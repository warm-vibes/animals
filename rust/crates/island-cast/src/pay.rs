//! Orders for powers. An order is a row from the moment its invoice is made; paid, it is carried out by the world
//! and closed; refused by the world, its stars go back and the viewer is told. Nothing is forgotten over a
//! restart: what was paid and not settled is taken up again.
//!
//! What must hold whatever fails (a restart, a crash, a book that cannot be written, Telegram not answering):
//! every payment Telegram tells of is written down before Telegram is told it was taken; an order is carried out
//! once, and is closed only when the world that carried it out is on the disk; stars paid for what was not
//! carried out are given back, tried again for as long as it takes. A payment is known by Telegram's own number
//! for it, its charge: told of twice it is one payment, whatever became of its order meanwhile.
//!
//! A server that only follows another reads the same book and has no part in any of this: its book takes no
//! writes, and neither the bot nor the settling runs over such a book.

use crate::hub::{unix, Ask, Hub, Now};
use crate::people::{self, Seen};
use crate::{herald, outbox, push, ton};
use crate::tg::{name_of, username_of, Bot};
use crate::{clan, link, nudge, voice};
use island_core::Kind;
use island_world::deed::{Deed, Verb};
use island_world::Power;
use rusqlite::{params, Connection, OpenFlags, OptionalExtension, Row, Transaction, TransactionBehavior};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::{oneshot, Semaphore};

/// Seconds an invoice may be paid for after it was made. Older, its payment is not let through: a link kept
/// from before a price changed, or from the earlier server, takes no stars.
const LINK_LIVES: u64 = 1800;
/// Seconds after which an invoice never paid is forgotten.
const UNPAID_KEPT: u64 = 86_400;
/// How many times the world is asked for one order with no answer coming back before the order is given up:
/// an order that brings the world down each time must not do so for ever.
const TRIES: u32 = 3;
/// How long the world is waited for: it answers between two ticks, a tenth of a second apart.
const WORLD_WAIT: Duration = Duration::from_secs(10);
/// The pause before a write that failed is tried again.
const BOOK_WAIT: Duration = Duration::from_secs(5);
/// How long one read or write waits for a book held by another process, such as a person looking into it.
const BOOK_BUSY: Duration = Duration::from_millis(1500);
/// The pause before Telegram is asked again for a payment that could not be written down. Short, since questions
/// about other payments come the same way and wait behind it.
const RETAKE: Duration = Duration::from_secs(1);
/// Telegram gives up on a payment whose question is not answered in ten seconds. This long is given to finding
/// the answer, and this long to the whole of it; what is left covers the way here behind a payment not written.
const JUDGED_IN: Duration = Duration::from_secs(2);
const ANSWERED_IN: Duration = Duration::from_secs(6);
/// How long the world is waited for with a payment's question: less than the question has.
const WORLD_SAYS: Duration = Duration::from_millis(1500);
const MINUTE: Duration = Duration::from_secs(60);
const UPDATING: &str = "Остров как раз обновляется. Попробуй через минуту";
const STALE: &str = "Этот счёт устарел. Открой остров и выбери силу ещё раз";
const HOUR: Duration = Duration::from_secs(3600);
/// How long the deed of an order that is over is kept, for whoever asks what they had paid for.
const DEEDS_KEPT: u64 = 30 * 86_400;
/// Said of a card that is no longer there, and of any card while the admins have put the deck away.
pub const GONE: &str = "Эта карта уже ушла. На столе новые";
pub const DECK_RESTS: &str = "Живые карты отдыхают. Обычные силы на месте";

pub struct Order {
    pub id: String,
    pub uid: i64,
    pub name: String,
    pub power: String,
    pub kind: Option<u8>,
    pub stars: u32,
    pub gift: bool,
    pub charge: Option<String>,
}

/// Whether what an order is for is a card of the living deck, by its name: the deed itself is then kept beside the
/// order, whole, as it was shown. A server from before the deck knows no such power, and gives its stars back.
#[must_use]
pub fn is_deed(power: &str) -> bool {
    power.starts_with("deed-")
}

/// An invoice not paid yet: what it is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unpaid {
    pub stars: u32,
    pub power: String,
    pub kind: Option<u8>,
}

/// What a payment turned out to be, once written down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paid {
    /// An invoice of ours, paid now: the world is to carry it out.
    Fresh,
    /// This very payment is in the book already, by its charge: Telegram told of it a second time. Nothing is done.
    Again,
    /// Stars for nothing that can be carried out, an invoice paid a second time or one never made here: kept as
    /// an order of its own that is to be given back.
    Back,
}

pub struct Book {
    db: Mutex<Connection>,
    /// Rows that could not be read, each said once and not every second.
    unread: Mutex<HashSet<String>>,
    /// Opened by a server that only follows: no write is taken, and no one settles by it.
    read_only: bool,
}

/// Writes a new order into the book in this state, whatever it is to be paid with; one already "paid" is paid now. For a
/// card, its `deed` goes in beside it: to be done within a transaction then, so that both are written or neither.
pub(crate) fn insert(db: &Connection, order: &Order, deed: Option<&Deed>, state: &str, now: f64) -> rusqlite::Result<()> {
    let kind = order.kind.map(|k| k.to_string()).unwrap_or_default();
    db.execute(
        "INSERT INTO orders (id, uid, name, power, species, stars, state, gift, made, paid) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
        params![order.id, order.uid, order.name, order.power, kind, order.stars, state, order.gift, now, (state == "paid").then_some(now)],
    )?;
    if let Some(deed) = deed {
        let whole = serde_json::to_string(deed).map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
        db.execute("INSERT INTO deeds (order_id, deed) VALUES (?1, ?2)", params![order.id, whole])?;
    }
    Ok(())
}

