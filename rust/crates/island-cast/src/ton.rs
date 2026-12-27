//! A second way to pay, for whoever has no Telegram Stars: the coin TON, taken on the plain web page only. Within
//! Telegram digital things are sold for Stars, and nothing here is offered there.
//!
//! The rail only receives. The server knows the owners' address (`TON_ADDRESS`) and no key to it: it can neither
//! send nor give back. An order gets a code of its own, the donor writes it as the transfer's comment, and a public
//! indexer (`TON_API`, toncenter's v3 by default) is read for what has come to the address. Without an address, or
//! while the admins have set no rate, there is no rail at all.
//!
//! What must hold: whatever comes under a code of ours is written down once, by its transaction's hash, together
//! with what it changes. It goes to its donor's credit, and the credit pays for the order when there is enough of
//! it and the order still waits: so what is too little, too late, too much or sent twice stays theirs for the next
//! power. A paid order is an order like any other, carried out by `pay`; refused by the world, its price goes back
//! to the credit. A transfer under no code of ours is kept for the admins to find its owner.
//!
//! A donor has no account: their browser keeps a key, in the page's own store and in a cookie of ours that outlives
//! it, and the book its hash. The same key, shown to them as «код запаса», opens their purse in any other browser.
//! An order's code proves nothing, nor does a transfer's hash, since everyone can read both on the chain: whoever has
//! lost the key asks the admins, who can move a purse once a transfer from the same wallet shows whose it was.

use crate::art;
use crate::herald::linked;
use crate::hub::{unix, Ask};
use crate::pay::{insert, is_deed, unfit, unfit_deed, why_back, world_says, Book, Order, DECK_RESTS, GONE};
use crate::tg::plain;
use crate::web::{aside, bytes, done, missing, power_of, say, App};
use axum::extract::{Path as Route, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::Response;
use axum::Json;
use island_world::deed::Deed;
use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The tables, made with the book. `ton_codes`: each order's code, its donor and its price. `ton_in`: every transfer
/// that came, by its hash, with the code of ours it is under: none (NULL) while it waits for the admins, '' when they
/// said it is no donor's. `ton_ledger`: what each donor's credit is the sum of, each line under a key that can be
/// written once: "in:<hash>", "pay:<order>", "back:<order>", and "out:<n>" with "into:<n>" for a purse moved.
pub const TABLE: &str = "CREATE TABLE IF NOT EXISTS ton_codes (code TEXT PRIMARY KEY, order_id TEXT NOT NULL, purse TEXT NOT NULL, nano INTEGER NOT NULL, made REAL NOT NULL);
     CREATE TABLE IF NOT EXISTS ton_in (hash TEXT PRIMARY KEY, source TEXT NOT NULL, nano INTEGER NOT NULL, comment TEXT NOT NULL, sent REAL NOT NULL, at REAL NOT NULL, code TEXT);
     CREATE TABLE IF NOT EXISTS ton_ledger (key TEXT PRIMARY KEY, purse TEXT NOT NULL, nano INTEGER NOT NULL, at REAL NOT NULL);
     CREATE INDEX IF NOT EXISTS ton_codes_purse ON ton_codes (purse);
     CREATE INDEX IF NOT EXISTS ton_codes_made ON ton_codes (made);
     CREATE INDEX IF NOT EXISTS ton_in_code ON ton_in (code);
     CREATE INDEX IF NOT EXISTS ton_ledger_purse ON ton_ledger (purse);";

/// What the charge of an order paid this way begins with: it has no payment of Telegram's behind it.
pub const CHARGE: &str = "ton:";

const API: &str = "https://toncenter.com/api/v3";
/// Nanotons in a TON.
const TON: i64 = 1_000_000_000;
/// Prices are whole hundredths of a TON, and no transfer smaller than one is asked for.
const CENT: i64 = TON / 100;
/// The most stars a TON may be set to stand for.
const RATE: u32 = 100_000;
/// Seconds an order may be paid for by a transfer sent after it was made: later, prices and the world are others.
const LIVES: u64 = 1800;
/// Seconds a code with no transfer is remembered, counted while the chain is read: whatever comes by then finds its
/// donor by itself.
const CODES_KEPT: u64 = 2 * 86_400;
/// Orders a donor may hold unpaid at once; orders made in a minute from one address, and for all. Whoever asks here is
/// unknown and a new donor at will, each order is a row in the book the Stars are written in too, and no one person
/// may use up what is for all.
const OPEN: i64 = 5;
const FROM_ONE: u32 = 6;
const A_MINUTE: u32 = 60;
/// The cookie a donor's key is in, and the seconds it is kept: the longest browsers allow. What a page's script
/// writes some of them forget within a week, a cookie of the server's own they do not.
const COOKIE: &str = "purse";
const COOKIE_KEPT: u64 = 400 * 86_400;
/// Seconds after which a transfer is taken for one that stays: a chain may yet drop its newest block and lay the
/// same transfer into another, under another hash.
const SETTLES: u64 = 15;
/// How far behind the newest transfer read the reading begins again each time, in seconds: what an indexer shows
/// late or in another order is still found, and what is found again is known by its hash.
const OVERLAP: u64 = 600;
/// Transactions asked for at once, and the pause before the next page: with no key one ask a second is allowed.
const PAGE: usize = 100;
const BETWEEN: Duration = Duration::from_millis(1200);
const ASK_WAIT: Duration = Duration::from_secs(15);
/// How often the chain is read while someone's order waits, and while none does.
const BUSY: Duration = Duration::from_secs(10);
const IDLE: Duration = Duration::from_secs(60);
/// Seconds without a reading after which a page is told that the chain cannot be seen just now.
const DEAF: u64 = 180;
/// Seconds an indexer may be behind the chain: an order is called too late only once the chain has been read this
/// far past its time.
const BEHIND: u64 = 60;
/// In the book: the rate, whether the rail is on (a server that only makes the video reads it), and the time of
/// the newest transfer read.
const RATED: &str = "ton_rate";
const ON: &str = "ton_on";
const UPTO: &str = "ton_upto";
/// The video's code leads to the plain page for this many seconds out of so many, while the rail is on.
const SHOWN: u64 = 30;
const TURN: u64 = 120;

/// The letters of a code, and how many it has after its «ISL-»: none that is read for another.
const LETTERS: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const LONG: usize = 6;
/// Transfers under no code shown to the admins at once.
const LOST: usize = 20;

// ---------------------------------------------------------------- what the chain is written with

fn unbase64(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let (mut held, mut bits) = (0_u32, 0_u32);
    for letter in text.trim().trim_end_matches('=').bytes() {
        let six = match letter {
            b'A'..=b'Z' => letter - b'A',
            b'a'..=b'z' => letter - b'a' + 26,
            b'0'..=b'9' => letter - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        };
        held = (held << 6) | u32::from(six);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((held >> bits) as u8);
            held &= (1 << bits) - 1;
        }
    }
    Some(out)
}

fn crc16(bytes: &[u8]) -> u16 {
    bytes.iter().fold(0, |crc, byte| (0..8).fold(crc ^ (u16::from(*byte) << 8), |crc, _| if crc & 0x8000 == 0 { crc << 1 } else { (crc << 1) ^ 0x1021 }))
}

/// The account behind an address as wallets write it, the way an indexer names it, and whether it is one of the
/// test network's. None for a mistyped one, which the sum at its end shows: money sent there would be no one's.
fn account_of(address: &str) -> Option<(String, bool)> {
    let bytes = unbase64(address).filter(|bytes| bytes.len() == 36)?;
    let (told, sum) = bytes.split_at(34);
    let good = matches!(told[0] & 0x7f, 0x11 | 0x51) && matches!(told[1], 0 | 0xff) && crc16(told).to_be_bytes() == sum;
    good.then(|| (format!("{}:{}", if told[1] == 0 { "0" } else { "-1" }, hex::encode_upper(&told[2..])), told[0] & 0x80 != 0))
}

/// A hash as the book keeps it, however an indexer writes it: one transaction must not have two names.
fn hash_of(text: &str) -> Option<String> {
    let bytes = if text.len() == 64 { hex::decode(text).ok()? } else { unbase64(text)? };
    (bytes.len() == 32).then(|| hex::encode(bytes))
}

/// The text of a comment out of a message's body, a "bag of cells" with one cell in it: four noughts, then the text.
/// None for anything else; a text too long for one cell is no code of ours.
fn text_of(bag: &[u8]) -> Option<String> {
    let rest = bag.strip_prefix(&[0xb5, 0xee, 0x9c, 0x72])?;
    let (flags, wide) = (*rest.first()?, usize::from(*rest.get(1)?));
    let (size, rest) = (usize::from(flags & 7), &rest[2..]);
    let number = |at: usize| Some(rest.get(at..at + size)?.iter().fold(0_usize, |n, byte| (n << 8) | usize::from(*byte)));
    if !(1..=4).contains(&size) || !(1..=8).contains(&wide) || number(0)? != 1 || number(size)? != 1 {
        return None;
    }
    // Three counts, the size of all cells, the root's number, and an index when the flags say there is one.
    let index = if flags & 0x80 == 0 { 0 } else { wide };
    let cell = rest.get(size * 4 + wide + index..)?;
    let (refs, halves) = (*cell.first()?, usize::from(*cell.get(1)?));
    if refs != 0 || halves % 2 != 0 {
        return None;
    }
    String::from_utf8(cell.get(2..2 + halves / 2)?.strip_prefix(&[0; 4])?.to_vec()).ok()
}

/// A message's comment: as the indexer read it, or out of its body when the indexer did not.
fn comment_of(message: &Value) -> String {
    let content = &message["message_content"];
    let read = content["decoded"]["comment"].as_str().filter(|_| content["decoded"]["type"] == "text_comment").map(str::to_owned);
    read.or_else(|| text_of(&unbase64(content["body"].as_str()?)?)).unwrap_or_default().trim().to_owned()
}

/// What in these words may be a code of ours, written as ours are. A donor may have typed it by hand: in small letters,
/// with no dash, among other words, with a letter we do not use for the digit it looks like.
fn codes_in(text: &str) -> Vec<String> {
    let all: Vec<char> = text.chars().flat_map(char::to_uppercase).collect();
    let code = |at: usize| {
        let rest = all[at..].strip_prefix(&['I', 'S', 'L'])?;
        let rest = if rest.first().is_some_and(|c| matches!(c, '-' | '_' | ' ' | '–' | '—')) { &rest[1..] } else { rest };
        if rest.get(LONG).is_some_and(|c| c.is_alphanumeric()) {
            return None;
        }
        let meant = |c: &char| match c {
            'O' => '0',
            'I' | 'L' => '1',
            c => *c,
        };
        let code: String = rest.get(..LONG)?.iter().map(meant).collect();
        code.bytes().all(|b| LETTERS.contains(&b)).then(|| format!("ISL-{code}"))
    };
    (0..all.len()).filter_map(code).collect()
}

/// Money that came to the address.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Transfer {
    hash: String,
    source: String,
    nano: i64,
    comment: String,
    /// When it was sent, in seconds since 1970, by the chain's own clock.
    sent: u64,
}

