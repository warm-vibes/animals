//! The viewers Telegram vouches for, each one row of the book kept over visits: who they are, how they first came,
//! whether the bot may write to them, and how far each has come: opened the island, did something in it for
//! nothing, asked for an invoice, paid. Read by the admins as a funnel, by where people came from.
//!
//! Nothing here stands in the way of a viewer or of money: a row that could not be written is said in the log and
//! the viewer is answered all the same, and who has paid is read from the payments themselves.

use crate::hub::unix;
use crate::pay::Book;
use crate::link;
use rusqlite::{params, OptionalExtension};
use serde::Serialize;
use std::collections::BTreeMap;

/// The table, made with the book. Whoever paid an earlier server is in it from the start: a customer of old is
/// not to be counted as a newcomer when they open the island next.
pub const TABLE: &str = "CREATE TABLE IF NOT EXISTS people (uid INTEGER PRIMARY KEY, name TEXT NOT NULL DEFAULT '',
         code TEXT UNIQUE DEFAULT (lower(hex(randomblob(5)))), first REAL NOT NULL, last REAL NOT NULL, src TEXT NOT NULL DEFAULT '',
         writes INTEGER NOT NULL DEFAULT 0, tz INTEGER, opened REAL, acted REAL, billed REAL);
     INSERT OR IGNORE INTO people (uid, name, first, last)
         SELECT uid, COALESCE(MAX(name), ''), MIN(COALESCE(made, 0)), MAX(COALESCE(made, 0)) FROM orders WHERE gift = 0 AND uid > 0 AND charge <> '' GROUP BY uid;";

/// Seconds a funnel looks back over: those who first came in the last week.
const WEEK: u64 = 7 * 86_400;
/// Places people came from shown to the admins, the busiest first.
const PLACES: usize = 12;
/// Minutes a clock on Earth may stand from Greenwich's, a day's worth of them and no more.
const CLOCK: i64 = 14 * 60;

/// A viewer heard from: what is known of them just now.
pub struct Seen<'a> {
    pub uid: i64,
    pub name: &'a str,
    /// The link they came by, whole; kept, by the place it was met at, only when they are new here.
    pub start: Option<&'a str>,
    /// True when the bot may write to them; false when that is not known.
    pub writes: bool,
    /// Their clock against Greenwich's, in minutes, when their page has told it.
    pub tz: Option<i64>,
    /// They have the island open; not so for one who only wrote to the bot.
    pub opened: bool,
}

/// What a viewer does the first time, besides opening the island and paying.
#[derive(Debug, Clone, Copy)]
pub enum Step {
    /// A vote, a cheer or a ward: something that costs nothing.
    Acted,
    /// An invoice made for them.
    Billed,
}

/// How many came that far, and the stars they have paid for powers carried out.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Funnel {
    /// Where they came from: `link::source`'s word, "r" for all friends together, "" for no link at all.
    pub src: String,
    pub came: u64,
    pub opened: u64,
    pub acted: u64,
    pub billed: u64,
    pub paid: u64,
    pub stars: u64,
}

impl Funnel {
    fn add(&mut self, other: &Self) {
        self.came += other.came;
        self.opened += other.opened;
        self.acted += other.acted;
        self.billed += other.billed;
        self.paid += other.paid;
        self.stars += other.stars;
    }
}

impl Book {
    /// Writes down that a viewer was heard from, and says the code their own link to friends has. The place they
    /// came from is the first one, for good.
    pub fn seen(&self, who: &Seen) -> Option<String> {
        let now = unix() as f64;
        let src = who.start.and_then(link::source).unwrap_or_default();
        // The friend whose link brought them binds them only as their row is made: later links change nothing.
        let friend = who.start.and_then(link::read).and_then(|link| link.friend);
        let tz = who.tz.filter(|minutes| (-CLOCK..=CLOCK).contains(minutes));
        self.lightly(|db| {
            db.query_row(
                "INSERT INTO people (uid, name, first, last, src, writes, tz, opened, by) VALUES (?1, ?2, ?3, ?3, ?4, ?5, ?6, ?7, (SELECT uid FROM people WHERE code=?8 AND uid<>?1))
                 ON CONFLICT(uid) DO UPDATE SET name=excluded.name, last=excluded.last, writes=MAX(writes, excluded.writes),
                     tz=COALESCE(excluded.tz, tz), opened=COALESCE(opened, excluded.opened)
                 RETURNING code",
                params![who.uid, who.name, now, src, who.writes, tz, who.opened.then_some(now), friend],
                |row| row.get::<_, Option<String>>(0),
            )
            .optional()
        })
        .flatten()
        .flatten()
    }