impl Book {
    /// The book at `path`; made when it is not there, with the earlier server's rows kept.
    ///
    /// # Errors
    /// When it cannot be opened or cannot be written: a server whose book takes no writes must not start, for it
    /// would let payments through and keep none of them.
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        let db = Connection::open(path)?;
        db.busy_timeout(BOOK_BUSY)?;
        // Writes go into a log beside the book (`orders.db-wal`), put on the disk once for each and not several times,
        // and whoever reads does not wait for them. The way a book is written stays with its file. Should another
        // process hold it just now it is written the older way, as rightly and only slower, until the next start.
        match db.query_row("PRAGMA journal_mode=WAL", [], |row| row.get::<_, String>(0)) {
            Ok(mode) if mode == "wal" => {}
            other => eprintln!("orders: the book has no log beside it this time: {other:?}"),
        }
        // Each write waits for the disk, for they are people's money; `lightly` is for those that are not.
        db.execute_batch("PRAGMA synchronous=FULL")?;
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS orders (id TEXT PRIMARY KEY, uid INTEGER, name TEXT, power TEXT, species TEXT, stars INTEGER,
                 state TEXT, gift INTEGER DEFAULT 0, charge TEXT, made REAL, paid REAL, settled REAL, reason TEXT);
             -- Asked for by their state every second: those paid, those to give back, the large ones done of late.
             CREATE INDEX IF NOT EXISTS orders_state ON orders (state, settled);
             CREATE TABLE IF NOT EXISTS kv (k TEXT PRIMARY KEY, v TEXT);
             -- A card's deed, as JSON, for an order whose power is a card's name.
             CREATE TABLE IF NOT EXISTS deeds (order_id TEXT PRIMARY KEY, deed TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS payments (charge TEXT PRIMARY KEY, order_id TEXT, uid INTEGER, stars INTEGER, at REAL);
             -- Payments an earlier server wrote with their orders only: Telegram may yet tell of one again.
             INSERT OR IGNORE INTO payments (charge, order_id, uid, stars, at)
                 SELECT charge, id, uid, stars, COALESCE(paid, made, 0) FROM orders WHERE charge IS NOT NULL AND charge <> '' AND charge NOT LIKE 'ton:%';",
        )?;
        db.execute_batch(people::TABLE)?;
        db.execute_batch(outbox::TABLE)?;
        db.execute_batch(push::TABLE)?;
        db.execute_batch(ton::TABLE)?;
        db.execute_batch(crate::faces::TABLE)?;
        clan::migrate(&db)?;
        nudge::migrate(&db)?;
        // Making tables that are there already writes nothing, and a file that is read-only still opens: this
        // is the one real write that shows the book can be written.
        db.execute("INSERT INTO kv VALUES ('boot', ?1) ON CONFLICT(k) DO UPDATE SET v=excluded.v", [unix().to_string()])?;
        Ok(Self { db: Mutex::new(db), unread: Mutex::new(HashSet::new()), read_only: false })
    }

    /// The book of another server, to be read and never written: for a server that follows it.
    ///
    /// # Errors
    /// When there is none yet, or it cannot be opened.
    pub fn followed(path: &Path) -> rusqlite::Result<Self> {
        let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
        db.busy_timeout(BOOK_BUSY)?;
        Ok(Self { db: Mutex::new(db), unread: Mutex::new(HashSet::new()), read_only: true })
    }

    /// None when the book could not be read or written: never to be taken for "nothing there".
    pub(crate) fn with<T>(&self, f: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> Option<T> {
        let db = self.db.lock().ok()?;
        f(&db).map_err(|e| eprintln!("orders: {e}")).ok()
    }

    /// Writes for which the disk is not waited: who was here, how far they came, what became of an evening letter.
    /// There are many of them at once when a post brings a crowd, and payments use the same book. A server that
    /// falls loses none of them, a machine that loses power may lose the last. Nothing of money goes this way.
    pub(crate) fn lightly<T>(&self, f: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> Option<T> {
        self.with(|db| {
            db.execute_batch("PRAGMA synchronous=NORMAL")?;
            let done = f(db);
            db.execute_batch("PRAGMA synchronous=FULL")?;
            done
        })
    }

    /// A new order for a power, as the tests make many of them.
    #[cfg(test)]
    pub fn make(&self, order: &Order) -> bool {
        self.write(order, None)
    }

    /// The same for a card.
    #[cfg(test)]
    pub fn make_deed(&self, order: &Order, deed: &Deed) -> bool {
        self.write(order, Some(deed))
    }

    /// A new order, a gift as good as paid; for a card with the deed it is for, and then both are written or neither.
    pub fn write(&self, order: &Order, deed: Option<&Deed>) -> bool {
        self.with(|db| {
            let all = Transaction::new_unchecked(db, TransactionBehavior::Immediate)?;
            insert(&all, order, deed, if order.gift { "paid" } else { "new" }, unix() as f64)?;
            all.commit()
        })
        .is_some()
    }

    /// The deed an order is for. None when the book could not be read, which is to be tried again; `Some(None)`
    /// when there is none, or one of a later server's that this one cannot read.
    #[must_use]
    pub fn deed(&self, id: &str) -> Option<Option<Deed>> {
        let whole: Option<String> = self.with(|db| db.query_row("SELECT deed FROM deeds WHERE order_id=?1", [id], |row| row.get(0)).optional())?;
        Some(whole.and_then(|whole| serde_json::from_str(&whole).map_err(|e| eprintln!("order {id}: its deed cannot be read: {e}")).ok()))
    }

    /// An invoice not paid yet and still young enough to be paid, if there is one.
    pub fn unpaid(&self, id: &str) -> Option<Unpaid> {
        let since = unix().saturating_sub(LINK_LIVES) as f64;
        self.with(|db| {
            db.query_row("SELECT stars, power, species FROM orders WHERE id=?1 AND state='new' AND made > ?2", params![id, since], |row| {
                let text = |column: usize| row.get::<_, Option<String>>(column).map(Option::unwrap_or_default);
                Ok(Unpaid { stars: row.get(0)?, power: text(1)?, kind: text(2)?.parse().ok() })
            })
            .optional()
        })
        .flatten()
    }

    /// Writes a payment down, whatever it is for. None when it could not be written: then it is in no way
    /// taken, and Telegram must be asked for it again.
    ///
    /// A payment that finds no invoice waiting for it is not dropped: it becomes an order of its own, already
    /// on its way back, so that its stars return and its payer is told. But first its charge is looked for: a
    /// payment written down before is passed by, or a crash between the writing and Telegram's being told would
    /// give back the stars of a power that is carried out all the same. The charge is written with what the
    /// payment changes, both or neither.
    pub fn paid(&self, id: &str, uid: i64, charge: &str, stars: i64) -> Option<Paid> {
        let now = unix() as f64;
        self.with(|db| {
            let all = Transaction::new_unchecked(db, TransactionBehavior::Immediate)?;
            if all.query_row("SELECT 1 FROM payments WHERE charge=?1", [charge], |_| Ok(())).optional()?.is_some() {
                return Ok(Paid::Again);
            }
            let stray = format!("{id}:{charge}");
            let paid = if all.execute("UPDATE orders SET state='paid', paid=?1, charge=?2, uid=?3 WHERE id=?4 AND state='new'", params![now, charge, uid, id])? == 1 {
                // The shares of those who invited the payer are of the same write: both or neither.
                clan::share(&all, id, uid, charge, stars)?;
                Paid::Fresh
            } else {
                let known: Option<Option<String>> = all.query_row("SELECT charge FROM orders WHERE id=?1", [id], |row| row.get(0)).optional()?;
                if known.as_ref().is_some_and(|was| was.as_deref() == Some(charge)) {
                    Paid::Again
                } else {
                    // Its name has the charge in it, so the same payment told twice makes one row. The words
                    // are '' and not NULL: the earlier server and `in_state` read them as text.
                    let reason = if known.is_some() { "twice" } else { "unknown" };
                    let made = all.execute(
                        "INSERT OR IGNORE INTO orders (id, uid, name, power, species, stars, state, gift, charge, made, paid, reason) VALUES (?1,?2,'','','',?3,'back',0,?4,?5,?5,?6)",
                        params![stray, uid, stars, charge, now, reason],
                    )?;
                    if made == 1 { Paid::Back } else { Paid::Again }
                }
            };
            // Telegram always names a charge; were it ever to name none, "none" must not stand for all such.
            if !charge.is_empty() {
                let kept_as = if paid == Paid::Back { stray.as_str() } else { id };
                all.execute("INSERT OR IGNORE INTO payments (charge, order_id, uid, stars, at) VALUES (?1,?2,?3,?4,?5)", params![charge, kept_as, uid, stars, now])?;
            }
            all.commit()?;
            Ok(paid)
        })
    }

    /// Closes an order. None when that could not be written: the order is then as it was, and whoever closes it
    /// must not go on as if it were closed. False when the book has no such order, which waiting does not mend:
    /// a person took the row away.
    #[must_use]
    pub fn close(&self, id: &str, state: &str, reason: &str) -> Option<bool> {
        self.with(|db| db.execute("UPDATE orders SET state=?1, settled=?2, reason=?3 WHERE id=?4", params![state, unix() as f64, reason, id])).map(|rows| rows > 0)
    }

    /// Marks an order's stars as given back, the reason it was refused kept. None when not written, false when
    /// the book has no such order.
    #[must_use]
    pub fn given_back(&self, id: &str) -> Option<bool> {
        self.with(|db| db.execute("UPDATE orders SET state='refunded', settled=?1 WHERE id=?2", params![unix() as f64, id])).map(|rows| rows > 0)
    }

    /// Why an order was refused, as it was written when it was.
    pub fn reason(&self, id: &str) -> String {
        self.with(|db| db.query_row("SELECT reason FROM orders WHERE id=?1", [id], |row| row.get::<_, Option<String>>(0)).optional()).flatten().flatten().unwrap_or_default()
    }

    fn order(row: &Row) -> rusqlite::Result<Order> {
        // The earlier server's table lets the words be NULL; stars and the viewer must be there, for a row
        // without them cannot be given back rightly.
        let text = |column: usize| row.get::<_, Option<String>>(column).map(Option::unwrap_or_default);
        let stars = u32::try_from(row.get::<_, i64>(5)?).map_err(|_| rusqlite::Error::IntegralValueOutOfRange(5, 0))?;
        Ok(Order { id: row.get(0)?, uid: row.get(1)?, name: text(2)?, power: text(3)?, kind: text(4)?.parse().ok(), stars, gift: row.get::<_, Option<bool>>(6)?.unwrap_or(false), charge: row.get(7)? })
    }

    /// Orders in a state, the oldest first. A row that cannot be read is said so, once, and left for a person:
    /// it never hides the others.
    pub fn in_state(&self, state: &str) -> Vec<Order> {
        self.with(|db| {
            let mut rows = db.prepare("SELECT id, uid, name, power, species, stars, gift, charge FROM orders WHERE state=?1 ORDER BY paid, rowid")?;
            let mut found = rows.query([state])?;
            let mut orders = Vec::new();
            while let Some(row) = found.next()? {
                match Self::order(row) {
                    Ok(order) => orders.push(order),
                    Err(e) => {
                        let id = row.get::<_, String>(0).unwrap_or_else(|_| "?".to_owned());
                        if self.unread.lock().is_ok_and(|mut said| said.insert(id.clone())) {
                            eprintln!("orders: the row '{id}' in state '{state}' cannot be read ({e}); it waits for a person");
                        }
                    }
                }
            }
            Ok(orders)
        })
        .unwrap_or_default()
    }

    /// Notes, before the world is asked, that it is about to be asked for this order; says how many times it
    /// now has been. Zero when another order was asked for and is not closed yet: that one must be settled
    /// first, since the world remembers one order only, the last. None when the note could not be written.
    pub fn begin(&self, id: &str) -> Option<u32> {
        self.with(|db| {
            let all = db.unchecked_transaction()?;
            let was: Option<String> = all.query_row("SELECT v FROM kv WHERE k='cast'", [], |row| row.get::<_, Option<String>>(0)).optional()?.flatten();
            let was = was.as_deref().and_then(|note| note.rsplit_once(' '));
            let mut tries = 1;
            match was {
                Some((before, n)) if before == id => tries += n.parse::<u32>().unwrap_or(0),
                Some((before, _)) => {
                    let open: i64 = all.query_row("SELECT COUNT(*) FROM orders WHERE id=?1 AND state='paid'", [before], |row| row.get(0))?;
                    if open > 0 {
                        return Ok(0);
                    }
                }
                None => {}
            }
            all.execute("INSERT INTO kv VALUES ('cast', ?1) ON CONFLICT(k) DO UPDATE SET v=excluded.v", [format!("{id} {tries}")])?;
            all.commit()?;
            Ok(tries)
        })
    }

    /// The order the world was asked for last.
    pub fn begun(&self) -> Option<String> {
        self.get("cast").and_then(|note| note.rsplit_once(' ').map(|(id, _)| id.to_owned()))
    }

    /// Forgets invoices made long ago and never paid; how many.
    pub fn sweep(&self) -> usize {
        let before = unix().saturating_sub(UNPAID_KEPT) as f64;
        self.with(|db| {
            let all = Transaction::new_unchecked(db, TransactionBehavior::Immediate)?;
            // By the orders that go, and not by all the deeds there are: this is done each minute.
            all.execute("DELETE FROM deeds WHERE order_id IN (SELECT id FROM orders WHERE state='new' AND made < ?1)", [before])?;
            let gone = all.execute("DELETE FROM orders WHERE state='new' AND made < ?1", [before])?;
            all.commit()?;
            Ok(gone)
        })
        .unwrap_or(0)
    }

    /// Forgets the deeds of orders that were over long ago, and any left without an order. It looks at every deed
    /// kept, so it is done seldom.
    pub fn tidy_deeds(&self) -> usize {
        let before = unix().saturating_sub(DEEDS_KEPT) as f64;
        self.with(|db| db.execute("DELETE FROM deeds WHERE order_id NOT IN (SELECT id FROM orders WHERE state NOT IN ('done', 'refunded') OR settled >= ?1)", [before])).unwrap_or(0)
    }

    /// Whether the admins have put the living deck away: `deck` in the book is `off`.
    pub fn deck_off(&self) -> bool {
        self.get("deck").as_deref() == Some("off")
    }

    /// Stars paid for powers carried out, and how many such orders: what the world has earned. What was paid for
    /// in TON has its price in stars too, but no star came for it: it is counted apart, by `ton`.
    pub fn earned(&self) -> (u64, u64) {
        self.with(|db| db.query_row("SELECT COALESCE(SUM(stars),0), COUNT(*) FROM orders WHERE state='done' AND gift=0 AND COALESCE(charge, '') NOT LIKE 'ton:%'", [], |row| Ok((row.get(0)?, row.get(1)?)))).unwrap_or((0, 0))
    }

    pub fn get(&self, key: &str) -> Option<String> {
        self.with(|db| db.query_row("SELECT v FROM kv WHERE k=?1", [key], |row| row.get(0)).optional()).flatten()
    }

    /// False when it could not be written.
    pub fn set(&self, key: &str, value: &str) -> bool {
        self.with(|db| db.execute("INSERT INTO kv VALUES (?1, ?2) ON CONFLICT(k) DO UPDATE SET v=excluded.v", [key, value])).is_some()
    }
}

/// Why the world refused a power, by the word kept with its order.
const fn why(refused: &str) -> &'static str {
    match refused.as_bytes() {
        b"NoneLeft" => "этого вида на острове уже нет",
        b"NoLand" => "для неё здесь нет земли",
        b"ended" | b"Ended" => "этот мир уже погиб",
        b"NoChase" => "погоня уже решилась",
        b"twice" => "этот счёт уже был оплачен раньше",
        _ => "мир не смог её принять",
    }
}

/// The world's word for why a card cannot be carried out, in words for a viewer; None for a word that says
/// nothing to one. What is so already is a comfort only of a rescue, so it is said by what the card does.
const fn card_words(refused: &str, verb: Verb) -> Option<&'static str> {
    Some(match (refused.as_bytes(), verb) {
        (b"Gone", _) => GONE,
        (b"Rests", _) => DECK_RESTS,
        (b"Already", Verb::Heal | Verb::Quench) => "Остров уже справился сам",
        (b"Already", Verb::Litter | Verb::Awaken) => "Таких уже полным-полно",
        (b"Already", Verb::Plague) => "Почти все уже болеют или переболели",
        (b"Already", _) => "Это уже происходит",
        (b"Full", _) => "Их уже полный остров",
        (b"Busy", _) => "Сейчас и так много защит. Попробуй через минуту",
        (b"Needless", _) => "Им сейчас никто не угрожает",
        (b"Few", _) => "Их слишком мало для такого",
        (b"Wet", _) => "Идёт ливень, не загорится",
        (b"NoneLeft", _) => "Этого вида на острове уже нет",
        (b"NoLand", _) => "Там уже нет земли",
        (b"Ended" | b"ended", _) => "Тот мир уже погиб. Новый рядом",
        _ => return None,
    })
}

/// Why a card cannot be bought just now, in words for the viewer, from the world's word for it.
#[must_use]
pub fn unfit_deed(refused: &str, verb: Verb) -> &'static str {
    card_words(refused, verb).unwrap_or(UPDATING)
}

/// Why the order of this name was not carried out, for the word that goes with its stars back or its TON: a card's
/// own words where they are known, as the end of a sentence.
pub(crate) fn why_back(book: &Book, id: &str, reason: &str) -> String {
    let deed = book.deed(id).flatten();
    let Some(words) = deed.and_then(|deed| card_words(reason, deed.verb)) else { return why(reason).to_owned() };
    let mut letters = words.chars();
    letters.next().map_or_else(String::new, |first| first.to_lowercase().chain(letters).collect())
}

/// Of a card of the chase with no chase to lay it into.
const NO_CHASE: &str = "Погоня уже решилась. Следующая через несколько минут";

/// Why a power cannot be bought just now, in words for the viewer; None when it can. Asked before an invoice is
/// made and again before its payment is let through, so that stars are not taken only to be given back.
#[must_use]
pub fn unfit(now: &Now, power: Power, kind: Option<Kind>) -> Option<&'static str> {
    // Until the world has told of itself for the first time its counts are all nought, and nought is not "gone":
    // nothing is known against the power yet. A payment is not let through on that, `refusal` asks for a world
    // heard of lately first.
    if now.at <= 0.0 {
        return None;
    }
    if now.ended {
        return Some("Этот мир погиб. Новый начнётся через полминуты");
    }
    if power.of_chase() && !now.menu.iter().any(|item| item.id == power.id()) {
        return Some(NO_CHASE);
    }
    // Having some of a kind does not promise a litter (it takes a grown female): that one may still come back.
    let gone = matches!(power, Power::Litter | Power::Plague) && kind.is_some_and(|k| now.counts[k.index()] == 0);
    gone.then_some("Этого вида на острове уже нет")
}

/// Why a payment asked about must not be let through, in words for the payer; None when it may be.
/// Of a card this is all but whether it can still be carried out: that is asked of the world itself (`deed_refusal`).
fn refusal(now: &Now, at: u64, order: Option<&Unpaid>, currency: &Value, amount: &Value) -> Option<&'static str> {
    if at as f64 - now.at >= 20.0 {
        return Some(UPDATING);
    }
    let Some(order) = order else { return Some(STALE) };
    if is_deed(&order.power) {
        return (currency != "XTR" || *amount != json!(order.stars)).then_some(STALE);
    }
    let Some(power) = Power::of(&order.power) else { return Some(STALE) };
    if currency != "XTR" || *amount != json!(order.stars) {
        return Some(STALE);
    }
    unfit(now, power, order.kind.and_then(|k| Kind::of(usize::from(k))))
}

/// Why the card of an unpaid order can no longer be carried out; None when it can. The world is waited for no
/// longer than the question allows: a world that says nothing is a "no", with which no stars are taken.
fn deed_refusal(hub: &Hub, book: &Book, id: &str) -> Option<&'static str> {
    let deed = match book.deed(id) {
        None => return Some(UPDATING),
        Some(None) => return Some(STALE),
        Some(Some(deed)) => Box::new(deed),
    };
    let verb = deed.verb;
    match world_says(hub, |reply| Ask::Fits { deed, reply }) {
        Some(Ok(())) => None,
        Some(Err(refused)) => Some(unfit_deed(&refused, verb)),
        None => Some(UPDATING),
    }
}

/// What the world answers to a question, waited for no longer than `WORLD_SAYS` and on a thread that may stand still;
/// None when it says nothing by then.
pub(crate) fn world_says<T>(hub: &Hub, ask: impl FnOnce(oneshot::Sender<T>) -> Ask) -> Option<T> {
    let (reply, mut answer) = oneshot::channel();
    if !hub.send(ask(reply)) {
        return None;
    }
    let until = Instant::now() + WORLD_SAYS;
    loop {
        match answer.try_recv() {
            Ok(said) => return Some(said),
            Err(oneshot::error::TryRecvError::Empty) if Instant::now() < until => std::thread::sleep(Duration::from_millis(10)),
            Err(_) => return None,
        }
    }
}