/// The transfer a transaction of `account` brought it; None when it brought nothing that stayed: the owners' own
/// sending, money of theirs that came back, a message with no money or one sent straight back.
fn transfer_of(told: &Value, account: &str) -> Option<Transfer> {
    let message = &told["in_msg"];
    let back = |message: &Value| message["bounced"] == true;
    let ours = told["account"].as_str().is_some_and(|told| told.eq_ignore_ascii_case(account));
    if !ours || told["emulated"] == true || back(message) || told["out_msgs"].as_array().is_some_and(|all| all.iter().any(back)) {
        return None;
    }
    Some(Transfer {
        hash: hash_of(told["hash"].as_str()?)?,
        source: message["source"].as_str().filter(|source| !source.is_empty())?.to_owned(),
        nano: message["value"].as_str()?.parse().ok().filter(|nano| *nano > 0)?,
        comment: comment_of(message),
        sent: told["now"].as_u64()?,
    })
}

/// When a transaction was, if it is one to stay: old enough by `now`, and not one the indexer itself calls less than
/// final. One not taken yet is met again by a later reading.
fn settled(told: &Value, now: u64) -> Option<u64> {
    told["now"].as_u64().filter(|sent| sent + SETTLES <= now && told["finality"].as_str().is_none_or(|word| word == "finalized"))
}

// ---------------------------------------------------------------- prices

/// So many nanotons in TON, as a person writes it.
fn shown(nano: i64) -> String {
    let (whole, part) = (nano / TON, nano % TON);
    if part == 0 { whole.to_string() } else { format!("{whole}.{part:09}").trim_end_matches('0').to_owned() }
}

/// What so many stars cost in nanotons at `rate` stars a TON, up to a whole hundredth of a TON.
fn cost(stars: u32, rate: u32) -> i64 {
    let (whole, step) = (i64::from(stars) * TON, i64::from(rate) * CENT);
    (whole + step - 1) / step * CENT
}

/// What is still to be sent for an order of this price by a donor with this credit.
fn lacking(price: i64, credit: i64) -> i64 {
    (price - credit).max(CENT)
}

// ---------------------------------------------------------------- the book

/// What came of an order asked for.
#[derive(Debug, PartialEq, Eq)]
enum Made {
    /// The donor's credit covered it: it is paid.
    Paid,
    /// It waits for a transfer under this code, and costs this much.
    Waits(String, i64),
    /// It was asked for before, and the world refused it since, for this reason: its price is in credit again.
    Refused(String),
    /// The donor holds as many unpaid as they may.
    Full,
}

/// What a transfer turned out to be, once written down.
#[derive(Debug, PartialEq, Eq)]
enum Taken {
    /// It paid for this order.
    Paid(String),
    /// It is its donor's credit.
    Credit,
    /// It is under no code of ours, and waits for the admins.
    Lost,
    /// It is in the book already.
    Again,
}

/// An order as its donor asks after it.
struct Standing {
    id: String,
    state: String,
    reason: String,
    price: i64,
    made: f64,
    /// What has come under its code.
    got: i64,
}

fn credit(db: &Connection, purse: &str) -> rusqlite::Result<i64> {
    db.query_row("SELECT COALESCE(SUM(nano), 0) FROM ton_ledger WHERE purse=?1", [purse], |row| row.get(0))
}

/// Pays for an order out of its donor's credit, if there is enough of it and the order still waits: from then on
/// it is a paid order like any other. To be done within the transaction of whatever gave cause for it.
fn pay(db: &Connection, order: &str, purse: &str, price: i64, now: f64) -> rusqlite::Result<bool> {
    if credit(db, purse)? < price || db.execute("UPDATE orders SET state='paid', paid=?1, charge=?2 WHERE id=?3 AND state='new'", params![now, format!("{CHARGE}{order}"), order])? != 1 {
        return Ok(false);
    }
    db.execute("INSERT INTO ton_ledger (key, purse, nano, at) VALUES (?1, ?2, ?3, ?4)", params![format!("pay:{order}"), purse, -price, now])?;
    Ok(true)
}