    /// Notes the first time a viewer came this far; any later time changes nothing.
    pub fn step(&self, uid: i64, step: Step) {
        let column = match step {
            Step::Acted => "acted",
            Step::Billed => "billed",
        };
        self.lightly(|db| db.execute(&format!("UPDATE people SET {column}=?1 WHERE uid=?2 AND {column} IS NULL"), params![unix() as f64, uid]));
    }

    /// A viewer is here just now, whatever they do. Written once in ten minutes: a page that is open says it far
    /// oftener, and the book is the payments' too.
    pub fn here(&self, uid: i64) {
        self.lightly(|db| db.execute("UPDATE people SET last=?1 WHERE uid=?2 AND last < ?1 - 600", params![unix() as f64, uid]));
    }

    /// Whether the bot may write to a viewer, when Telegram says it changed: they stopped the bot, or let it on.
    pub fn may_write(&self, uid: i64, may: bool) {
        self.with(|db| db.execute("UPDATE people SET writes=?1 WHERE uid=?2", params![may, uid]));
    }

    /// How far those who first came in the last week have come, by where they came from, the most first; and all
    /// of them together, those from places not shown too.
    pub fn funnel(&self) -> (Vec<Funnel>, Funnel) {
        let since = unix().saturating_sub(WEEK) as f64;
        let rows = self.with(|db| {
            db.prepare(
                "SELECT src, COUNT(*), COUNT(opened), COUNT(acted), COUNT(billed), COALESCE(SUM(uid IN (SELECT uid FROM payments)), 0), COALESCE(SUM(stars), 0)
                 FROM people LEFT JOIN (SELECT uid AS payer, SUM(stars) AS stars FROM orders WHERE state='done' AND gift=0 GROUP BY uid) ON payer=uid
                 WHERE first > ?1 GROUP BY src",
            )?
            .query_map([since], |row| Ok(Funnel { src: row.get(0)?, came: row.get(1)?, opened: row.get(2)?, acted: row.get(3)?, billed: row.get(4)?, paid: row.get(5)?, stars: row.get(6)? }))?
            .collect::<rusqlite::Result<Vec<_>>>()
        });
        let (mut places, mut all) = (BTreeMap::<String, Funnel>::new(), Funnel::default());
        for row in rows.unwrap_or_default() {
            all.add(&row);
            // Each friend has a code of their own: together they are one place.
            let src = if row.src.starts_with("r_") { "r".to_owned() } else { row.src.clone() };
            places.entry(src.clone()).or_insert_with(|| Funnel { src, ..Funnel::default() }).add(&row);
        }
        let mut places: Vec<Funnel> = places.into_values().collect();
        places.sort_by_key(|place| std::cmp::Reverse(place.came));
        places.truncate(PLACES);
        (places, all)
    }

    /// The beginning of a link that opens the island, to be followed by where it is met (`link`): straight into
    /// the Mini App when the bot has one of its own, else into a chat with the bot, whose answer has a button to
    /// it. None until the bot has told Telegram's name for it.
    pub fn door(&self) -> Option<String> {
        self.get("door").filter(|door| !door.is_empty())
    }
}

