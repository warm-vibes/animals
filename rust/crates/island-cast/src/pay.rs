//! Orders for powers. An order is a row from the moment its invoice is made; paid, it is carried out by the world
//! and closed; refused by the world, its stars go back and the viewer is told. Nothing is forgotten over a
//! restart: what was paid and not settled is taken up again.

use crate::hub::{unix, Ask, Hub};
use crate::tg::Bot;
use island_core::Kind;
use island_world::Power;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::json;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::oneshot;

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

pub struct Book(Mutex<Connection>);

impl Book {
    /// The book at `path`; made when it is not there, with the earlier server's rows kept.
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        let db = Connection::open(path)?;
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS orders (id TEXT PRIMARY KEY, uid INTEGER, name TEXT, power TEXT, species TEXT, stars INTEGER,
                 state TEXT, gift INTEGER DEFAULT 0, charge TEXT, made REAL, paid REAL, settled REAL, reason TEXT);
             CREATE TABLE IF NOT EXISTS kv (k TEXT PRIMARY KEY, v TEXT);",
        )?;
        Ok(Self(Mutex::new(db)))
    }

    fn with<T>(&self, f: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> Option<T> {
        let db = self.0.lock().ok()?;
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

    /// The stars an invoice not paid yet is for, if there is one.
    pub fn unpaid(&self, id: &str) -> Option<u32> {
        self.with(|db| db.query_row("SELECT stars FROM orders WHERE id=?1 AND state='new'", [id], |row| row.get(0)).optional()).flatten()
    }

    /// Marks it paid; false when it was paid already or is not ours.
    pub fn paid(&self, id: &str, uid: i64, charge: &str) -> bool {
        self.with(|db| db.execute("UPDATE orders SET state='paid', paid=?1, charge=?2, uid=?3 WHERE id=?4 AND state='new'", params![unix() as f64, charge, uid, id])) == Some(1)
    }

    pub fn close(&self, id: &str, state: &str, reason: &str) {
        self.with(|db| db.execute("UPDATE orders SET state=?1, settled=?2, reason=?3 WHERE id=?4", params![state, unix() as f64, reason, id]));
    }

    /// Orders in a state, the oldest first.
    pub fn in_state(&self, state: &str) -> Vec<Order> {
        self.with(|db| {
            let mut rows = db.prepare("SELECT id, uid, name, power, species, stars, gift, charge FROM orders WHERE state=?1 ORDER BY paid")?;
            let found = rows.query_map([state], |row| {
                let kind: String = row.get(4)?;
                Ok(Order { id: row.get(0)?, uid: row.get(1)?, name: row.get(2)?, power: row.get(3)?, kind: kind.parse().ok(), stars: row.get(5)?, gift: row.get(6)?, charge: row.get(7)? })
            })?;
            found.collect()
        })
        .unwrap_or_default()
    }

    /// Stars paid for powers carried out, and how many such orders: what the world has earned.
    pub fn earned(&self) -> (u64, u64) {
        self.with(|db| db.query_row("SELECT COALESCE(SUM(stars),0), COUNT(*) FROM orders WHERE state='done' AND gift=0", [], |row| Ok((row.get(0)?, row.get(1)?)))).unwrap_or((0, 0))
    }

    pub fn get(&self, key: &str) -> Option<String> {
        self.with(|db| db.query_row("SELECT v FROM kv WHERE k=?1", [key], |row| row.get(0)).optional()).flatten()
    }

    pub fn set(&self, key: &str, value: &str) {
        self.with(|db| db.execute("INSERT INTO kv VALUES (?1, ?2) ON CONFLICT(k) DO UPDATE SET v=excluded.v", [key, value]));
    }
}

const fn why(refused: &str) -> &'static str {
    match refused.as_bytes() {
        b"NoneLeft" => "этого вида на острове уже нет",
        b"NoLand" => "для неё здесь нет земли",
        b"ended" => "этот мир уже погиб",
        _ => "мир не смог её принять",
    }
}

/// Every second, for good: what is paid goes to the world; what the world refuses is given back.
pub async fn settle(hub: Arc<Hub>, book: Arc<Book>, bot: Bot) {
    loop {
        tokio::time::sleep(Duration::from_secs(1)).await;
        for order in book.in_state("paid") {
            let (Some(power), kind) = (Power::of(&order.power), order.kind.and_then(|k| Kind::of(usize::from(k)))) else {
                book.close(&order.id, "back", "unknown");
                continue;
            };
            let (reply, answer) = oneshot::channel();
            if !hub.send(Ask::Cast { power, kind, by: order.name.clone(), reply }) {
                continue;
            }
            match answer.await {
                Ok(Ok(())) => {
                    book.close(&order.id, "done", "");
                    println!("order done {} {}", order.id, order.power);
                }
                Ok(Err(refused)) => book.close(&order.id, "back", &refused),
                Err(_) => {}
            }
            // One at a time, so that each has its moment on the screen.
            tokio::time::sleep(Duration::from_secs(3)).await;
        }
        for order in book.in_state("back") {
            if order.gift {
                book.close(&order.id, "refunded", "gift");
                continue;
            }
            let Some(charge) = &order.charge else { continue };
            match bot.call("refundStarPayment", json!({"user_id": order.uid, "telegram_payment_charge_id": charge}), 20).await {
                Ok(_) => {}
                Err(said) if said.contains("ALREADY_REFUNDED") => {}
                Err(said) => {
                    eprintln!("refund {}: {said}", order.id);
                    continue;
                }
            }
            let reason = book.with(|db| db.query_row("SELECT reason FROM orders WHERE id=?1", [&order.id], |row| row.get::<_, String>(0))).unwrap_or_default();
            book.close(&order.id, "refunded", &reason);
            println!("order given back {} {reason}", order.id);
            let text = format!("Звёзды вернулись: {} ⭐. Сила не сработала: {}.", order.stars, why(&reason));
            let _ = bot.call("sendMessage", json!({"chat_id": order.uid, "text": text}), 20).await;
        }
    }
}