/// What came of an order that was asked for before; None when this donor never asked for it. A page asks again when
/// the answer was lost on its way, and must not buy the same thing twice by it.
fn known(db: &Connection, order: &str, purse: &str, now: f64) -> rusqlite::Result<Option<Made>> {
    type Row = (String, String, Option<String>, Option<i64>);
    let found: Option<Row> = db
        .query_row(
            "SELECT o.state, COALESCE(o.reason, ''), c.code, c.nano FROM orders o LEFT JOIN ton_codes c ON c.purse=?2 AND c.order_id=o.id WHERE o.id=?1",
            [order, purse],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .optional()?;
    Ok(match found {
        None => None,
        Some((state, _, Some(code), Some(price))) if state == "new" => Some(if pay(db, order, purse, price, now)? { Made::Paid } else { Made::Waits(code, price) }),
        Some((state, reason, ..)) if state == "back" || state == "refunded" => Some(Made::Refused(reason)),
        Some(_) => Some(Made::Paid),
    })
}

/// Whose transfers those under a code are.
fn purse_by(db: &Connection, code: &str) -> rusqlite::Result<Option<String>> {
    db.query_row("SELECT purse FROM ton_codes WHERE code=?1", [code], |row| row.get(0)).optional()
}

/// What came of an admin's giving a transfer to a donor.
#[derive(Debug, PartialEq, Eq)]
enum Given {
    Done,
    NoCode,
    /// No such transfer has come, or it is a donor's already.
    NoTransfer,
}

/// The purses behind two codes, for an admin who is to move one into the other.
#[derive(Debug, PartialEq, Eq)]
struct Pair {
    /// What is in the first.
    credit: i64,
    /// Transfers under both came from one wallet.
    same: bool,
}

impl Book {
    /// A key for a donor's page to keep, from SQLite's own generator, which is seeded by the system.
    fn ton_key(&self) -> Option<String> {
        self.with(|db| db.query_row("SELECT lower(hex(randomblob(16)))", [], |row| row.get(0)))
    }

    /// An order asked for before, as it stands now. The inner None when it is new.
    fn ton_known(&self, order: &str, purse: &str, now: u64) -> Option<Option<Made>> {
        self.with(|db| {
            let all = Transaction::new_unchecked(db, TransactionBehavior::Immediate)?;
            let known = known(&all, order, purse, now as f64)?;
            all.commit()?;
            Ok(known)
        })
    }

    /// An order for so many nanotons: paid at once when the donor's credit covers it, else given a code. One asked
    /// for before is not made again. A card's deed is written with it, as with an order in stars.
    fn ton_order(&self, order: &Order, deed: Option<&Deed>, purse: &str, price: i64, now: u64) -> Option<Made> {
        self.with(|db| {
            let all = Transaction::new_unchecked(db, TransactionBehavior::Immediate)?;
            if let Some(made) = known(&all, &order.id, purse, now as f64)? {
                all.commit()?;
                return Ok(made);
            }
            insert(&all, order, deed, "new", now as f64)?;
            if pay(&all, &order.id, purse, price, now as f64)? {
                all.commit()?;
                return Ok(Made::Paid);
            }
            let since = now.saturating_sub(LIVES) as f64;
            let open: i64 = all.query_row("SELECT COUNT(*) FROM ton_codes c JOIN orders o ON o.id=c.order_id WHERE c.purse=?1 AND c.made > ?2 AND o.state='new'", params![purse, since], |row| row.get(0))?;
            if open >= OPEN {
                return Ok(Made::Full);
            }
            loop {
                let dice: Vec<u8> = all.query_row("SELECT randomblob(?1)", [LONG as i64], |row| row.get(0))?;
                let code = format!("ISL-{}", dice.iter().map(|byte| char::from(LETTERS[usize::from(byte % 32)])).collect::<String>());
                // One given to another before is thrown again.
                if all.execute("INSERT OR IGNORE INTO ton_codes (code, order_id, purse, nano, made) VALUES (?1, ?2, ?3, ?4, ?5)", params![code, order.id, purse, price, now as f64])? == 1 {
                    all.commit()?;
                    return Ok(Made::Waits(code, price));
                }
            }
        })
    }

    /// Writes a transfer down with all it changes, both or neither. None when it could not be written: it is then
    /// read again.
    fn ton_take(&self, came: &Transfer, now: u64) -> Option<Taken> {
        self.with(|db| {
            let all = Transaction::new_unchecked(db, TransactionBehavior::Immediate)?;
            let mut code: Option<(String, String, i64, f64)> = None;
            let mut known = None;
            for meant in codes_in(&came.comment) {
                code = all.query_row("SELECT order_id, purse, nano, made FROM ton_codes WHERE code=?1", [&meant], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))).optional()?;
                if code.is_some() {
                    known = Some(meant);
                    break;
                }
            }
            // A stranger's comment can be as long as they like, and is kept only to be looked at.
            let comment: String = came.comment.chars().take(64).collect();
            let new = all.execute(
                "INSERT OR IGNORE INTO ton_in (hash, source, nano, comment, sent, at, code) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![came.hash, came.source, came.nano, comment, came.sent as f64, now as f64, known],
            )?;
            if new == 0 {
                return Ok(Taken::Again);
            }
            let mut taken = Taken::Lost;
            if let Some((order, purse, price, made)) = code {
                all.execute("INSERT INTO ton_ledger (key, purse, nano, at) VALUES (?1, ?2, ?3, ?4)", params![format!("in:{}", came.hash), purse, came.nano, now as f64])?;
                let in_time = came.sent as f64 <= made + LIVES as f64;
                taken = if in_time && pay(&all, &order, &purse, price, now as f64)? { Taken::Paid(order) } else { Taken::Credit };
            }
            all.commit()?;
            Ok(taken)
        })
    }

    /// What the world refused goes back to its donor's credit: the coins themselves the server cannot send. Closed
    /// with it, both or neither, so that it is done once. As `Book::given_back` answers.
    #[must_use]
    pub fn ton_back(&self, order: &str) -> Option<bool> {
        self.with(|db| {
            let all = Transaction::new_unchecked(db, TransactionBehavior::Immediate)?;
            let now = unix() as f64;
            let back = all.execute("INSERT OR IGNORE INTO ton_ledger (key, purse, nano, at) SELECT 'back:' || ?1, purse, -nano, ?2 FROM ton_ledger WHERE key='pay:' || ?1", params![order, now])?;
            let closed = all.execute("UPDATE orders SET state='refunded', settled=?1 WHERE id=?2", params![now, order])?;
            all.commit()?;
            if back == 0 {
                eprintln!("ton: order {order}: no credit was paid for it, or it was given back before");
            }
            Ok(closed > 0)
        })
    }

    fn ton_credit(&self, purse: &str) -> Option<i64> {
        self.with(|db| credit(db, purse))
    }

    /// A donor has given the key of a purse of theirs: what this browser's own purse has goes into it, with the orders
    /// still open there, so that whatever comes for them comes to the one purse. False when no such purse is known.
    fn ton_join(&self, own: Option<&str>, to: &str) -> Option<bool> {
        self.with(|db| {
            let all = Transaction::new_unchecked(db, TransactionBehavior::Immediate)?;
            let there: bool = all.query_row("SELECT EXISTS (SELECT 1 FROM ton_codes WHERE purse=?1) OR EXISTS (SELECT 1 FROM ton_ledger WHERE purse=?1)", [to], |row| row.get(0))?;
            if there && let Some(own) = own.filter(|own| *own != to) {
                all.execute("UPDATE ton_codes SET purse=?1 WHERE purse=?2", [to, own])?;
                all.execute("UPDATE ton_ledger SET purse=?1 WHERE purse=?2", [to, own])?;
            }
            all.commit()?;
            Ok(there)
        })
    }

    /// The purses behind two codes. The inner None when one of them is no code of ours.
    fn ton_pair(&self, from: &str, to: &str) -> Option<Option<Pair>> {
        self.with(|db| {
            let (Some(had), Some(_)) = (purse_by(db, from)?, purse_by(db, to)?) else { return Ok(None) };
            let same = db.query_row("SELECT EXISTS (SELECT 1 FROM ton_in a JOIN ton_in b ON b.source=a.source WHERE a.code=?1 AND b.code=?2)", [from, to], |row| row.get(0))?;
            Ok(Some(Pair { credit: credit(db, &had)?, same }))
        })
    }

    /// An admin's word that two codes are one person's, who has lost the key of the first: all its purse has goes to
    /// the purse of the second, as two lines of the ledger. How much; the inner None when a code is not ours.
    fn ton_move(&self, from: &str, to: &str) -> Option<Option<i64>> {
        self.with(|db| {
            let all = Transaction::new_unchecked(db, TransactionBehavior::Immediate)?;
            let (Some(had), Some(gets)) = (purse_by(&all, from)?, purse_by(&all, to)?) else { return Ok(None) };
            let nano = if had == gets { 0 } else { credit(&all, &had)?.max(0) };
            if nano > 0 {
                let number: String = all.query_row("SELECT lower(hex(randomblob(8)))", [], |row| row.get(0))?;
                for (key, purse, nano) in [("out", &had, -nano), ("into", &gets, nano)] {
                    all.execute("INSERT INTO ton_ledger (key, purse, nano, at) VALUES (?1, ?2, ?3, ?4)", params![format!("{key}:{number}"), purse, nano, unix() as f64])?;
                }
            }
            all.commit()?;
            Ok(Some(nano))
        })
    }

    /// How an order stands, asked after by its code. The inner None when the code is none of this donor's.
    fn ton_standing(&self, purse: &str, code: &str) -> Option<Option<Standing>> {
        self.with(|db| {
            db.query_row(
                "SELECT COALESCE(o.state, ''), COALESCE(o.reason, ''), c.nano, c.made, (SELECT COALESCE(SUM(i.nano), 0) FROM ton_in i WHERE i.code=c.code), c.order_id
                 FROM ton_codes c LEFT JOIN orders o ON o.id=c.order_id WHERE c.code=?1 AND c.purse=?2",
                [code, purse],
                |row| Ok(Standing { state: row.get(0)?, reason: row.get(1)?, price: row.get(2)?, made: row.get(3)?, got: row.get(4)?, id: row.get(5)? }),
            )
            .optional()
        })
    }

    /// What is still to be sent under a code whose order waits.
    fn ton_asked(&self, code: &str, now: u64) -> Option<i64> {
        self.with(|db| {
            let waits = db
                .query_row("SELECT c.purse, c.nano FROM ton_codes c JOIN orders o ON o.id=c.order_id WHERE c.code=?1 AND c.made > ?2 AND o.state='new'", params![code, now.saturating_sub(LIVES) as f64], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
                })
                .optional()?;
            waits.map(|(purse, price)| Ok(lacking(price, credit(db, &purse)?))).transpose()
        })
        .flatten()
    }

    /// Whether anyone's order waits for a transfer, or did of late: one sent at the last moment is still on its way.
    fn ton_waits(&self, now: u64) -> bool {
        let since = now.saturating_sub(LIVES * 2) as f64;
        // CROSS: the codes made of late are few and are gone through first, whatever else the book holds.
        self.with(|db| db.query_row("SELECT EXISTS (SELECT 1 FROM ton_codes c CROSS JOIN orders o ON o.id=c.order_id WHERE c.made > ?1 AND o.state='new')", [since], |row| row.get(0))).unwrap_or(false)
    }

    /// Forgets codes made long ago under which nothing came.
    fn ton_sweep(&self, now: u64) {
        let before = now.saturating_sub(CODES_KEPT) as f64;
        self.with(|db| db.execute("DELETE FROM ton_codes WHERE made < ?1 AND NOT EXISTS (SELECT 1 FROM ton_in i WHERE i.code=ton_codes.code)", [before]));
    }

    /// An admin's word on whose a transfer is that came under no code of ours: it goes to the credit of whoever
    /// has this code.
    fn ton_give(&self, hash: &str, code: &str) -> Option<Given> {
        self.with(|db| {
            let all = Transaction::new_unchecked(db, TransactionBehavior::Immediate)?;
            let Some(purse) = purse_by(&all, code)? else { return Ok(Given::NoCode) };
            if all.execute("UPDATE ton_in SET code=?1 WHERE hash=?2 AND COALESCE(code, '')=''", [code, hash])? != 1 {
                return Ok(Given::NoTransfer);
            }
            all.execute("INSERT INTO ton_ledger (key, purse, nano, at) SELECT 'in:' || hash, ?1, nano, ?2 FROM ton_in WHERE hash=?3", params![purse, unix() as f64, hash])?;
            all.commit()?;
            Ok(Given::Done)
        })
    }

    /// An admin's word that a transfer is no donor's: it is shown no more, and can still be given by its hash.
    fn ton_pass(&self, hash: &str) -> bool {
        self.with(|db| db.execute("UPDATE ton_in SET code='' WHERE hash=?1 AND code IS NULL", [hash])).is_some()
    }

    /// Nanotons that came under our codes, and those of them that are donors' credit still.
    fn ton_sums(&self) -> (i64, i64) {
        self.with(|db| db.query_row("SELECT (SELECT COALESCE(SUM(nano), 0) FROM ton_in WHERE code <> ''), (SELECT COALESCE(SUM(nano), 0) FROM ton_ledger)", [], |row| Ok((row.get(0)?, row.get(1)?)))).unwrap_or((0, 0))
    }

    /// Transfers under no code of ours, dust left out: hash, TON, comment, when sent; and how many there are in all.
    /// The largest first: a donor's money is not to be hidden behind a heap of small change, whoever sends it.
    fn ton_lost(&self) -> (Vec<Value>, u64) {
        self.with(|db| {
            let all = db.query_row("SELECT COUNT(*) FROM ton_in WHERE code IS NULL AND nano >= ?1", [CENT], |row| row.get(0))?;
            let shown = db
                .prepare("SELECT hash, nano, comment, sent FROM ton_in WHERE code IS NULL AND nano >= ?1 ORDER BY nano DESC, sent DESC LIMIT ?2")?
                .query_map([CENT, LOST as i64], |row| Ok(json!({"hash": row.get::<_, String>(0)?, "ton": shown(row.get(1)?), "comment": row.get::<_, String>(2)?, "at": row.get::<_, f64>(3)?})))?
                .collect::<rusqlite::Result<_>>()?;
            Ok((shown, all))
        })
        .unwrap_or_default()
    }
}

// ---------------------------------------------------------------- the rail

/// A reading of the chain that did not come about, and the seconds the indexer asks to be left alone for.
#[derive(Debug)]
struct Unread {
    said: String,
    wait: Option<u64>,
}

fn unread(said: &str) -> Unread {
    Unread { said: said.to_owned(), wait: None }
}

/// Orders made in one minute: which it is, how many in all, and how many from each address.
#[derive(Default)]
struct Minute {
    of: u64,
    all: u32,
    from: HashMap<IpAddr, u32>,
}

pub struct Rail {
    /// Where donors send, as wallets write it, and the same account as an indexer names it.
    address: String,
    account: String,
    api: String,
    key: String,
    http: reqwest::Client,
    /// Stars a TON stands for, by which each power's price in stars is its price in TON; nought, the rail is off.
    rate: AtomicU32,
    /// When the chain was last read to its end.
    heard: AtomicU64,
    made: Mutex<Minute>,
}

impl Rail {
    /// The rail to this address. None when none is given, or when it cannot be what the owners meant: said in the
    /// log, and nothing is offered rather than money be sent astray.
    pub fn open(book: &Book, address: &str, api: &str, key: String) -> Option<Self> {
        let address = address.trim().replace('+', "-").replace('/', "_");
        let api = if api.is_empty() { API } else { api.trim_end_matches('/') };
        let rail = match account_of(&address) {
            _ if address.is_empty() => None,
            Some((_, true)) if !api.contains("testnet") => {
                eprintln!("ton: TON_ADDRESS is the test network's and TON_API is not; the rail is off");
                None
            }
            Some((account, _)) => {
                let rate = book.get(RATED).and_then(|rate| rate.parse().ok()).filter(|rate| *rate <= RATE).unwrap_or(0);
                Some(Self { address, account, api: api.to_owned(), key, http: reqwest::Client::new(), rate: AtomicU32::new(rate), heard: AtomicU64::new(0), made: Mutex::default() })
            }
            None => {
                eprintln!("ton: TON_ADDRESS is not an address as wallets write it, or has a slip in it; the rail is off");
                None
            }
        };
        // No code was given before the rail first stood, so nothing before that moment is looked for: what came to
        // the owners' address earlier is their own affair.
        let rail = rail.filter(|_| book.with(|db| db.execute("INSERT OR IGNORE INTO kv VALUES (?1, ?2)", params![UPTO, unix().to_string()])).is_some());
        book.set(ON, if rail.as_ref().is_some_and(|rail| rail.rate().is_some()) { "1" } else { "" });
        rail
    }

    /// Stars a TON stands for; None while the rail is off.
    fn rate(&self) -> Option<u32> {
        Some(self.rate.load(Ordering::Relaxed)).filter(|rate| *rate > 0)
    }

    /// Whether the chain was read of late.
    fn fresh(&self, now: u64) -> bool {
        now.saturating_sub(self.heard.load(Ordering::Relaxed)) < DEAF
    }

    /// Whether the chain has been read past the last moment at which an order made then could be paid for.
    fn past(&self, made: f64) -> bool {
        self.heard.load(Ordering::Relaxed) as f64 > made + (LIVES + BEHIND) as f64
    }

    /// Whether one more order may be made in this minute, and counts it. One refused for its own address takes
    /// nothing from the others'.
    fn room(&self, now: u64, from: Option<IpAddr>) -> bool {
        let Ok(mut made) = self.made.lock() else { return false };
        if made.of != now / 60 {
            *made = Minute { of: now / 60, ..Minute::default() };
        }
        if made.all >= A_MINUTE {
            return false;
        }
        if let Some(from) = from {
            let own = made.from.entry(from).or_default();
            if *own >= FROM_ONE {
                return false;
            }
            *own += 1;
        }
        made.all += 1;
        true
    }

