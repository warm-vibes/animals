//! The evening letter: at most one a day to a viewer who lets the bot write to them, in the evening where they
//! are, about their own animal and the island as it is today, all of it true. Nothing is sent to one who was here
//! in the last hours, or when there is nothing to tell; «Тише» under each letter ends them for good.
//!
//! Off until the admins turn it on. The tales are written into the book all the while, so that the first evening
//! has something to say.

use crate::hub::{unix, Hub, Now};
use crate::outbox::{self, Letter, EVENING};
use crate::pay::Book;
use crate::wards::{Tale, Wards};
use island_core::Kind;
use island_world::animal::Cause;
use island_world::tell::capital;
use rusqlite::{params, OptionalExtension, Transaction, TransactionBehavior};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

/// Viewers with an animal of their own, now or once: its tale and when that last changed, whether they asked for
/// silence, when they were last written to, and how many letters in a row they did not come back after.
pub const TABLE: &str = "CREATE TABLE IF NOT EXISTS keepers (uid INTEGER PRIMARY KEY, tale TEXT, alive INTEGER NOT NULL DEFAULT 0, changed REAL NOT NULL DEFAULT 0,
         quiet INTEGER NOT NULL DEFAULT 0, sent REAL NOT NULL DEFAULT 0, missed INTEGER NOT NULL DEFAULT 0);";

/// What the button «Тише» sends back.
pub const HUSH: &str = "hush";

/// Whom may be written to at `?1`: they let the bot, did not ask for silence, and were not here for three hours.
const MAY: &str = "p.writes=1 AND p.uid > 0 AND COALESCE(k.quiet, 0)=0 AND p.last < ?1 - 10800";
/// Who has a letter due at `?1`. Seen in the last three weeks; with an animal alive, or something of it not told
/// yet; not written to in the last twenty hours, nor, after three letters they did not come back for, in the last
/// week; and it is between seven and nine in the evening where they are, or in Moscow when that is not known.
const DUE: &str = "p.last > ?1 - 1814400 AND k.tale IS NOT NULL AND (k.alive=1 OR k.changed > k.sent)
     AND k.sent < ?1 - 72000 AND NOT (k.missed >= 3 AND k.sent > p.last AND k.sent > ?1 - 604800)
     AND (CAST(?1 AS INTEGER) + COALESCE(p.tz, 180) * 60) % 86400 BETWEEN 68400 AND 75599";
/// Letters at most in a day in all, and in one pass: the bot's calls are few, and payments need them.
const A_DAY: usize = 5000;
const A_PASS: usize = 40;
const PASS: Duration = Duration::from_secs(20);
/// Seconds a letter may wait for its turn.
const LIVES: u64 = 3600;

#[must_use]
pub fn on(book: &Book) -> bool {
    book.get("push").is_some_and(|on| on == "1")
}

/// Turns the letters on or off; false when that could not be written.
pub fn switch(book: &Book, on: bool) -> bool {
    if !on {
        book.give_up_waiting(EVENING, "off");
    }
    book.set("push", if on { "1" } else { "" })
}

impl Book {
    /// Whether a viewer may be written to at this moment.
    pub fn may_call(&self, uid: i64, now: u64) -> bool {
        self.with(|db| db.query_row(&format!("SELECT 1 FROM people p LEFT JOIN keepers k ON k.uid=p.uid WHERE {MAY} AND p.uid=?2"), params![now as f64, uid], |_| Ok(())).optional()).flatten().is_some()
    }

    /// Whether a viewer lets the bot write to them, and whether they asked it to be silent.
    pub fn letters(&self, uid: i64) -> (bool, bool) {
        self.with(|db| db.query_row("SELECT p.writes, COALESCE(k.quiet, 0) FROM people p LEFT JOIN keepers k ON k.uid=p.uid WHERE p.uid=?1", [uid], |row| Ok((row.get(0)?, row.get(1)?))).optional())
            .flatten()
            .unwrap_or((false, false))
    }

    /// A viewer asks for silence, or takes it back. False when that could not be written.
    pub fn hush(&self, uid: i64, quiet: bool) -> bool {
        self.with(|db| db.execute("INSERT INTO keepers (uid, quiet) VALUES (?1, ?2) ON CONFLICT(uid) DO UPDATE SET quiet=excluded.quiet", params![uid, quiet])).is_some()
    }

