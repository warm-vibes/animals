//! Those who play as the others see them, and what they owe each other: the name and the @name of each, or
//! «Аноним» when they hide; the rank that stars paid give; who came by whose link, and the share of every payment
//! that goes to the three before, for ever; and the balance those shares make, spent in the shop or asked for.
//!
//! No sum is kept twice. A share is written with its payment, in one transaction, by the order it was paid for; what
//! somebody has is counted from the shares of orders that were carried out, less what was spent and asked for. So an
//! order given back takes its shares, its rank and its spending back with it, by the one write that says so.

use crate::hub::unix;
use crate::pay::{Book, Order};
use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};
use serde_json::{Value, json};

/// Of every payment, in hundredths: to whoever invited the payer, to whoever invited them, and once more.
pub const SHARES: [i64; 3] = [10, 5, 2];
/// The least that may be asked for out of a balance, in stars.
pub const LEAST: i64 = 100;
/// The ranks, by the stars paid in all.
pub const RANKS: [(i64, &str); 4] = [(1, "Друг"), (100, "Хранитель"), (500, "Меценат"), (2000, "Легенда")];
pub const HIDDEN: &str = "Аноним";
/// How many a list of the most generous has.
const HALL: usize = 10;
/// Midnight is Moscow's.
pub const MOSCOW: u64 = 3 * 3600;

/// Orders that are a payment kept: neither given back nor on the way back.
const KEPT: &str = "o.state NOT IN ('back', 'refunded')";

const TABLES: &str = "CREATE TABLE IF NOT EXISTS people (uid INTEGER PRIMARY KEY, name TEXT NOT NULL DEFAULT '',
         code TEXT UNIQUE DEFAULT (lower(hex(randomblob(5)))), first REAL NOT NULL, last REAL NOT NULL, src TEXT NOT NULL DEFAULT '',
         writes INTEGER NOT NULL DEFAULT 0, tz INTEGER, opened REAL, acted REAL, billed REAL);
     CREATE TABLE IF NOT EXISTS shares (order_id TEXT, level INTEGER, uid INTEGER, hundredths INTEGER, charge TEXT, at REAL, PRIMARY KEY (order_id, level));
     CREATE INDEX IF NOT EXISTS shares_uid ON shares (uid);
     CREATE TABLE IF NOT EXISTS payouts (id INTEGER PRIMARY KEY AUTOINCREMENT, uid INTEGER, stars INTEGER, state TEXT, at REAL, settled REAL, by INTEGER);
     CREATE INDEX IF NOT EXISTS orders_uid ON orders (uid);
     INSERT OR IGNORE INTO people (uid, name, first, last, writes)
         SELECT uid, COALESCE(MAX(name), ''), MIN(COALESCE(made, 0)), MAX(COALESCE(made, 0)), 1 FROM orders WHERE uid IS NOT NULL AND uid <> 0 GROUP BY uid;";

/// Brings a book of any version before up to this one; done again it changes nothing.
pub fn migrate(db: &Connection) -> rusqlite::Result<()> {
    db.execute_batch(TABLES)?;
    for (table, column, kind) in [("people", "username", "TEXT"), ("people", "hidden", "INTEGER NOT NULL DEFAULT 0"), ("people", "by", "INTEGER"), ("orders", "username", "TEXT"), ("orders", "balance", "INTEGER NOT NULL DEFAULT 0")] {
        let there: bool = db.query_row("SELECT COUNT(*) FROM pragma_table_info(?1) WHERE name=?2", [table, column], |row| row.get(0))?;
        if !there {
            db.execute_batch(&format!("ALTER TABLE {table} ADD COLUMN {column} {kind}"))?;
        }
    }
    db.execute_batch("CREATE INDEX IF NOT EXISTS people_by ON people (by)")
}