    /// What each of these, by its name and its price in stars, costs in TON, for the page; null while the rail is off.
    #[must_use]
    pub fn prices(&self, all: impl Iterator<Item = (String, u32)>) -> Value {
        self.rate().map_or(Value::Null, |rate| Value::Object(all.map(|(id, stars)| (id, json!(shown(cost(stars, rate))))).collect::<Map<_, _>>()))
    }

    /// What a wallet opens on: whom to pay, how much, and the comment.
    fn link(&self, code: &str, nano: i64) -> String {
        format!("ton://transfer/{}?amount={nano}&text={code}", self.address)
    }

    /// One page of what the account did since a moment, the oldest first.
    async fn page(&self, since: u64, skip: usize) -> Result<Vec<Value>, Unread> {
        let query = [("account", self.account.clone()), ("start_utime", since.to_string()), ("sort", "asc".to_owned()), ("limit", PAGE.to_string()), ("offset", skip.to_string())];
        let mut ask = self.http.get(format!("{}/transactions", self.api)).query(&query).timeout(ASK_WAIT);
        if !self.key.is_empty() {
            ask = ask.header("X-API-Key", &self.key);
        }
        let answer = ask.send().await.map_err(|e| unread(if e.is_timeout() { "timeout" } else { "network" }))?;
        if !answer.status().is_success() {
            let wait = answer.headers().get("retry-after").and_then(|wait| wait.to_str().ok()?.trim().parse().ok());
            return Err(Unread { said: format!("HTTP {}", answer.status().as_u16()), wait });
        }
        let mut told: Value = answer.json().await.map_err(|_| unread("not json"))?;
        match told["transactions"].take() {
            Value::Array(all) => Ok(all),
            _ => Err(unread("no list of transactions")),
        }
    }

    /// Reads the chain from a little before the newest transfer read to its end, and takes what came. Where it is
    /// broken off, the next reading goes on: the place is written down only behind what is in the book.
    async fn read(&self, book: &Book, now: u64) -> Result<(), Unread> {
        let mut upto: u64 = book.get(UPTO).and_then(|upto| upto.parse().ok()).ok_or_else(|| unread("the book does not say since when"))?;
        let since = upto.saturating_sub(OVERLAP);
        let mut skip = 0;
        loop {
            let page = self.page(since, skip).await?;
            let before = upto;
            for told in &page {
                let Some(sent) = settled(told, now) else { continue };
                if let Some(came) = transfer_of(told, &self.account) {
                    let what = format!("{} TON from {}, transaction {}", shown(came.nano), came.source, came.hash);
                    match book.ton_take(&came, now).ok_or_else(|| unread("the book takes no writes"))? {
                        Taken::Paid(order) => println!("ton: {what}: order {order} is paid"),
                        Taken::Credit => println!("ton: {what}: to the donor's credit"),
                        Taken::Lost => println!("ton: {what}: under no code of ours, for the admins to see"),
                        Taken::Again => {}
                    }
                }
                upto = upto.max(sent);
            }
            if upto > before && !book.set(UPTO, &upto.to_string()) {
                return Err(unread("the book takes no writes"));
            }
            if page.len() < PAGE {
                self.heard.store(now, Ordering::Relaxed);
                return Ok(());
            }
            skip += page.len();
            tokio::time::sleep(BETWEEN).await;
        }
    }
}

/// How long the indexer is left alone after so many readings failed in a row: ever longer, but no longer than a
/// minute while a donor waits; and never less than it asked for itself.
fn rest(failed: u32, waits: bool, asked: Option<u64>) -> Duration {
    let own = (BUSY * 2_u32.pow(failed.min(6))).min(if waits { IDLE } else { IDLE * 5 });
    own.max(Duration::from_secs(asked.unwrap_or(0).min(3600)))
}

async fn watch(book: &Book, rail: &Rail) {
    let (mut last, mut swept): (Option<Instant>, Option<Instant>) = (None, None);
    let (mut failed, mut said, mut asked) = (0, String::new(), None);
    loop {
        tokio::time::sleep(BUSY / 2).await;
        let waits = book.ton_waits(unix());
        let due = if failed > 0 { rest(failed, waits, asked) } else if waits { BUSY } else { IDLE };
        if last.is_some_and(|at| at.elapsed() < due) {
            continue;
        }
        match rail.read(book, unix()).await {
            Ok(()) => {
                if failed > 0 {
                    println!("ton: the chain is read again");
                }
                (failed, asked) = (0, None);
                said.clear();
                // Only now that all sent so far is in the book: a code must not go before its transfer was looked for.
                if swept.is_none_or(|at| at.elapsed() > Duration::from_secs(3600)) {
                    swept = Some(Instant::now());
                    book.ton_sweep(unix());
                }
            }
            Err(unread) => {
                failed += 1;
                asked = unread.wait;
                if said != unread.said {
                    eprintln!("ton: the chain could not be read ({}); tried again by itself, and nothing sent meanwhile is lost", unread.said);
                    said = unread.said;
                }
            }
        }
        last = Some(Instant::now());
    }
}

/// Watches the address, for good. Should the watch fall it is begun again: the rest of the server does without it,
/// and what was sent meanwhile is found.
pub async fn run(book: Arc<Book>, rail: Arc<Rail>) {
    println!("ton: transfers to {} are taken, {}", rail.address, rail.rate().map_or_else(|| "but no rate is set and nothing is offered".to_owned(), |rate| format!("{rate} stars a TON")));
    loop {
        let (book, rail) = (book.clone(), rail.clone());
        let _ = tokio::spawn(async move { watch(&book, &rail).await }).await;
        eprintln!("ton: the watch fell; it is begun again");
        tokio::time::sleep(BUSY).await;
    }
}

/// Where the video's code leads just now, when that is the plain page, where TON is taken: a part of the time,
/// while the rail is on. Asked by whichever server makes the video, out of the book both read.
#[must_use]
pub fn way(book: &Book, origin: &str, now: u64) -> Option<String> {
    (now % TURN < SHOWN && !origin.is_empty() && book.get(ON).is_some_and(|on| on == "1")).then(|| format!("{origin}/#ton"))
}

// ---------------------------------------------------------------- the page and the admins

/// A key as a donor's browser keeps it, and the purse it opens; None for what is no key of ours.
fn purse_of(key: &str) -> Option<(String, String)> {
    let good = key.len() == 32 && key.bytes().all(|b| b.is_ascii_hexdigit());
    good.then(|| (key.to_owned(), hex::encode(Sha256::digest(key))))
}

/// The key in our cookie, if the browser sent one.
fn cookie_of(headers: &HeaderMap) -> Option<&str> {
    let sent = headers.get_all(header::COOKIE).iter().filter_map(|line| line.to_str().ok());
    sent.flat_map(|line| line.split(';')).find_map(|one| one.trim().strip_prefix(COOKIE)?.strip_prefix('='))
}

/// The answer with the donor's key put into our cookie, or put there anew: it is kept from the last time they came.
/// No script reads it, and no other site can have it sent.
fn kept(key: &str, mut answer: Response) -> Response {
    if let Ok(cookie) = HeaderValue::from_str(&format!("{COOKIE}={key}; Path=/api/; Max-Age={COOKIE_KEPT}; Secure; HttpOnly; SameSite=Strict")) {
        answer.headers_mut().append(header::SET_COOKIE, cookie);
    }
    answer
}

/// Where an ask comes from: the last address in the proxies' own list that is not one of a private network. A
/// proxy adds whom it heard at the list's end, so what a visitor writes there themselves stands further to the left.
/// An IPv6 visitor has a whole network of addresses, and is known by that. None when no proxy told.
fn from_of(headers: &HeaderMap) -> Option<IpAddr> {
    let written = headers.get_all("x-forwarded-for").iter().filter_map(|line| line.to_str().ok()).flat_map(|line| line.split(','));
    let told: Vec<IpAddr> = written.filter_map(|one| Some(one.trim().parse::<IpAddr>().ok()?.to_canonical())).collect();
    let inner = |ip: &IpAddr| match ip {
        IpAddr::V4(ip) => ip.is_private() || ip.is_loopback() || ip.is_link_local(),
        IpAddr::V6(ip) => ip.is_loopback() || ip.segments()[0] & 0xfe00 == 0xfc00 || ip.segments()[0] & 0xffc0 == 0xfe80,
    };
    told.into_iter().rev().find(|ip| !inner(ip)).map(|ip| match ip {
        IpAddr::V6(ip) => {
            let [a, b, c, d, ..] = ip.segments();
            IpAddr::from([a, b, c, d, 0, 0, 0, 0])
        }
        v4 => v4,
    })
}

fn minute() -> Response {
    say(StatusCode::SERVICE_UNAVAILABLE, "Минуту")
}

/// What a donor's page shows for them to pay by.
fn bill(rail: &Rail, code: &str, price: i64, credit: i64) -> Value {
    let nano = lacking(price, credit);
    json!({"code": code, "ton": shown(nano), "price": shown(price), "link": rail.link(code, nano), "address": rail.address})
}

/// A power asked for by a donor on the plain page.
pub async fn order(State(app): State<Arc<App>>, headers: HeaderMap, Json(body): Json<Value>) -> Response {
    aside(&app, move |app| sell(app, &headers, &body)).await.unwrap_or_else(minute)
}