    /// Viewers a letter could go to, were it evening for them; and letters made in the last day.
    pub fn reach(&self) -> (u64, u64) {
        let now = unix();
        let may = self.with(|db| db.query_row("SELECT COUNT(*) FROM people p JOIN keepers k ON k.uid=p.uid WHERE p.writes=1 AND p.uid > 0 AND k.quiet=0 AND k.tale IS NOT NULL", [], |row| row.get(0)));
        (may.unwrap_or(0), self.lately(EVENING, now.saturating_sub(86_400)).map_or(0, |sent| sent.len() as u64))
    }

    /// The tales of animals alive when they were last written down.
    pub fn tales(&self) -> HashMap<i64, Tale> {
        let rows = self.with(|db| db.prepare("SELECT uid, tale FROM keepers WHERE alive=1")?.query_map([], |row| Ok((row.get(0)?, row.get::<_, String>(1)?)))?.collect::<rusqlite::Result<Vec<_>>>());
        rows.unwrap_or_default().into_iter().filter_map(|(uid, tale)| Some((uid, serde_json::from_str(&tale).ok()?))).collect()
    }

    fn keep_tales(&self, tales: &[(i64, Tale)], now: u64) -> bool {
        self.with(|db| {
            let all = Transaction::new_unchecked(db, TransactionBehavior::Immediate)?;
            for (uid, tale) in tales {
                all.execute(
                    "INSERT INTO keepers (uid, tale, alive, changed) VALUES (?1, ?2, ?3, ?4) ON CONFLICT(uid) DO UPDATE SET tale=excluded.tale, alive=excluded.alive, changed=excluded.changed",
                    params![uid, serde_json::to_string(tale).unwrap_or_default(), tale.alive, now as f64],
                )?;
            }
            all.commit()
        })
        .is_some()
    }

    /// Those whose letter is due now, the longest without one first.
    fn due(&self, now: u64, most: usize) -> Vec<(i64, i64, Tale)> {
        let rows = self.with(|db| {
            db.prepare(&format!("SELECT p.uid, COALESCE(p.tz, 180), k.tale FROM people p JOIN keepers k ON k.uid=p.uid WHERE {MAY} AND {DUE} ORDER BY k.sent, p.uid LIMIT ?2"))?
                .query_map(params![now as f64, most as i64], |row| Ok((row.get(0)?, row.get(1)?, row.get::<_, String>(2)?)))?
                .collect::<rusqlite::Result<Vec<_>>>()
        });
        let (mut due, mut strange) = (Vec::new(), Vec::new());
        for (uid, tz, tale) in rows.unwrap_or_default() {
            match serde_json::from_str(&tale) {
                Ok(tale) => due.push((uid, tz, tale)),
                Err(_) => strange.push(uid),
            }
        }
        self.pass_by(&strange, now);
        due
    }

    /// Tales a later version of the server wrote, which this one cannot read, are kept as they are; their viewers are
    /// taken for written to, or they would stand before all others in every pass.
    fn pass_by(&self, strange: &[i64], now: u64) {
        if strange.is_empty() {
            return;
        }
        eprintln!("push: {} tales cannot be read by this server; their viewers get no letter today", strange.len());
        self.with(|db| {
            let all = Transaction::new_unchecked(db, TransactionBehavior::Immediate)?;
            for uid in strange {
                all.execute("UPDATE keepers SET sent=?1 WHERE uid=?2", params![now as f64, uid])?;
            }
            all.commit()
        });
    }

    /// Writes evening letters down together with their viewers having been written to, all in one: a write each
    /// would keep payments waiting. How many were new.
    fn call(&self, letters: &[Letter], now: u64) -> usize {
        if letters.is_empty() {
            return 0;
        }
        self.with(|db| {
            let all = Transaction::new_unchecked(db, TransactionBehavior::Immediate)?;
            let mut made = 0;
            for letter in letters {
                made += usize::from(outbox::put(&all, letter, now)?);
                all.execute(
                    "UPDATE keepers SET missed = CASE WHEN COALESCE((SELECT last FROM people WHERE people.uid=keepers.uid), 0) > sent THEN 1 ELSE missed + 1 END, sent=?1 WHERE uid=?2",
                    params![now as f64, letter.chat],
                )?;
            }
            all.commit()?;
            Ok(made)
        })
        .unwrap_or(0)
    }
}