/// A @name as Telegram allows one; anything else is none.
#[must_use]
pub fn username(given: &str) -> Option<String> {
    ((3..=32).contains(&given.len()) && given.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')).then(|| given.to_owned())
}

/// The rank so many stars give, from 0 for none.
#[must_use]
pub fn rank(stars: i64) -> u8 {
    RANKS.iter().filter(|(from, _)| stars >= *from).count() as u8
}

/// A person as everybody sees them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Face {
    /// «Вася @vasya», or «Аноним».
    pub name: String,
    pub status: u8,
    pub hidden: bool,
}

impl Face {
    fn of(name: &str, username_: Option<&str>, hidden: bool, stars: i64) -> Self {
        if hidden {
            return Self { name: HIDDEN.to_owned(), status: 0, hidden };
        }
        // A name with an @ of its own could pass for somebody else's.
        let plain = name.replace('@', "").trim().to_owned();
        let plain = if plain.is_empty() { "Игрок".to_owned() } else { plain };
        let name = match username_.and_then(username) {
            Some(tag) if tag == plain => format!("@{tag}"),
            Some(tag) => format!("{plain} @{tag}"),
            None => plain,
        };
        Self { name, status: rank(stars), hidden }
    }

    /// With the rank before the name.
    #[must_use]
    pub fn titled(&self) -> String {
        match self.status {
            0 => self.name.clone(),
            n => format!("{} {}", RANKS[usize::from(n) - 1].1, self.name),
        }
    }
}

/// Somebody heard from just now, by their page or by the bot.
#[derive(Debug, Clone, Copy, Default)]
pub struct Met<'a> {
    pub uid: i64,
    pub name: &'a str,
    pub username: Option<&'a str>,
    /// The code of the friend whose link they came by; it binds them only when they are new.
    pub friend: Option<&'a str>,
    /// Known to the game from before this book knew them: not new, whatever the book says.
    pub old: bool,
    /// The bot may write to them; false when that is not known.
    pub writes: bool,
}

/// Writes the shares of a payment to the three before its payer. Within the payment's own transaction.
pub fn share(all: &Transaction, order: &str, payer: i64, charge: &str, stars: i64) -> rusqlite::Result<()> {
    let mut who = payer;
    for (level, part) in SHARES.iter().enumerate() {
        let before: Option<i64> = all.query_row("SELECT by FROM people WHERE uid=?1", [who], |row| row.get(0)).optional()?.flatten();
        let Some(before) = before.filter(|before| *before != payer) else { return Ok(()) };
        // A star has a hundred hundredths and a share is so many of a hundred: nothing is ever rounded.
        all.execute("INSERT OR IGNORE INTO shares (order_id, level, uid, hundredths, charge, at) VALUES (?1,?2,?3,?4,?5,?6)", params![order, level as i64 + 1, before, stars.max(0) * part, charge, unix() as f64])?;
        who = before;
    }
    Ok(())
}

/// What somebody has, in hundredths of a star.
fn balance(db: &Connection, uid: i64) -> rusqlite::Result<(i64, i64, i64, i64)> {
    let one = |sql: &str| db.query_row(sql, [uid], |row| row.get::<_, i64>(0));
    let earned = one("SELECT COALESCE(SUM(s.hundredths), 0) FROM shares s JOIN orders o ON o.id=s.order_id WHERE s.uid=?1 AND o.state='done'")?;
    let spent = one(&format!("SELECT COALESCE(SUM(o.stars), 0) * 100 FROM orders o WHERE o.uid=?1 AND o.balance=1 AND {KEPT}"))?;
    let waiting = one("SELECT COALESCE(SUM(stars), 0) * 100 FROM payouts WHERE uid=?1 AND state='wait'")?;
    let paid = one("SELECT COALESCE(SUM(stars), 0) * 100 FROM payouts WHERE uid=?1 AND state='paid'")?;
    Ok((earned, spent, waiting, paid))
}