fn sell(app: &App, headers: &HeaderMap, body: &Value) -> Response {
    let Some((rail, rate)) = app.ton.as_ref().and_then(|rail| Some((rail, rail.rate()?))) else { return missing() };
    if body["init"].as_str().is_some_and(|init| !init.is_empty()) {
        return say(StatusCode::FORBIDDEN, "В Telegram остров берёт звёзды");
    }
    // A card by its name, or a power and its kind.
    let card = body["power"].as_str().filter(|power| is_deed(power));
    let power = match card {
        Some(_) => None,
        None => match power_of(body) {
            Ok(found) => Some(found),
            Err(refusal) => return refusal,
        },
    };
    let typed = body["name"].as_str().unwrap_or_default();
    if linked(typed) {
        return say(StatusCode::BAD_REQUEST, "Имя увидят все: напиши его без ссылок и знаков @ # / $");
    }
    let now = unix();
    let given = body["key"].as_str().and_then(purse_of).or_else(|| purse_of(cookie_of(headers)?));
    // The page's own number for this one wish: with it the same wish asked for again is the same order.
    let once = body["once"].as_str().filter(|once| (8..=64).contains(&once.len()));
    let answer = |key: &str, purse: &str, id: &str, made: Option<Made>| match made {
        Some(Made::Paid) => kept(key, done(json!({"key": key, "paid": true}))),
        Some(Made::Waits(code, price)) => {
            let mut told = bill(rail, &code, price, app.book.ton_credit(purse).unwrap_or(0));
            told["key"] = json!(key);
            kept(key, done(told))
        }
        Some(Made::Refused(reason)) => say(StatusCode::CONFLICT, &format!("Сила не сработала: {}. Её цена снова в запасе", why_back(&app.book, id, &reason))),
        Some(Made::Full) => say(StatusCode::TOO_MANY_REQUESTS, "Слишком много неоплаченных счетов подряд. Оплати открытый или загляни через полчаса"),
        None => minute(),
    };
    let id_of = |purse: &str, once: &str| hex::encode(&Sha256::digest(format!("{purse}:{once}"))[..8]);
    // Looked for before anything can stand in its way: it may be paid already, and the world have changed since.
    if let (Some((key, purse)), Some(once)) = (&given, once) {
        let id = id_of(purse, once);
        match app.book.ton_known(&id, purse, now) {
            Some(None) => {}
            Some(known) => return answer(key, purse, &id, known),
            None => return minute(),
        }
    }
    // What the world is sure to refuse is not sold.
    if let Some((power, kind)) = power
        && let Some(why) = app.hub.now.read().ok().and_then(|now| unfit(&now, power, kind))
    {
        return say(StatusCode::CONFLICT, why);
    }
    if !rail.room(now, from_of(headers)) {
        return say(StatusCode::TOO_MANY_REQUESTS, "Сейчас много желающих. Попробуй через минуту");
    }
    let Some((key, purse)) = given.or_else(|| purse_of(&app.book.ton_key()?)) else { return minute() };
    let id = id_of(&purse, &once.map_or_else(|| format!("{now}{:?}", Instant::now()), str::to_owned));
    // What a card does, its words and its price are the world's at this moment, and are written down with the order: an
    // admin's price for a power is no part of them. The world is asked last, when nothing else stands in the way.
    let deed = match card.map(|card| dealt(app, card)).transpose() {
        Ok(deed) => deed,
        Err(refusal) => return refusal,
    };
    let (id_of_it, kind, stars) = match (&deed, power) {
        (Some(deed), _) => (deed.id.clone(), None, deed.price),
        (None, Some((power, kind))) => (power.id().to_owned(), kind.map(|k| k as u8), app.hub.price(power)),
        (None, None) => return minute(),
    };
    // The number 0 is nobody's in Telegram: the viewer is known by their key alone.
    let order = Order { id, uid: 0, name: plain(typed).unwrap_or_else(|| "Зритель".to_owned()), power: id_of_it, kind, stars, gift: false, charge: None };
    let made = app.book.ton_order(&order, deed.as_deref(), &purse, cost(stars, rate), now);
    if made == Some(Made::Paid) {
        println!("ton: order {} is paid out of the donor's credit", order.id);
    }
    answer(&key, &purse, &order.id, made)
}

/// The card of this name as the world has it now, if it may be bought.
fn dealt(app: &App, card: &str) -> Result<Box<Deed>, Response> {
    if app.deck_off() {
        return Err(say(StatusCode::CONFLICT, DECK_RESTS));
    }
    match world_says(&app.hub, |reply| Ask::Deal { id: card.to_owned(), reply }) {
        Some(Some((deed, Ok(())))) => Ok(deed),
        Some(Some((deed, Err(refused)))) => Err(say(StatusCode::CONFLICT, unfit_deed(&refused, deed.verb))),
        Some(None) => Err(say(StatusCode::CONFLICT, GONE)),
        None => Err(minute()),
    }
}

/// What a donor has in credit, and how the order under a code of theirs stands: "wait"; "look", its time is over and
/// the chain not yet read so far; "late"; "paid"; "done"; or "credit" when the world refused it. Answered while no
/// rate is set too: what was sent before is theirs. With `join`, the key of another purse of theirs, that one is
/// this browser's from now on.
pub async fn purse(State(app): State<Arc<App>>, headers: HeaderMap, Json(body): Json<Value>) -> Response {
    aside(&app, move |app| held(app, &headers, &body)).await.unwrap_or_else(minute)
}

fn held(app: &App, headers: &HeaderMap, body: &Value) -> Response {
    let Some(rail) = &app.ton else { return missing() };
    let now = unix();
    let named = body["key"].as_str().and_then(purse_of);
    // A page that lost its key, or is given another purse's, is told which to keep.
    let mut tells = named.is_none();
    let mut own = named.or_else(|| purse_of(cookie_of(headers)?));
    if let Some(typed) = body["join"].as_str() {
        let Some(joined) = purse_of(&typed.trim().to_lowercase()) else { return say(StatusCode::BAD_REQUEST, "Код запаса: 32 буквы и цифры подряд") };
        match app.book.ton_join(own.as_ref().map(|(_, purse)| purse.as_str()), &joined.1) {
            Some(true) => (own, tells) = (Some(joined), true),
            Some(false) => return say(StatusCode::NOT_FOUND, "Такого запаса нет. Проверь код"),
            None => return minute(),
        }
    }
    let Some((key, purse)) = own else { return done(json!({"credit": "0", "fresh": rail.fresh(now)})) };
    let Some(credit) = app.book.ton_credit(&purse) else { return minute() };
    let mut told = json!({"credit": shown(credit), "fresh": rail.fresh(now)});
    if tells {
        told["key"] = json!(key);
    }
    if let Some(code) = body["code"].as_str() {
        let Some(found) = app.book.ton_standing(&purse, code) else { return minute() };
        if let Some(order) = found {
            told["order"] = json!(match order.state.as_str() {
                "new" if now as f64 <= order.made + LIVES as f64 => "wait",
                // Sent in time it still pays, whenever it is read: until it could have been, no one is told to pay again.
                "new" if !rail.past(order.made) => "look",
                "paid" | "back" => "paid",
                "done" => "done",
                "refunded" => "credit",
                _ => "late",
            });
            told["got"] = json!(shown(order.got));
            told["why"] = json!(if order.reason.is_empty() { String::new() } else { why_back(&app.book, &order.id, &order.reason) });
            told["bill"] = bill(rail, code, order.price, credit);
        }
    }
    kept(&key, done(told))
}

/// The square code a wallet's camera reads, for an order that waits.
pub async fn picture(State(app): State<Arc<App>>, Route(name): Route<String>) -> Response {
    let drawn = aside(&app, move |app| {
        let code = name.strip_suffix(".png")?;
        let link = app.ton.as_ref()?.link(code, app.book.ton_asked(code, unix())?);
        Some(art::encode(&art::enlarged(&art::code(&link)?, 6), false))
    });
    // Never kept: what is to be sent changes with what has come.
    drawn.await.flatten().map_or_else(missing, |picture| bytes(picture, "image/png", "no-store"))
}

/// An admin's word on the rail, if there is one in `body`: the rate; whose a lost transfer is, or that it is no
/// donor's; one purse moved into another, looked at first and done when they are `sure`. What is to be said to them
/// of the two purses, null when none were named.
pub fn told(app: &App, body: &Value) -> Result<Value, Response> {
    let Some(rail) = &app.ton else { return Ok(Value::Null) };
    if !body["ton"].is_null() {
        let rate = body["ton"].as_u64().and_then(|rate| u32::try_from(rate).ok()).filter(|rate| *rate <= RATE);
        let Some(rate) = rate else { return Err(say(StatusCode::BAD_REQUEST, "Курс: целое число звёзд за 1 TON, до 100000. 0 выключает")) };
        if !app.book.set(RATED, &rate.to_string()) || !app.book.set(ON, if rate > 0 { "1" } else { "" }) {
            return Err(minute());
        }
        rail.rate.store(rate, Ordering::Relaxed);
        println!("ton: an admin set {rate} stars a TON");
    }
    let code_in = |word: &Value| codes_in(word.as_str().unwrap_or_default()).into_iter().next().ok_or_else(|| say(StatusCode::BAD_REQUEST, "Код выглядит так: ISL-7K2M9Q"));
    let no_code = || say(StatusCode::NOT_FOUND, "Такого кода нет. Коды без перевода живут два дня: пусть зритель откроет новый счёт и назовёт его код");
    if let Some(hash) = body["ton_give"]["hash"].as_str() {
        let Some(hash) = hash_of(hash.trim()) else { return Err(say(StatusCode::BAD_REQUEST, "Это не хэш перевода")) };
        let code = code_in(&body["ton_give"]["code"])?;
        match app.book.ton_give(&hash, &code) {
            Some(Given::Done) => println!("ton: an admin gave the transfer {hash} to the donor of {code}"),
            Some(Given::NoCode) => return Err(no_code()),
            Some(Given::NoTransfer) => return Err(say(StatusCode::NOT_FOUND, "Такой перевод не приходил, или он уже зачтён")),
            None => return Err(minute()),
        }
    }
    if let Some(hash) = body["ton_pass"].as_str() {
        if !app.book.ton_pass(hash) {
            return Err(minute());
        }
        println!("ton: an admin says the transfer {hash} is no donor's");
    }
    let pair = &body["ton_move"];
    if pair.is_null() {
        return Ok(Value::Null);
    }
    let (from, to) = (code_in(&pair["from"])?, code_in(&pair["to"])?);
    if pair["sure"] == true {
        let moved = app.book.ton_move(&from, &to).ok_or_else(minute)?.ok_or_else(no_code)?;
        println!("ton: an admin moved {} TON from the purse of {from} to that of {to}", shown(moved));
        return Ok(json!({"moved": shown(moved)}));
    }
    let pair = app.book.ton_pair(&from, &to).ok_or_else(minute)?.ok_or_else(no_code)?;
    Ok(json!({"credit": shown(pair.credit), "same": pair.same}))
}