/// The beginning of a link into the island, by what Telegram says of the bot (`getMe`).
#[must_use]
pub fn door_of(username: &str, main_app: bool) -> String {
    if username.is_empty() { String::new() } else { format!("https://t.me/{username}?{}=", if main_app { "startapp" } else { "start" }) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tg::came_by;
    use crate::pay::{Order, Paid};

    fn book(name: &str) -> (Book, std::path::PathBuf) {
        let path = std::env::temp_dir().join(format!("island-people-{name}-{}", std::process::id()));
        let _ = std::fs::remove_file(&path);
        (Book::open(&path).expect("a book"), path)
    }

    fn who<'a>(uid: i64, start: Option<&'a str>) -> Seen<'a> {
        Seen { uid, name: "Аня", start, writes: false, tz: None, opened: true }
    }

    /// A viewer's row: name, src, writes, tz.
    fn row(book: &Book, uid: i64) -> (String, String, bool, Option<i64>) {
        book.with(|db| db.query_row("SELECT name, src, writes, tz FROM people WHERE uid=?1", [uid], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)))).expect("a row")
    }

    #[test]
    fn a_viewer_is_one_row_and_the_place_they_first_came_from_stays() {
        let (book, path) = book("row");
        let code = book.seen(&who(7, Some("tv-p_rain"))).expect("a code");
        assert_eq!(came_by(&format!("r_{code}")), Some(format!("r_{code}").as_str()), "their code makes a link: {code}");
        assert_eq!(row(&book, 7), ("Аня".to_owned(), "tv".to_owned(), false, None));
        let again = Seen { name: "Анна", writes: true, tz: Some(180), ..who(7, Some("ch_12")) };
        assert_eq!(book.seen(&again), Some(code.clone()), "the same code for good");
        assert_eq!(row(&book, 7), ("Анна".to_owned(), "tv".to_owned(), true, Some(180)));
        // What is not told is not forgotten, and a clock no place on Earth has is not one.
        assert_eq!(book.seen(&Seen { tz: Some(99_999), ..who(7, None) }), Some(code.clone()));
        assert_eq!(row(&book, 7), ("Аня".to_owned(), "tv".to_owned(), true, Some(180)));
        book.may_write(7, false);
        assert!(!row(&book, 7).2);
        assert_ne!(book.seen(&who(8, Some("<b>"))), Some(code));
        assert_eq!(row(&book, 8).1, "", "a link written wrong is no place");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn the_funnel_counts_people_by_where_they_came_from() {
        let (book, path) = book("funnel");
        for (uid, start) in [(1, Some("tv")), (2, Some("tv-p_rain")), (3, Some("r_0a1b2c3d4e")), (4, Some("r_ffffffffff")), (5, None)] {
            assert!(book.seen(&who(uid, start)).is_some());
        }
        // Wrote to the bot and never opened the island.
        assert!(book.seen(&Seen { opened: false, ..who(6, Some("tv")) }).is_some());
        for _ in 0..2 {
            book.step(1, Step::Acted);
            book.step(2, Step::Acted);
            book.step(2, Step::Billed);
        }
        let order = |id: &str| Order { id: id.to_owned(), uid: 2, name: "Аня".to_owned(), power: "rain".to_owned(), kind: None, stars: 25, gift: false, charge: None };
        for (id, charge) in [("a", "c1"), ("b", "c2")] {
            assert!(book.make(&order(id)));
            assert_eq!(book.paid(id, 2, charge, 25), Some(Paid::Fresh));
        }
        assert_eq!(book.close("a", "done", ""), Some(true));
        let (places, all) = book.funnel();
        let funnel = |src: &str, counts: [u64; 6]| Funnel { src: src.to_owned(), came: counts[0], opened: counts[1], acted: counts[2], billed: counts[3], paid: counts[4], stars: counts[5] };
        assert_eq!(places, [funnel("tv", [3, 2, 2, 1, 1, 25]), funnel("r", [2, 2, 0, 0, 0, 0]), funnel("", [1, 1, 0, 0, 0, 0])]);
        assert_eq!(all, funnel("", [6, 5, 2, 1, 1, 25]));
        // One who came long ago is no longer of the week.
        book.with(|db| db.execute("UPDATE people SET first=1 WHERE uid=2", [])).expect("sql");
        assert_eq!(book.funnel().1, funnel("", [5, 4, 1, 0, 0, 0]));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn who_paid_an_earlier_server_is_no_newcomer() {
        let (book, path) = book("before");
        book.with(|db| {
            db.execute_batch(
                "DROP TABLE people;
                 INSERT INTO orders (id, uid, name, stars, state, gift, charge, made) VALUES ('a', 7, 'Аня', 25, 'done', 0, 'c1', 100.0), ('b', 7, 'Анна', 25, 'done', 0, 'c2', 200.0),
                     ('c', 8, NULL, 25, 'new', 0, NULL, 100.0), ('d', 9, 'Админ', 25, 'done', 1, NULL, 100.0), ('e', -1, 'Разработчик', 25, 'done', 0, 'c3', 100.0);",
            )
        })
        .expect("sql");
        drop(book);
        let book = Book::open(&path).expect("a book");
        let known: Vec<(i64, f64)> = book.with(|db| db.prepare("SELECT uid, first FROM people")?.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?.collect()).expect("people");
        assert_eq!(known, [(7, 100.0)]);
        assert!(book.seen(&who(7, Some("tv"))).is_some());
        assert_eq!((row(&book, 7).1.as_str(), book.funnel().1), ("", Funnel::default()));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_link_opens_the_app_at_once_when_the_bot_has_one() {
        assert_eq!(door_of("island_bot", true), "https://t.me/island_bot?startapp=");
        assert_eq!(door_of("island_bot", false), "https://t.me/island_bot?start=");
        assert_eq!(door_of("", true), "");
    }
}