impl Book {
    /// Writes down that somebody was heard from. Whoever comes for the first time, and by a friend's link, is bound
    /// to that friend for good; nobody new can have invited anyone, so no circle can be made.
    pub fn met(&self, who: &Met) -> Option<Face> {
        let now = unix() as f64;
        self.with(|db| {
            let all = Transaction::new_unchecked(db, TransactionBehavior::Immediate)?;
            let known = who.old || all.query_row("SELECT 1 FROM people WHERE uid=?1", [who.uid], |_| Ok(())).optional()?.is_some();
            let by: Option<i64> = match who.friend.filter(|_| !known) {
                Some(code) => all.query_row("SELECT uid FROM people WHERE code=?1 AND uid<>?2", params![code, who.uid], |row| row.get(0)).optional()?,
                None => None,
            };
            all.execute(
                "INSERT INTO people (uid, name, username, first, last, writes, by) VALUES (?1,?2,?3,?4,?4,?5,?6)
                 ON CONFLICT(uid) DO UPDATE SET name=excluded.name, username=excluded.username, last=excluded.last, writes=MAX(writes, excluded.writes)",
                params![who.uid, who.name, who.username.and_then(username), now, who.writes, by],
            )?;
            all.commit()
        })?;
        self.face(who.uid)
    }

    /// Those who played before the book knew of people: known, and as good as having let the bot write.
    pub fn old_ones(&self, all: &[(i64, String)]) -> bool {
        self.with(|db| {
            let tx = Transaction::new_unchecked(db, TransactionBehavior::Immediate)?;
            for (uid, name) in all {
                tx.execute("INSERT OR IGNORE INTO people (uid, name, first, last, writes) VALUES (?1,?2,0,0,1)", params![uid, name])?;
            }
            tx.commit()
        })
        .is_some()
    }

    /// Stars somebody has paid in all; gifts and acts out of a balance are none.
    fn stars(db: &Connection, uid: i64) -> rusqlite::Result<i64> {
        db.query_row(&format!("SELECT COALESCE(SUM(p.stars), 0) FROM payments p JOIN orders o ON o.id=p.order_id WHERE p.uid=?1 AND {KEPT}"), [uid], |row| row.get(0))
    }