/// Does a write of an order's state over until the book takes it. Nothing else is settled meanwhile, which is
/// the safe way round: with a book that takes no writes, a next pass would find the order as it was and carry it
/// out, or tell of it, again. An order no longer in the book is not waited for: no later try would find it.
async fn written(id: &str, state: &str, write: impl Fn() -> Option<bool>) {
    loop {
        match write() {
            Some(true) => return,
            Some(false) => {
                eprintln!("order {id}: it is no longer in the book, so '{state}' is written nowhere; it is passed by");
                return;
            }
            None => {
                eprintln!("order {id}: '{state}' could not be written; nothing else is settled until it is");
                tokio::time::sleep(BOOK_WAIT).await;
            }
        }
    }
}

async fn close(book: &Book, id: &str, state: &str, reason: &str) {
    written(id, state, || book.close(id, state, reason)).await;
}

/// A power asked of the world and not answered yet.
pub(crate) struct Asked {
    id: String,
    power: String,
    answer: oneshot::Receiver<Result<(), String>>,
}

enum Heard {
    /// Answered, and the order closed.
    Settled,
    /// No answer yet. The world may still carry it out, so nothing else may be asked of it meanwhile.
    Silent(Asked),
    /// The ask was dropped without an answer: the world is stopping, or could not save itself. The order stays
    /// paid and is asked for again, first of all.
    Unsure,
}

async fn hear(book: &Book, mut asked: Asked) -> Heard {
    match tokio::time::timeout(WORLD_WAIT, &mut asked.answer).await {
        Err(_) => {
            eprintln!("order {}: the world has not answered; nothing more is asked of it until it does", asked.id);
            Heard::Silent(asked)
        }
        Ok(Err(_)) => {
            eprintln!("order {}: the world gave no answer; it will be asked again", asked.id);
            Heard::Unsure
        }
        Ok(Ok(Ok(()))) => {
            close(book, &asked.id, "done", "").await;
            println!("order done {} {}", asked.id, asked.power);
            Heard::Settled
        }
        Ok(Ok(Err(refused))) => {
            close(book, &asked.id, "back", &refused).await;
            println!("order refused {} {}: {refused}", asked.id, asked.power);
            Heard::Settled
        }
    }
}

/// An order that is not to be asked of the world again: asked for `TRIES` times with no answer written down
/// (most likely it brings the world down), or asked for once and since made unreadable. The world is asked only
/// whether it carried it out; if not, the stars go back. False when the world did not say.
async fn give_up(hub: &Hub, book: &Book, id: &str, why: &str) -> bool {
    let (reply, answer) = oneshot::channel();
    if !hub.send(Ask::Carried { order: id.to_owned(), reply }) {
        return false;
    }
    match tokio::time::timeout(WORLD_WAIT, answer).await {
        Ok(Ok(true)) => {
            close(book, id, "done", "").await;
            println!("order done {id}");
            true
        }
        Ok(Ok(false)) => {
            eprintln!("order {id}: {why}, and the world did not carry it out; its stars go back");
            close(book, id, "back", "late").await;
            true
        }
        _ => false,
    }
}

/// What an order has the world do.
enum Act {
    Cast(Power, Option<Kind>),
    /// A card, and whether its payment was let through by the world's own word, as one in stars is. One in TON comes
    /// when it comes: whether the card may still be had for its price is asked with the carrying out.
    Enact(Box<Deed>, bool),
}

/// What is paid goes to the world, one order at a time, each closed before the next is asked for.
pub(crate) async fn carry_out(hub: &Hub, book: &Book, waiting: &mut Option<Asked>) {
    if let Some(asked) = waiting.take() {
        match hear(book, asked).await {
            Heard::Settled => {}
            Heard::Silent(asked) => {
                *waiting = Some(asked);
                return;
            }
            Heard::Unsure => return,
        }
    }
    let mut orders = book.in_state("paid");
    // An order asked for and not closed goes before all others, after a restart too.
    let begun = book.begun();
    if let Some(at) = begun.as_ref().and_then(|id| orders.iter().position(|order| order.id == *id)) {
        orders[..=at].rotate_right(1);
    }
    for order in orders {
        let act = if is_deed(&order.power) {
            // A book that cannot be read just now says nothing of the card: the order waits for the next pass.
            let Some(deed) = book.deed(&order.id) else { return };
            let vetted = !order.charge.as_ref().is_some_and(|charge| charge.starts_with(ton::CHARGE));
            // The deck put away stops what comes in TON for a card as it stops the payments in stars; but not an order
            // the world was asked for already, which it may have carried out.
            if !vetted && deed.is_some() && begun.as_ref() != Some(&order.id) && book.deck_off() {
                close(book, &order.id, "back", "Rests").await;
                continue;
            }
            deed.map(|deed| Act::Enact(Box::new(deed), vetted))
        } else {
            Power::of(&order.power).map(|power| Act::Cast(power, order.kind.and_then(|k| Kind::of(usize::from(k)))))
        };
        let Some(act) = act else {
            // A server of a later version may have carried it out already, and then gone back to this one.
            if begun.as_ref() != Some(&order.id) {
                close(book, &order.id, "back", "unknown").await;
            } else if !give_up(hub, book, &order.id, "this server does not know its power").await {
                return;
            }
            continue;
        };
        // A server that is stopping asks for nothing new: an ask the world no longer hears would only count
        // against the order.
        if hub.stop.load(Ordering::Relaxed) {
            return;
        }
        match book.begin(&order.id) {
            None => {
                eprintln!("order {}: the book cannot be written; the world is not asked", order.id);
                return;
            }
            Some(0) => {
                // The order asked for before goes first whenever it can be read, so the one in the way is a row
                // that no longer can be. Nothing is cast past it while it is open, since the world remembers one
                // order only; and it is not left to hold every later order up for ever: closed by what the world
                // says of it, it stands in nobody's way, and unreadable still, it waits for a person. The order
                // that met it has its turn on the next pass.
                if let Some(before) = book.begun() {
                    let _ = give_up(hub, book, &before, "it was asked of the world and can no longer be read").await;
                }
                return;
            }
            Some(tries) if tries > TRIES => {
                if !give_up(hub, book, &order.id, "it was asked of the world again and again and never answered").await {
                    return;
                }
                continue;
            }
            Some(_) => {}
        }
        let (reply, answer) = oneshot::channel();
        // Whoever paid is shown as they wish to be, with the rank this very payment gives them: see `faces`.
        let (id, by) = (order.id.clone(), hub.faces.look(book, order.uid).unwrap_or_else(|| order.name.clone()));
        let thanks = order.charge.is_some() && !order.gift;
        let ask = match act {
            Act::Cast(power, kind) => Ask::Cast { order: id, power, kind, by, thanks, reply },
            Act::Enact(deed, vetted) => Ask::Enact { order: id, deed, by, vetted, thanks, reply },
        };
        if !hub.send(ask) {
            return;
        }
        match hear(book, Asked { id: order.id, power: order.power, answer }).await {
            // Refused, the rank of a payment on its way back goes with it.
            Heard::Settled => {
                hub.faces.look(book, order.uid);
                hub.praise(book);
            }
            Heard::Silent(asked) => {
                *waiting = Some(asked);
                return;
            }
            Heard::Unsure => return,
        }
        // One at a time, so that each has its moment on the screen.
        tokio::time::sleep(Duration::from_secs(3)).await;
    }
}

/// A giving back that Telegram refused: when it is tried next, and what was said.
struct Owed {
    next: Instant,
    wait: Duration,
    said: String,
    told: bool,
}

/// The seconds Telegram asks to be left alone for, when it names them.
pub(crate) fn retry_after(said: &str) -> Option<u64> {
    said.rsplit_once("retry after ")?.1.trim().parse().ok()
}

/// A giving back did not happen: it is tried again later, each time twice as late, up to an hour (a minute when
/// Telegram was only out of reach). The order stays owed, since the commonest lasting cause, too few stars on
/// the bot's balance, mends itself. The admins are told once, on the first refusal that is not a passing one.
async fn put_off(bot: &Bot, admins: &[i64], owed: &mut HashMap<String, Owed>, order: &Order, said: String) {
    // Being asked to wait is no refusal: after many givings back at once Telegram says so, and then gives back.
    let passing = matches!(said.as_str(), "timeout" | "network" | "not json") || retry_after(&said).is_some();
    let debt = owed.entry(order.id.clone()).or_insert_with(|| Owed { next: Instant::now(), wait: Duration::from_millis(500), said: String::new(), told: false });
    debt.wait = (debt.wait * 2).min(if passing { MINUTE } else { HOUR }).max(Duration::from_secs(retry_after(&said).unwrap_or(0)));
    debt.next = Instant::now() + debt.wait;
    if debt.said != said {
        eprintln!("refund {} ({} stars to {}): {said}; tried again by itself, next in {} s", order.id, order.stars, order.uid, debt.wait.as_secs());
        debt.said.clone_from(&said);
    }
    if !passing && !debt.told {
        let text = format!("Не получается вернуть звёзды: заказ {}, зритель {}, {} ⭐.\nTelegram: {said}\nПробую снова сам, всё реже, пока не получится.", order.id, order.uid, order.stars);
        // Told only when the word reached someone: if it reached no admin, it is said again with the next try.
        for admin in admins {
            match bot.call("sendMessage", json!({"chat_id": admin, "text": text}), 10).await {
                Ok(_) => debt.told = true,
                Err(why_not) => eprintln!("refund {}: the admin {admin} could not be told: {why_not}", order.id),
            }
        }
    }
}

/// What the world refused is given back, and its payer told once.
async fn give_back(book: &Book, bot: &Bot, admins: &[i64], owed: &mut HashMap<String, Owed>) {
    for order in book.in_state("back") {
        if order.gift {
            close(book, &order.id, "refunded", "gift").await;
            continue;
        }
        if order.charge.as_ref().is_some_and(|charge| charge.starts_with(ton::CHARGE)) {
            // No stars were paid and no coins can be sent: the price is its donor's to spend again.
            written(&order.id, "refunded", || book.ton_back(&order.id)).await;
            println!("order {} is back in its donor's credit: {}", order.id, book.reason(&order.id));
            continue;
        }
        if owed.get(&order.id).is_some_and(|debt| Instant::now() < debt.next) {
            continue;
        }
        let said = match order.charge.as_deref().filter(|charge| !charge.is_empty()) {
            Some(charge) => bot.call("refundStarPayment", json!({"user_id": order.uid, "telegram_payment_charge_id": charge}), 20).await,
            None => Err("no charge id was kept with the order, it cannot be given back by itself".to_owned()),
        };
        match said {
            Ok(_) => {}
            Err(said) if said.contains("ALREADY_REFUNDED") => {}
            Err(said) => {
                put_off(bot, admins, owed, &order, said).await;
                continue;
            }
        }
        owed.remove(&order.id);
        // Written before the payer is told, and not passed until it is: the word goes out once, not each second.
        let reason = book.reason(&order.id);
        written(&order.id, "refunded", || book.given_back(&order.id)).await;
        println!("order given back {} {reason}", order.id);
        let text = format!("Звёзды вернулись: {} ⭐. Сила не сработала: {}.", order.stars, why_back(book, &order.id, &reason));
        let _ = bot.call("sendMessage", json!({"chat_id": order.uid, "text": text}), 20).await;
    }
}

/// What is paid goes to the world, every second, for good.
async fn carry_out_all(hub: &Hub, book: &Book) {
    let mut waiting = None;
    let mut swept = Instant::now();
    let mut tidied = Instant::now();
    loop {
        tokio::time::sleep(Duration::from_secs(1)).await;
        carry_out(hub, book, &mut waiting).await;
        if swept.elapsed() >= MINUTE {
            swept = Instant::now();
            let gone = book.sweep();
            if gone > 0 {
                println!("orders: {gone} invoices never paid are forgotten");
            }
            // Kept up with here too, for a stream that goes on with no page open to ask.
            hub.deck_off.store(book.deck_off(), Ordering::Relaxed);
            if tidied.elapsed() >= HOUR {
                tidied = Instant::now();
                book.tidy_deeds();
            }
        }
    }
}

/// What the world refused is given back, every second, for good.
async fn give_back_all(book: &Book, bot: &Bot, admins: &[i64]) {
    let mut owed = HashMap::new();
    loop {
        tokio::time::sleep(Duration::from_secs(1)).await;
        give_back(book, bot, admins, &mut owed).await;
    }
}

/// Settles orders, for good. The two halves go side by side: with Telegram slow or out of reach each giving back
/// takes its twenty seconds, and powers paid for must not wait behind them. An order is never in the hands of
/// both, since each half takes orders of its own state only.
pub async fn settle(hub: Arc<Hub>, book: Arc<Book>, bot: Bot, admins: Vec<i64>) {
    if book.read_only {
        eprintln!("orders: a server that only follows has no part in money; nothing is settled here");
        return std::future::pending().await;
    }
    tokio::join!(carry_out_all(&hub, &book), give_back_all(&book, &bot, &admins));
}