const HELLO: &str = "Это живой остров. Олени, лисы, волки, зайцы и тетерева живут сами по себе, прямо сейчас.\n\nСмотри, голосуй за погоду, бери зверя под опеку. А за звёзды можно вмешаться: ливень или пожар, выводок или мор. Остров может дойти до золотого века. Или погибнуть.";
const TERMS: &str = "Звёзды меняют только игру: погоду, зверей, землю. Выигрышей и призов нет.\n\nСила срабатывает сразу и видна всем зрителям под твоим именем. Не сработала — звёзды возвращаются сами.";

/// The bot, for good: it answers a greeting, lets a payment through, and writes down what was paid.
pub async fn bot(hub: Arc<Hub>, book: Arc<Book>, bot: Bot, origin: String) {
    if bot.off() {
        println!("bot: no token");
        return;
    }
    let button = json!({"inline_keyboard": [[{"text": "Смотреть остров", "web_app": {"url": format!("{origin}/")}}]]});
    let mut offset: i64 = book.get("offset").and_then(|v| v.parse().ok()).unwrap_or(0);
    let mut named = false;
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
                if said != "timeout" {
                    eprintln!("bot: {said}");
                }
                tokio::time::sleep(Duration::from_secs(3)).await;
                continue;
            }
        };
        for update in updates.as_array().map_or(&[][..], Vec::as_slice) {
            if let Some(query) = update.get("pre_checkout_query") {
                let wanted = book.unpaid(query["invoice_payload"].as_str().unwrap_or_default());
                let alive = hub.now.read().is_ok_and(|now| unix() as f64 - now.at < 20.0);
                let ok = alive && query["currency"] == "XTR" && wanted.is_some_and(|stars| query["total_amount"] == json!(stars));
                let mut body = json!({"pre_checkout_query_id": query["id"], "ok": ok});
                if !ok {
                    body["error_message"] = json!("Остров как раз обновляется. Попробуй через минуту: звёзды не списаны.");
                }
                let _ = bot.call("answerPreCheckoutQuery", body, 10).await;
            }
            let message = &update["message"];
            if let Some(payment) = message.get("successful_payment") {
                let id = payment["invoice_payload"].as_str().unwrap_or_default();
                let fresh = book.paid(id, message["from"]["id"].as_i64().unwrap_or(0), payment["telegram_payment_charge_id"].as_str().unwrap_or_default());
                println!("{} {id} {}", if fresh { "paid" } else { "paid twice or unknown" }, payment["total_amount"]);
            } else if message["chat"]["type"] == "private" {
                let text = message["text"].as_str().unwrap_or_default();
                let chat = &message["chat"]["id"];
                if text.starts_with("/terms") || text.starts_with("/paysupport") {
                    let _ = bot.call("sendMessage", json!({"chat_id": chat, "text": TERMS}), 20).await;
                } else if !text.is_empty() {
                    let _ = bot.call("sendMessage", json!({"chat_id": chat, "text": HELLO, "reply_markup": button}), 20).await;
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

    #[test]
    fn an_order_is_paid_once_and_what_is_earned_counts_only_what_was_done() {
        let dir = std::env::temp_dir().join(format!("island-book-{}", std::process::id()));
        let _ = std::fs::remove_file(&dir);
        let book = Book::open(&dir).expect("a book");
        let order = |id: &str, gift: bool| Order { id: id.to_owned(), uid: 7, name: "Вася".to_owned(), power: "rain".to_owned(), kind: None, stars: 25, gift, charge: None };
        assert!(book.make(&order("a", false)) && book.make(&order("g", true)) && !book.make(&order("a", false)));
        assert_eq!(book.unpaid("a"), Some(25));
        assert!(book.in_state("paid").iter().all(|o| o.id == "g"), "a gift needs no payment");
        assert!(book.paid("a", 7, "charge-1") && !book.paid("a", 7, "charge-2") && !book.paid("nobody", 7, "x"));
        assert_eq!(book.unpaid("a"), None);
        assert_eq!(book.in_state("paid").len(), 2);
        book.close("a", "done", "");
        book.close("g", "done", "");
        assert_eq!(book.earned(), (25, 1), "gifts earn nothing");
        book.set("offset", "5");
        book.set("offset", "6");
        assert_eq!(book.get("offset").as_deref(), Some("6"));
        let _ = std::fs::remove_file(&dir);
    }
}