/// «1 детёныш», «2 детёныша», «5 детёнышей».
fn young(n: u32) -> String {
    let word = match (n % 10, n % 100) {
        (1, tens) if tens != 11 => "детёныш",
        (2..=4, tens) if !(12..=14).contains(&tens) => "детёныша",
        _ => "детёнышей",
    };
    format!("{n} {word}")
}

/// How an animal's life ended, in a few plain words and no more grief than there is.
#[must_use]
pub fn end_of(tale: &Tale) -> String {
    let how = match tale.cause {
        _ if tale.ended => return format!("Остров, где {} {}, погиб, но родился новый", tale.she("жила", "жил"), tale.name),
        Some(Cause::Age) => tale.she("прожила долгую жизнь", "прожил долгую жизнь"),
        Some(Cause::Hunger) => tale.she("не пережила голод", "не пережил голод"),
        Some(Cause::Thirst) => tale.she("не пережила сушь", "не пережил сушь"),
        Some(Cause::Killed) => tale.she("не ушла от хищника", "не ушёл от хищника"),
        Some(Cause::Fire) => tale.she("не спаслась от пожара", "не спасся от пожара"),
        Some(Cause::Sickness) => tale.she("не пережила мор", "не пережил мор"),
        Some(Cause::Cold) => tale.she("не пережила стужу", "не пережил стужу"),
        Some(Cause::Meteor) => tale.she("погибла под метеоритом", "погиб под метеоритом"),
        Some(Cause::Heat) => tale.she("не пережила зной", "не пережил зной"),
        None => tale.she("осталась в памяти острова", "остался в памяти острова"),
    };
    format!("{} {how}", tale.name)
}

/// The viewer's own animal, in one sentence with no stop after it.
fn own(tale: &Tale) -> String {
    let many = tale.young;
    if !tale.alive {
        // Of those born to a whole line it is not known whose they were.
        let left = if many > 0 && tale.heirs == 0 && !tale.ended {
            format!(", но {} {many} {}", tale.she("оставила", "оставил"), if many % 10 == 1 && many % 100 != 11 { "детёныша" } else { "детёнышей" })
        } else {
            String::new()
        };
        return format!("{}{left}", end_of(tale));
    }
    let state = if tale.sick {
        tale.she("приболела, но держится", "приболел, но держится")
    } else if tale.hungry {
        tale.she("проголодалась и ищет еду", "проголодался и ищет еду")
    } else {
        tale.she("сыта и здорова", "сыт и здоров")
    };
    let kin = match (many, tale.heirs) {
        (0, _) => String::new(),
        (_, 0) => format!(", у {} уже {}", tale.she("неё", "него"), young(many)),
        _ => format!(", в роду уже {}", young(many)),
    };
    if tale.heirs > 0 { format!("Твой род ведёт {}: {state}{kin}", tale.name) } else { format!("{} {state}{kin}", tale.name) }
}

/// The last few of a kind, as they are told of here and in the channel.
#[must_use]
pub fn last_of(kind: Kind, left: u32) -> String {
    if left == 1 { format!("Из {} на острове остался всего один зверь", kind.life().of_many) } else { format!("{} на острове последние: их всего {left}", capital(kind.life().many)) }
}

/// The island today, in one sentence: what weighs most.
fn today(now: &Now) -> String {
    let kind = |wanted: fn(u32) -> bool| Kind::ALL.into_iter().find(|kind| wanted(now.counts[kind.index()]));
    if now.stage == 2 {
        return "Остров сегодня в аду, и ему очень нужна помощь".to_owned();
    }
    if let Some(kind) = kind(|left| left == 0) {
        return format!("{} сегодня на острове нет, вернуть их может ковчег", capital(kind.life().of_many));
    }
    if let Some(kind) = kind(|left| left < crate::call::FEW) {
        return last_of(kind, now.counts[kind.index()]);
    }
    if now.stage == 1 {
        return "На острове золотой век, всё цветёт".to_owned();
    }
    let season = ["весна", "лето", "осень", "зима"][usize::from(now.season.min(3))];
    format!("На острове сейчас {season}, гармония {:.0}%", now.mood)
}

#[must_use]
pub fn words(tale: &Tale, now: &Now) -> String {
    format!("{}. {}.", own(tale), today(now))
}

