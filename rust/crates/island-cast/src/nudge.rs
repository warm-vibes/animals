//! When the bot may write to somebody of its own accord, and which of the news it takes. Pure rules over one small row
//! for each person; what the news are, the world says.

use crate::clan::MOSCOW;
use crate::hub::unix;
use crate::pay::Book;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

/// Letters a day at most, and seconds from one to the next.
pub const A_DAY: u8 = 5;
pub const APART: u64 = 9000;
/// Hours of the day, Moscow's, within which one is written.
pub const HOURS: std::ops::Range<u64> = 10..22;
/// Not within so many seconds of playing.
pub const PLAYED: u64 = 3600;
/// After so many that nobody answered, one a day.
pub const TIRED: u8 = 6;

/// Of the letters to one person.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Told {
    pub sent: u64,
    /// How many on the day the last was sent.
    pub today: u8,
    pub last: String,
    /// In a row, neither pressed nor followed by a visit.
    pub missed: u8,
    /// When they last had the page open.
    pub visited: u64,
    /// When their animal was last fed for nothing; and what was so when they were last written to: which animal, its
    /// young, and those that led the line.
    pub fed: u64,
    pub mark: [u32; 3],
}

const fn day(at: u64) -> u64 {
    (at + MOSCOW) / 86_400
}

impl Told {
    /// Whether a letter may be written at this moment.
    #[must_use]
    pub fn may(&self, now: u64) -> bool {
        let hour = (now + MOSCOW) % 86_400 / 3600;
        let since = now.saturating_sub(self.sent);
        HOURS.contains(&hour)
            && now.saturating_sub(self.visited) >= PLAYED
            && since >= APART
            && (day(now) != day(self.sent) || self.today < A_DAY)
            && (self.missed < TIRED || since >= 86_400)
    }

    /// The first of the kinds of news that is not the kind last told, if there is one.
    #[must_use]
    pub fn pick(&self, kinds: &[&str]) -> Option<usize> {
        kinds.iter().position(|kind| *kind != self.last)
    }

    pub fn wrote(&mut self, kind: &str, now: u64) {
        self.today = if day(now) == day(self.sent) { self.today.saturating_add(1) } else { 1 };
        self.missed = self.missed.saturating_add(1);
        (self.sent, self.last) = (now, kind.to_owned());
    }
}

pub fn migrate(db: &Connection) -> rusqlite::Result<()> {
    db.execute_batch("CREATE TABLE IF NOT EXISTS nudges (uid INTEGER PRIMARY KEY, told TEXT)")
}

/// Telegram's words that say nobody is there to be written to, now or later.
#[must_use]
pub fn gone(said: &str) -> bool {
    said.starts_with("Forbidden") || said.contains("chat not found") || said.contains("deactivated")
}

impl Book {
    pub(crate) fn told(db: &Connection, uid: i64) -> rusqlite::Result<Told> {
        let row: Option<String> = db.query_row("SELECT told FROM nudges WHERE uid=?1", [uid], |row| row.get(0)).optional()?;
        Ok(row.and_then(|told| serde_json::from_str(&told).ok()).unwrap_or_default())
    }

    pub(crate) fn retold<T>(&self, uid: i64, change: impl FnOnce(&mut Told) -> T) -> Option<T> {
        self.with(|db| {
            let mut told = Self::told(db, uid)?;
            let said = change(&mut told);
            db.execute("INSERT INTO nudges VALUES (?1, ?2) ON CONFLICT(uid) DO UPDATE SET told=excluded.told", params![uid, serde_json::to_string(&told).unwrap_or_default()])?;
            Ok(said)
        })
    }

    /// Takes one of the news for a letter to go now, and notes it as written before it is sent: a crash loses a
    /// letter and never sends it twice. Which, and whether it is the first of all; none when nothing may be written.
    pub fn nudge(&self, uid: i64, kinds: &[&str], now: u64) -> Option<(usize, bool)> {
        let may = self.with(|db| Ok(db.query_row("SELECT p.writes AND COALESCE(k.quiet, 0)=0 AND p.last <= ?2 FROM people p LEFT JOIN keepers k ON k.uid=p.uid WHERE p.uid=?1", params![uid, now.saturating_sub(PLAYED) as f64], |row| row.get::<_, bool>(0)).optional()?.unwrap_or(false) && Self::told(db, uid)?.may(now)))?;
        if !may {
            return None;
        }
        self.retold(uid, |told| {
            let first = told.sent == 0;
            let n = told.pick(kinds)?;
            told.wrote(kinds[n], now);
            Some((n, first))
        })
        .flatten()
    }

    /// They have the page open just now.
    pub fn visited(&self, uid: i64) {
        self.retold(uid, |told| (told.missed, told.visited) = (0, unix()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Noon in Moscow, of some day.
    const NOON: u64 = 20_000 * 86_400 + 9 * 3600;

    #[test]
    fn letters_keep_their_hours_their_distance_and_their_number() {
        let mut told = Told::default();
        assert!(told.may(NOON));
        for (hour, may) in [(9, false), (10, true), (21, true), (22, false), (3, false)] {
            assert_eq!(told.may(NOON - 12 * 3600 + hour * 3600), may, "{hour}");
        }
        told.wrote("born", NOON);
        assert!(!told.may(NOON + APART - 1) && told.may(NOON + APART));
        assert_eq!((told.pick(&["born", "close"]), told.pick(&["born"])), (Some(1), None), "never one kind twice running");
        let early = NOON - 2 * 3600;
        let mut many = Told::default();
        let sent = (0..12 * 60).filter(|minute| { let now = early + minute * 60; let may = many.may(now); if may { many.wrote("x", now) } may }).count();
        assert_eq!(sent, 5, "from ten to ten");
        many.today = A_DAY;
        assert!(!many.may(many.sent + 1) && many.may(NOON + 86_400));
        assert!(!Told { visited: NOON - PLAYED + 1, ..Told::default() }.may(NOON) && Told { visited: NOON - PLAYED, ..Told::default() }.may(NOON));
    }

    #[test]
    fn whoever_answers_nothing_is_written_to_once_a_day() {
        let mut told = Told::default();
        for n in 0..6 {
            told.wrote("x", NOON - 86_400 + n);
        }
        assert!(!told.may(NOON) && told.may(NOON + 5));
        told.missed = 0;
        (told.sent, told.today) = (NOON - APART, 1);
        assert!(told.may(NOON), "one press, and it is as before");
        assert!(gone("Forbidden: bot was blocked by the user") && !gone("Too Many Requests: retry after 5"));
    }
}