const HELLO: &str = "Это живой остров. Олени, лисы, волки, зайцы и тетерева живут сами по себе, прямо сейчас.\n\nСмотри, голосуй за погоду, бери зверя под опеку. А за звёзды можно вмешаться: ливень или пожар, выводок или мор. Остров может дойти до золотого века. Или погибнуть.";
const TERMS: &str = "Звёзды меняют только игру: погоду, зверей, землю. Выигрышей и призов нет.\n\nСила срабатывает сразу и видна всем зрителям под твоим именем. Не сработала — звёзды возвращаются сами.";

/// Greetings waiting or being sent at once, and how many are sent at a time. More than can wait are dropped: a
/// crowd writing to the bot must not grow a queue without end.
const GREETINGS: usize = 256;
const GREETERS: usize = 6;
/// One chat is greeted this often at most.
const GREET_EVERY: Duration = Duration::from_secs(5);

/// Writes down a payment Telegram tells of. False when it could not be written: Telegram must then not be told
/// that the update was taken, so that it is sent again.
fn payment(book: &Book, message: &Value, payment: &Value) -> bool {
    let id = payment["invoice_payload"].as_str().unwrap_or_default();
    let charge = payment["telegram_payment_charge_id"].as_str().unwrap_or_default();
    let (uid, stars) = (message["from"]["id"].as_i64().unwrap_or(0), payment["total_amount"].as_i64().unwrap_or(0));
    if uid != 0 {
        let from = &message["from"];
        book.seen(&Seen { uid, name: &name_of(from), start: None, writes: true, tz: None, opened: false });
        book.tagged(uid, username_of(from).as_deref());
    }
    let written = book.paid(id, uid, charge, stars);
    // The charge and the payer are always in the log: whatever happens next, a person can give the stars back.
    let what = format!("order {id}, {stars} stars from {uid}, charge {charge}");
    match written {
        Some(Paid::Fresh) => println!("paid: {what}"),
        Some(Paid::Again) => println!("paid, told of again: {what}"),
        Some(Paid::Back) => eprintln!("paid for no open invoice, to be given back: {what}"),
        None => eprintln!("PAID AND NOT WRITTEN DOWN, Telegram is asked for it again: {what}"),
    }
    if charge.is_empty() {
        eprintln!("payment for {id}: Telegram named no charge; if refused it cannot be given back by itself");
    }
    written.is_some()
}

/// Why a payment Telegram asks about must not be let through; None when it may be. Looks into the book, and so
/// may wait for it.
fn judge(hub: &Hub, book: &Book, query: &Value) -> Option<&'static str> {
    let wanted = book.unpaid(query["invoice_payload"].as_str().unwrap_or_default());
    let why_not = hub.now.read().map_or(Some(UPDATING), |now| refusal(&now, unix(), wanted.as_ref(), &query["currency"], &query["total_amount"]));
    // The deck put away stops invoices made before it too, or a card that does harm would go on taking stars for
    // as long as they live. What is paid for already is carried out all the same.
    let why_not = why_not.or_else(|| {
        wanted.filter(|order| is_deed(&order.power))?;
        if book.deck_off() { Some(DECK_RESTS) } else { deed_refusal(hub, book, query["invoice_payload"].as_str().unwrap_or_default()) }
    });
    // Stars are let through only into a book that takes writes just now: the payment has to be written into it.
    why_not.or_else(|| (!book.set("asked", &unix().to_string())).then_some(UPDATING))
}

/// Answers Telegram's question whether a payment may go through. Whatever the book or Telegram does, it is over
/// in `ANSWERED_IN`: a book that keeps it waiting is a "no", with which no stars are taken, and an answer lost on
/// the way is sent again while there is time.
async fn let_through(hub: Arc<Hub>, book: Arc<Book>, bot: Bot, query: Value) {
    let until = Instant::now() + ANSWERED_IN;
    let asked = query["id"].clone();
    let judged = tokio::task::spawn_blocking(move || judge(&hub, &book, &query));
    let why_not = match tokio::time::timeout(JUDGED_IN, judged).await {
        Ok(Ok(why_not)) => why_not,
        _ => Some(UPDATING),
    };
    let mut body = json!({"pre_checkout_query_id": asked, "ok": why_not.is_none()});
    if let Some(why_not) = why_not {
        body["error_message"] = json!(format!("{why_not}: звёзды не списаны."));
    }
    loop {
        let left = until.saturating_duration_since(Instant::now());
        if left < Duration::from_secs(1) {
            eprintln!("bot: a payment's question went unanswered; Telegram takes no stars for it");
            return;
        }
        let Err(said) = bot.call("answerPreCheckoutQuery", body.clone(), left.as_secs().min(3)).await else { return };
        eprintln!("bot: answerPreCheckoutQuery: {said}");
        let pause = match (said.as_str(), retry_after(&said)) {
            (_, Some(seconds)) => Duration::from_secs(seconds),
            ("timeout" | "network" | "not json", None) => Duration::from_millis(300),
            _ => return,
        };
        tokio::time::sleep(pause.min(until.saturating_duration_since(Instant::now()))).await;
    }
}

/// What the bot has in hand between one word from Telegram and the next.
struct Desk {
    hub: Arc<Hub>,
    book: Arc<Book>,
    bot: Bot,
    origin: String,
    /// Who may make a channel the island's.
    admins: Vec<i64>,
    /// The first update not dealt with yet. Asking for it tells Telegram that all before it were taken.
    offset: i64,
    /// Updates dealt with that come after a payment not written down: they are sent again with it, and passed by.
    dealt: HashSet<i64>,
    greeted: HashMap<i64, Instant>,
    waiting: Arc<Semaphore>,
    sending: Arc<Semaphore>,
}

impl Desk {
    fn new(hub: Arc<Hub>, book: Arc<Book>, bot: Bot, origin: &str) -> Self {
        let offset = book.get("offset").and_then(|v| v.parse().ok()).unwrap_or(0);
        Self { hub, book, bot, origin: origin.to_owned(), admins: Vec::new(), offset, dealt: HashSet::new(), greeted: HashMap::new(), waiting: Arc::new(Semaphore::new(GREETINGS)), sending: Arc::new(Semaphore::new(GREETERS)) }
    }

    /// Deals with updates in their order and waits for nothing but the book, so that no question about a payment
    /// stands behind anything slow. False when a payment among them could not be written down: the offset then
    /// stays before it, and Telegram sends it again. What comes after it is dealt with all the same, except for
    /// more payments, which would only wait for the same book.
    fn take(&mut self, updates: &[Value]) -> bool {
        let mut lost = false;
        for update in updates {
            let Some(id) = update["update_id"].as_i64() else { continue };
            let message = &update["message"];
            if self.dealt.remove(&id) {
                // Dealt with when it came the first time.
            } else if let Some(query) = update.get("pre_checkout_query") {
                tokio::spawn(let_through(self.hub.clone(), self.book.clone(), self.bot.clone(), query.clone()));
            } else if let Some(paid) = message.get("successful_payment") {
                if lost || !payment(&self.book, message, paid) {
                    lost = true;
                    continue;
                }
            } else if let Some(change) = update.get("my_chat_member") {
                // Someone stopped the bot, or let it on again: whether it may write to them is known from here.
                if change["chat"]["type"] == "private" {
                    self.book.may_write(change["from"]["id"].as_i64().unwrap_or(0), change["new_chat_member"]["status"] != "kicked");
                } else if change["chat"]["type"] == "channel" {
                    herald::member(&self.book, &self.admins, change);
                }
            } else if let Some(pressed) = update.get("callback_query") {
                self.pressed(pressed);
            } else {
                self.greet(message);
            }
            if lost {
                self.dealt.insert(id);
            } else {
                // After it is dealt with: a payment is never skipped by a crash.
                self.offset = id + 1;
                self.book.set("offset", &self.offset.to_string());
            }
        }
        !lost
    }

    /// A button under one of the bot's own letters. The one there is ends them.
    fn pressed(&self, query: &Value) {
        if query["data"] == voice::FEED {
            tokio::spawn(voice::pressed(self.hub.clone(), self.book.clone(), self.bot.clone(), query.clone()));
            return;
        }
        let hushed = query["data"] == push::HUSH && query["from"]["id"].as_i64().is_some_and(|uid| self.book.hush(uid, true));
        let said = match (query["data"] == push::HUSH, hushed) {
            (true, true) => "Хорошо, больше не пишу. Захочешь вестей с острова, отправь мне /push",
            (true, false) => "Не вышло, нажми ещё раз",
            _ => "",
        };
        let answer = json!({"callback_query_id": query["id"], "text": said, "show_alert": hushed});
        // As a greeting is: on a task of its own, and dropped when too many wait.
        if let Ok(place) = self.waiting.clone().try_acquire_owned() {
            let (bot, sending) = (self.bot.clone(), self.sending.clone());
            tokio::spawn(async move {
                let _place = place;
                if let Ok(_turn) = sending.acquire().await {
                    let _ = bot.call("answerCallbackQuery", answer, 5).await;
                }
            });
        }
    }

    fn greet(&mut self, message: &Value) {
        if message["chat"]["type"] != "private" {
            return;
        }
        let text = message["text"].as_str().unwrap_or_default();
        let chat = message["chat"]["id"].as_i64().unwrap_or(0);
        // The link they came by, when they came by one: kept with who they are, and handed on to the page, which
        // opens on what they were about to do.
        let start = text.strip_prefix("/start").map(|start| start.trim().to_owned());
        self.greeted.retain(|_, at| at.elapsed() < GREET_EVERY);
        // The terms and the word on payments are asked for by name and always answered: Telegram expects that of
        // a bot that takes stars. Only a greeting is held to one a chat in a while.
        let mut terms = text.starts_with("/terms") || text.starts_with("/paysupport");
        let words = if terms {
            json!({"chat_id": chat, "text": TERMS})
        } else if let Some(words) = {
            if text.starts_with('/') && start.is_none() && chat > 0 {
                // One not known yet is written down first: a wish must not be lost with its viewer.
                let from = &message["from"];
                self.book.seen(&Seen { uid: chat, name: &name_of(from), start: None, writes: true, tz: None, opened: false });
                self.book.tagged(chat, username_of(from).as_deref());
            }
            voice::answer(&self.hub, &self.book, chat, text)
        } {
            terms = true;
            words
        } else if !text.is_empty() && (!self.greeted.contains_key(&chat) || start.as_ref().is_some_and(|start| !start.is_empty())) {
            let link = start.as_ref().filter(|start| link::read(start).is_some()).map(|start| format!("?s={start}")).unwrap_or_default();
            json!({"chat_id": chat, "text": HELLO, "reply_markup": {"inline_keyboard": [[{"text": "Играть", "web_app": {"url": format!("{}/{link}", self.origin)}}]]}})
        } else {
            return;
        };
        // Said on a task of its own and never waited for here: a crowd saying hello must not stand between a
        // payment's question and its answer.
        if let Ok(place) = self.waiting.clone().try_acquire_owned() {
            if !terms {
                self.greeted.insert(chat, Instant::now());
            }
            let (bot, sending, book) = (self.bot.clone(), self.sending.clone(), self.book.clone());
            let who = message["from"]["id"].as_i64().zip(start).map(|(uid, start)| (uid, name_of(&message["from"]), username_of(&message["from"]), start));
            tokio::spawn(async move {
                let _place = place;
                if let Some((uid, name, tag, start)) = who {
                    // Before they are answered, so that they are known by the time they press the button. Whoever
                    // starts the bot lets it write to them.
                    let seen = move || {
                        book.seen(&Seen { uid, name: &name, start: Some(&start), writes: true, tz: None, opened: false });
                        book.tagged(uid, tag.as_deref());
                    };
                    let _ = tokio::task::spawn_blocking(seen).await;
                }
                if let Ok(_turn) = sending.acquire().await {
                    let _ = bot.call("sendMessage", words, 5).await;
                }
            });
        }
    }
}

/// How often the bot is asked again who it is: a Mini App of its own may be given to it at any time, and all links
/// then lead straight into it.
const ASKED_AGAIN: Duration = Duration::from_secs(600);

/// Learns the bot's name, and the door every link into the island goes by: with a Mini App of the bot's own a link
/// opens the island at once; without, by way of its chat. False when Telegram did not answer.
async fn learn(book: &Book, bot: &Bot) -> bool {
    match bot.call("getMe", json!({}), 20).await {
        Ok(me) => {
            let name = me["username"].as_str().unwrap_or_default();
            let door = people::door_of(name, me["has_main_web_app"] == json!(true));
            if book.get("door").as_deref() != Some(&door) {
                println!("bot: @{name}, links begin with {door}");
                book.set("bot", name);
                book.set("door", &door);
            }
            true
        }
        Err(said) => {
            eprintln!("bot: getMe: {said}");
            false
        }
    }
}

/// Learns the bot's name for the page and gives its chats their button, asking until Telegram answers.
async fn introduce(book: Arc<Book>, bot: Bot, origin: String) {
    while !learn(&book, &bot).await {
        tokio::time::sleep(Duration::from_secs(5)).await;
    }
    let _ = bot.call("setChatMenuButton", json!({"menu_button": {"type": "web_app", "text": "Остров", "web_app": {"url": format!("{origin}/")}}}), 20).await;
}

