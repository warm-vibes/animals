//! Orders for powers. An order is a row from the moment its invoice is made; paid, it is carried out by the world
//! and closed; refused by the world, its stars go back and the viewer is told. Nothing is forgotten over a
//! restart: what was paid and not settled is taken up again.
//!
//! What must hold whatever fails (a restart, a crash, a book that cannot be written, Telegram not answering):
//! every payment Telegram tells of is written down before Telegram is told it was taken; an order is carried out
//! once, and is closed only when the world that carried it out is on the disk; stars paid for what was not
//! carried out are given back, tried again for as long as it takes.

use crate::hub::{unix, Ask, Hub, Now};
use crate::tg::Bot;
use island_core::Kind;
use island_world::Power;
use rusqlite::{params, Connection, OptionalExtension, Row};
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
const MINUTE: Duration = Duration::from_secs(60);
const HOUR: Duration = Duration::from_secs(3600);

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
    /// This very payment is in the book already: Telegram told of it a second time.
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
    /// The book at `path`; made when it is not there, with the earlier server's rows kept.
    ///
    /// # Errors
    /// When it cannot be opened or cannot be written: a server whose book takes no writes must not start, for it
    /// would let payments through and keep none of them.
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        let db = Connection::open(path)?;
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS orders (id TEXT PRIMARY KEY, uid INTEGER, name TEXT, power TEXT, species TEXT, stars INTEGER,
                 state TEXT, gift INTEGER DEFAULT 0, charge TEXT, made REAL, paid REAL, settled REAL, reason TEXT);
             CREATE TABLE IF NOT EXISTS kv (k TEXT PRIMARY KEY, v TEXT);",
        )?;
        // Making tables that are there already writes nothing, and a file that is read-only still opens: this
        // is the one real write that shows the book can be written.
        db.execute("INSERT INTO kv VALUES ('boot', ?1) ON CONFLICT(k) DO UPDATE SET v=excluded.v", [unix().to_string()])?;
        Ok(Self { db: Mutex::new(db), unread: Mutex::new(HashSet::new()) })
    }

    /// None when the book could not be read or written: never to be taken for "nothing there".
    fn with<T>(&self, f: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> Option<T> {
        let db = self.db.lock().ok()?;
        f(&db).map_err(|e| eprintln!("orders: {e}")).ok()
    }

    /// A new order; a gift is as good as paid.
    pub fn make(&self, order: &Order) -> bool {
        let state = if order.gift { "paid" } else { "new" };
        let kind = order.kind.map(|k| k.to_string()).unwrap_or_default();
        let now = unix() as f64;
        self.with(|db| {
            db.execute(
                "INSERT INTO orders (id, uid, name, power, species, stars, state, gift, made, paid) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
                params![order.id, order.uid, order.name, order.power, kind, order.stars, state, order.gift, now, order.gift.then_some(now)],
            )
        })
        .is_some()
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
    /// on its way back, so that its stars return and its payer is told.
    pub fn paid(&self, id: &str, uid: i64, charge: &str, stars: i64) -> Option<Paid> {
        let now = unix() as f64;
        self.with(|db| {
            let all = db.unchecked_transaction()?;
            let paid = if all.execute("UPDATE orders SET state='paid', paid=?1, charge=?2, uid=?3 WHERE id=?4 AND state='new'", params![now, charge, uid, id])? == 1 {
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
                        params![format!("{id}:{charge}"), uid, stars, charge, now, reason],
                    )?;
                    if made == 1 { Paid::Back } else { Paid::Again }
                }
            };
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
        self.with(|db| db.execute("DELETE FROM orders WHERE state='new' AND made < ?1", [before])).unwrap_or(0)
    }

    /// Stars paid for powers carried out, and how many such orders: what the world has earned.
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

const fn why(refused: &str) -> &'static str {
    match refused.as_bytes() {
        b"NoneLeft" => "этого вида на острове уже нет",
        b"NoLand" => "для неё здесь нет земли",
        b"ended" => "этот мир уже погиб",
        b"twice" => "этот счёт уже был оплачен раньше",
        _ => "мир не смог её принять",
    }
}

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
    // Having some of a kind does not promise a litter (it takes a grown female): that one may still come back.
    let gone = matches!(power, Power::Litter | Power::Plague) && kind.is_some_and(|k| now.counts[k.index()] == 0);
    gone.then_some("Этого вида на острове уже нет")
}