/// The rail for the admins, with what their last word on two purses came to; null when the owners gave no address.
#[must_use]
pub fn desk(app: &App, pair: Value) -> Value {
    app.ton.as_ref().map_or(Value::Null, |rail| {
        let ((got, credit), (lost, all)) = (app.book.ton_sums(), app.book.ton_lost());
        json!({"rate": rail.rate().unwrap_or(0), "address": rail.address, "got": shown(got), "credit": shown(credit), "fresh": rail.fresh(unix()), "lost": lost, "lost_all": all, "pair": pair})
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::hub::Hub;
    use crate::pay::tests::{card, shared, wait};
    use crate::pay::{carry_out, Paid};
    use axum::extract::Query;
    use axum::response::IntoResponse;
    use std::sync::atomic::AtomicBool;

    pub(crate) const ADDRESS: &str = "UQBz0t2G7kGAOG63surT7KoJ28ha7fSriBX63N55ZMZCi_7l";
    const ACCOUNT: &str = "0:73D2DD86EE4180386EB7B2EAD3ECAA09DBC85AEDF4AB8815FADCDE7964C6428B";
    /// What toncenter's v3 answers, written by its documented shape: an exact transfer, one too small whose comment
    /// the indexer did not read, one with other words, one with none, the owners' own sending, money of theirs that
    /// came back, a transfer sent straight back, one only foreseen, the first one again, and one more than an hour late.
    const RECORDED: &str = include_str!("../fixtures/ton.json");
    /// When the recorded orders were made.
    const THEN: u64 = 1_766_650_000;
    const EXACT: &str = "1c8e2b049f8ba088a6805f9384f5d96df0195d0487a99d15aef0b58f4136f6d1";

    fn recorded() -> Vec<Value> {
        serde_json::from_str::<Value>(RECORDED).expect("json")["transactions"].as_array().expect("a list").clone()
    }

    /// An indexer on this machine: it answers with what it holds, as it is asked to, or refuses while it is down.
    struct Indexer {
        api: String,
        holds: Arc<Mutex<Vec<Value>>>,
        down: Arc<AtomicBool>,
        asked: Arc<Mutex<Vec<HashMap<String, String>>>>,
    }

    impl Indexer {
        async fn new(holds: Vec<Value>) -> Self {
            let (holds, down, asked) = (Arc::new(Mutex::new(holds)), Arc::new(AtomicBool::new(false)), Arc::<Mutex<Vec<HashMap<String, String>>>>::default());
            let (all, refuses, kept) = (holds.clone(), down.clone(), asked.clone());
            let answer = move |headers: HeaderMap, Query(query): Query<HashMap<String, String>>| {
                let number = |name: &str| query.get(name).and_then(|n| n.parse::<u64>().ok()).unwrap_or(0);
                let (since, skip, limit) = (number("start_utime"), number("offset") as usize, number("limit") as usize);
                let mut query = query;
                query.insert("key".to_owned(), headers.get("x-api-key").and_then(|key| key.to_str().ok()).unwrap_or_default().to_owned());
                kept.lock().expect("the asks").push(query);
                let page: Vec<Value> = all.lock().expect("the chain").iter().filter(|one| one["now"].as_u64() >= Some(since)).skip(skip).take(limit).cloned().collect();
                let answer = if refuses.load(Ordering::Relaxed) {
                    (StatusCode::TOO_MANY_REQUESTS, [("retry-after", "7")], "slower").into_response()
                } else {
                    Json(json!({"transactions": page, "address_book": {}})).into_response()
                };
                async { answer }
            };
            let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await.expect("a port");
            let api = format!("http://{}/api/v3", listener.local_addr().expect("an address"));
            tokio::spawn(axum::serve(listener, axum::Router::new().route("/api/v3/transactions", axum::routing::get(answer))).into_future());
            Self { api, holds, down, asked }
        }

        fn rail(&self, book: &Book) -> Rail {
            Rail::open(book, ADDRESS, &self.api, "a-key".to_owned()).expect("a rail")
        }
    }

    fn sql(book: &Book, text: &str) {
        book.with(|db| db.execute_batch(text)).expect("sql");
    }

    fn order(id: &str) -> Order {
        Order { id: id.to_owned(), uid: 0, name: "Аня".to_owned(), power: "rain".to_owned(), kind: None, stars: 25, gift: false, charge: None }
    }

    /// An order made at `THEN` under this code, both by one name.
    fn waits(book: &Book, code: &str, purse: &str, price: i64) {
        book.with(|db| {
            insert(db, &order(code), None, "new", THEN as f64)?;
            db.execute("INSERT INTO ton_codes (code, order_id, purse, nano, made) VALUES (?1, ?1, ?2, ?3, ?4)", params![code, purse, price, THEN as f64])
        })
        .expect("an order");
    }

    fn state(book: &Book, id: &str) -> String {
        book.with(|db| db.query_row("SELECT state FROM orders WHERE id=?1", [id], |row| row.get(0))).expect("an order")
    }

    /// A transfer as the indexer tells of it.
    fn told(hash: &str, sent: u64, nano: i64, comment: &str) -> Value {
        json!({"account": ACCOUNT, "hash": hex::encode(Sha256::digest(hash)), "now": sent, "out_msgs": [], "in_msg": {"source": "0:AB", "value": nano.to_string(), "bounced": false,
            "message_content": {"body": "", "decoded": {"type": "text_comment", "comment": comment}}}})
    }

    fn came(hash: &str, sent: u64, nano: i64, comment: &str) -> Transfer {
        transfer_of(&told(hash, sent, nano, comment), ACCOUNT).expect("a transfer")
    }

    #[test]
    fn an_address_with_a_slip_in_it_opens_no_rail() {
        assert_eq!(account_of(ADDRESS), Some((ACCOUNT.to_owned(), false)));
        assert_eq!(account_of("EQCxE6mUtQJKFnGfaROTKOt1lZbDiiX1kCixRv7Nw2Id_sDs").map(|(account, _)| account).as_deref(), Some("0:B113A994B5024A16719F69139328EB759596C38A25F59028B146FECDC3621DFE"));
        let test = "0QBz0t2G7kGAOG63surT7KoJ28ha7fSriBX63N55ZMZCi0Vv";
        assert_eq!(account_of(test), Some((ACCOUNT.to_owned(), true)));
        let (book, path) = shared("ton-address");
        let opens = |address: &str, api: &str| Rail::open(&book, address, api, String::new()).is_some();
        assert!(!opens("", "") && book.get(UPTO).is_none(), "the time to look from is that of the first address given");
        assert!(opens(ADDRESS, "") && opens(&ADDRESS.replace('_', "/"), ""), "written either way");
        for bad in ["", ACCOUNT, "UQBz0t2G7kGAOG63surT7KoJ28ha7fSriBX63N55ZMZCi_7m", "UQBz0t2G7kGAOG63surT7KoJ28ha7fSriBX63N55ZMZCi_7", "UQBz0t2G7kGAOG63surT7KoJ28ha7fSriBX63N55ZMZCi_7lAA", "кошелёк"] {
            assert!(!opens(bad, ""), "{bad:?}");
        }
        assert!(!opens(test, "") && opens(test, "https://testnet.toncenter.com/api/v3"));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_price_in_stars_is_a_price_in_ton_by_the_rate() {
        for (stars, rate, price) in [(25, 250, "0.1"), (250, 250, "1"), (25, 300, "0.09"), (75, 70, "1.08"), (5, 100_000, "0.01"), (10_000, 1, "10000")] {
            assert_eq!(shown(cost(stars, rate)), price, "{stars} at {rate}");
        }
        assert_eq!((shown(0), shown(1), shown(1_250_000_000)), ("0".to_owned(), "0.000000001".to_owned(), "1.25".to_owned()));
        assert_eq!((lacking(5 * CENT, 2 * CENT), lacking(5 * CENT, 5 * CENT - 1), lacking(5 * CENT, 0)), (3 * CENT, CENT, 5 * CENT), "a transfer too small to be worth its fee is not asked for");
    }

    #[test]
    fn only_money_that_came_and_stayed_is_a_transfer() {
        let read: Vec<(i64, String, u64)> = recorded().iter().filter_map(|one| transfer_of(one, ACCOUNT)).map(|one| (one.nano, one.comment, one.sent - THEN)).collect();
        let one = |nano: i64, comment: &str, after: u64| (nano, comment.to_owned(), after);
        let first = one(100_000_000, "ISL-7K2M9Q", 60);
        assert_eq!(read, [first.clone(), one(300_000_000, "ISL-4HX8TB", 70), one(200_000_000, "isl-7k2m9q спасибо", 80), one(40_000_000, "", 85), first, one(500_000_000, "ISL-9ZQ3WD", 4000)]);
        assert!(recorded().iter().all(|one| transfer_of(one, "0:AB").is_none()), "what came to another account is not ours");
        // A hash is the same however it is written, and what is none is no transfer.
        let mut one = recorded()[0].clone();
        assert_eq!(transfer_of(&one, ACCOUNT).expect("a transfer").hash, EXACT);
        one["hash"] = json!(EXACT.to_uppercase());
        assert_eq!(transfer_of(&one, &ACCOUNT.to_lowercase()).expect("a transfer").hash, EXACT);
        one["hash"] = json!("short");
        assert_eq!(transfer_of(&one, ACCOUNT), None);
        // A body as a wallet makes it, with an empty comment and the sum at its end; and what is no such body.
        let bag = |text: &str| text_of(&unbase64(text).expect("letters"));
        assert_eq!(bag("te6cckEBAQEABgAACAAAAADjAK8P").as_deref(), Some(""));
        for other in ["", "te6cckEBAQEAAgAAAEysuc0=", "te6cckEBAQEABgAACAAAAAE=", "te6cckECAQEABgAA", "AAAA"] {
            assert_eq!(bag(other), None, "{other}");
        }
    }

    #[tokio::test]
    async fn each_recorded_transfer_does_its_work_once() {
        let (book, path) = shared("ton-recorded");
        let indexer = Indexer::new(recorded()).await;
        assert!(book.set(UPTO, &THEN.to_string()));
        for (code, purse, price) in [("ISL-7K2M9Q", "anya", 100_000_000), ("ISL-4HX8TB", "vasya", 500_000_000), ("ISL-9ZQ3WD", "petya", 500_000_000)] {
            waits(&book, code, purse, price);
        }
        // Read twice, and once more by a server begun again: what is told of again changes nothing.
        for _ in 0..2 {
            let rail = indexer.rail(&book);
            for _ in 0..2 {
                rail.read(&book, THEN + 5000).await.expect("read");
                assert!(rail.fresh(THEN + 5000) && !rail.fresh(THEN + 5000 + DEAF));
            }
        }
        // Exact: paid, by an order the settling takes up as any other. Too little, and too late: credit.
        let paid = book.in_state("paid");
        assert_eq!(paid.iter().map(|order| (order.id.as_str(), order.charge.as_deref(), order.gift)).collect::<Vec<_>>(), [("ISL-7K2M9Q", Some("ton:ISL-7K2M9Q"), false)]);
        assert_eq!((state(&book, "ISL-4HX8TB").as_str(), state(&book, "ISL-9ZQ3WD").as_str()), ("new", "new"));
        let credits = || ["anya", "vasya", "petya"].map(|purse| book.ton_credit(purse).expect("a sum"));
        // Typed by hand in small letters and with a word after it, a code is still the code.
        assert_eq!(credits(), [200_000_000, 300_000_000, 500_000_000]);
        assert_eq!(book.ton_sums(), (1_100_000_000, 1_000_000_000));
        // Under no code of ours: kept for the admins, who say it is no donor's, or find whose it is, once.
        let (lost, all) = book.ton_lost();
        assert_eq!((lost.iter().map(|one| (one["ton"].clone(), one["comment"].clone())).collect::<Vec<_>>(), all), (vec![(json!("0.04"), json!(""))], 1));
        let hash = lost[0]["hash"].as_str().expect("a hash");
        assert!(book.ton_pass(hash) && book.ton_lost() == (Vec::new(), 0));
        assert_eq!((book.ton_sums(), credits()), ((1_100_000_000, 1_000_000_000), [200_000_000, 300_000_000, 500_000_000]), "and it changes no sum");
        assert_eq!((book.ton_give(hash, "ISL-000000"), book.ton_give(hash, "ISL-7K2M9Q"), book.ton_give(hash, "ISL-4HX8TB"), book.ton_give(EXACT, "ISL-4HX8TB")), (Some(Given::NoCode), Some(Given::Done), Some(Given::NoTransfer), Some(Given::NoTransfer)));
        assert!(book.ton_pass(EXACT) && book.ton_lost().1 == 0);
        assert_eq!((credits(), book.ton_sums()), ([240_000_000, 300_000_000, 500_000_000], (1_140_000_000, 1_040_000_000)));
        // Asked as the indexer's own words for it are, from a little before the newest transfer read.
        let asked = indexer.asked.lock().expect("the asks").clone();
        assert_eq!((asked[0]["account"].as_str(), asked[0]["sort"].as_str(), asked[0]["key"].as_str()), (ACCOUNT, "asc", "a-key"));
        assert_eq!((asked[0]["start_utime"].clone(), asked[1]["start_utime"].clone()), ((THEN - OVERLAP).to_string(), (THEN + 4000 - OVERLAP).to_string()));
        // Done, it has earned no stars, and Telegram's payments know nothing of it.
        assert_eq!(book.close("ISL-7K2M9Q", "done", ""), Some(true));
        assert_eq!(book.earned(), (0, 0));
        drop(book);
        let book = Book::open(&path).expect("a book");
        assert_eq!(book.with(|db| db.query_row("SELECT COUNT(*) FROM payments", [], |row| row.get::<_, i64>(0))), Some(0));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_donors_credit_pays_for_what_it_covers_and_for_no_more() {
        let (book, path) = shared("ton-credit");
        let ask = |id: &str, purse: &str, price: i64| book.ton_order(&order(id), None, purse, price, THEN).expect("written");
        let Made::Waits(code, 50) = ask("a", "anya", 50) else { panic!("no credit yet") };
        assert!(code.len() == 10 && code.starts_with("ISL-") && code[4..].bytes().all(|b| LETTERS.contains(&b)), "{code}");
        assert!(book.ton_waits(THEN + LIVES) && !book.ton_waits(THEN + LIVES * 3));
        // Too little, and the rest sent after it: together they pay, and what is over stays.
        assert_eq!(book.ton_take(&came("1", THEN + 1, 30, &code), THEN), Some(Taken::Credit));
        assert_eq!((book.ton_credit("anya"), book.ton_asked(&code, THEN)), (Some(30), Some(CENT)));
        assert_eq!(book.ton_take(&came("2", THEN + 2, 60, &code), THEN), Some(Taken::Paid("a".to_owned())));
        assert_eq!((book.ton_credit("anya"), book.ton_asked(&code, THEN), state(&book, "a").as_str()), (Some(40), None, "paid"));
        // Sent once more for the same order: hers, and the order is not paid twice.
        assert_eq!(book.ton_take(&came("3", THEN + 3, 50, &code), THEN), Some(Taken::Credit));
        // Two orders and credit for one: the first has it. Another's credit is another's.
        assert_eq!(ask("b", "anya", 60), Made::Paid);
        assert!(matches!(ask("c", "anya", 60), Made::Waits(..)) && matches!(ask("d", "vasya", 10), Made::Waits(..)));
        assert_eq!((book.ton_credit("anya"), book.ton_credit("vasya")), (Some(30), Some(0)));
        // Refused by the world, the price is hers again, and once.
        assert_eq!((book.close("b", "back", "NoLand"), book.ton_back("b"), book.ton_back("b"), book.ton_credit("anya")), (Some(true), Some(true), Some(true), Some(90)));
        assert_eq!((state(&book, "b").as_str(), book.reason("b").as_str()), ("refunded", "NoLand"));
        // Sent in time is in time whenever it is read; a moment later it is credit.
        let Made::Waits(last, _) = ask("e", "petya", 50) else { panic!("no credit") };
        assert_eq!(book.ton_take(&came("4", THEN + LIVES + 1, 50, &last), THEN + 9000), Some(Taken::Credit));
        let Made::Waits(last, _) = ask("f", "sasha", 50) else { panic!("no credit") };
        assert_eq!(book.ton_take(&came("5", THEN + LIVES, 50, &last), THEN + 9000), Some(Taken::Paid("f".to_owned())));
        // So many unpaid and no more, of one donor's.
        let made: Vec<bool> = (0..=OPEN).map(|n| matches!(ask(&format!("g{n}"), "misha", 50), Made::Waits(..))).collect();
        assert_eq!(made.iter().filter(|made| **made).count(), OPEN as usize);
        assert_eq!(ask("g9", "misha", 50), Made::Full);
        assert_eq!(book.with(|db| db.query_row("SELECT COUNT(*) FROM orders WHERE id='g9'", [], |row| row.get::<_, i64>(0))), Some(0), "one refused is written nowhere");
        // A code under which something came is remembered for good, one with nothing for two days.
        book.ton_sweep(THEN + CODES_KEPT + 1);
        let codes: Vec<String> = book.with(|db| db.prepare("SELECT order_id FROM ton_codes ORDER BY order_id")?.query_map([], |row| row.get(0))?.collect()).expect("codes");
        assert_eq!(codes, ["a", "e", "f"]);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_code_is_known_however_a_person_typed_it() {
        for typed in ["ISL-7K2M9Q", "isl-7k2m9q", " Isl 7k2m9q ", "isl7k2m9q", "за дождь: ISL—7K2M9Q!", "ISL-7K2M9Q, спасибо"] {
            assert_eq!(codes_in(typed), ["ISL-7K2M9Q"], "{typed}");
        }
        assert_eq!(codes_in("isl-lOi2m9"), ["ISL-1012M9"], "a letter we do not use is the digit it looks like");
        assert_eq!(codes_in("ISL-7K2M9Q или ISL-4HX8TB"), ["ISL-7K2M9Q", "ISL-4HX8TB"]);
        for other in ["", "ISL-", "ISL-7K2M9", "ISL-7K2M9QX", "ISL-7K2MUU", "ISL-ОЛЕНЬ7", "island", "7K2M9Q", "ISL--7K2M9Q"] {
            assert!(codes_in(other).is_empty(), "{other}");
        }
    }

    #[test]
    fn an_order_asked_for_again_is_the_same_order() {
        let (book, path) = shared("ton-again");
        let ask = |id: &str, price: i64| book.ton_order(&order(id), None, "anya", price, THEN).expect("written");
        let Made::Waits(code, 50) = ask("a", 50) else { panic!("no credit yet") };
        assert_eq!(ask("a", 70), Made::Waits(code.clone(), 50), "with its own code and its own price");
        assert_eq!(book.ton_take(&came("1", THEN + 1, 150, &code), THEN), Some(Taken::Paid("a".to_owned())));
        assert_eq!((ask("a", 50), ask("b", 40), ask("b", 40), book.ton_credit("anya")), (Made::Paid, Made::Paid, Made::Paid, Some(60)), "each is paid for once");
        assert_eq!((book.ton_known("b", "anya", THEN), book.ton_known("c", "anya", THEN)), (Some(Some(Made::Paid)), Some(None)));
        // Refused since, it is told so and not bought again.
        assert_eq!((book.close("b", "back", "NoLand"), ask("b", 40), book.ton_back("b"), ask("b", 40)), (Some(true), Made::Refused("NoLand".to_owned()), Some(true), Made::Refused("NoLand".to_owned())));
        assert_eq!(book.ton_credit("anya"), Some(100));
        let _ = std::fs::remove_file(path);
    }

    /// Cards and powers, in stars and in TON, in one book: each goes the one way, is done once or goes back whole, and is
    /// still so when the book is opened anew.
    #[test]
    fn cards_and_powers_in_stars_and_in_ton_go_one_way_and_each_once() {
        let (book, path) = shared("ton-cards");
        let card = card();
        let of = |id: &str| Order { power: card.id.clone(), stars: card.price, ..order(id) };
        let sent = |id: &str, order: &Order, deed: Option<&Deed>| {
            let Some(Made::Waits(code, 50)) = book.ton_order(order, deed, id, 50, THEN) else { panic!("no credit yet") };
            assert_eq!(book.ton_take(&came(id, THEN + 1, 50, &code), THEN), Some(Taken::Paid(id.to_owned())));
        };
        sent("card", &of("card"), Some(&card));
        sent("late", &of("late"), Some(&card));
        sent("rain", &order("rain"), None);
        assert!(book.make_deed(&of("stars"), &card));
        assert_eq!(book.paid("stars", 7, "c1", i64::from(card.price)), Some(Paid::Fresh));
        assert_eq!((book.deed("card"), book.deed("stars"), book.deed("rain")), (Some(Some(card.clone())), Some(Some(card.clone())), Some(None)), "the card as it was sold, whichever way it was paid for");
        // Asked for again after a lost answer, a card is the same order with the same deed, and no second one is written.
        assert_eq!(book.ton_order(&of("card"), Some(&card), "card", 70, THEN), Some(Made::Paid));

        let (asks, asked) = std::sync::mpsc::channel();
        let hub = Hub::new(asks);
        let (tells, told) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for ask in asked {
                let (order, vetted, reply) = match ask {
                    Ask::Enact { order, vetted, reply, .. } => (order, Some(vetted), reply),
                    Ask::Cast { order, reply, .. } => (order, None, reply),
                    _ => continue,
                };
                let _ = reply.send(if order == "late" { Err("Gone".to_owned()) } else { Ok(()) });
                let _ = tells.send((order, vetted));
            }
        });
        wait(async {
            for _ in 0..2 {
                carry_out(&hub, &book, &mut None).await;
            }
        });
        let mut asked: Vec<(String, Option<bool>)> = told.try_iter().collect();
        asked.sort();
        let once = [("card", Some(false)), ("late", Some(false)), ("rain", None), ("stars", Some(true))].map(|(id, vetted)| (id.to_owned(), vetted));
        assert_eq!(asked, once, "each once, and only the one in TON is judged by the world as it is carried out");
        assert_eq!(why_back(&book, "late", &book.reason("late")), "эта карта уже ушла. На столе новые");
        assert_eq!((book.ton_back("late"), book.ton_credit("late"), book.ton_credit("card")), (Some(true), Some(50), Some(0)), "its price is the donor's again");

        // The deck put away: what comes for a card then is not carried out, and a power is as before.
        assert!(book.set("deck", "off"));
        sent("shut", &of("shut"), Some(&card));
        sent("bloom", &order("bloom"), None);
        wait(carry_out(&hub, &book, &mut None));
        assert_eq!(told.try_iter().map(|(id, _)| id).collect::<Vec<_>>(), ["bloom"]);
        assert_eq!(why_back(&book, "shut", &book.reason("shut")), "живые карты отдыхают. Обычные силы на месте");

        assert_eq!(book.earned(), (u64::from(card.price), 1), "stars alone are earned");
        drop(book);
        let book = Book::open(&path).expect("a book");
        assert_eq!(["card", "stars", "rain", "bloom", "late", "shut"].map(|id| state(&book, id)), ["done", "done", "done", "done", "refunded", "back"]);
        let count = |table: &str| book.with(|db| db.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| row.get::<_, i64>(0)));
        assert_eq!((count("payments"), count("deeds"), count("orders")), (Some(1), Some(4), Some(6)), "a payment of Telegram's is one, and no order is lost or doubled");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_purse_is_found_again_by_its_key_or_moved_by_an_admin() {
        let (book, path) = shared("ton-purse");
        for (code, purse) in [("ISL-7K2M9Q", "phone"), ("ISL-4HX8TB", "desk"), ("ISL-9ZQ3WD", "lost"), ("ISL-000000", "other")] {
            waits(&book, code, purse, 500);
        }
        assert_eq!(book.ton_take(&came("1", THEN + 1, 100, "ISL-7K2M9Q"), THEN), Some(Taken::Credit));
        // No such purse, and nothing is touched; one's own again, and nothing changes.
        assert_eq!((book.ton_join(Some("phone"), "nobody"), book.ton_join(Some("phone"), "phone"), book.ton_credit("phone")), (Some(false), Some(true), Some(100)));
        // The phone is given the desk's key: all it had is there, and so is what comes for its open order.
        assert_eq!((book.ton_join(Some("phone"), "desk"), book.ton_join(None, "desk")), (Some(true), Some(true)));
        assert_eq!(book.ton_take(&came("2", THEN + 2, 400, "ISL-7K2M9Q"), THEN), Some(Taken::Paid("ISL-7K2M9Q".to_owned())));
        assert_eq!((book.close("ISL-7K2M9Q", "back", "NoLand"), book.ton_back("ISL-7K2M9Q")), (Some(true), Some(true)));
        assert_eq!((book.ton_credit("phone"), book.ton_credit("desk")), (Some(0), Some(500)));
        // A key is lost. A little sent from the same wallet under a new code shows whose purse it was.
        assert_eq!(book.ton_take(&came("3", THEN + 3, 70, "ISL-9ZQ3WD"), THEN), Some(Taken::Credit));
        assert_eq!((book.ton_pair("ISL-9ZQ3WD", "ISL-000000"), book.ton_pair("ISL-9ZQ3WD", "ISL-111111")), (Some(Some(Pair { credit: 70, same: false })), Some(None)));
        assert_eq!(book.ton_take(&came("4", THEN + 4, 10, "ISL-000000"), THEN), Some(Taken::Credit));
        assert_eq!(book.ton_pair("ISL-9ZQ3WD", "ISL-000000"), Some(Some(Pair { credit: 70, same: true })));
        let sums = book.ton_sums();
        assert_eq!((book.ton_move("ISL-9ZQ3WD", "ISL-000000"), book.ton_move("ISL-9ZQ3WD", "ISL-000000"), book.ton_move("ISL-111111", "ISL-000000")), (Some(Some(70)), Some(Some(0)), Some(None)), "once, and there is nothing more to move");
        assert_eq!((book.ton_credit("lost"), book.ton_credit("other"), book.ton_sums()), (Some(0), Some(80), sums));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn no_one_address_takes_the_minute_from_the_others() {
        let (book, path) = shared("ton-room");
        let rail = Rail::open(&book, ADDRESS, "", String::new()).expect("a rail");
        let at = |n: u8| Some(IpAddr::from([203, 0, 113, n]));
        let many = |from: Option<IpAddr>, minute: u64| (0..100).filter(|_| rail.room(minute * 60, from)).count();
        assert_eq!((many(at(1), 1), many(at(1), 1), many(at(2), 1)), (6, 0, 6));
        assert_eq!((many(None, 1), many(at(3), 1)), (48, 0), "from wherever they come, only so many in all");
        assert_eq!(many(at(1), 2), 6, "and the next minute is another");
        // Whom the proxies heard, not what the visitor wrote before them.
        let from = |lines: &[&str]| {
            let mut headers = HeaderMap::new();
            for line in lines {
                headers.append("x-forwarded-for", line.parse().expect("a line"));
            }
            from_of(&headers).map(|ip| ip.to_string())
        };
        assert_eq!(from(&["198.51.100.7, 203.0.113.9"]).as_deref(), Some("203.0.113.9"));
        assert_eq!(from(&["203.0.113.9, 172.18.0.1", "127.0.0.1"]).as_deref(), Some("203.0.113.9"));
        assert_eq!(from(&["2001:db8:1:2:3:4:5:6"]).as_deref(), Some("2001:db8:1:2::"));
        assert_eq!((from(&[]), from(&["10.0.0.1"]), from(&["unknown, fd00::1"])), (None, None, None), "told of no one, no one is counted apart");
        // An order is over only once the chain was read past its time.
        rail.heard.store(THEN + LIVES + BEHIND, Ordering::Relaxed);
        assert!(!rail.past(THEN as f64) && rail.past(THEN as f64 - 1.0));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_transfer_the_book_does_not_take_is_not_taken() {
        let (book, path) = shared("ton-failed");
        waits(&book, "ISL-7K2M9Q", "anya", 50);
        sql(&book, "PRAGMA query_only=ON");
        assert_eq!(book.ton_take(&came("1", THEN + 1, 50, "ISL-7K2M9Q"), THEN), None);
        sql(&book, "PRAGMA query_only=OFF");
        // Broken off between the transfer and what it changes, neither is there: the ledger here takes no line.
        sql(&book, "CREATE TRIGGER broken BEFORE INSERT ON ton_ledger BEGIN SELECT RAISE(ABORT, 'no'); END");
        assert_eq!((book.ton_take(&came("1", THEN + 1, 50, "ISL-7K2M9Q"), THEN), book.ton_sums(), state(&book, "ISL-7K2M9Q").as_str()), (None, (0, 0), "new"));
        sql(&book, "DROP TRIGGER broken");
        assert_eq!(book.ton_take(&came("1", THEN + 1, 50, "ISL-7K2M9Q"), THEN), Some(Taken::Paid("ISL-7K2M9Q".to_owned())));
        let _ = std::fs::remove_file(path);
    }

    #[tokio::test]
    async fn a_transfer_laid_into_another_block_counts_once() {
        let (book, path) = shared("ton-reorg");
        let indexer = Indexer::new(vec![told("dropped", THEN + 100, 50, "ISL-7K2M9Q")]).await;
        let rail = indexer.rail(&book);
        assert!(book.set(UPTO, &THEN.to_string()));
        waits(&book, "ISL-7K2M9Q", "anya", 50);
        waits(&book, "ISL-4HX8TB", "vasya", 50);
        // Seen while its block may yet be dropped: not taken, and not passed by.
        rail.read(&book, THEN + 100 + SETTLES - 1).await.expect("read");
        assert_eq!((state(&book, "ISL-7K2M9Q").as_str(), book.ton_sums()), ("new", (0, 0)));
        // Nor is one that is old enough and that the indexer still calls less than final.
        indexer.holds.lock().expect("the chain")[0]["finality"] = json!("confirmed");
        rail.read(&book, THEN + 150).await.expect("read");
        assert_eq!((book.ton_sums(), book.get(UPTO)), ((0, 0), Some(THEN.to_string())));
        // Its block was dropped, and it stands in the next one under another hash: that one alone counts.
        *indexer.holds.lock().expect("the chain") = vec![told("kept", THEN + 105, 50, "ISL-7K2M9Q")];
        rail.read(&book, THEN + 200).await.expect("read");
        assert_eq!((state(&book, "ISL-7K2M9Q").as_str(), book.ton_sums()), ("paid", (50, 0)));
        // One the indexer shows only now, though it was sent before the last one read, is found; and those known
        // are known in whatever order and under whatever spelling of their hash they come.
        let mut known = told("kept", THEN + 105, 50, "ISL-7K2M9Q");
        known["hash"] = json!(known["hash"].as_str().expect("a hash").to_uppercase());
        *indexer.holds.lock().expect("the chain") = vec![known, told("behind", THEN + 90, 50, "ISL-4HX8TB")];
        rail.read(&book, THEN + 210).await.expect("read");
        assert_eq!((state(&book, "ISL-4HX8TB").as_str(), book.ton_sums()), ("paid", (100, 0)));
        let _ = std::fs::remove_file(path);
    }

    #[tokio::test]
    async fn an_indexer_away_for_hours_makes_no_transfer_lost() {
        let (book, path) = shared("ton-away");
        // More than a page of strangers' dust came meanwhile, and a donor's transfer after it.
        let mut chain: Vec<Value> = (0..PAGE as u64 + 20).map(|n| told(&format!("dust{n}"), THEN + 1000 + n, 1, "")).collect();
        chain.push(told("anya", THEN + 1500, 50, "ISL-7K2M9Q"));
        let indexer = Indexer::new(chain).await;
        assert!(book.set(UPTO, &THEN.to_string()));
        waits(&book, "ISL-7K2M9Q", "anya", 50);
        let rail = indexer.rail(&book);
        indexer.down.store(true, Ordering::Relaxed);
        let unread = rail.read(&book, THEN + 9000).await.expect_err("it is down");
        assert_eq!((unread.said.as_str(), unread.wait), ("HTTP 429", Some(7)));
        assert_eq!((rail.fresh(THEN + 9000), book.get(UPTO)), (false, Some(THEN.to_string())), "the place stays where it was");
        indexer.down.store(false, Ordering::Relaxed);
        rail.read(&book, THEN + 9000).await.expect("read");
        assert_eq!((state(&book, "ISL-7K2M9Q").as_str(), book.get(UPTO)), ("paid", Some((THEN + 1500).to_string())), "sent in time, it pays however late it is read");
        assert_eq!(indexer.asked.lock().expect("the asks").last().map(|asked| asked["offset"].clone()), Some(PAGE.to_string()));
        assert_eq!(book.ton_lost(), (Vec::new(), 0), "dust is not shown to the admins");
        // Nothing listens where the indexer should be.
        let nowhere = Rail::open(&book, ADDRESS, "http://127.0.0.1:9/api/v3", String::new()).expect("a rail");
        assert_eq!(nowhere.read(&book, THEN + 9000).await.expect_err("no one is there").said, "network");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn an_indexer_that_refuses_is_asked_ever_more_seldom() {
        assert_eq!([1, 2, 3, 40].map(|failed| rest(failed, false, None).as_secs()), [20, 40, 80, 300]);
        assert_eq!([1, 2, 3, 40].map(|failed| rest(failed, true, None).as_secs()), [20, 40, 60, 60], "but not too seldom while a donor waits");
        assert_eq!((rest(1, true, Some(90)).as_secs(), rest(1, true, Some(1 << 40)).as_secs()), (90, 3600));
    }

    #[test]
    fn the_videos_code_leads_to_the_plain_page_a_part_of_the_time_and_only_with_the_rail_on() {
        let (book, path) = shared("ton-way");
        let _ = Rail::open(&book, ADDRESS, "", String::new()).expect("a rail");
        assert_eq!(way(&book, "https://island.example", 0), None, "no rate yet, nothing to lead to");
        assert!(book.set(RATED, "250"));
        let _ = Rail::open(&book, ADDRESS, "", String::new()).expect("a rail");
        let led = (0..TURN).filter(|now| way(&book, "https://island.example", *now).is_some()).count();
        assert_eq!((led as u64, way(&book, "https://island.example", TURN).as_deref(), way(&book, "", 0)), (SHOWN, Some("https://island.example/#ton"), None));
        // Begun again without an address, the server takes the way off the video too.
        assert!(Rail::open(&book, "", "", String::new()).is_none());
        assert_eq!(way(&book, "https://island.example", 0), None);
        let _ = std::fs::remove_file(path);
    }
}
