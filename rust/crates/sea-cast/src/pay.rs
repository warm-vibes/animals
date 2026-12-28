//! Orders for powers. An order is a row from the moment its invoice is made; paid, it is carried out by the sea
//! and closed; refused by the sea, its stars go back and the viewer is told. Nothing is forgotten over a
//! restart: what was paid and not settled is taken up again.
//!
//! What must hold whatever fails (a restart, a crash, a book that cannot be written, Telegram not answering):
//! every payment Telegram tells of is written down before Telegram is told it was taken; an order is carried out
//! once, and is closed only when the sea that carried it out is on the disk; stars paid for what was not
//! carried out are given back, tried again for as long as it takes. A payment is known by Telegram's own number
//! for it, its charge: told of twice it is one payment, whatever became of its order meanwhile.
//!
//! This is the island's way with money, taken over whole with its tests: the sea stands in the island's place.

use crate::clan::{self, Met};
use crate::hub::{Ask, Hub, Now, unix};
use crate::tg::{Bot, name_of, username_of};
use crate::{link, nudge, voice};
use sea_world::deed::Deed;
use sea_world::power::{Done, Power, Refused, Target};
use rusqlite::{Connection, OptionalExtension, Row, Transaction, TransactionBehavior, params};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::{Semaphore, oneshot};

/// Seconds an invoice may be paid for after it was made. Older, its payment is not let through: a link kept
/// from before a price changed takes no stars.
const LINK_LIVES: u64 = 1800;
/// Seconds after which an invoice never paid is forgotten.
const UNPAID_KEPT: u64 = 86_400;
/// How many times the sea is asked for one order with no answer coming back before the order is given up:
/// an order that brings the sea down each time must not do so for ever.
const TRIES: u32 = 3;
/// How long the sea is waited for: it answers between two ticks, a tenth of a second apart.
const SEA_WAIT: Duration = Duration::from_secs(10);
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
/// How long the sea is waited for with a payment's question: less than the question has.
const SEA_SAYS: Duration = Duration::from_millis(1500);
const MINUTE: Duration = Duration::from_secs(60);
const UPDATING: &str = "Вода как раз просыпается. Попробуй через минуту";
const STALE: &str = "Этот счёт устарел. Открой лагуну и выбери ещё раз";
const HOUR: Duration = Duration::from_secs(3600);

pub struct Order {
    pub id: String,
    pub uid: i64,
    pub name: String,
    pub username: Option<String>,
    pub power: String,
    /// Where and for whom, as it was when the invoice was made; none in a row of a layout not known here.
    pub target: Option<Target>,
    /// The whole deed of a living card, as it was shown: what is paid for is this, and not what the card became.
    pub deed: Option<Deed>,
    pub stars: u32,
    pub gift: bool,
    pub charge: Option<String>,
}

/// The name such orders have in the place of a power's.
pub const DEED: &str = "deed";

/// What an order is for: one of the powers, or the deed of a card.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Act {
    Power(Power, Target),
    Deed(Box<Deed>),
}

impl Act {
    /// None when this server knows nothing of the kind, or the row cannot be read.
    fn of(power: &str, target: Option<Target>, deed: Option<&Deed>) -> Option<Self> {
        if power == DEED {
            return deed.map(|deed| Self::Deed(Box::new(deed.clone())));
        }
        Power::of(power).zip(target).map(|(power, target)| Self::Power(power, target))
    }
}

impl Order {
    /// What is written of whom and what it is for.
    pub(crate) fn kept(&self) -> String {
        match &self.deed {
            Some(deed) => serde_json::to_string(deed),
            None => self.target.map_or_else(|| Ok(String::new()), |target| serde_json::to_string(&target)),
        }
        .unwrap_or_default()
    }
}

/// An invoice not paid yet: what it is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unpaid {
    pub stars: u32,
    pub power: String,
    pub target: Option<Target>,
    pub deed: Option<Deed>,
}

/// What a payment turned out to be, once written down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paid {
    /// An invoice of ours, paid now: the sea is to carry it out.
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
}