/// Why a payment asked about must not be let through, in words for the payer; None when it may be.
fn refusal(now: &Now, at: u64, order: Option<&Unpaid>, currency: &Value, amount: &Value) -> Option<&'static str> {
    const STALE: &str = "Этот счёт устарел. Открой остров и выбери силу ещё раз";
    if at as f64 - now.at >= 20.0 {
        return Some("Остров как раз обновляется. Попробуй через минуту");
    }
    let Some(order) = order else { return Some(STALE) };
    let Some(power) = Power::of(&order.power) else { return Some(STALE) };
    if currency != "XTR" || *amount != json!(order.stars) {
        return Some(STALE);
    }
    unfit(now, power, order.kind.and_then(|k| Kind::of(usize::from(k))))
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
struct Asked {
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

/// What is paid goes to the world, one order at a time, each closed before the next is asked for.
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
    if let Some(at) = book.begun().and_then(|id| orders.iter().position(|order| order.id == id)) {
        orders[..=at].rotate_right(1);
    }
    for order in orders {
        let (Some(power), kind) = (Power::of(&order.power), order.kind.and_then(|k| Kind::of(usize::from(k)))) else {
            close(book, &order.id, "back", "unknown").await;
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
        if !hub.send(Ask::Cast { order: order.id.clone(), power, kind, by: order.name.clone(), reply }) {
            return;
        }
        match hear(book, Asked { id: order.id, power: order.power, answer }).await {
            Heard::Settled => {}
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

/// What the world refused is given back, and its payer told once.
async fn give_back(book: &Book, bot: &Bot, admins: &[i64], owed: &mut HashMap<String, Owed>) {
    for order in book.in_state("back") {
        if order.gift {
            close(book, &order.id, "refunded", "gift").await;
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
        let text = format!("Звёзды вернулись: {} ⭐. Сила не сработала: {}.", order.stars, why(&reason));
        let _ = bot.call("sendMessage", json!({"chat_id": order.uid, "text": text}), 20).await;
    }
}

/// Every second, for good: what is paid goes to the world; what the world refuses is given back.
pub async fn settle(hub: Arc<Hub>, book: Arc<Book>, bot: Bot, admins: Vec<i64>) {
    let mut waiting = None;
    let mut owed = HashMap::new();
    let mut swept = Instant::now();
    loop {
        tokio::time::sleep(Duration::from_secs(1)).await;
        carry_out(&hub, &book, &mut waiting).await;
        give_back(&book, &bot, &admins, &mut owed).await;
        if swept.elapsed() >= MINUTE {
            swept = Instant::now();
            let gone = book.sweep();
            if gone > 0 {
                println!("orders: {gone} invoices never paid are forgotten");
            }
        }
    }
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

/// Answers Telegram's question whether a payment may go through. It must be answered within ten seconds, so
/// nothing slow stands before it, and one answer lost on the way is sent once more.
async fn let_through(hub: &Hub, book: &Book, bot: &Bot, query: &Value) {
    let wanted = book.unpaid(query["invoice_payload"].as_str().unwrap_or_default());
    let mut why_not = hub.now.read().map_or(Some("Остров как раз обновляется. Попробуй через минуту"), |now| refusal(&now, unix(), wanted.as_ref(), &query["currency"], &query["total_amount"]));
    // Stars are let through only into a book that takes writes just now: the payment has to be written into it.
    if why_not.is_none() && !book.set("asked", &unix().to_string()) {
        why_not = Some("Остров как раз обновляется. Попробуй через минуту");
    }
    let mut body = json!({"pre_checkout_query_id": query["id"], "ok": why_not.is_none()});
    if let Some(why_not) = why_not {
        body["error_message"] = json!(format!("{why_not}: звёзды не списаны."));
    }
    for _ in 0..2 {
        match bot.call("answerPreCheckoutQuery", body.clone(), 4).await {
            Err(said) if said == "timeout" || said == "network" => eprintln!("bot: the answer to a payment's question did not get through ({said})"),
            Err(said) => {
                eprintln!("bot: answerPreCheckoutQuery: {said}");
                return;
            }
            Ok(_) => return,
        }
    }
}

/// The bot, for good: it answers a greeting, lets a payment through, and writes down what was paid.
pub async fn bot(hub: Arc<Hub>, book: Arc<Book>, bot: Bot, origin: String) {
    if bot.off() {
        println!("bot: no token");
        return;
    }
    let button = json!({"inline_keyboard": [[{"text": "Смотреть остров", "web_app": {"url": format!("{origin}/")}}]]});
    let mut offset: i64 = book.get("offset").and_then(|v| v.parse().ok()).unwrap_or(0);
    let mut named = false;
    let (waiting, sending) = (Arc::new(Semaphore::new(GREETINGS)), Arc::new(Semaphore::new(GREETERS)));
    let mut greeted: HashMap<i64, Instant> = HashMap::new();
    loop {
        if !named {
            match bot.call("getMe", json!({}), 20).await {
                Ok(me) => {
                    book.set("bot", me["username"].as_str().unwrap_or_default());
                    let _ = bot.call("setChatMenuButton", json!({"menu_button": {"type": "web_app", "text": "Остров", "web_app": {"url": format!("{origin}/")}}}), 20).await;
                    println!("bot: @{}", me["username"].as_str().unwrap_or("?"));
                    named = true;
                }
                Err(said) => {
                    eprintln!("bot: {said}");
                    tokio::time::sleep(Duration::from_secs(5)).await;
                    continue;
                }
            }
        }
        let updates = match bot.call("getUpdates", json!({"offset": offset, "timeout": 25, "allowed_updates": ["message", "pre_checkout_query"]}), 40).await {
            Ok(updates) => updates,
            Err(said) => {
                if said.contains("Conflict") {
                    // Two servers on one token each take some of the updates: a payment may reach the other.
                    eprintln!("bot: ANOTHER SERVER IS TAKING THIS BOT'S UPDATES ({said}); a payment may reach it and not this one");
                } else if said != "timeout" {
                    eprintln!("bot: {said}");
                }
                tokio::time::sleep(Duration::from_secs(3)).await;
                continue;
            }
        };
        for update in updates.as_array().map_or(&[][..], Vec::as_slice) {
            if let Some(query) = update.get("pre_checkout_query") {
                let_through(&hub, &book, &bot, query).await;
            }
            let message = &update["message"];
            if let Some(paid) = message.get("successful_payment") {
                if !payment(&book, message, paid) {
                    // Not written, so not taken: the offset stays, and Telegram sends this update again.
                    tokio::time::sleep(BOOK_WAIT).await;
                    break;
                }
            } else if message["chat"]["type"] == "private" {
                let text = message["text"].as_str().unwrap_or_default();
                let chat = message["chat"]["id"].as_i64().unwrap_or(0);
                greeted.retain(|_, at| at.elapsed() < GREET_EVERY);
                // The terms and the word on payments are asked for by name and always answered: Telegram expects
                // that of a bot that takes stars. Only a greeting is held to one a chat in a while.
                let terms = text.starts_with("/terms") || text.starts_with("/paysupport");
                let words = if terms {
                    Some(json!({"chat_id": chat, "text": TERMS}))
                } else {
                    (!text.is_empty() && !greeted.contains_key(&chat)).then(|| json!({"chat_id": chat, "text": HELLO, "reply_markup": button}))
                };
                // Said on a task of its own and never waited for here: a crowd saying hello must not stand
                // between a payment's question and its answer.
                if let (Some(words), Ok(place)) = (words, waiting.clone().try_acquire_owned()) {
                    if !terms {
                        greeted.insert(chat, Instant::now());
                    }
                    let (bot, sending) = (bot.clone(), sending.clone());
                    tokio::spawn(async move {
                        let _place = place;
                        if let Ok(_turn) = sending.acquire().await {
                            let _ = bot.call("sendMessage", words, 5).await;
                        }
                    });
                }
            }
            // After it is dealt with: a payment is never skipped by a crash.
            offset = update["update_id"].as_i64().unwrap_or(offset) + 1;
            book.set("offset", &offset.to_string());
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
        assert_eq!(state(&book, "a"), "new");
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
                    Ask::Cast { order, reply, .. } => {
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

    fn wait<T>(work: impl Future<Output = T>) -> T {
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
        assert!(hub.send(Ask::Cast { order: "a".to_owned(), power: Power::Rain, kind: None, by: String::new(), reply }));
        assert_eq!(wait(answer), Ok(Ok(())));
        let mut waiting = None;
        wait(carry_out(&hub, &book, &mut waiting));
        assert_eq!(state(&book, "a"), "done", "asked whether it was carried out, the world says yes: no stars go back");
        assert_eq!(cast.try_iter().count(), 1, "and it is not cast again");
    }
}