/// Writes down the tales that changed.
fn keep(wards: &std::sync::Mutex<Wards>, book: &Book, now: u64) {
    let changed = wards.lock().map(|mut wards| wards.changed()).unwrap_or_default();
    // Not under the lock: the world's thread waits for it.
    if !changed.is_empty()
        && !book.keep_tales(&changed, now)
        && let Ok(mut wards) = wards.lock()
    {
        wards.keep(changed.iter().map(|(uid, _)| *uid));
    }
}

/// Writes the letters that are due; how many.
fn evening(hub: &Hub, book: &Book, now: u64) -> usize {
    let Some(state) = hub.now.read().ok().map(|state| state.clone()) else { return 0 };
    // Of a world that is silent or has just died nothing true can be said.
    if !on(book) || state.ended || now as f64 - state.at > 20.0 {
        return 0;
    }
    let Some(sent) = book.lately(EVENING, now.saturating_sub(86_400)) else { return 0 };
    let letter = |(uid, tz, kept): (i64, i64, Tale)| {
        let tale = hub.wards.lock().ok().and_then(|wards| wards.of(uid).cloned()).unwrap_or(kept);
        let day = (now as i64 + tz * 60) / 86_400;
        Letter { key: format!("evening:{uid}:{day}"), sort: EVENING, chat: uid, text: words(&tale, &state), button: "На остров", link: "dm", to: if tale.alive { format!("-a_{}_{}", tale.world, tale.id) } else { String::new() }, until: now + LIVES, ..Letter::default() }
    };
    let letters: Vec<Letter> = book.due(now, A_PASS.min(A_DAY.saturating_sub(sent.len()))).into_iter().map(letter).collect();
    book.call(&letters, now)
}