/// The bot, for good: it answers a greeting, lets a payment through, and writes down what was paid.
pub async fn bot(hub: Arc<Hub>, book: Arc<Book>, bot: Bot, origin: String, admins: Vec<i64>) {
    if bot.off() {
        println!("bot: no token");
        return;
    }
    if book.read_only {
        eprintln!("bot: a server that only follows speaks to no one; the bot is not started");
        return;
    }
    let mut desk = Desk { admins, ..Desk::new(hub, book.clone(), bot.clone(), &origin) };
    // On a task of its own: a question about a payment, asked while the server was starting, has seconds left.
    tokio::spawn(voice::write_home(desk.hub.clone(), book.clone(), bot.clone(), origin.clone()));
    let asking = bot.clone();
    tokio::spawn(async move {
        introduce(book.clone(), asking.clone(), origin).await;
        loop {
            tokio::time::sleep(ASKED_AGAIN).await;
            learn(&book, &asking).await;
        }
    });
    loop {
        match bot.call("getUpdates", json!({"offset": desk.offset, "timeout": 25, "allowed_updates": ["message", "pre_checkout_query", "my_chat_member", "callback_query"]}), 40).await {
            Ok(updates) => {
                if !desk.take(updates.as_array().map_or(&[][..], Vec::as_slice)) {
                    tokio::time::sleep(RETAKE).await;
                }
            }
            Err(said) => {
                if said.contains("Conflict") {
                    // Two servers on one token each take some of the updates: a payment may reach the other.
                    eprintln!("bot: ANOTHER SERVER IS TAKING THIS BOT'S UPDATES ({said}); a payment may reach it and not this one");
                } else if said != "timeout" {
                    eprintln!("bot: {said}");
                }
                tokio::time::sleep(Duration::from_secs(3)).await;
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::sync::mpsc;

    /// A book in a file of its own, gone when the test is.
    struct Kept(Book, std::path::PathBuf);

    impl Drop for Kept {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.1);
        }
    }

    impl std::ops::Deref for Kept {
        type Target = Book;
        fn deref(&self) -> &Book {
            &self.0
        }
    }

    fn book(name: &str) -> Kept {
        let path = std::env::temp_dir().join(format!("island-book-{name}-{}", std::process::id()));
        let _ = std::fs::remove_file(&path);
        Kept(Book::open(&path).expect("a book"), path)
    }

    fn order(id: &str, gift: bool) -> Order {
        Order { id: id.to_owned(), uid: 7, name: "Вася".to_owned(), power: "rain".to_owned(), kind: None, stars: 25, gift, charge: None }
    }

    fn sql(book: &Book, text: &str) {
        book.with(|db| db.execute_batch(text)).expect("sql");
    }

    fn state(book: &Book, id: &str) -> String {
        book.with(|db| db.query_row("SELECT state FROM orders WHERE id=?1", [id], |row| row.get(0))).expect("an order")
    }

    /// Every payment written down: its charge, and the order it is kept as.
    fn charges(book: &Book) -> Vec<(String, String)> {
        book.with(|db| db.prepare("SELECT charge, order_id FROM payments ORDER BY charge")?.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?.collect()).expect("payments")
    }

    fn ids(orders: &[Order]) -> Vec<&str> {
        orders.iter().map(|o| o.id.as_str()).collect()
    }

    #[test]
    fn an_order_is_paid_once_and_what_is_earned_counts_only_what_was_done() {
        let book = book("once");
        assert!(book.make(&order("a", false)) && book.make(&order("g", true)) && !book.make(&order("a", false)));
        assert_eq!(book.unpaid("a"), Some(Unpaid { stars: 25, power: "rain".to_owned(), kind: None }));
        assert_eq!(ids(&book.in_state("paid")), ["g"], "a gift needs no payment");
        assert_eq!(book.paid("a", 7, "charge-1", 25), Some(Paid::Fresh));
        assert_eq!(book.unpaid("a"), None);
        assert_eq!(book.in_state("paid").len(), 2);
        assert_eq!((book.close("a", "done", ""), book.close("g", "done", ""), book.close("nobody", "done", "")), (Some(true), Some(true), Some(false)));
        assert_eq!(book.earned(), (25, 1), "gifts earn nothing");
        assert!(book.set("offset", "5") && book.set("offset", "6"));
        assert_eq!(book.get("offset").as_deref(), Some("6"));
    }

    #[test]
    fn a_payment_that_hits_no_new_row_becomes_an_order_to_give_back() {
        let book = book("stray");
        assert!(book.make(&order("a", false)));
        assert_eq!(book.paid("a", 7, "c1", 25), Some(Paid::Fresh));
        assert_eq!(book.paid("a", 7, "c1", 25), Some(Paid::Again), "the same payment told twice changes nothing");
        assert!(book.in_state("back").is_empty());
        // A second payer of the same link, and a payment for an invoice never made here.
        assert_eq!(book.paid("a", 8, "c2", 25), Some(Paid::Back));
        assert_eq!(book.paid("a", 8, "c2", 25), Some(Paid::Again), "and told twice it is still one row");
        assert_eq!(book.paid("nobody", 9, "c3", 50), Some(Paid::Back));
        let back = book.in_state("back");
        assert_eq!(ids(&back), ["a:c2", "nobody:c3"]);
        assert_eq!((back[0].uid, back[0].stars, back[0].charge.as_deref(), back[0].gift), (8, 25, Some("c2"), false));
        assert_eq!((back[1].uid, back[1].stars, back[1].charge.as_deref()), (9, 50, Some("c3")));
        assert_eq!((book.reason("a:c2").as_str(), book.reason("nobody:c3").as_str()), ("twice", "unknown"));
        assert_eq!(ids(&book.in_state("paid")), ["a"], "the first payer's order is untouched");
        // The earlier server reads these columns as text: none may be NULL in a row made here.
        let nulls: i64 = book.with(|db| db.query_row("SELECT COUNT(*) FROM orders WHERE name IS NULL OR power IS NULL OR species IS NULL OR reason IS NULL AND state='back'", [], |row| row.get(0))).expect("a count");
        assert_eq!(nulls, 0);
        assert_eq!((book.given_back("a:c2"), book.given_back("nobody")), (Some(true), Some(false)));
        assert_eq!((state(&book, "a:c2").as_str(), book.reason("a:c2").as_str()), ("refunded", "twice"));
        assert_eq!(book.earned(), (0, 0), "nothing given back was earned");
    }

    #[test]
    fn a_write_that_fails_is_not_confirmed() {
        let book = book("failed");
        assert!(book.make(&order("a", false)));
        let message = json!({"from": {"id": 7}});
        let paid = json!({"invoice_payload": "a", "telegram_payment_charge_id": "c1", "total_amount": 25});
        // The book can be read and not written, as on a full disk or under another's lock.
        sql(&book, "PRAGMA query_only=ON");
        assert!(book.unpaid("a").is_some(), "it reads");
        assert_eq!(book.paid("a", 7, "c1", 25), None, "not written is not 'paid before'");
        assert!(!payment(&book, &message, &paid), "so Telegram is not told it was taken");
        assert_eq!((book.close("a", "done", ""), book.given_back("a")), (None, None), "not written is not 'no such order'");
        assert!(!book.set("offset", "9") && !book.make(&order("b", false)));
        assert_eq!(book.begin("a"), None, "and the world is not asked");
        assert_eq!((state(&book, "a").as_str(), charges(&book)), ("new", Vec::new()));
        sql(&book, "PRAGMA query_only=OFF");
        assert!(payment(&book, &message, &paid), "sent again by Telegram, it is taken");
        assert_eq!(ids(&book.in_state("paid")), ["a"]);
        assert_eq!(book.in_state("paid")[0].charge.as_deref(), Some("c1"));
        assert!(payment(&book, &message, &paid), "and a third time it is known");
        assert!(book.in_state("back").is_empty());
    }

    #[test]
    fn one_unreadable_row_does_not_hide_the_others() {
        let book = book("rows");
        assert!(book.make(&order("a", true)) && book.make(&order("b", true)) && book.make(&order("c", true)) && book.make(&order("d", true)));
        sql(&book, "UPDATE orders SET name=NULL, species=NULL, gift=NULL, paid=1 WHERE id='a'; UPDATE orders SET stars=NULL, paid=2 WHERE id='b'; UPDATE orders SET stars=-5, paid=3 WHERE id='c'; UPDATE orders SET paid=4 WHERE id='d'");
        let paid = book.in_state("paid");
        assert_eq!(ids(&paid), ["a", "d"], "words may be missing; stars may not");
        assert_eq!((paid[0].name.as_str(), paid[0].kind, paid[0].gift), ("", None, false));
    }

    #[test]
    fn an_old_invoice_cannot_be_paid_and_a_very_old_one_is_forgotten() {
        let book = book("old");
        assert!(book.make(&order("a", false)) && book.make(&order("b", false)) && book.make(&order("p", false)));
        assert_eq!(book.paid("p", 7, "c", 25), Some(Paid::Fresh));
        let now = unix();
        sql(&book, &format!("UPDATE orders SET made={} WHERE id='a'; UPDATE orders SET made={} WHERE id IN ('b', 'p')", now - LINK_LIVES - 5, now - UNPAID_KEPT - 5));
        assert_eq!((book.unpaid("a"), book.unpaid("b")), (None, None));
        assert_eq!(book.sweep(), 1, "only the unpaid one older than a day");
        assert_eq!((state(&book, "a").as_str(), state(&book, "p").as_str()), ("new", "paid"));
        assert_eq!(book.paid("a", 7, "late", 25), Some(Paid::Fresh), "a payment let through in time is taken whenever it comes");
    }

    #[test]
    fn one_order_at_a_time_is_asked_of_the_world_and_its_tries_are_counted() {
        let book = book("begin");
        assert!(book.make(&order("a", true)) && book.make(&order("b", true)));
        assert_eq!(book.begun(), None);
        assert_eq!((book.begin("a"), book.begin("a")), (Some(1), Some(2)));
        assert_eq!(book.begin("b"), Some(0), "not while the one before it is open");
        assert_eq!(book.begun().as_deref(), Some("a"));
        assert_eq!(book.close("a", "done", ""), Some(true));
        assert_eq!((book.begin("b"), book.begun().as_deref()), (Some(1), Some("b")));
    }

    #[test]
    fn a_payment_the_world_is_sure_to_refuse_is_not_let_through() {
        let now = Now { at: 1000.0, counts: [5, 0, 3, 2, 1], ..Now::default() };
        let rain = Unpaid { stars: 25, power: "rain".to_owned(), kind: None };
        let litter = |kind: u8| Unpaid { stars: 60, power: Power::Litter.id().to_owned(), kind: Some(kind) };
        let (xtr, stars) = (json!("XTR"), json!(25));
        assert_eq!(refusal(&now, 1005, Some(&rain), &xtr, &stars), None);
        assert!(refusal(&now, 1020, Some(&rain), &xtr, &stars).is_some(), "the world has been silent too long");
        assert!(refusal(&now, 1005, None, &xtr, &stars).is_some(), "no such invoice");
        assert!(refusal(&now, 1005, Some(&rain), &json!("USD"), &stars).is_some());
        assert!(refusal(&now, 1005, Some(&rain), &xtr, &json!(24)).is_some(), "another price");
        assert!(refusal(&now, 1005, Some(&Unpaid { power: "cull".to_owned(), ..rain.clone() }), &xtr, &stars).is_some(), "a power the world has not");
        assert!(refusal(&Now { ended: true, ..now.clone() }, 1005, Some(&rain), &xtr, &stars).is_some(), "a dead world");
        assert_eq!(refusal(&now, 1005, Some(&litter(0)), &xtr, &json!(60)), None);
        assert!(refusal(&now, 1005, Some(&litter(1)), &xtr, &json!(60)).is_some(), "no foxes left");
        assert_eq!(unfit(&now, Power::Ark, Kind::of(1)), None, "an ark is for a kind that is gone");
        assert!(unfit(&now, Power::Plague, Kind::of(1)).is_some());
        assert_eq!(unfit(&Now::default(), Power::Plague, Kind::of(1)), None, "a world not heard of yet is not an empty one");
        assert!(refusal(&Now::default(), 1005, Some(&litter(1)), &xtr, &json!(60)).is_some(), "but no payment is let through on it");
        assert_eq!((retry_after("Too Many Requests: retry after 35"), retry_after("Bad Request: CHARGE_ID_INVALID")), (Some(35), None));
    }

    /// A world for the settling to ask: it answers each ask as `said` tells it to, and counts the casts.
    fn world(said: impl Fn(&str) -> Option<Result<(), String>> + Send + 'static) -> (Hub, mpsc::Receiver<String>) {
        let (asks, asked) = mpsc::channel();
        let (casts, cast) = mpsc::channel();
        std::thread::spawn(move || {
            let mut last = String::new();
            for ask in asked {
                match ask {
                    Ask::Cast { order, reply, .. } | Ask::Enact { order, reply, .. } => {
                        let _ = casts.send(order.clone());
                        if let Some(answer) = said(&order) {
                            if answer.is_ok() {
                                last = order;
                            }
                            let _ = reply.send(answer);
                        }
                    }
                    Ask::Carried { order, reply } => {
                        let _ = reply.send(order == last);
                    }
                    _ => {}
                }
            }
        });
        (Hub::new(asks), cast)
    }

    pub(crate) fn wait<T>(work: impl Future<Output = T>) -> T {
        tokio::runtime::Builder::new_current_thread().enable_all().build().expect("a runtime").block_on(work)
    }

    #[test]
    fn what_the_world_answers_closes_the_order_and_what_it_refuses_goes_back() {
        let book = book("carry");
        let mut refused = order("no", true);
        refused.power = "litter".to_owned();
        let mut unknown = order("old", true);
        unknown.power = "cull".to_owned();
        assert!(book.make(&unknown) && book.make(&refused));
        sql(&book, "UPDATE orders SET paid=1 WHERE id='old'; UPDATE orders SET paid=2 WHERE id='no'");
        let (hub, cast) = world(|_| Some(Err("NoKind".to_owned())));
        let mut waiting = None;
        wait(carry_out(&hub, &book, &mut waiting));
        assert_eq!(cast.try_iter().collect::<Vec<_>>(), ["no"], "a power the world has not is never asked of it");
        assert_eq!((state(&book, "old").as_str(), book.reason("old").as_str()), ("back", "unknown"));
        assert_eq!((state(&book, "no").as_str(), book.reason("no").as_str()), ("back", "NoKind"));
        assert!(waiting.is_none());
    }

    #[test]
    fn an_order_never_answered_is_asked_alone_and_then_given_back() {
        let book = book("poison");
        assert!(book.make(&order("bad", true)) && book.make(&order("good", true)));
        sql(&book, "UPDATE orders SET paid=1 WHERE id='bad'; UPDATE orders SET paid=2 WHERE id='good'");
        // The world drops the first order's asks unanswered, as a world that fell or could not save would.
        let (hub, cast) = world(|order| (order != "bad").then_some(Ok(())));
        let mut waiting = None;
        for _ in 0..TRIES {
            wait(carry_out(&hub, &book, &mut waiting));
            assert_eq!((state(&book, "bad").as_str(), state(&book, "good").as_str()), ("paid", "paid"), "nothing else is asked meanwhile");
        }
        assert_eq!(cast.try_iter().collect::<Vec<_>>(), ["bad"; TRIES as usize]);
        wait(carry_out(&hub, &book, &mut waiting));
        assert_eq!((state(&book, "bad").as_str(), book.reason("bad").as_str()), ("back", "late"), "the world did not carry it out: its stars go back");
        assert_eq!(state(&book, "good"), "done", "and the next has its turn");
        assert_eq!(cast.try_iter().collect::<Vec<_>>(), ["good"]);
    }

    #[test]
    fn an_order_gone_from_the_book_or_no_longer_readable_holds_no_other_up() {
        let book = book("gone");
        assert!(book.make(&order("a", true)) && book.make(&order("b", true)) && book.make(&order("c", true)));
        sql(&book, "UPDATE orders SET paid=1 WHERE id='a'; UPDATE orders SET paid=2 WHERE id='b'; UPDATE orders SET paid=3 WHERE id='c'");
        // A row taken away by hand while it is being settled: closing it finds nothing, and does not wait.
        sql(&book, "DELETE FROM orders WHERE id='a'");
        wait(close(&book, "a", "done", ""));
        wait(written("a", "refunded", || book.given_back("a")));
        // An order asked of the world, then made unreadable by hand before its answer was written.
        assert_eq!(book.begin("b"), Some(1));
        sql(&book, "UPDATE orders SET stars=NULL WHERE id='b'");
        let (hub, cast) = world(|_| Some(Ok(())));
        let mut waiting = None;
        wait(carry_out(&hub, &book, &mut waiting));
        assert_eq!((state(&book, "b").as_str(), book.reason("b").as_str(), state(&book, "c").as_str()), ("back", "late", "paid"), "the world did not carry it out: it is closed, not cast");
        wait(carry_out(&hub, &book, &mut waiting));
        assert_eq!(state(&book, "c"), "done", "and the order behind it has its turn");
        assert_eq!(cast.try_iter().collect::<Vec<_>>(), ["c"]);
        assert!(book.in_state("back").is_empty(), "what cannot be read is given back by a person, not by itself");
    }

    #[test]
    fn an_order_the_world_did_carry_out_is_done_however_often_it_was_asked() {
        let book = book("carried");
        assert!(book.make(&order("a", true)));
        let (hub, cast) = world(|_| Some(Ok(())));
        // The world carried it out and the server fell before that was written, each time up to the last try.
        for n in 1..=TRIES {
            assert_eq!(book.begin("a"), Some(n));
        }
        let (reply, answer) = oneshot::channel();
        assert!(hub.send(Ask::Cast { order: "a".to_owned(), power: Power::Rain, kind: None, by: String::new(), thanks: false, reply }));
        assert_eq!(wait(answer), Ok(Ok(())));
        let mut waiting = None;
        wait(carry_out(&hub, &book, &mut waiting));
        assert_eq!(state(&book, "a"), "done", "asked whether it was carried out, the world says yes: no stars go back");
        assert_eq!(cast.try_iter().count(), 1, "and it is not cast again");
    }

    #[test]
    fn a_payment_is_known_by_its_charge_whatever_became_of_its_order() {
        let book = book("charge");
        assert!(book.make(&order("a", false)) && book.make(&order("b", false)));
        assert_eq!((book.paid("a", 7, "c1", 25), book.paid("a", 8, "c2", 25)), (Some(Paid::Fresh), Some(Paid::Back)));
        let pair = |charge: &str, order: &str| (charge.to_owned(), order.to_owned());
        assert_eq!(charges(&book), [pair("c1", "a"), pair("c2", "a:c2")]);
        // Told of again when its order is done, given back, or taken out of the book by hand: nothing moves.
        assert_eq!((book.close("a", "done", ""), book.given_back("a:c2")), (Some(true), Some(true)));
        assert_eq!((book.paid("a", 7, "c1", 25), book.paid("a", 8, "c2", 25)), (Some(Paid::Again), Some(Paid::Again)));
        assert_eq!((state(&book, "a").as_str(), state(&book, "a:c2").as_str()), ("done", "refunded"));
        sql(&book, "DELETE FROM orders WHERE id IN ('a', 'a:c2')");
        assert_eq!((book.paid("a", 7, "c1", 25), book.paid("a", 8, "c2", 25)), (Some(Paid::Again), Some(Paid::Again)));
        assert_eq!(book.paid("b", 7, "c1", 25), Some(Paid::Again), "nor does one payment pay for two orders");
        assert_eq!(state(&book, "b"), "new");
        assert!(book.in_state("back").is_empty() && book.in_state("paid").is_empty());
        // No charge named is no name for a payment: two such are two.
        assert_eq!((book.paid("b", 7, "", 25), book.paid("b", 7, "", 25), book.paid("x", 9, "", 50)), (Some(Paid::Fresh), Some(Paid::Again), Some(Paid::Back)));
        assert_eq!(charges(&book).len(), 2);
    }

    #[test]
    fn the_payments_of_an_earlier_book_are_known_too() {
        let path = std::env::temp_dir().join(format!("island-book-earlier-{}", std::process::id()));
        let _ = std::fs::remove_file(&path);
        // The table as the first server made it, with the rows it left: a kind by its name, words not there.
        Connection::open(&path)
            .and_then(|db| {
                db.execute_batch(
                    "CREATE TABLE orders (id TEXT PRIMARY KEY, uid INTEGER, name TEXT, power TEXT, species TEXT, stars INTEGER,
                         state TEXT, gift INTEGER DEFAULT 0, charge TEXT, made REAL, paid REAL, settled REAL, reason TEXT);
                     CREATE TABLE kv (k TEXT PRIMARY KEY, v TEXT);
                     INSERT INTO kv VALUES ('offset', '77');
                     INSERT INTO orders VALUES ('old', 5, 'Аня', 'litter', 'deer', 50, 'done', 0, 'c0', 1.0, 2.0, 3.0, NULL);
                     INSERT INTO orders VALUES ('gift', 5, NULL, 'rain', NULL, 25, 'done', 1, NULL, 1.0, 2.0, 3.0, NULL);
                     INSERT INTO orders VALUES ('open', 5, 'Аня', 'rain', NULL, 25, 'new', 0, NULL, 1.0, NULL, NULL, NULL);",
                )
            })
            .expect("an earlier book");
        for time in ["first", "second"] {
            let book = Book::open(&path).expect("it opens");
            assert_eq!(charges(&book), [("c0".to_owned(), "old".to_owned())], "opened the {time} time");
            assert_eq!((book.earned(), book.get("offset").as_deref()), ((50, 1), Some("77")));
            assert_eq!(book.paid("old", 5, "c0", 50), Some(Paid::Again));
            assert!(book.in_state("back").is_empty());
        }
        let _ = std::fs::remove_file(&path);
    }

    /// Telegram as the bot meets it, on this machine: every call is kept, and answered as the test says. A call
    /// answered "hang" is never answered.
    pub(crate) struct Telegram {
        pub(crate) bot: Bot,
        calls: Arc<Mutex<Vec<(String, Value)>>>,
    }

    impl Telegram {
        pub(crate) async fn new(said: impl Fn(&str, &Value) -> Result<Value, String> + Send + Sync + 'static) -> Self {
            let calls: Arc<Mutex<Vec<(String, Value)>>> = Arc::default();
            let (kept, said) = (calls.clone(), Arc::new(said));
            let answer = move |uri: axum::http::Uri, body: axum::body::Bytes| {
                // A call with a picture in it is no JSON: it is kept as the text it is.
                let body = serde_json::from_slice(&body).unwrap_or_else(|_| json!({"form": String::from_utf8_lossy(&body)}));
                let (kept, said) = (kept.clone(), said.clone());
                async move {
                    let method = uri.path().rsplit('/').next().unwrap_or_default().to_owned();
                    let told = said(&method, &body);
                    kept.lock().expect("the calls").push((method, body));
                    axum::Json(match told {
                        Ok(result) => json!({"ok": true, "result": result}),
                        Err(hang) if hang == "hang" => std::future::pending().await,
                        Err(why) => json!({"ok": false, "description": why}),
                    })
                }
            };
            let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await.expect("a port");
            let address = listener.local_addr().expect("an address");
            tokio::spawn(axum::serve(listener, axum::Router::new().fallback(answer)).into_future());
            Self { bot: Bot::of_a_test(format!("http://{address}")), calls }
        }

        /// What was sent under this method so far.
        pub(crate) fn sent(&self, method: &str) -> Vec<Value> {
            self.calls.lock().expect("the calls").iter().filter(|(called, _)| called == method).map(|(_, body)| body.clone()).collect()
        }

        /// Waits until this many calls of the method came, and says them all.
        async fn heard(&self, method: &str, many: usize) -> Vec<Value> {
            let until = Instant::now() + Duration::from_secs(9);
            while self.sent(method).len() < many && Instant::now() < until {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
            self.sent(method)
        }
    }

    fn payment_update(id: i64, order: &str, charge: &str) -> Value {
        json!({"update_id": id, "message": {"from": {"id": 7}, "chat": {"id": 7, "type": "private"}, "successful_payment": {"currency": "XTR", "total_amount": 25, "invoice_payload": order, "telegram_payment_charge_id": charge}}})
    }

    fn question_update(id: i64, order: &str) -> Value {
        json!({"update_id": id, "pre_checkout_query": {"id": format!("q{id}"), "from": {"id": 7}, "currency": "XTR", "total_amount": 25, "invoice_payload": order}})
    }

    /// A hub whose world told of itself just now.
    fn awake(hub: Hub) -> Arc<Hub> {
        if let Ok(mut now) = hub.now.write() {
            (now.at, now.counts) = (unix() as f64, [5; 5]);
        }
        Arc::new(hub)
    }

    pub(crate) fn shared(name: &str) -> (Arc<Book>, std::path::PathBuf) {
        let path = std::env::temp_dir().join(format!("island-book-{name}-{}", std::process::id()));
        let _ = std::fs::remove_file(&path);
        (Arc::new(Book::open(&path).expect("a book")), path)
    }

    #[test]
    fn the_book_waits_for_the_disk_with_money_and_not_with_the_rest() {
        let (book, path) = shared("log");
        let pragma = |name: &str| book.with(|db| db.query_row(&format!("PRAGMA {name}"), [], |row| row.get::<_, rusqlite::types::Value>(0))).expect("a pragma");
        let (wal, full) = (rusqlite::types::Value::Text("wal".to_owned()), rusqlite::types::Value::Integer(2));
        assert_eq!((pragma("journal_mode"), pragma("synchronous")), (wal.clone(), full.clone()));
        let light = book.lightly(|db| db.query_row("PRAGMA synchronous", [], |row| row.get::<_, i64>(0)));
        assert_eq!((light, pragma("synchronous")), (Some(1), full.clone()));
        assert_eq!((book.lightly(|db| db.execute("no such words", [])), pragma("synchronous")), (None, full), "and again after one that failed");
        // A server that follows opens the book whether or not its own server has it open just now.
        assert!(book.set("targets", "[]"));
        assert_eq!(Book::followed(&path).expect("the book").get("targets").as_deref(), Some("[]"));
        drop(book);
        let follower = Book::followed(&path).expect("the book");
        assert_eq!(follower.get("targets").as_deref(), Some("[]"));
        let again = Book::open(&path).expect("the book");
        assert!(again.set("targets", "[1]"));
        assert_eq!(follower.get("targets").as_deref(), Some("[1]"));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_payment_told_of_again_after_a_crash_is_cast_once_and_never_given_back() {
        let (book, path) = shared("redelivered");
        assert!(book.make(&order("a", false)));
        let (hub, cast) = world(|_| Some(Ok(())));
        let hub = awake(hub);
        wait(async {
            let telegram = Telegram::new(|_, _| Ok(json!(true))).await;
            let update = [payment_update(5, "a", "c1")];
            let mut desk = Desk::new(hub.clone(), book.clone(), telegram.bot.clone(), "");
            assert!(desk.take(&update));
            assert_eq!((desk.offset, book.get("offset").as_deref()), (6, Some("6")));
            // The server fell after the payment was written and before the offset was; and once more after the
            // power was carried out.
            for state_then in ["paid", "done"] {
                assert!(book.set("offset", "5"));
                let mut desk = Desk::new(hub.clone(), book.clone(), telegram.bot.clone(), "");
                assert!(desk.take(&update));
                assert_eq!((desk.offset, state(&book, "a").as_str()), (6, state_then));
                carry_out(&hub, &book, &mut None).await;
                give_back(&book, &telegram.bot, &[], &mut HashMap::new()).await;
            }
            assert!(telegram.sent("refundStarPayment").is_empty());
        });
        assert_eq!(cast.try_iter().collect::<Vec<_>>(), ["a"]);
        assert_eq!(book.earned(), (25, 1));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_payment_not_written_is_asked_for_again_and_holds_no_question_up() {
        let (book, path) = shared("lost");
        assert!(book.make(&order("a", false)) && book.make(&order("b", false)) && book.make(&order("c", false)));
        let (hub, _cast) = world(|_| Some(Ok(())));
        let hub = awake(hub);
        wait(async {
            let telegram = Telegram::new(|_, _| Ok(json!(true))).await;
            let mut desk = Desk::new(hub, book.clone(), telegram.bot.clone(), "");
            let updates = [question_update(1, "a"), payment_update(2, "a", "c1"), question_update(3, "b"), payment_update(4, "c", "c2")];
            assert!(desk.take(&updates[..1]));
            assert_eq!(telegram.heard("answerPreCheckoutQuery", 1).await, [json!({"pre_checkout_query_id": "q1", "ok": true})]);
            sql(&book, "PRAGMA query_only=ON");
            assert!(!desk.take(&updates[1..]));
            assert_eq!(desk.offset, 2, "Telegram is not told the payment was taken");
            let told = telegram.heard("answerPreCheckoutQuery", 2).await;
            assert_eq!((&told[1]["pre_checkout_query_id"], &told[1]["ok"]), (&json!("q3"), &json!(false)), "answered, and with no: the book takes no writes");
            sql(&book, "PRAGMA query_only=OFF");
            assert!(desk.take(&updates[1..]), "all of it is sent again");
            assert_eq!((desk.offset, ids(&book.in_state("paid"))), (5, vec!["a", "c"]));
            tokio::time::sleep(Duration::from_millis(200)).await;
            assert_eq!(telegram.sent("answerPreCheckoutQuery").len(), 2, "a question already answered is not answered twice");
            assert!(desk.dealt.is_empty());
        });
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_payment_question_is_answered_in_time_whatever_the_bot_and_the_book_are_doing() {
        let (book, path) = shared("intime");
        assert!(book.make(&order("a", false)));
        let (hub, _cast) = world(|_| Some(Ok(())));
        let hub = awake(hub);
        wait(async {
            // Greetings and the terms hang for ever, and the first answer to a payment's question is lost.
            let lost = std::sync::atomic::AtomicBool::new(true);
            let telegram = Telegram::new(move |method, _| match method {
                "sendMessage" => Err("hang".to_owned()),
                "answerPreCheckoutQuery" if lost.swap(false, Ordering::Relaxed) => Err("Too Many Requests: retry after 1".to_owned()),
                _ => Ok(json!(true)),
            })
            .await;
            let mut desk = Desk::new(hub, book.clone(), telegram.bot.clone(), "");
            let mut updates: Vec<Value> = (1..=40).map(|n| json!({"update_id": n, "message": {"chat": {"id": n, "type": "private"}, "text": if n % 2 == 0 { "/start" } else { "/terms" }}})).collect();
            updates.push(question_update(41, "a"));
            let began = Instant::now();
            assert!(desk.take(&updates));
            let told = telegram.heard("answerPreCheckoutQuery", 2).await;
            assert_eq!((told.len(), &told[1]["ok"]), (2, &json!(true)));
            assert!(began.elapsed() < Duration::from_secs(5), "{:?}", began.elapsed());
            // Another process holds the book and does not let go: no stars are taken into it.
            let holder = Connection::open(&path).expect("the book");
            holder.execute_batch("BEGIN EXCLUSIVE").expect("held");
            let began = Instant::now();
            tokio::spawn(let_through(desk.hub.clone(), book.clone(), telegram.bot.clone(), question_update(42, "a")["pre_checkout_query"].clone()));
            let told = telegram.heard("answerPreCheckoutQuery", 3).await;
            assert_eq!((told.len(), &told[2]["ok"]), (3, &json!(false)));
            assert!(began.elapsed() < ANSWERED_IN, "{:?}", began.elapsed());
        });
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn who_starts_the_bot_by_a_link_is_known_by_it_and_is_led_on_to_what_they_wanted() {
        let (book, path) = shared("start");
        let (hub, _cast) = world(|_| Some(Ok(())));
        let hub = awake(hub);
        wait(async {
            let telegram = Telegram::new(|method, _| Ok(if method == "getMe" { json!({"username": "island_bot", "has_main_web_app": false}) } else { json!(true) })).await;
            introduce(book.clone(), telegram.bot.clone(), "https://island.example".to_owned()).await;
            assert_eq!(book.door().as_deref(), Some("https://t.me/island_bot?start="));
            let mut desk = Desk::new(hub, book.clone(), telegram.bot.clone(), "https://island.example");
            let said = |id: i64, text: &str| json!({"update_id": id, "message": {"from": {"id": id, "first_name": "Аня"}, "chat": {"id": id, "type": "private"}, "text": text}});
            assert!(desk.take(&[said(11, "/start web-p_rain")]));
            assert!(desk.take(&[said(12, "/start <script>")]));
            let mut told = telegram.heard("sendMessage", 2).await;
            told.sort_by_key(|body| body["chat_id"].as_i64());
            let button = |body: &Value| body["reply_markup"]["inline_keyboard"][0][0].clone();
            assert_eq!(button(&told[0]), json!({"text": "Играть", "web_app": {"url": "https://island.example/?s=web-p_rain"}}));
            assert_eq!(button(&told[1])["web_app"]["url"], json!("https://island.example/"), "a link written wrong leads to the island all the same");
            let known = |uid: i64| book.with(|db| db.query_row("SELECT src, writes, opened IS NULL FROM people WHERE uid=?1", [uid], |row| Ok((row.get::<_, String>(0)?, row.get::<_, bool>(1)?, row.get::<_, bool>(2)?))));
            assert_eq!(known(11), Some(("web".to_owned(), true, true)));
            assert_eq!(known(12), Some((String::new(), true, true)));
            // They stop the bot.
            let stopped = json!({"update_id": 13, "my_chat_member": {"chat": {"id": 11, "type": "private"}, "from": {"id": 11}, "new_chat_member": {"status": "kicked"}}});
            assert!(desk.take(&[stopped]));
            assert_eq!((known(11).map(|row| row.1), desk.offset), (Some(false), 14));
            // They press «Тише» under a letter, and later ask for letters again.
            let hush = json!({"update_id": 14, "callback_query": {"id": "c1", "from": {"id": 12}, "data": "hush"}});
            assert!(desk.take(&[hush]));
            assert_eq!((book.letters(12), desk.offset), ((true, true), 15));
            assert_eq!(telegram.heard("answerCallbackQuery", 1).await[0]["callback_query_id"], json!("c1"));
            desk.greeted.clear();
            assert!(book.set("nudges", "0"));
            assert!(desk.take(&[json!({"update_id": 15, "message": {"from": {"id": 12}, "chat": {"id": 12, "type": "private"}, "text": "/push"}})]));
            assert_eq!(book.letters(12), (true, false));
            // The letters go to no one yet, and none is promised for tonight; one the bot never saw is heard too.
            let words = telegram.heard("sendMessage", 3).await[2]["text"].as_str().unwrap_or_default().to_owned();
            assert!(words.starts_with("Запомнил"), "{words}");
            assert!(push::switch(&book, true) && desk.take(&[said(17, "/push")]));
            assert_eq!((telegram.heard("sendMessage", 4).await[3]["text"].as_str().map(|text| text.starts_with("Снова")), book.letters(17)), (Some(true), (true, false)));
            // An admin makes the bot an administrator of a channel.
            desk.admins = vec![1];
            assert!(desk.take(&[json!({"update_id": 16, "my_chat_member": {"chat": {"id": -1001, "type": "channel", "title": "Остров"}, "from": {"id": 1}, "new_chat_member": {"status": "administrator"}}})]));
            assert_eq!(herald::channel(&book).map(|channel| channel.id), Some(-1001));
        });
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_giving_back_refused_is_tried_again_and_its_people_are_told_once() {
        let book = book("refund");
        assert_eq!((book.paid("x", 7, "c1", 25), book.paid("y", 8, "c2", 50)), (Some(Paid::Back), Some(Paid::Back)));
        wait(async {
            let poor = Arc::new(std::sync::atomic::AtomicBool::new(true));
            let still = poor.clone();
            let telegram = Telegram::new(move |method, body| match (method, body["telegram_payment_charge_id"].as_str()) {
                ("refundStarPayment", Some("c2")) => Err("Bad Request: CHARGE_ALREADY_REFUNDED".to_owned()),
                ("refundStarPayment", _) if still.load(Ordering::Relaxed) => Err("Bad Request: BALANCE_TOO_LOW".to_owned()),
                _ => Ok(json!(true)),
            })
            .await;
            let mut owed = HashMap::new();
            give_back(&book, &telegram.bot, &[1], &mut owed).await;
            assert_eq!((state(&book, "x:c1").as_str(), state(&book, "y:c2").as_str()), ("back", "refunded"), "one that waits does not hold the next");
            give_back(&book, &telegram.bot, &[1], &mut owed).await;
            assert_eq!(telegram.sent("refundStarPayment").len(), 2, "not tried again before its time");
            let hurry = |owed: &mut HashMap<String, Owed>| owed.values_mut().for_each(|debt| debt.next = Instant::now());
            hurry(&mut owed);
            give_back(&book, &telegram.bot, &[1], &mut owed).await;
            poor.store(false, Ordering::Relaxed);
            hurry(&mut owed);
            give_back(&book, &telegram.bot, &[1], &mut owed).await;
            give_back(&book, &telegram.bot, &[1], &mut owed).await;
            assert_eq!((state(&book, "x:c1").as_str(), owed.len(), telegram.sent("refundStarPayment").len()), ("refunded", 0, 4));
            let to = |who: i64| telegram.sent("sendMessage").iter().filter(|body| body["chat_id"] == who).count();
            assert_eq!((to(1), to(7), to(8)), (1, 1, 1));
        });
    }

    #[test]
    fn a_power_paid_in_ton_and_refused_is_its_donors_credit_and_telegram_is_not_asked() {
        let (book, path) = shared("ton");
        for id in ["yes", "no"] {
            assert!(book.make(&Order { uid: 0, ..order(id, false) }));
            sql(&book, &format!("UPDATE orders SET state='paid', paid=1, charge='ton:{id}' WHERE id='{id}'; INSERT INTO ton_ledger VALUES ('in:{id}', 'anya', 50, 1), ('pay:{id}', 'anya', -50, 1)"));
        }
        let credit = || book.with(|db| db.query_row("SELECT SUM(nano) FROM ton_ledger WHERE purse='anya'", [], |row| row.get::<_, i64>(0))).expect("a sum");
        let (hub, cast) = world(|order| Some(if order == "yes" { Ok(()) } else { Err("NoLand".to_owned()) }));
        wait(async {
            let telegram = Telegram::new(|_, _| Ok(json!(true))).await;
            let mut waiting = None;
            carry_out(&hub, &book, &mut waiting).await;
            assert_eq!((credit(), state(&book, "yes").as_str(), state(&book, "no").as_str()), (0, "done", "back"));
            for _ in 0..2 {
                give_back(&book, &telegram.bot, &[1], &mut HashMap::new()).await;
            }
            assert!(telegram.calls.lock().expect("the calls").is_empty(), "no stars to give back, and no one there to tell");
        });
        assert_eq!((credit(), state(&book, "no").as_str(), book.reason("no").as_str(), cast.try_iter().count()), (50, "refunded", "NoLand", 2));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_giving_back_that_hangs_does_not_keep_a_paid_power_waiting() {
        let (book, path) = shared("hang");
        assert_eq!(book.paid("x", 7, "c1", 25), Some(Paid::Back));
        assert!(book.make(&order("a", false)));
        assert_eq!(book.paid("a", 7, "c2", 25), Some(Paid::Fresh));
        let (hub, cast) = world(|_| Some(Ok(())));
        wait(async {
            let telegram = Telegram::new(|_, _| Err("hang".to_owned())).await;
            // The first power is on its way before the first giving back is; the second is paid while that hangs.
            let settling = tokio::spawn(settle(Arc::new(hub), book.clone(), telegram.bot.clone(), Vec::new()));
            assert_eq!(telegram.heard("refundStarPayment", 1).await.len(), 1);
            assert!(book.make(&order("b", true)));
            let until = Instant::now() + Duration::from_secs(9);
            while state(&book, "b") != "done" && Instant::now() < until {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            settling.abort();
        });
        assert_eq!((state(&book, "a").as_str(), state(&book, "b").as_str(), state(&book, "x:c1").as_str()), ("done", "done", "back"));
        assert_eq!(cast.try_iter().collect::<Vec<_>>(), ["a", "b"]);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_power_this_server_does_not_know_is_given_back_only_if_it_was_not_carried_out() {
        let book = book("later");
        assert!(book.make(&Order { power: "aurora".to_owned(), ..order("a", true) }) && book.make(&Order { power: "aurora".to_owned(), ..order("b", true) }));
        sql(&book, "UPDATE orders SET paid=1 WHERE id='a'; UPDATE orders SET paid=2 WHERE id='b'");
        // A later server asked the world for the first, the world carried it out, and that was not written.
        assert_eq!(book.begin("a"), Some(1));
        let (hub, _cast) = world(|_| Some(Ok(())));
        let (reply, answer) = oneshot::channel();
        assert!(hub.send(Ask::Cast { order: "a".to_owned(), power: Power::Rain, kind: None, by: String::new(), thanks: false, reply }));
        assert_eq!(wait(answer), Ok(Ok(())));
        wait(carry_out(&hub, &book, &mut None));
        assert_eq!((state(&book, "a").as_str(), state(&book, "b").as_str(), book.reason("b").as_str()), ("done", "back", "unknown"));
    }

    /// A card as the world makes one.
    pub(crate) fn card() -> Deed {
        let mut world = island_world::World::new(7, 1);
        (0..300).for_each(|_| world.step());
        world.offers().next().cloned().expect("a card")
    }

    fn of_a_card(id: &str, card: &Deed, gift: bool) -> Order {
        Order { power: card.id.clone(), stars: card.price, ..order(id, gift) }
    }

    #[test]
    fn a_cards_order_and_its_deed_are_written_together_and_forgotten_together() {
        let (book, card) = (book("deeds"), card());
        assert!(book.make_deed(&of_a_card("a", &card, false), &card));
        assert_eq!(book.deed("a"), Some(Some(card.clone())), "every number of it as it was");
        assert_eq!(book.unpaid("a"), Some(Unpaid { stars: card.price, power: card.id.clone(), kind: None }));
        assert_eq!(book.deed("b"), Some(None));
        // Neither without the other, whichever of the two fails.
        assert!(!book.make_deed(&of_a_card("a", &card, false), &card));
        sql(&book, "INSERT INTO deeds VALUES ('c', '{}')");
        assert!(!book.make_deed(&of_a_card("c", &card, false), &card));
        assert_eq!((book.unpaid("c"), book.deed("c")), (None, Some(None)), "and one that makes no sense is none");
        assert!(book.make(&order("p", false)));
        sql(&book, &format!("UPDATE orders SET made={} WHERE id='a'", unix() - UNPAID_KEPT - 5));
        let deeds = |book: &Book| book.with(|db| db.query_row("SELECT COUNT(*) FROM deeds", [], |row| row.get::<_, i64>(0)));
        assert_eq!((book.sweep(), book.deed("a"), deeds(&book)), (1, Some(None), Some(1)), "a's went with it");
        // One without an order goes in time, and so does one whose order was over long ago; no other.
        for id in ["d", "e", "f"] {
            assert!(book.make_deed(&of_a_card(id, &card, true), &card));
        }
        assert_eq!((book.close("d", "done", ""), book.close("e", "done", "")), (Some(true), Some(true)));
        sql(&book, &format!("UPDATE orders SET settled={} WHERE id='d'", unix() - DEEDS_KEPT - 5));
        assert_eq!((book.tidy_deeds(), deeds(&book)), (2, Some(2)));
        assert!(book.deed("e").flatten().is_some() && book.deed("f").flatten().is_some());
        assert!(book.unpaid("p").is_some());
        sql(&book, "DROP TABLE deeds");
        assert_eq!(book.deed("a"), None, "a book that cannot be read does not say there is none");
    }

    #[test]
    fn a_payment_for_a_card_is_let_through_only_while_the_world_says_it_fits() {
        let (book, card) = (book("cardasked"), card());
        assert!(book.make_deed(&of_a_card("a", &card, false), &card));
        let ask = |stars: u32| json!({"id": "q", "currency": "XTR", "total_amount": stars, "invoice_payload": "a"});
        // What the world says, or None for a world that holds the question and never answers it.
        let judged = |said: Option<Result<(), &'static str>>, stars: u32| {
            let (asks, asked) = mpsc::channel();
            let hub = awake(Hub::new(asks));
            std::thread::spawn(move || {
                let mut held = Vec::new();
                for ask in asked {
                    if let Ask::Fits { reply, .. } = ask {
                        match said {
                            Some(said) => drop(reply.send(said.map_err(str::to_owned))),
                            None => held.push(reply),
                        }
                    }
                }
            });
            judge(&hub, &book, &ask(stars))
        };
        assert_eq!(judged(Some(Ok(())), card.price), None);
        assert_eq!(judged(Some(Ok(())), card.price + 5), Some(STALE), "another price");
        for (refused, words) in [("Gone", GONE), ("Few", "Их слишком мало для такого"), ("Ended", "Тот мир уже погиб. Новый рядом"), ("NoKind", UPDATING)] {
            assert_eq!(judged(Some(Err(refused)), card.price), Some(words));
        }
        // The deck put away: an invoice made before that takes no stars, whatever the world says.
        assert!(book.set("deck", "off"));
        assert_eq!(judged(Some(Ok(())), card.price), Some(DECK_RESTS));
        assert!(book.set("deck", "on"));
        assert_eq!(judged(Some(Ok(())), card.price), None);
        let began = Instant::now();
        assert_eq!(judged(None, card.price), Some(UPDATING));
        assert!(began.elapsed() < JUDGED_IN, "{:?}", began.elapsed());
        sql(&book, "UPDATE deeds SET deed='{\"verb\":\"Sing\"}'");
        assert_eq!(judged(Some(Ok(())), card.price), Some(STALE));
        sql(&book, "DROP TABLE deeds");
        assert_eq!(judged(Some(Ok(())), card.price), Some(UPDATING));
    }

    #[test]
    fn what_is_so_already_is_said_by_what_the_card_does() {
        let said = |verb: Verb| unfit_deed("Already", verb);
        assert_eq!([said(Verb::Heal), said(Verb::Quench)], ["Остров уже справился сам"; 2]);
        assert_eq!([said(Verb::Sky), said(Verb::Burn), said(Verb::Shelter)], ["Это уже происходит"; 3]);
        assert!(said(Verb::Plague) != said(Verb::Sky) && unfit_deed("Busy", Verb::Shelter) != unfit_deed("Full", Verb::Come));
        // Every word the world has for it is known here, but the one that says nothing to a viewer.
        use island_world::power::Refused;
        for refused in [Refused::NoneLeft, Refused::NoLand, Refused::Ended, Refused::Already, Refused::Full, Refused::Few, Refused::Wet, Refused::Gone, Refused::Needless, Refused::Busy] {
            assert!(card_words(&format!("{refused:?}"), Verb::Come).is_some(), "{refused:?}");
        }
    }

    #[test]
    fn what_was_sold_is_what_is_carried_out_and_what_cannot_be_goes_back_once() {
        let (book, card) = (book("cardpaid"), Deed { verb: Verb::Heal, ..card() });
        for id in ["a", "b", "c", "d"] {
            assert!(book.make_deed(&of_a_card(id, &card, false), &card));
            assert_eq!(book.paid(id, 7, &format!("c-{id}"), i64::from(card.price)), Some(Paid::Fresh));
        }
        sql(&book, "UPDATE orders SET paid=1 WHERE id='a'; UPDATE orders SET paid=2 WHERE id='b'; UPDATE orders SET paid=3 WHERE id='c'; UPDATE orders SET paid=4 WHERE id='d';
                    UPDATE deeds SET deed='{\"verb\":\"Sing\"}' WHERE order_id='c'; DELETE FROM deeds WHERE order_id='d'");
        let (asks, asked) = mpsc::channel();
        let (done, deeds) = mpsc::channel();
        std::thread::spawn(move || {
            for ask in asked {
                if let Ask::Enact { order, deed, by, reply, .. } = ask {
                    let _ = reply.send(if order == "a" { Ok(()) } else { Err("Already".to_owned()) });
                    let _ = done.send((order, *deed, by));
                }
            }
        });
        let hub = Hub::new(asks);
        wait(async {
            let telegram = Telegram::new(|_, _| Ok(json!(true))).await;
            carry_out(&hub, &book, &mut None).await;
            let mut owed = HashMap::new();
            give_back(&book, &telegram.bot, &[], &mut owed).await;
            give_back(&book, &telegram.bot, &[], &mut owed).await;
            assert_eq!(telegram.sent("refundStarPayment").len(), 3);
            let told: Vec<String> = telegram.sent("sendMessage").iter().filter_map(|body| body["text"].as_str().map(str::to_owned)).collect();
            assert!(told.len() == 3 && told[0].contains("остров уже справился сам"), "{told:?}");
        });
        assert_eq!(deeds.try_iter().collect::<Vec<_>>(), [("a".to_owned(), card.clone(), "Вася".to_owned()), ("b".to_owned(), card, "Вася".to_owned())]);
        assert_eq!(["a", "b", "c", "d"].map(|id| (state(&book, id), book.reason(id))), [("done", ""), ("refunded", "Already"), ("refunded", "unknown"), ("refunded", "unknown")].map(|(state, reason)| (state.to_owned(), reason.to_owned())));
        assert_eq!(book.earned(), (u64::from(of_a_card("a", &self::card(), false).stars), 1));
    }

    #[test]
    fn a_card_this_server_cannot_read_is_done_if_the_world_did_it_and_a_shut_book_gives_nothing_back() {
        let (book, card) = (book("cardlater"), card());
        assert!(book.make_deed(&of_a_card("a", &card, true), &card));
        assert_eq!(book.begin("a"), Some(1));
        let (hub, cast) = world(|_| Some(Ok(())));
        let (reply, answer) = oneshot::channel();
        assert!(hub.send(Ask::Enact { order: "a".to_owned(), deed: Box::new(card.clone()), by: String::new(), vetted: true, thanks: false, reply }));
        assert_eq!(wait(answer), Ok(Ok(())));
        sql(&book, "UPDATE deeds SET deed='{}'");
        wait(carry_out(&hub, &book, &mut None));
        assert_eq!((state(&book, "a").as_str(), cast.try_iter().count()), ("done", 1));
        // The deeds cannot be read at all: the order waits, and is neither asked for nor given back.
        assert!(book.make_deed(&of_a_card("b", &card, true), &card));
        sql(&book, "ALTER TABLE deeds RENAME TO away");
        wait(carry_out(&hub, &book, &mut None));
        assert_eq!((state(&book, "b").as_str(), cast.try_iter().count()), ("paid", 0));
        sql(&book, "ALTER TABLE away RENAME TO deeds");
        wait(carry_out(&hub, &book, &mut None));
        assert_eq!((state(&book, "b").as_str(), cast.try_iter().count()), ("done", 1));
    }

    #[test]
    fn a_server_that_follows_reads_the_book_and_has_no_part_in_money() {
        let (kept, path) = shared("followed");
        assert!(kept.make(&order("a", true)) && kept.set("targets", "[]"));
        assert_eq!(kept.paid("x", 7, "c1", 25), Some(Paid::Back));
        let (hub, cast) = world(|_| Some(Ok(())));
        let hub = awake(hub);
        let book = Arc::new(Book::followed(&path).expect("the book"));
        assert_eq!(book.get("targets").as_deref(), Some("[]"));
        assert!(!book.set("offset", "9") && !book.make(&order("b", true)));
        assert_eq!((book.paid("y", 7, "c9", 25), book.close("a", "done", ""), book.begin("a"), book.sweep()), (None, None, None, 0));
        wait(async {
            let telegram = Telegram::new(|_, _| Ok(json!([]))).await;
            // Even started by mistake and with a token, neither of the two that deal with money does anything.
            let both = async { tokio::join!(settle(hub.clone(), book.clone(), telegram.bot.clone(), vec![1]), super::bot(hub.clone(), book.clone(), telegram.bot.clone(), String::new(), vec![1])) };
            assert!(tokio::time::timeout(Duration::from_millis(2500), both).await.is_err());
            assert!(telegram.calls.lock().expect("the calls").is_empty());
        });
        assert_eq!(cast.try_iter().count(), 0);
        assert_eq!((state(&kept, "a").as_str(), state(&kept, "x:c1").as_str(), charges(&kept).len()), ("paid", "back", 1));
        assert!(Book::followed(&path.with_extension("none")).is_err(), "a book that is not there is not made");
        let _ = std::fs::remove_file(path);
    }
}