impl Book {
    /// The book at `path`; made when it is not there.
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
        // Each write waits for the disk, for they are people's money.
        db.execute_batch("PRAGMA synchronous=FULL")?;
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS orders (id TEXT PRIMARY KEY, uid INTEGER, name TEXT, power TEXT, target TEXT, stars INTEGER,
                 state TEXT, gift INTEGER DEFAULT 0, charge TEXT, made REAL, paid REAL, settled REAL, reason TEXT);
             -- Asked for by their state every second: those paid and those to give back.
             CREATE INDEX IF NOT EXISTS orders_state ON orders (state, settled);
             CREATE TABLE IF NOT EXISTS kv (k TEXT PRIMARY KEY, v TEXT);
             CREATE TABLE IF NOT EXISTS payments (charge TEXT PRIMARY KEY, order_id TEXT, uid INTEGER, stars INTEGER, at REAL);",
        )?;
        clan::migrate(&db)?;
        nudge::migrate(&db)?;
        // Making tables that are there already writes nothing, and a file that is read-only still opens: this
        // is the one real write that shows the book can be written.
        db.execute("INSERT INTO kv VALUES ('boot', ?1) ON CONFLICT(k) DO UPDATE SET v=excluded.v", [unix().to_string()])?;
        Ok(Self { db: Mutex::new(db), unread: Mutex::new(HashSet::new()) })
    }

    /// None when the book could not be read or written: never to be taken for "nothing there".
    pub(crate) fn with<T>(&self, f: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> Option<T> {
        let db = self.db.lock().ok()?;
        f(&db).map_err(|e| eprintln!("orders: {e}")).ok()
    }

    /// A new order; a gift is as good as paid.
    pub fn write(&self, order: &Order) -> bool {
        let state = if order.gift { "paid" } else { "new" };
        let target = order.kept();
        let now = unix() as f64;
        self.with(|db| {
            db.execute(
                "INSERT INTO orders (id, uid, name, power, target, stars, state, gift, made, paid, username) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
                params![order.id, order.uid, order.name, order.power, target, order.stars, state, order.gift, now, order.gift.then_some(now), order.username],
            )
        })
        .is_some()
    }

    /// How many invoices a viewer holds that may still be paid.
    #[must_use]
    pub fn held(&self, uid: i64) -> Option<u32> {
        let since = unix().saturating_sub(LINK_LIVES) as f64;
        self.with(|db| db.query_row("SELECT COUNT(*) FROM orders WHERE uid=?1 AND state='new' AND made > ?2", params![uid, since], |row| row.get(0)))
    }

    /// How a viewer's own order stands, and why it was refused if it was.
    #[must_use]
    pub fn standing(&self, id: &str, uid: i64) -> Option<(String, String)> {
        self.with(|db| {
            db.query_row("SELECT state, COALESCE(reason, '') FROM orders WHERE id=?1 AND uid=?2", params![id, uid], |row| Ok((row.get(0)?, row.get(1)?)))
                .optional()
        })
        .flatten()
    }

    /// An invoice not paid yet and still young enough to be paid, if there is one.
    pub fn unpaid(&self, id: &str) -> Option<Unpaid> {
        let since = unix().saturating_sub(LINK_LIVES) as f64;
        self.with(|db| {
            db.query_row("SELECT stars, power, target FROM orders WHERE id=?1 AND state='new' AND made > ?2", params![id, since], |row| {
                let text = |column: usize| row.get::<_, Option<String>>(column).map(Option::unwrap_or_default);
                let (power, of) = (text(1)?, text(2)?);
                Ok(Unpaid { stars: row.get(0)?, target: serde_json::from_str(&of).ok(), deed: deed_of(&power, &of), power })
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
                    // Its name has the charge in it, so the same payment told twice makes one row.
                    let reason = if known.is_some() { "twice" } else { "unknown" };
                    let made = all.execute(
                        "INSERT OR IGNORE INTO orders (id, uid, name, power, target, stars, state, gift, charge, made, paid, reason) VALUES (?1,?2,'','','',?3,'back',0,?4,?5,?5,?6)",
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
        // Words may be NULL in a row changed by hand; stars and the viewer must be there, for a row without them
        // cannot be given back rightly.
        let text = |column: usize| row.get::<_, Option<String>>(column).map(Option::unwrap_or_default);
        let stars = u32::try_from(row.get::<_, i64>(5)?).map_err(|_| rusqlite::Error::IntegralValueOutOfRange(5, 0))?;
        let (power, of) = (text(3)?, text(4)?);
        Ok(Order { id: row.get(0)?, uid: row.get(1)?, name: text(2)?, username: row.get(8)?, target: serde_json::from_str(&of).ok(), deed: deed_of(&power, &of), power, stars, gift: row.get::<_, Option<bool>>(6)?.unwrap_or(false), charge: row.get(7)? })
    }

    /// Orders in a state, the oldest first. A row that cannot be read is said so, once, and left for a person:
    /// it never hides the others.
    pub fn in_state(&self, state: &str) -> Vec<Order> {
        self.with(|db| {
            let mut rows = db.prepare("SELECT id, uid, name, power, target, stars, gift, charge, username FROM orders WHERE state=?1 ORDER BY paid, rowid")?;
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

    /// Notes, before the sea is asked, that it is about to be asked for this order; says how many times it
    /// now has been. Zero when another order was asked for and is not closed yet: that one must be settled
    /// first, since the sea remembers one order only, the last. None when the note could not be written.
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

    /// The order the sea was asked for last.
    pub fn begun(&self) -> Option<String> {
        self.get("cast").and_then(|note| note.rsplit_once(' ').map(|(id, _)| id.to_owned()))
    }

    /// Forgets invoices made long ago and never paid; how many.
    pub fn sweep(&self) -> usize {
        let before = unix().saturating_sub(UNPAID_KEPT) as f64;
        self.with(|db| {
            let all = Transaction::new_unchecked(db, TransactionBehavior::Immediate)?;
            let gone = all.execute("DELETE FROM orders WHERE state='new' AND made < ?1", [before])?;
            all.commit()?;
            Ok(gone)
        })
        .unwrap_or(0)
    }

    /// Stars paid for powers carried out, and how many such orders: what the sea has earned.
    pub fn earned(&self) -> (u64, u64) {
        self.with(|db| db.query_row("SELECT COALESCE(SUM(stars),0), COUNT(*) FROM orders WHERE state='done' AND gift=0", [], |row| Ok((row.get(0)?, row.get(1)?)))).unwrap_or((0, 0))
    }

    pub fn get(&self, key: &str) -> Option<String> {
        self.with(|db| db.query_row("SELECT v FROM kv WHERE k=?1", [key], |row| row.get(0)).optional()).flatten()
    }

    /// False when it could not be written.
    pub fn set(&self, key: &str, value: &str) -> bool {
        self.with(|db| db.execute("INSERT INTO kv VALUES (?1, ?2) ON CONFLICT(k) DO UPDATE SET v=excluded.v", [key, value])).is_some()
    }
}

/// The deed kept with an order that is for one.
fn deed_of(power: &str, kept: &str) -> Option<Deed> {
    (power == DEED).then(|| serde_json::from_str(kept).ok()).flatten()
}

/// Why an order was not carried out, by the word kept with it, as the end of a sentence.
#[must_use]
pub fn why(refused: &str) -> &'static str {
    match refused {
        "twice" => "этот счёт уже был оплачен раньше",
        word => Refused::of(word).map_or("вода не смогла это принять", Refused::why),
    }
}

/// Why a payment asked about must not be let through, in words for the payer; None when it may be, as far as the book
/// and the clock tell: whether it can still be carried out is asked of the sea itself.
fn refusal(now: &Now, at: u64, order: Option<&Unpaid>, currency: &Value, amount: &Value) -> Option<&'static str> {
    if at as f64 - now.at >= 20.0 {
        return Some(UPDATING);
    }
    let known = order.filter(|order| Act::of(&order.power, order.target, order.deed.as_ref()).is_some());
    let right = known.is_some_and(|order| currency == "XTR" && *amount == json!(order.stars));
    (!right).then_some(STALE)
}

/// Why what an unpaid order is for can no longer be done; None when it can. The sea is waited for no longer than the
/// question allows: a sea that says nothing is a "no", with which no stars are taken.
fn unfit(hub: &Hub, order: &Unpaid) -> Option<&'static str> {
    let Some(act) = Act::of(&order.power, order.target, order.deed.as_ref()) else { return Some(STALE) };
    let said = sea_says(hub, |reply| match act {
        Act::Power(power, target) => Ask::Fits { power, target, reply },
        Act::Deed(deed) => Ask::Payable { deed: *deed, reply },
    });
    match said {
        Some(Ok(())) => None,
        Some(Err(refused)) => Some(refused.words()),
        None => Some(UPDATING),
    }
}

/// What the sea answers to a question, waited for no longer than `SEA_SAYS` and on a thread that may stand still;
/// None when it says nothing by then.
fn sea_says<T>(hub: &Hub, ask: impl FnOnce(oneshot::Sender<T>) -> Ask) -> Option<T> {
    let (reply, mut answer) = oneshot::channel();
    if !hub.send(ask(reply)) {
        return None;
    }
    let until = Instant::now() + SEA_SAYS;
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

/// A power asked of the sea and not answered yet.
struct Asked {
    id: String,
    power: String,
    answer: oneshot::Receiver<Result<Done, Refused>>,
}

enum Heard {
    /// Answered, and the order closed.
    Settled,
    /// No answer yet. The sea may still carry it out, so nothing else may be asked of it meanwhile.
    Silent(Asked),
    /// The ask was dropped without an answer: the sea is stopping, or could not save itself. The order stays
    /// paid and is asked for again, first of all.
    Unsure,
}

async fn hear(book: &Book, mut asked: Asked) -> Heard {
    match tokio::time::timeout(SEA_WAIT, &mut asked.answer).await {
        Err(_) => {
            eprintln!("order {}: the sea has not answered; nothing more is asked of it until it does", asked.id);
            Heard::Silent(asked)
        }
        Ok(Err(_)) => {
            eprintln!("order {}: the sea gave no answer; it will be asked again", asked.id);
            Heard::Unsure
        }
        Ok(Ok(Ok(_))) => {
            close(book, &asked.id, "done", "").await;
            println!("order done {} {}", asked.id, asked.power);
            Heard::Settled
        }
        Ok(Ok(Err(refused))) => {
            close(book, &asked.id, "back", refused.id()).await;
            println!("order refused {} {}: {}", asked.id, asked.power, refused.id());
            Heard::Settled
        }
    }
}

/// An order that is not to be asked of the sea again: asked for `TRIES` times with no answer written down
/// (most likely it brings the sea down), or asked for once and since made unreadable. The sea is asked only
/// whether it carried it out; if not, the stars go back. False when the sea did not say.
async fn give_up(hub: &Hub, book: &Book, id: &str, why: &str) -> bool {
    let (reply, answer) = oneshot::channel();
    if !hub.send(Ask::Carried { order: id.to_owned(), reply }) {
        return false;
    }
    match tokio::time::timeout(SEA_WAIT, answer).await {
        Ok(Ok(true)) => {
            close(book, id, "done", "").await;
            println!("order done {id}");
            true
        }
        Ok(Ok(false)) => {
            eprintln!("order {id}: {why}, and the sea did not carry it out; its stars go back");
            close(book, id, "back", "late").await;
            true
        }
        _ => false,
    }
}

/// What is paid goes to the sea, one order at a time, each closed before the next is asked for.
async fn carry_out(hub: &Hub, book: &Book, waiting: &mut Option<Asked>) {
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
        let Some(act) = Act::of(&order.power, order.target, order.deed.as_ref()) else {
            // A server of a later version may have carried it out already, and then gone back to this one.
            if begun.as_ref() != Some(&order.id) {
                close(book, &order.id, "back", "unknown").await;
            } else if !give_up(hub, book, &order.id, "this server does not know its power").await {
                return;
            }
            continue;
        };
        // A server that is stopping asks for nothing new: an ask the sea no longer hears would only count
        // against the order.
        if hub.stop.load(Ordering::Relaxed) {
            return;
        }
        match book.begin(&order.id) {
            None => {
                eprintln!("order {}: the book cannot be written; the sea is not asked", order.id);
                return;
            }
            Some(0) => {
                // The order asked for before goes first whenever it can be read, so the one in the way is a row
                // that no longer can be. Nothing is cast past it while it is open, since the sea remembers one
                // order only; and it is not left to hold every later order up for ever: closed by what the sea
                // says of it, it stands in nobody's way, and unreadable still, it waits for a person. The order
                // that met it has its turn on the next pass.
                if let Some(before) = book.begun() {
                    let _ = give_up(hub, book, &before, "it was asked of the sea and can no longer be read").await;
                }
                return;
            }
            Some(tries) if tries > TRIES => {
                if !give_up(hub, book, &order.id, "it was asked of the sea again and again and never answered").await {
                    return;
                }
                continue;
            }
            Some(_) => {}
        }
        let (reply, answer) = oneshot::channel();
        // Whoever paid is shown as they wish to be at this moment, with the rank this very payment gives them.
        let face = book.face(order.uid);
        let by = face.map_or_else(|| order.name.clone(), |face| face.titled());
        let thanks = order.charge.is_some() && !order.gift;
        let id = order.id.clone();
        let ask = match act {
            Act::Power(power, target) => Ask::Cast { order: id, power, target, by, thanks, reply },
            Act::Deed(deed) => Ask::Carry { order: id, deed: *deed, by, thanks, reply },
        };
        if !hub.send(ask) {
            return;
        }
        match hear(book, Asked { id: order.id, power: order.power, answer }).await {
            Heard::Settled => crate::voice::show(hub, book, order.uid),
            Heard::Silent(asked) => {
                *waiting = Some(asked);
                return;
            }
            Heard::Unsure => return,
        }
        // One at a time, so that each has its moment on the screen.
        tokio::time::sleep(Duration::from_secs(1)).await;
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
fn retry_after(said: &str) -> Option<u64> {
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

/// What the sea refused is given back, and its payer told once.
async fn give_back(book: &Book, bot: &Bot, admins: &[i64], owed: &mut HashMap<String, Owed>) {
    for order in book.in_state("back") {
        if order.gift {
            written(&order.id, "refunded", || book.given_back(&order.id)).await;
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
        let text = format!("Звёзды вернулись: {} ⭐. Не сработало: {}.", order.stars, why(&reason));
        let _ = bot.call("sendMessage", json!({"chat_id": order.uid, "text": text}), 20).await;
    }
}

/// What is paid goes to the sea, every second, for good.
async fn carry_out_all(hub: &Hub, book: &Book) {
    let mut waiting = None;
    let mut swept = Instant::now();
    loop {
        tokio::time::sleep(Duration::from_secs(1)).await;
        carry_out(hub, book, &mut waiting).await;
        if swept.elapsed() >= MINUTE {
            swept = Instant::now();
            let gone = book.sweep();
            if gone > 0 {
                println!("orders: {gone} invoices never paid are forgotten");
            }
        }
    }
}

/// What the sea refused is given back, every second, for good.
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
    tokio::join!(carry_out_all(&hub, &book), give_back_all(&book, &bot, &admins));
}

const HELLO: &str = "Это Лагуна. Ты начинаешь светящейся нитью и сам решаешь, кем станешь.\n\nСобери тело в редакторе: пасть, хвост, глаза, панцирь. Расти, охоться, а потом выходи на сушу к пяти племенам: пой, танцуй, дари, рычи и собирай свою стаю.\n\nТвой зверь живёт и без тебя, а я напишу, когда он проголодается.\n\n/friends: позвать друзей и получать долю с их оплат. /hide: играть без имени. /quiet: без писем.";
const TERMS: &str = "Звёзды меняют только игру: твоё существо или воду для всех. Выигрышей и призов нет, исход решает сама вода.\n\nВсё, за что заплачено, происходит сразу и видно всем под твоим именем. Не сработало: звёзды возвращаются сами.\n\nЕсли с оплатой что-то не так, напиши сюда /paysupport и расскажи одним сообщением. Мы увидим.";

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
        // Whoever pays by a link passed on to them is a person of their own, with their own friend before them.
        book.met(&Met { uid, name: &name_of(from), username: username_of(from).as_deref(), writes: true, ..Met::default() });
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
    let why_not = why_not.or_else(|| wanted.as_ref().and_then(|order| unfit(hub, order)));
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
    /// Who hears of a payer who needs help.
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
            } else if let Some(query) = update.get("callback_query") {
                tokio::spawn(voice::pressed(self.hub.clone(), self.book.clone(), self.bot.clone(), query.clone()));
            } else if let Some(paid) = message.get("successful_payment") {
                if lost || !payment(&self.book, message, paid) {
                    lost = true;
                    continue;
                }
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

    /// Says something on a task of its own, never waited for here: a crowd saying hello must not stand between a
    /// payment's question and its answer. False when too many wait already.
    fn say(&self, words: Value) -> bool {
        let Ok(place) = self.waiting.clone().try_acquire_owned() else { return false };
        let (bot, sending) = (self.bot.clone(), self.sending.clone());
        tokio::spawn(async move {
            let _place = place;
            if let Ok(_turn) = sending.acquire().await {
                let _ = bot.call("sendMessage", words, 5).await;
            }
        });
        true
    }

    fn greet(&mut self, message: &Value) {
        if message["chat"]["type"] != "private" {
            return;
        }
        let text = message["text"].as_str().unwrap_or_default();
        let chat = message["chat"]["id"].as_i64().unwrap_or(0);
        // The link they came by: whose it is binds them, if they are new; where it leads goes on to the button.
        let came = text.strip_prefix("/start").map(str::trim).filter(|start| !start.is_empty()).and_then(|start| Some((start, link::read(start)?)));
        if chat > 0 {
            let from = &message["from"];
            let friend = came.as_ref().and_then(|(_, link)| link.friend.as_deref());
            self.book.met(&Met { uid: chat, name: &name_of(from), username: username_of(from).as_deref(), friend, old: self.hub.knew(chat), writes: true });
        }
        self.greeted.retain(|_, at| at.elapsed() < GREET_EVERY);
        // The terms and the word on payments are asked for by name and always answered: Telegram expects that of
        // a bot that takes stars. Only a greeting is held to one a chat in a while.
        if text.starts_with("/paysupport") {
            let told = text.trim_start_matches("/paysupport").trim();
            if told.is_empty() {
                self.say(json!({"chat_id": chat, "text": "Напиши, что случилось, одной строкой после команды:\n/paysupport звёзды списались, а в воде ничего"}));
            } else {
                let told: String = told.chars().take(600).collect();
                eprintln!("paysupport: from {chat}: {told}");
                for admin in &self.admins {
                    self.say(json!({"chat_id": admin, "text": format!("Просят помочь с оплатой. Зритель {} ({chat}):\n{told}", name_of(&message["from"]))}));
                }
                self.say(json!({"chat_id": chat, "text": "Передали админам, они посмотрят."}));
            }
        } else if let Some(words) = voice::answer(&self.hub, &self.book, chat, text) {
            self.say(words);
        } else if text.starts_with("/terms") {
            self.say(json!({"chat_id": chat, "text": TERMS}));
        } else if came.is_some() || !text.is_empty() && !self.greeted.contains_key(&chat) {
            let place = came.filter(|(_, link)| link.thing.is_some()).map_or("", |(start, _)| start);
            let button = json!({"text": "Играть", "web_app": {"url": voice::at(&self.origin, place)}});
            if self.say(json!({"chat_id": chat, "text": HELLO, "reply_markup": {"inline_keyboard": [[button]]}})) {
                self.greeted.insert(chat, Instant::now());
            }
        }
    }
}

/// How often the bot is asked again who it is: a Mini App of its own may be given to it at any time, and all links
/// then lead straight into it.
const ASKED_AGAIN: Duration = Duration::from_secs(600);

/// Learns the bot's name, and the door every link into the game goes by. False when Telegram did not answer.
async fn learn(book: &Book, bot: &Bot) -> bool {
    match bot.call("getMe", json!({}), 20).await {
        Ok(me) => {
            let (name, door) = (me["username"].as_str().unwrap_or_default(), me["has_main_web_app"] == json!(true));
            let door = link::door_of(name, door);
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
    let _ = bot.call("setChatMenuButton", json!({"menu_button": {"type": "web_app", "text": "Нырнуть", "web_app": {"url": format!("{origin}/")}}}), 20).await;
}

/// The bot, for good: it answers a greeting, lets a payment through, and writes down what was paid.
pub async fn bot(hub: Arc<Hub>, book: Arc<Book>, bot: Bot, origin: String, admins: Vec<i64>) {
    if bot.off() {
        println!("bot: no token");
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
        match bot.call("getUpdates", json!({"offset": desk.offset, "timeout": 25, "allowed_updates": ["message", "pre_checkout_query", "callback_query"]}), 40).await {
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
mod tests {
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
        let path = std::env::temp_dir().join(format!("rna-book-{name}-{}", std::process::id()));
        let _ = std::fs::remove_file(&path);
        Kept(Book::open(&path).expect("a book"), path)
    }

    const HERE: Target = Target { who: 7, n: 0 };

    fn done() -> Done {
        Done { text: String::new() }
    }

    fn order(id: &str, gift: bool) -> Order {
        Order { id: id.to_owned(), uid: 7, name: "Вася".to_owned(), username: None, power: "shield".to_owned(), target: Some(HERE), deed: None, stars: 25, gift, charge: None }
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
        assert!(book.write(&order("a", false)) && book.write(&order("g", true)) && !book.write(&order("a", false)));
        assert_eq!(book.unpaid("a"), Some(Unpaid { stars: 25, power: "shield".to_owned(), target: Some(HERE), deed: None }));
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
        assert!(book.write(&order("a", false)));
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
        let nulls: i64 = book.with(|db| db.query_row("SELECT COUNT(*) FROM orders WHERE name IS NULL OR power IS NULL OR target IS NULL OR reason IS NULL AND state='back'", [], |row| row.get(0))).expect("a count");
        assert_eq!(nulls, 0);
        assert_eq!((book.given_back("a:c2"), book.given_back("nobody")), (Some(true), Some(false)));
        assert_eq!((state(&book, "a:c2").as_str(), book.reason("a:c2").as_str()), ("refunded", "twice"));
        assert_eq!(book.earned(), (0, 0), "nothing given back was earned");
    }

    #[test]
    fn a_write_that_fails_is_not_confirmed() {
        let book = book("failed");
        assert!(book.write(&order("a", false)));
        let message = json!({"from": {"id": 7}});
        let paid = json!({"invoice_payload": "a", "telegram_payment_charge_id": "c1", "total_amount": 25});
        // The book can be read and not written, as on a full disk or under another's lock.
        sql(&book, "PRAGMA query_only=ON");
        assert!(book.unpaid("a").is_some(), "it reads");
        assert_eq!(book.paid("a", 7, "c1", 25), None, "not written is not 'paid before'");
        assert!(!payment(&book, &message, &paid), "so Telegram is not told it was taken");
        assert_eq!((book.close("a", "done", ""), book.given_back("a")), (None, None), "not written is not 'no such order'");
        assert!(!book.set("offset", "9") && !book.write(&order("b", false)));
        assert_eq!(book.begin("a"), None, "and the sea is not asked");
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
        assert!(book.write(&order("a", true)) && book.write(&order("b", true)) && book.write(&order("c", true)) && book.write(&order("d", true)));
        sql(&book, "UPDATE orders SET name=NULL, target=NULL, gift=NULL, paid=1 WHERE id='a'; UPDATE orders SET stars=NULL, paid=2 WHERE id='b'; UPDATE orders SET stars=-5, paid=3 WHERE id='c'; UPDATE orders SET paid=4 WHERE id='d'");
        let paid = book.in_state("paid");
        assert_eq!(ids(&paid), ["a", "d"], "words may be missing; stars may not");
        assert_eq!((paid[0].name.as_str(), paid[0].target, paid[0].gift), ("", None, false));
    }

    #[test]
    fn an_old_invoice_cannot_be_paid_and_a_very_old_one_is_forgotten() {
        let book = book("old");
        assert!(book.write(&order("a", false)) && book.write(&order("b", false)) && book.write(&order("p", false)));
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
        assert!(book.write(&order("a", true)) && book.write(&order("b", true)));
        assert_eq!(book.begun(), None);
        assert_eq!((book.begin("a"), book.begin("a")), (Some(1), Some(2)));
        assert_eq!(book.begin("b"), Some(0), "not while the one before it is open");
        assert_eq!(book.begun().as_deref(), Some("a"));
        assert_eq!(book.close("a", "done", ""), Some(true));
        assert_eq!((book.begin("b"), book.begun().as_deref()), (Some(1), Some("b")));
    }

    #[test]
    fn a_payment_the_world_is_sure_to_refuse_is_not_let_through() {
        let now = Now { at: 1000.0 };
        let shade = Unpaid { stars: 25, power: "shield".to_owned(), target: Some(HERE), deed: None };
        let (xtr, stars) = (json!("XTR"), json!(25));
        assert_eq!(refusal(&now, 1005, Some(&shade), &xtr, &stars), None);
        assert!(refusal(&now, 1020, Some(&shade), &xtr, &stars).is_some(), "the sea has been silent too long");
        assert!(refusal(&now, 1005, None, &xtr, &stars).is_some(), "no such invoice");
        assert!(refusal(&now, 1005, Some(&shade), &json!("USD"), &stars).is_some());
        assert!(refusal(&now, 1005, Some(&shade), &xtr, &json!(24)).is_some(), "another price");
        assert!(refusal(&now, 1005, Some(&Unpaid { power: "cull".to_owned(), ..shade.clone() }), &xtr, &stars).is_some(), "a power the sea has not");
        assert!(refusal(&now, 1005, Some(&Unpaid { target: None, ..shade }), &xtr, &stars).is_some(), "a place that cannot be read");
        assert!(refusal(&Now::default(), 1005, None, &xtr, &stars).is_some(), "a sea not heard of yet");
        // What the sea itself says of it: it is asked anew when the payer is about to pay.
        let (hub, _cast) = water(|_| Some(Ok(done())));
        assert_eq!(unfit(&hub, &Unpaid { stars: 60, power: "brood".to_owned(), target: Some(Target { who: 9, n: 0 }), deed: None }), Some(Refused::Gone.words()));
        assert_eq!(unfit(&hub, &Unpaid { stars: 60, power: "brood".to_owned(), target: Some(HERE), deed: None }), None);
        assert_eq!((retry_after("Too Many Requests: retry after 35"), retry_after("Bad Request: CHARGE_ID_INVALID")), (Some(35), None));
    }

    /// A world for the settling to ask: it answers each ask as `said` tells it to, and counts the casts.
    fn water(said: impl Fn(&str) -> Option<Result<Done, Refused>> + Send + 'static) -> (Hub, mpsc::Receiver<String>) {
        let (asks, asked) = mpsc::channel();
        let (casts, cast) = mpsc::channel();
        std::thread::spawn(move || {
            let mut last = String::new();
            for ask in asked {
                match ask {
                    Ask::Cast { order, reply, .. } | Ask::Carry { order, reply, .. } => {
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
                    Ask::Play(_) | Ask::Lab { .. } | Ask::Edit { .. } | Ask::Spend { .. } | Ask::Height { .. } | Ask::Feed { .. } | Ask::Face { .. } | Ask::Wrote { .. } | Ask::Card { .. } => {}
                    Ask::Payable { deed, reply } => {
                        let _ = reply.send(if deed.who == 9 { Err(Refused::Gone) } else { Ok(()) });
                    }
                    Ask::Fits { target, reply, .. } => {
                        let _ = reply.send(if target.who == 9 { Err(Refused::Gone) } else { Ok(()) });
                    }
                }
            }
        });
        (Hub::new(asks), cast)
    }

    fn wait<T>(work: impl Future<Output = T>) -> T {
        tokio::runtime::Builder::new_current_thread().enable_all().build().expect("a runtime").block_on(work)
    }

    #[test]
    fn what_the_world_answers_closes_the_order_and_what_it_refuses_goes_back() {
        let book = book("carry");
        let mut refused = order("no", true);
        refused.power = "brood".to_owned();
        let mut unknown = order("old", true);
        unknown.power = "cull".to_owned();
        assert!(book.write(&unknown) && book.write(&refused));
        sql(&book, "UPDATE orders SET paid=1 WHERE id='old'; UPDATE orders SET paid=2 WHERE id='no'");
        let (hub, cast) = water(|_| Some(Err(Refused::Nobody)));
        let mut waiting = None;
        wait(carry_out(&hub, &book, &mut waiting));
        assert_eq!(cast.try_iter().collect::<Vec<_>>(), ["no"], "a power the sea has not is never asked of it");
        assert_eq!((state(&book, "old").as_str(), book.reason("old").as_str()), ("back", "unknown"));
        assert_eq!((state(&book, "no").as_str(), book.reason("no").as_str()), ("back", "Nobody"));
        assert!(waiting.is_none());
    }

    /// The order of a living card, with its whole deed in it.
    fn card(id: &str, who: i64) -> Order {
        use sea_world::deed::{Atom, Verb};
        let deed = Deed { id: "c5".into(), who, acts: vec![Atom::of(Verb::Feast, 64)], strength: 2, price: 10, own: true, name: "Полный стол".into(), reason: "Вокруг ни «крошки»".into(), until: 99, side: None };
        Order { power: DEED.to_owned(), stars: deed.stars(), deed: Some(deed), ..order(id, false) }
    }

    #[test]
    fn a_living_card_is_paid_for_once_and_done_after_a_restart_as_it_was_shown() {
        let path = std::env::temp_dir().join(format!("rna-book-card-{}", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let book = Book::open(&path).unwrap();
        assert!(book.write(&card("a", 7)) && book.write(&card("no", 9)));
        let wanted = book.unpaid("a").unwrap();
        assert_eq!((wanted.stars, &wanted.deed), (20, &card("a", 7).deed));
        let (hub, _cast) = water(|_| Some(Ok(done())));
        assert_eq!((unfit(&hub, &wanted), unfit(&hub, &book.unpaid("no").unwrap())), (None, Some(Refused::Gone.words())), "asked of the sea again before the stars are taken");
        assert!(refusal(&Now { at: 1000.0 }, 1005, Some(&wanted), &json!("XTR"), &json!(10)).is_some(), "the price of its strength and no other");
        assert_eq!((book.paid("a", 7, "c1", 20), book.paid("a", 7, "c1", 20), book.paid("a", 7, "c2", 20)), (Some(Paid::Fresh), Some(Paid::Again), Some(Paid::Back)));
        // The server falls between the payment and the deed.
        drop(book);
        let book = Book::open(&path).unwrap();
        assert_eq!(book.in_state("paid")[0].deed, card("a", 7).deed);
        let (hub, cast) = water(|order| Some(if order == "a" { Ok(done()) } else { Err(Refused::Gone) }));
        wait(carry_out(&hub, &book, &mut None));
        wait(carry_out(&hub, &book, &mut None));
        assert_eq!((state(&book, "a"), cast.try_iter().collect::<Vec<_>>()), ("done".to_owned(), vec!["a".to_owned()]));
        // One the sea refuses goes back, as does one whose deed cannot be read.
        assert_eq!((book.paid("no", 9, "c3", 20), book.write(&card("torn", 7)), book.paid("torn", 7, "c4", 20)), (Some(Paid::Fresh), true, Some(Paid::Fresh)));
        sql(&book, "UPDATE orders SET target='{' WHERE id='torn'");
        wait(carry_out(&hub, &book, &mut None));
        assert_eq!((state(&book, "no"), state(&book, "torn"), book.reason("no")), ("back".to_owned(), "back".to_owned(), "Gone".to_owned()));
        assert_eq!(book.earned(), (20, 1));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn an_order_never_answered_is_asked_alone_and_then_given_back() {
        let book = book("poison");
        assert!(book.write(&order("bad", true)) && book.write(&order("good", true)));
        sql(&book, "UPDATE orders SET paid=1 WHERE id='bad'; UPDATE orders SET paid=2 WHERE id='good'");
        // The sea drops the first order's asks unanswered, as a world that fell or could not save would.
        let (hub, cast) = water(|order| (order != "bad").then_some(Ok(done())));
        let mut waiting = None;
        for _ in 0..TRIES {
            wait(carry_out(&hub, &book, &mut waiting));
            assert_eq!((state(&book, "bad").as_str(), state(&book, "good").as_str()), ("paid", "paid"), "nothing else is asked meanwhile");
        }
        assert_eq!(cast.try_iter().collect::<Vec<_>>(), ["bad"; TRIES as usize]);
        wait(carry_out(&hub, &book, &mut waiting));
        assert_eq!((state(&book, "bad").as_str(), book.reason("bad").as_str()), ("back", "late"), "the sea did not carry it out: its stars go back");
        assert_eq!(state(&book, "good"), "done", "and the next has its turn");
        assert_eq!(cast.try_iter().collect::<Vec<_>>(), ["good"]);
    }

    #[test]
    fn an_order_gone_from_the_book_or_no_longer_readable_holds_no_other_up() {
        let book = book("gone");
        assert!(book.write(&order("a", true)) && book.write(&order("b", true)) && book.write(&order("c", true)));
        sql(&book, "UPDATE orders SET paid=1 WHERE id='a'; UPDATE orders SET paid=2 WHERE id='b'; UPDATE orders SET paid=3 WHERE id='c'");
        // A row taken away by hand while it is being settled: closing it finds nothing, and does not wait.
        sql(&book, "DELETE FROM orders WHERE id='a'");
        wait(close(&book, "a", "done", ""));
        wait(written("a", "refunded", || book.given_back("a")));
        // An order asked of the sea, then made unreadable by hand before its answer was written.
        assert_eq!(book.begin("b"), Some(1));
        sql(&book, "UPDATE orders SET stars=NULL WHERE id='b'");
        let (hub, cast) = water(|_| Some(Ok(done())));
        let mut waiting = None;
        wait(carry_out(&hub, &book, &mut waiting));
        assert_eq!((state(&book, "b").as_str(), book.reason("b").as_str(), state(&book, "c").as_str()), ("back", "late", "paid"), "the sea did not carry it out: it is closed, not cast");
        wait(carry_out(&hub, &book, &mut waiting));
        assert_eq!(state(&book, "c"), "done", "and the order behind it has its turn");
        assert_eq!(cast.try_iter().collect::<Vec<_>>(), ["c"]);
        assert!(book.in_state("back").is_empty(), "what cannot be read is given back by a person, not by itself");
    }

    #[test]
    fn an_order_the_world_did_carry_out_is_done_however_often_it_was_asked() {
        let book = book("carried");
        assert!(book.write(&order("a", true)));
        let (hub, cast) = water(|_| Some(Ok(done())));
        // The sea carried it out and the server fell before that was written, each time up to the last try.
        for n in 1..=TRIES {
            assert_eq!(book.begin("a"), Some(n));
        }
        let (reply, answer) = oneshot::channel();
        assert!(hub.send(Ask::Cast { order: "a".to_owned(), power: Power::Shield, target: HERE, by: String::new(), thanks: false, reply }));
        assert_eq!(wait(answer), Ok(Ok(done())));
        let mut waiting = None;
        wait(carry_out(&hub, &book, &mut waiting));
        assert_eq!(state(&book, "a"), "done", "asked whether it was carried out, the sea says yes: no stars go back");
        assert_eq!(cast.try_iter().count(), 1, "and it is not cast again");
    }

    #[test]
    fn a_payment_is_known_by_its_charge_whatever_became_of_its_order() {
        let book = book("charge");
        assert!(book.write(&order("a", false)) && book.write(&order("b", false)));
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

    /// Telegram as the bot meets it, on this machine: every call is kept, and answered as the test says. A call
    /// answered "hang" is never answered.
    struct Telegram {
        bot: Bot,
        calls: Arc<Mutex<Vec<(String, Value)>>>,
    }

    impl Telegram {
        async fn new(said: impl Fn(&str, &Value) -> Result<Value, String> + Send + Sync + 'static) -> Self {
            let calls: Arc<Mutex<Vec<(String, Value)>>> = Arc::default();
            let (kept, said) = (calls.clone(), Arc::new(said));
            let answer = move |uri: axum::http::Uri, body: axum::body::Bytes| {
                let body: Value = serde_json::from_slice(&body).unwrap_or_default();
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
        fn sent(&self, method: &str) -> Vec<Value> {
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
            now.at = unix() as f64;
        }
        Arc::new(hub)
    }

    fn shared(name: &str) -> (Arc<Book>, std::path::PathBuf) {
        let path = std::env::temp_dir().join(format!("rna-book-{name}-{}", std::process::id()));
        let _ = std::fs::remove_file(&path);
        (Arc::new(Book::open(&path).expect("a book")), path)
    }

    #[test]
    fn a_payment_told_of_again_after_a_crash_is_cast_once_and_never_given_back() {
        let (book, path) = shared("redelivered");
        assert!(book.write(&order("a", false)));
        let (hub, cast) = water(|_| Some(Ok(done())));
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
        assert!(book.write(&order("a", false)) && book.write(&order("b", false)) && book.write(&order("c", false)));
        let (hub, _cast) = water(|_| Some(Ok(done())));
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
        assert!(book.write(&order("a", false)));
        let (hub, _cast) = water(|_| Some(Ok(done())));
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
    fn a_giving_back_that_hangs_does_not_keep_a_paid_power_waiting() {
        let (book, path) = shared("hang");
        assert_eq!(book.paid("x", 7, "c1", 25), Some(Paid::Back));
        assert!(book.write(&order("a", false)));
        assert_eq!(book.paid("a", 7, "c2", 25), Some(Paid::Fresh));
        let (hub, cast) = water(|_| Some(Ok(done())));
        wait(async {
            let telegram = Telegram::new(|_, _| Err("hang".to_owned())).await;
            // The first power is on its way before the first giving back is; the second is paid while that hangs.
            let settling = tokio::spawn(settle(Arc::new(hub), book.clone(), telegram.bot.clone(), Vec::new()));
            assert_eq!(telegram.heard("refundStarPayment", 1).await.len(), 1);
            assert!(book.write(&order("b", true)));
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
        assert!(book.write(&Order { power: "aurora".to_owned(), ..order("a", true) }) && book.write(&Order { power: "aurora".to_owned(), ..order("b", true) }));
        sql(&book, "UPDATE orders SET paid=1 WHERE id='a'; UPDATE orders SET paid=2 WHERE id='b'");
        // A later server asked the sea for the first, the sea carried it out, and that was not written.
        assert_eq!(book.begin("a"), Some(1));
        let (hub, _cast) = water(|_| Some(Ok(done())));
        let (reply, answer) = oneshot::channel();
        assert!(hub.send(Ask::Cast { order: "a".to_owned(), power: Power::Shield, target: HERE, by: String::new(), thanks: false, reply }));
        assert_eq!(wait(answer), Ok(Ok(done())));
        wait(carry_out(&hub, &book, &mut None));
        assert_eq!((state(&book, "a").as_str(), state(&book, "b").as_str(), book.reason("b").as_str()), ("done", "back", "unknown"));
    }

    /// A card as the sea makes one.

    #[test]
    fn the_bot_greets_shows_its_button_answers_on_terms_and_passes_a_payer_on_to_the_admins() {
        let (book, path) = shared("start");
        let (hub, _cast) = water(|_| Some(Ok(done())));
        let hub = awake(hub);
        wait(async {
            let telegram = Telegram::new(|method, _| Ok(if method == "getMe" { json!({"username": "sea_bot"}) } else { json!(true) })).await;
            introduce(book.clone(), telegram.bot.clone(), "https://sea.example".to_owned()).await;
            assert_eq!(book.get("bot").as_deref(), Some("sea_bot"));
            assert_eq!(telegram.sent("setChatMenuButton")[0]["menu_button"]["web_app"]["url"], json!("https://sea.example/"));
            let mut desk = Desk { admins: vec![1], ..Desk::new(hub, book.clone(), telegram.bot.clone(), "https://sea.example") };
            let said = |id: i64, text: &str| json!({"update_id": id, "message": {"from": {"id": id}, "chat": {"id": id, "type": "private"}, "text": text}});
            assert!(desk.take(&[said(11, "/start x"), said(12, "/terms"), said(13, "/paysupport"), said(14, "/paysupport где звёзды")]));
            let told = telegram.heard("sendMessage", 5).await;
            let to = |who: i64| told.iter().find(|body| body["chat_id"] == who).cloned().unwrap_or_default();
            assert_eq!(to(11)["reply_markup"]["inline_keyboard"][0][0]["web_app"]["url"], json!("https://sea.example/"));
            assert_eq!(to(12)["text"], json!(TERMS));
            assert!(to(1)["text"].as_str().is_some_and(|text| text.contains("14") && text.contains("где звёзды")), "{told:?}");
            assert!(to(13)["text"].is_string() && to(14)["text"].is_string());
        });
        let _ = std::fs::remove_file(path);
    }

    /// Whoever starts the bot by a link is bound to its friend and has one button that goes on to where the link
    /// leads; a hostile link is only a greeting. A meal is given by its button, once, and hiding is at once.
    #[test]
    fn a_link_goes_on_through_the_bot_and_a_button_feeds() {
        let (book, path) = shared("links");
        let (asks, asked) = mpsc::channel();
        let hub = awake(Hub::new(asks));
        let faces = std::thread::spawn(move || {
            let (mut meals, mut faces) = (0, Vec::new());
            while let Ok(ask) = asked.recv_timeout(Duration::from_secs(4)) {
                match ask {
                    Ask::Feed { reply, .. } => {
                        meals += 1;
                        let _ = reply.send(if meals == 1 { Ok(sea_world::people::Fed { name: "Буля".into(), much: 5, left: 9 }) } else { Err(600) });
                    }
                    Ask::Face { who, name, .. } => faces.push((who, name)),
                    _ => {}
                }
            }
            faces
        });
        wait(async {
            let telegram = Telegram::new(|method, _| Ok(if method == "getMe" { json!({"username": "sea_bot", "has_main_web_app": true}) } else { json!(true) })).await;
            assert!(learn(&book, &telegram.bot).await);
            assert_eq!(book.get("door").as_deref(), Some("https://t.me/sea_bot?startapp="));
            book.met(&Met { uid: 1, name: "Аня", ..Met::default() });
            let code = book.account(1).unwrap()["code"].as_str().unwrap().to_owned();
            let mut desk = Desk::new(hub, book.clone(), telegram.bot.clone(), "https://sea.example");
            let said = |id: i64, text: &str| json!({"update_id": id, "message": {"from": {"id": id, "first_name": "Вася", "username": "vasya"}, "chat": {"id": id, "type": "private"}, "text": text}});
            let press = |id: i64| json!({"update_id": id, "callback_query": {"id": format!("q{id}"), "from": {"id": 21}, "data": voice::FEED}});
            assert!(desk.take(&[said(21, &format!("/start p_rain-r{code}")), said(22, "/start p_rain&x=//evil"), said(23, "/hide"), said(24, "/friends"), press(30)]));
            let told = telegram.heard("sendMessage", 4).await;
            let to = |who: i64| told.iter().find(|body| body["chat_id"] == who).cloned().unwrap_or_default();
            let button = |who: i64| to(who)["reply_markup"]["inline_keyboard"][0][0].clone();
            assert_eq!(button(21), json!({"text": "Играть", "web_app": {"url": format!("https://sea.example/?s=p_rain-r{code}")}}));
            assert_eq!(button(22)["web_app"]["url"], json!("https://sea.example/"));
            assert_eq!(book.account(1).unwrap()["invited"], json!([1, 0, 0]));
            assert!(to(24)["text"].as_str().unwrap().contains("https://t.me/sea_bot?startapp=r_") && button(24)["url"].as_str().unwrap().starts_with("https://t.me/share/url?url=https%3A%2F%2F"), "{told:?}");
            let fed = telegram.heard("answerCallbackQuery", 1).await;
            assert!(fed[0]["text"].as_str().unwrap().starts_with("Буля сыт: +5"), "{fed:?}");
            assert!(desk.take(&[press(31)]));
            assert!(telegram.heard("answerCallbackQuery", 2).await[1]["text"].as_str().unwrap().contains("10 мин"));
            // A letter: one, with both buttons, by the rules of `nudge`; whoever shut the bot has none.
            let news = [sea_world::people::News { kind: "born", text: "Родился Мо.".into(), thing: "kin" }];
            let noon = 20_000 * 86_400 + 9 * 3600;
            let letter = voice::letter(&book, "https://sea.example", 21, &news, noon).unwrap();
            assert!(letter["text"].as_str().unwrap().contains("/quiet"), "the first says how to stop");
            let keys = &letter["reply_markup"]["inline_keyboard"][0];
            assert_eq!((keys[0]["callback_data"].clone(), keys[1]["web_app"]["url"].clone()), (json!("feed"), json!("https://sea.example/?s=bot-kin")));
            assert!(voice::letter(&book, "", 21, &news, noon + 86_400).is_none(), "the same kind twice running");
            assert!(voice::letter(&book, "", 1, &news, noon).is_none(), "who never let the bot write");
            book.writes(22, false);
            assert!(voice::letter(&book, "", 22, &news, noon).is_none(), "who shut it");
        });
        assert!(faces.join().unwrap().contains(&(23, clan::HIDDEN.to_owned())));
        let _ = std::fs::remove_file(path);
    }
}