    /// How somebody is shown just now; none when the book does not know them.
    #[must_use]
    pub fn face(&self, uid: i64) -> Option<Face> {
        self.with(|db| {
            let row = db.query_row("SELECT name, username, hidden FROM people WHERE uid=?1", [uid], |row| Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?, row.get(2)?))).optional()?;
            let Some((name, tag, hidden)) = row else { return Ok(None) };
            Ok(Some(Face::of(&name, tag.as_deref(), hidden, Self::stars(db, uid)?)))
        })
        .flatten()
    }

    /// The bot may write to them no more, or may again.
    pub fn writes(&self, uid: i64, may: bool) {
        self.with(|db| db.execute("UPDATE people SET writes=?1 WHERE uid=?2", params![may, uid]));
    }

    /// Hides somebody everywhere, or shows them again; how they are shown from now on.
    pub fn hide(&self, uid: i64, hidden: bool) -> Option<Face> {
        self.with(|db| db.execute("UPDATE people SET hidden=?1 WHERE uid=?2", params![hidden, uid]))?;
        self.face(uid)
    }

    /// The most generous, today and ever.
    #[must_use]
    pub fn hall(&self) -> Value {
        let now = unix();
        let midnight = (now + MOSCOW) / 86_400 * 86_400 - MOSCOW;
        let since = |from: u64| {
            self.with(|db| {
                db.prepare(&format!(
                    "SELECT COALESCE(w.name, ''), w.username, COALESCE(w.hidden, 0), SUM(p.stars) AS much, p.uid FROM payments p JOIN orders o ON o.id=p.order_id LEFT JOIN people w ON w.uid=p.uid
                     WHERE {KEPT} AND p.at >= ?1 GROUP BY p.uid ORDER BY much DESC, MIN(p.at) LIMIT ?2"
                ))?
                .query_map(params![from as f64, HALL as i64], |row| Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?, row.get::<_, bool>(2)?, row.get::<_, i64>(3)?, row.get::<_, i64>(4)?)))?
                .map(|row| {
                    let (name, tag, hidden, much, uid) = row?;
                    let face = Face::of(&name, tag.as_deref(), hidden, Self::stars(db, uid)?);
                    Ok(json!({"name": face.name, "status": face.status, "stars": much}))
                })
                .collect::<rusqlite::Result<Vec<_>>>()
            })
            .unwrap_or_default()
        };
        json!({"today": since(midnight), "ever": since(0)})
    }

    /// Everything somebody's own sheet shows of them. Sums are in hundredths of a star.
    #[must_use]
    pub fn account(&self, uid: i64) -> Option<Value> {
        self.with(|db| {
            let row = db.query_row("SELECT code, hidden FROM people WHERE uid=?1", [uid], |row| Ok((row.get::<_, Option<String>>(0)?, row.get::<_, bool>(1)?))).optional()?;
            let Some((code, hidden)) = row else { return Ok(None) };
            let one = "SELECT uid FROM people WHERE by=?1".to_owned();
            let two = format!("SELECT uid FROM people WHERE by IN ({one})");
            let three = format!("SELECT uid FROM people WHERE by IN ({two})");
            let many = |of: &str| db.query_row(&format!("SELECT COUNT(*) FROM ({of})"), [uid], |row| row.get::<_, i64>(0));
            let (earned, spent, waiting, paid) = balance(db, uid)?;
            let stars = Self::stars(db, uid)?;
            let next = RANKS.iter().find(|(from, _)| stars < *from).map(|(from, name)| json!([name, from - stars]));
            Ok(Some(json!({
                "code": code, "hidden": hidden, "paid": stars, "status": rank(stars), "next": next, "invited": [many(&one)?, many(&two)?, many(&three)?],
                "earned": earned, "spent": spent, "waiting": waiting, "out": paid, "has": earned - spent - waiting - paid, "shares": SHARES, "least": LEAST,
            })))
        })
        .flatten()
    }

    /// Writes an act paid for out of its asker's balance: as good as paid, and no payment. False when the balance has
    /// not so much. Refused by the world, it is given back by its order's state, and nothing need be returned.
    pub fn spend(&self, order: &Order) -> Option<bool> {
        let target = order.target.and_then(|target| serde_json::to_string(&target).ok()).unwrap_or_default();
        self.with(|db| {
            let all = Transaction::new_unchecked(db, TransactionBehavior::Immediate)?;
            let (earned, spent, waiting, paid) = balance(&all, order.uid)?;
            if earned - spent - waiting - paid < i64::from(order.stars) * 100 {
                return Ok(false);
            }
            all.execute(
                "INSERT INTO orders (id, uid, name, power, target, stars, state, gift, made, paid, balance) VALUES (?1,?2,?3,?4,?5,?6,'paid',1,?7,?7,1)",
                params![order.id, order.uid, order.name, order.power, target, order.stars, unix() as f64],
            )?;
            all.commit()?;
            Ok(true)
        })
    }

    /// Asks for all whole stars of a balance to be paid out: how many, or none when there are too few or something
    /// waits already. Only a row: whoever pays does it by hand.
    pub fn ask_out(&self, uid: i64) -> Option<Option<i64>> {
        self.with(|db| {
            let all = Transaction::new_unchecked(db, TransactionBehavior::Immediate)?;
            let (earned, spent, waiting, paid) = balance(&all, uid)?;
            let stars = (earned - spent - waiting - paid) / 100;
            if waiting > 0 || stars < LEAST {
                return Ok(None);
            }
            all.execute("INSERT INTO payouts (uid, stars, state, at) VALUES (?1,?2,'wait',?3)", params![uid, stars, unix() as f64])?;
            all.commit()?;
            Ok(Some(stars))
        })
    }

    /// What waits to be paid out, for the admins: with the real names, for they must know whom to pay.
    #[must_use]
    pub fn asked_out(&self) -> Vec<Value> {
        self.with(|db| {
            db.prepare("SELECT o.id, o.uid, o.stars, o.at, COALESCE(p.name, ''), p.username FROM payouts o LEFT JOIN people p ON p.uid=o.uid WHERE o.state='wait' ORDER BY o.id LIMIT 50")?
                .query_map([], |row| Ok(json!({"id": row.get::<_, i64>(0)?, "uid": row.get::<_, i64>(1)?, "stars": row.get::<_, i64>(2)?, "at": row.get::<_, f64>(3)?, "name": Face::of(&row.get::<_, String>(4)?, row.get::<_, Option<String>>(5)?.as_deref(), false, 0).name})))?
                .collect()
        })
        .unwrap_or_default()
    }

    /// An admin's word on a request: paid by hand, or declined and back on the balance. Whose it was, and how much;
    /// none when it does not wait any more.
    pub fn settle_out(&self, id: i64, paid: bool, admin: i64) -> Option<(i64, i64)> {
        self.with(|db| {
            db.query_row("UPDATE payouts SET state=?1, settled=?2, by=?3 WHERE id=?4 AND state='wait' RETURNING uid, stars", params![if paid { "paid" } else { "declined" }, unix() as f64, admin, id], |row| Ok((row.get(0)?, row.get(1)?))).optional()
        })
        .flatten()
    }
}