/// Keeps the tales, and writes the evening's letters when they are on, for as long as the server runs.
pub async fn run(hub: Arc<Hub>, book: Arc<Book>) {
    loop {
        tokio::time::sleep(PASS).await;
        keep(&hub.wards, &book, unix());
        // One in the evening is for when none are written by day.
        let made = if crate::voice::on(&book) { 0 } else { evening(&hub, &book, unix()) };
        if made > 0 {
            println!("push: {made} evening letters");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::outbox::Carrier;
    use crate::pay::tests::{shared, wait, Telegram};
    use crate::people::Seen;
    use serde_json::json;

    fn tale() -> Tale {
        Tale { id: 3, world: 1, kind: Kind::Deer, name: "Ласка".to_owned(), female: true, alive: true, cause: None, ended: false, young: 0, heirs: 0, hungry: false, sick: false, weak: false, hunted: false, moment: None }
    }

    /// Half past seven in the evening in Moscow, today.
    fn half_past_seven() -> u64 {
        unix() / 86_400 * 86_400 + 16 * 3600 + 1800
    }

    fn hub_at(now: u64) -> Hub {
        let (asks, _) = std::sync::mpsc::channel();
        let hub = Hub::new(asks);
        *hub.now.write().expect("now") = Now { at: now as f64, number: 1, counts: [40, 9, 7, 30, 20], mood: 63.0, ..Now::default() };
        hub
    }

    /// A viewer with an animal, who let the bot write and was last here so many hours before `now`.
    fn viewer(book: &Book, uid: i64, tz: Option<i64>, now: u64, hours: u64) {
        assert!(book.seen(&Seen { uid, name: "Аня", start: None, writes: true, tz, opened: true }).is_some());
        here(book, uid, now - hours * 3600);
        assert!(book.keep_tales(&[(uid, tale())], now - hours * 3600));
    }

    fn here(book: &Book, uid: i64, at: u64) {
        book.with(|db| db.execute("UPDATE people SET last=?1 WHERE uid=?2", params![at as f64, uid])).expect("sql");
    }

    fn written(book: &Book) -> Vec<i64> {
        book.with(|db| db.prepare("SELECT chat FROM outbox ORDER BY id")?.query_map([], |row| row.get(0))?.collect()).expect("letters")
    }

    #[test]
    fn one_letter_a_day_in_the_viewers_own_evening_and_only_to_who_wants_it() {
        let (book, path) = shared("push-who");
        let now = half_past_seven();
        let hub = hub_at(now);
        viewer(&book, 1, Some(180), now, 5);
        viewer(&book, 2, None, now, 5);
        viewer(&book, 3, Some(600), now, 5); // it is past two at night in Vladivostok
        viewer(&book, 4, Some(180), now, 2); // was here two hours ago
        viewer(&book, 5, Some(180), now, 24 * 22); // has not come for three weeks
        viewer(&book, 6, Some(180), now, 5);
        book.may_write(6, false);
        viewer(&book, 7, Some(180), now, 5);
        assert!(book.hush(7, true));
        assert!(book.seen(&Seen { uid: 8, name: "Боря", start: None, writes: true, tz: None, opened: true }).is_some());
        here(&book, 8, now - 5 * 3600); // never had an animal
        assert_eq!((evening(&hub, &book, now), written(&book).len()), (0, 0), "off until it is turned on");
        assert!(switch(&book, true));
        assert_eq!((evening(&hub, &book, now), written(&book)), (2, vec![1, 2]));
        // Not again that evening, nor by a server started anew.
        assert_eq!(evening(&hub_at(now + 600), &Book::open(&path).expect("the book"), now + 600), 0);
        // Vladivostok's own evening is Moscow's noon.
        let noon = now - 7 * 3600 + 86_400;
        assert_eq!((evening(&hub_at(noon), &book, noon), written(&book).last()), (1, Some(&3)));
        // A silent world, and a dead one, have nothing to say.
        let tomorrow = now + 86_400;
        assert_eq!(evening(&hub, &book, tomorrow), 0);
        let dead = hub_at(tomorrow);
        dead.now.write().expect("now").ended = true;
        assert_eq!(evening(&dead, &book, tomorrow), 0);
        assert_eq!(evening(&hub_at(tomorrow), &book, tomorrow), 3, "the first two, and the one who was here the day before");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn who_does_not_come_back_is_written_to_less_and_a_told_end_is_not_told_twice() {
        let (book, path) = shared("push-less");
        let start = half_past_seven();
        assert!(switch(&book, true));
        viewer(&book, 1, Some(180), start, 5);
        let on_day = |day: u64| evening(&hub_at(start + day * 86_400), &book, start + day * 86_400);
        let got: Vec<u64> = (0..18).filter(|day| on_day(*day) == 1).collect();
        assert_eq!(got, [0, 1, 2, 9, 16], "three evenings, then once a week");
        here(&book, 1, start + 17 * 86_400 + 7200);
        let got: Vec<u64> = (18..22).filter(|day| on_day(*day) == 1).collect();
        assert_eq!(got, [18, 19, 20], "they came: every evening again");
        // The animal dies: told once, and then there is nothing new until there is.
        here(&book, 1, start + 21 * 86_400 + 7200);
        assert!(book.keep_tales(&[(1, Tale { alive: false, cause: Some(Cause::Age), ..tale() })], start + 21 * 86_400 + 7200));
        let got: Vec<u64> = (22..26).filter(|day| on_day(*day) == 1).collect();
        assert_eq!(got, [22]);
        assert!(book.tales().is_empty());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn tales_of_a_later_server_keep_no_one_elses_letter_back() {
        let (book, path) = shared("push-strange");
        let now = half_past_seven();
        assert!(switch(&book, true));
        for uid in 1..=A_PASS as i64 + 1 {
            viewer(&book, uid, Some(180), now, 5);
        }
        book.with(|db| db.execute("UPDATE keepers SET tale=replace(tale, '\"Deer\"', '\"Dragon\"') WHERE uid <= ?1", [A_PASS as i64])).expect("sql");
        assert_eq!(evening(&hub_at(now), &book, now), 0, "a pass full of tales that cannot be read");
        assert_eq!((evening(&hub_at(now), &book, now), written(&book)), (1, vec![A_PASS as i64 + 1]), "and the next has whoever stood behind them");
        let kept: i64 = book.with(|db| db.query_row("SELECT COUNT(*) FROM keepers WHERE tale LIKE '%Dragon%'", [], |row| row.get(0))).expect("a count");
        assert_eq!(kept, A_PASS as i64, "the tales are there for a server that can");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_letter_has_a_way_back_and_a_way_to_end_them() {
        let (book, path) = shared("push-sent");
        let now = unix();
        // The clock where they are is set so that it is evening there now.
        let tz = (68_400 + 1800 - (now % 86_400) as i64) / 60;
        let tz = if tz < -840 { tz + 1440 } else if tz > 840 { tz - 1440 } else { tz };
        assert!(switch(&book, true));
        for uid in [1, 2, 3] {
            viewer(&book, uid, Some(tz), now, 5);
        }
        assert_eq!(evening(&hub_at(now), &book, now), 3);
        here(&book, 2, now);
        wait(async {
            let telegram = Telegram::new(|_, body| if body["chat_id"] == 3 { Err("Forbidden: bot was blocked by the user".to_owned()) } else { Ok(json!({"message_id": 9})) }).await;
            let mut carrier = Carrier::new(book.clone(), telegram.bot.clone(), "https://island.example", &path);
            while carrier.carry().await {}
            let sent = telegram.sent("sendMessage");
            assert_eq!(sent.iter().map(|body| body["chat_id"].as_i64()).collect::<Vec<_>>(), [Some(1), Some(3)], "who came by in the meantime is let be");
            assert_eq!(sent[0]["text"], json!("Ласка сыта и здорова. На острове сейчас весна, гармония 63%."));
            assert_eq!(sent[0]["reply_markup"]["inline_keyboard"], json!([[{"text": "На остров", "web_app": {"url": "https://island.example/?s=dm-a_1_3"}}, {"text": "Тише", "callback_data": "hush"}]]));
        });
        assert_eq!((book.letters(1), book.letters(3)), ((true, false), (false, false)), "who blocked the bot is not written to again");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_tale_the_book_does_not_take_is_kept_for_the_next_time() {
        let (book, path) = shared("push-keep");
        let wards = std::sync::Mutex::new(Wards::from(HashMap::from([(1, tale())])));
        wards.lock().expect("wards").keep([1].into_iter());
        book.with(|db| db.execute_batch("PRAGMA query_only=ON")).expect("sql");
        keep(&wards, &book, 100);
        book.with(|db| db.execute_batch("PRAGMA query_only=OFF")).expect("sql");
        assert!(book.tales().is_empty());
        keep(&wards, &book, 100);
        assert_eq!(book.tales(), HashMap::from([(1, tale())]));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn every_letter_reads_well() {
        let causes = [Cause::Age, Cause::Hunger, Cause::Thirst, Cause::Killed, Cause::Fire, Cause::Sickness, Cause::Cold, Cause::Meteor, Cause::Heat];
        let mut tales = Vec::new();
        for female in [true, false] {
            for (young, heirs) in [(0, 0), (1, 0), (4, 0), (12, 3), (21, 0), (0, 2)] {
                let one = Tale { female, young, heirs, name: "Можжевельник".to_owned(), ..tale() };
                tales.extend([one.clone(), Tale { sick: true, ..one.clone() }, Tale { hungry: true, ..one.clone() }, Tale { alive: false, ended: true, ..one.clone() }, Tale { alive: false, ..one.clone() }]);
                tales.extend(causes.map(|cause| Tale { alive: false, cause: Some(cause), ..one.clone() }));
            }
        }
        let calm = Now { counts: [40, 9, 7, 30, 20], mood: 63.4, season: 3, ..Now::default() };
        let days = [calm.clone(), Now { stage: 1, ..calm.clone() }, Now { stage: 2, ..calm.clone() }, Now { counts: [40, 0, 7, 30, 20], ..calm.clone() }, Now { counts: [40, 9, 1, 30, 20], ..calm.clone() }, Now { counts: [40, 9, 4, 30, 20], ..calm.clone() }];
        for tale in &tales {
            for day in &days {
                let text = words(tale, day);
                assert!(text.chars().count() < 200 && text.ends_with('.') && text.matches(". ").count() == 1 && !text.contains("  ") && !text.contains(".."), "{text}");
            }
        }
        let says = |tale: Tale| own(&tale);
        assert_eq!(says(Tale { young: 4, ..tale() }), "Ласка сыта и здорова, у неё уже 4 детёныша");
        assert_eq!(says(Tale { young: 21, heirs: 2, ..tale() }), "Твой род ведёт Ласка: сыта и здорова, в роду уже 21 детёныш");
        assert_eq!(says(Tale { young: 2, alive: false, cause: Some(Cause::Age), ..tale() }), "Ласка прожила долгую жизнь, но оставила 2 детёнышей");
        assert_eq!(today(&days[3]), "Лис сегодня на острове нет, вернуть их может ковчег");
        assert_eq!((today(&days[4]), today(&days[5])), ("Из волков на острове остался всего один зверь".to_owned(), "Волки на острове последние: их всего 4".to_owned()));
        assert_eq!(young(11), "11 детёнышей");
    }
}