/// So many hundredths of a star, as they are said: «12,5».
#[must_use]
pub fn said(hundredths: i64) -> String {
    let (whole, part) = (hundredths / 100, hundredths % 100);
    if part == 0 { whole.to_string() } else { format!("{whole},{part:02}").trim_end_matches('0').to_owned() }
}

/// The page that hands a link on to a friend.
#[must_use]
pub fn hand_on(link: &str, words: &str) -> String {
    let escaped = |text: &str| text.bytes().map(|b| if b.is_ascii_alphanumeric() { char::from(b).to_string() } else { format!("%{b:02X}") }).collect::<String>();
    format!("https://t.me/share/url?url={}&text={}", escaped(link), escaped(words))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pay::Paid;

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

    fn path(name: &str) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!("clan-{name}-{}", std::process::id()));
        let _ = std::fs::remove_file(&path);
        path
    }

    fn book(name: &str) -> Kept {
        let path = path(name);
        Kept(Book::open(&path).expect("a book"), path)
    }

    fn code(book: &Book, uid: i64) -> String {
        book.account(uid).unwrap()["code"].as_str().unwrap().to_owned()
    }

    /// Comes in, by a friend's link if there is one.
    fn come(book: &Book, uid: i64, friend: Option<i64>) {
        let friend = friend.map(|friend| code(book, friend));
        book.met(&Met { uid, name: &format!("И{uid}"), friend: friend.as_deref(), ..Met::default() }).unwrap();
    }

    fn order(id: &str, uid: i64, stars: u32) -> Order {
        Order { id: id.into(), uid, name: "И".into(), username: None, power: "rain".into(), target: None, stars, gift: false, charge: None }
    }

    /// Pays, and what was paid for is carried out.
    fn pays(book: &Book, id: &str, uid: i64, stars: u32) {
        assert!(book.write(&order(id, uid, stars)));
        assert_eq!(book.paid(id, uid, &format!("c-{id}"), i64::from(stars)), Some(Paid::Fresh));
        assert_eq!(book.close(id, "done", ""), Some(true));
    }

    fn n(book: &Book, uid: i64, key: &str) -> i64 {
        book.account(uid).unwrap()[key].as_i64().unwrap()
    }

    fn by(book: &Book, uid: i64) -> Option<i64> {
        book.with(|db| db.query_row("SELECT by FROM people WHERE uid=?1", [uid], |row| row.get(0))).unwrap()
    }

    #[test]
    fn whoever_comes_new_by_a_link_is_bound_for_good_and_nobody_else() {
        let book = book("bound");
        come(&book, 1, None);
        come(&book, 2, Some(1));
        assert_eq!(by(&book, 2), Some(1));
        come(&book, 3, None);
        come(&book, 2, Some(3));
        assert_eq!(by(&book, 2), Some(1), "the first link wins");
        come(&book, 1, Some(2));
        come(&book, 1, Some(1));
        assert_eq!(by(&book, 1), None, "no circle, and nobody of their own");
        come(&book, 3, Some(1));
        assert_eq!(by(&book, 3), None, "whoever was here is not new");
        let friend = code(&book, 1);
        book.met(&Met { uid: 4, name: "x", friend: Some(&friend), old: true, ..Met::default() });
        assert_eq!(by(&book, 4), None, "nor is whoever the game knew before the book did");
        book.met(&Met { uid: 5, name: "x", friend: Some("0000000000"), ..Met::default() });
        assert_eq!(by(&book, 5), None, "a code nobody has");
        assert_eq!(book.account(1).unwrap()["invited"], json!([1, 0, 0]));
    }

    #[test]
    fn three_before_a_payer_have_their_shares_to_the_hundredth_and_once() {
        let book = book("shares");
        come(&book, 1, None);
        for uid in 2..=5 {
            come(&book, uid, Some(uid - 1));
        }
        pays(&book, "a", 5, 33);
        assert_eq!([4, 3, 2, 1, 5].map(|uid| n(&book, uid, "earned")), [330, 165, 66, 0, 0]);
        assert_eq!(book.paid("a", 5, "c-a", 33), Some(Paid::Again));
        assert_eq!(n(&book, 4, "earned"), 330, "told of twice it is one payment");
        assert_eq!(book.account(1).unwrap()["invited"], json!([1, 1, 1]));
        // Paid and not carried out yet it is nobody's; given back it is taken back.
        assert!(book.write(&order("b", 5, 100)));
        assert_eq!(book.paid("b", 5, "c-b", 100), Some(Paid::Fresh));
        assert_eq!((n(&book, 4, "earned"), n(&book, 5, "paid")), (330, 133));
        assert_eq!(book.close("b", "back", "Full"), Some(true));
        assert_eq!((n(&book, 4, "earned"), n(&book, 5, "paid")), (330, 33));
        // One done and given back later all the same.
        assert_eq!(book.given_back("a"), Some(true));
        assert_eq!((n(&book, 4, "earned"), n(&book, 5, "paid"), book.hall()["ever"].clone()), (0, 0, json!([])));
        // A gift is no payment.
        assert!(book.write(&Order { gift: true, ..order("g", 5, 100) }) && book.close("g", "done", "") == Some(true));
        assert_eq!((n(&book, 4, "earned"), book.face(5).unwrap().status), (0, 0));
        assert_eq!([said(330), said(1250), said(1205), said(100)], ["3,3", "12,5", "12,05", "1"]);
    }

    #[test]
    fn a_balance_is_spent_once_comes_back_and_is_only_asked_for() {
        let book = book("balance");
        come(&book, 1, None);
        come(&book, 2, Some(1));
        pays(&book, "a", 2, 350);
        assert_eq!((n(&book, 1, "has"), book.spend(&order("x", 1, 36))), (3500, Some(false)));
        assert_eq!(book.spend(&order("x", 1, 35)), Some(true));
        assert_eq!((n(&book, 1, "has"), book.spend(&order("y", 1, 1))), (0, Some(false)));
        assert_eq!(book.spend(&order("x", 1, 0)), None, "one order, once");
        assert_eq!((book.in_state("paid").len(), book.in_state("paid")[0].gift, book.in_state("paid")[0].charge.is_none()), (1, true, true));
        assert_eq!((n(&book, 1, "paid"), book.earned()), (0, (350, 1)), "it is no payment");
        assert!(book.close("x", "back", "Full").is_some());
        assert_eq!(n(&book, 1, "has"), 3500);
        assert!(book.given_back("x").is_some());
        assert_eq!((n(&book, 1, "has"), book.ask_out(1)), (3500, Some(None)), "too few to ask for");
        pays(&book, "b", 2, 1005);
        assert_eq!(book.ask_out(1), Some(Some(135)));
        assert_eq!((n(&book, 1, "has"), n(&book, 1, "waiting"), book.ask_out(1), book.spend(&order("z", 1, 1))), (50, 13_500, Some(None), Some(false)));
        let id = book.asked_out()[0]["id"].as_i64().unwrap();
        assert_eq!((book.settle_out(id, false, 9), book.settle_out(id, true, 9)), (Some((1, 135)), None));
        assert_eq!(n(&book, 1, "has"), 13_550, "declined, it is back");
        book.ask_out(1);
        let id = book.asked_out()[0]["id"].as_i64().unwrap();
        assert_eq!(book.settle_out(id, true, 9), Some((1, 135)));
        assert_eq!((n(&book, 1, "has"), n(&book, 1, "out"), book.asked_out().len()), (50, 13_500, 0));
    }

    #[test]
    fn a_name_is_shown_with_its_rank_or_not_at_all() {
        let book = book("face");
        let me = Met { uid: 1, name: "Вася @durov", username: Some("vasya_p"), ..Met::default() };
        assert_eq!(book.met(&me).unwrap(), Face { name: "Вася durov @vasya_p".into(), status: 0, hidden: false });
        pays(&book, "a", 1, 500);
        assert_eq!(book.face(1).unwrap().titled(), "Меценат Вася durov @vasya_p");
        assert_eq!(book.hall()["today"][0], json!({"name": "Вася durov @vasya_p", "status": 3, "stars": 500}));
        assert_eq!(book.hide(1, true).unwrap(), Face { name: HIDDEN.into(), status: 0, hidden: true });
        assert!(!book.hall().to_string().contains("asya") && !book.hall().to_string().contains("Вася"));
        assert!(book.met(&me).unwrap().hidden, "coming back does not show them");
        assert_eq!(book.hide(1, false).unwrap().status, 3);
        assert_eq!([0, 1, 99, 100, 500, 2000].map(rank), [0, 1, 1, 2, 3, 4]);
        for bad in ["ab", "vasya p", "<b>x</b>", "вася", &"a".repeat(33)] {
            assert_eq!(username(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_book_of_before_opens_with_its_payers_known() {
        let path = path("old");
        Connection::open(&path).unwrap().execute_batch(
            "CREATE TABLE orders (id TEXT PRIMARY KEY, uid INTEGER, name TEXT, power TEXT, target TEXT, stars INTEGER, state TEXT, gift INTEGER DEFAULT 0, charge TEXT, made REAL, paid REAL, settled REAL, reason TEXT);
             CREATE TABLE kv (k TEXT PRIMARY KEY, v TEXT);
             CREATE TABLE payments (charge TEXT PRIMARY KEY, order_id TEXT, uid INTEGER, stars INTEGER, at REAL);
             INSERT INTO orders VALUES ('a', 7, 'Вася', 'rain', '', 120, 'done', 0, 'c', 1, 1, 1, ''), ('p', 7, 'Вася', 'rain', '{\"who\":7}', 35, 'paid', 0, 'd', 2, 2, NULL, NULL);
             INSERT INTO payments VALUES ('c', 'a', 7, 120, 1), ('d', 'p', 7, 35, 2);",
        ).unwrap();
        for _ in 0..2 {
            let book = Book::open(&path).unwrap();
            assert_eq!(book.face(7).unwrap(), Face { name: "Вася".into(), status: 2, hidden: false });
            assert_eq!((book.in_state("paid").len(), book.earned(), code(&book, 7).len()), (1, (120, 1), 10));
        }
        let _ = std::fs::remove_file(&path);
    }
}
