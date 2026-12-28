//! What the bot says of its own accord: posts to the channel and evening letters to viewers. Each is a row of the
//! book from the moment it is thought of, and one task sends them one after another, so that nothing else the bot
//! does ever waits for it. Answers to a viewer's own word and to a payment's question do not go by here.
//!
//! A letter is written down as going before Telegram is asked. Should the server fall, or no answer come, no one
//! knows whether it arrived, and it is not sent again: a word lost is better than a word said twice. What Telegram
//! plainly did not take is tried again, later and later, until its time is past.

use crate::hub::{unix, Hub};
use crate::pay::{retry_after, Book};
use crate::tg::Bot;
use crate::{herald, push};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const TABLE: &str = "CREATE TABLE IF NOT EXISTS outbox (id INTEGER PRIMARY KEY AUTOINCREMENT, key TEXT NOT NULL UNIQUE, sort TEXT NOT NULL, chat INTEGER NOT NULL,
         text TEXT NOT NULL, button TEXT NOT NULL, link TEXT NOT NULL, photo TEXT NOT NULL, made REAL NOT NULL, due REAL NOT NULL, until REAL NOT NULL,
         tries INTEGER NOT NULL DEFAULT 0, state TEXT NOT NULL DEFAULT 'wait', message INTEGER, said TEXT NOT NULL DEFAULT '');
     CREATE INDEX IF NOT EXISTS outbox_state ON outbox (state, due);";

/// A moment of the island for the channel; its post that stays at the top; a letter to a viewer about their own
/// animal; a word to an admin.
pub const MOMENT: &str = "moment";
pub const PIN: &str = "pin";
pub const EVENING: &str = "evening";
pub const NOTE: &str = "note";

/// Between two letters: Telegram takes about thirty a second from a bot, and answers to viewers need theirs.
const PACE: Duration = Duration::from_millis(70);
const IDLE: Duration = Duration::from_secs(1);
/// The first wait before a letter not taken is tried again, doubled each time up to the last, in seconds.
const AGAIN: (u64, u64) = (5, 600);
/// How long a picture may be on its way, and a word alone.
const WAITS: (u64, u64) = (60, 20);
/// Seconds rows are kept after they were made: the channel's, whose numbers are in its links, and the letters.
const KEPT: (u64, u64) = (30 * 86_400, 2 * 86_400);

/// Something to say, as whoever thought of it hands it over.
#[derive(Debug, Clone, Default)]
pub struct Letter {
    /// What it is, in a word of its own: the same is never written down twice.
    pub key: String,
    pub sort: &'static str,
    pub chat: i64,
    pub text: String,
    /// The word on its button. A channel's button opens the island by `link`, where `{id}` is the post's number.
    pub button: &'static str,
    pub link: &'static str,
    /// What the link leads to within, after a dash: «-e_<world>_<news>» or «-a_<world>_<animal>»; empty for the island as it is.
    pub to: String,
    /// Its picture's name in the folder of pictures; empty for none.
    pub photo: String,
    /// When it is no longer worth saying, in seconds since 1970.
    pub until: u64,
}

/// A letter whose turn has come.
#[derive(Debug, Clone)]
struct Row {
    id: i64,
    sort: String,
    chat: i64,
    text: String,
    button: String,
    link: String,
    photo: String,
    until: f64,
    tries: u32,
}

/// The folder the pictures wait in.
#[must_use]
pub fn pictures(data: &Path) -> PathBuf {
    data.join("cards")
}

/// Writes a letter down; false when the same is there already.
pub fn put(db: &Connection, letter: &Letter, now: u64) -> rusqlite::Result<bool> {
    db.execute(
        "INSERT OR IGNORE INTO outbox (key, sort, chat, text, button, link, photo, made, due, until) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?8,?9)",
        params![letter.key, letter.sort, letter.chat, letter.text, letter.button, format!("{}{}", letter.link, letter.to), letter.photo, now as f64, letter.until as f64],
    )
    .map(|rows| rows == 1)
}

impl Book {
    /// A letter to be sent. False when it was not written: the same is there already, or the book takes no writes.
    pub fn post(&self, letter: &Letter) -> bool {
        self.with(|db| put(db, letter, unix())).unwrap_or(false)
    }

    /// Whether a letter under this key was ever written down, whatever became of it.
    pub fn posted(&self, key: &str) -> bool {
        self.with(|db| db.query_row("SELECT 1 FROM outbox WHERE key=?1", [key], |_| Ok(())).optional()).flatten().is_some()
    }

    /// The letters of a sort made after `since` and not given up: their keys, and when each was made. None when
    /// the book could not be read, which is not "none sent".
    pub fn lately(&self, sort: &str, since: u64) -> Option<Vec<(String, u64)>> {
        self.with(|db| {
            db.prepare("SELECT key, made FROM outbox WHERE sort=?1 AND made > ?2 AND state <> 'dropped' ORDER BY made, id")?
                .query_map(params![sort, since as f64], |row| Ok((row.get(0)?, row.get::<_, f64>(1)? as u64)))?
                .collect()
        })
    }

    fn next_letter(&self, now: u64) -> Option<Row> {
        self.with(|db| {
            db.query_row(
                "SELECT id, sort, chat, text, button, link, photo, until, tries FROM outbox WHERE state='wait' AND due <= ?1 ORDER BY sort = 'evening', due, id LIMIT 1",
                [now as f64],
                |row| Ok(Row { id: row.get(0)?, sort: row.get(1)?, chat: row.get(2)?, text: row.get(3)?, button: row.get(4)?, link: row.get(5)?, photo: row.get(6)?, until: row.get(7)?, tries: row.get(8)? }),
            )
            .optional()
        })
        .flatten()
    }

    /// Notes what becomes of a letter. For an evening one the disk is not waited for: they go by the hundred, and a
    /// machine that loses power at that moment costs a viewer the same letter twice, no more.
    fn mark<T>(&self, row: &Row, f: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> Option<T> {
        if row.sort == EVENING { self.lightly(f) } else { self.with(f) }
    }

    /// Where a letter now stands, with what Telegram said of it. False when that could not be written.
    fn stands(&self, row: &Row, state: &str, said: &str) -> bool {
        self.mark(row, |db| db.execute("UPDATE outbox SET state=?1, said=?2 WHERE id=?3", params![state, said, row.id])).is_some()
    }

    fn try_later(&self, row: &Row, due: u64, tries: u32, said: &str) {
        self.mark(row, |db| db.execute("UPDATE outbox SET state='wait', due=?1, tries=?2, said=?3, photo=?4 WHERE id=?5", params![due as f64, tries, said, row.photo, row.id]));
    }

    /// Gives up every letter of this sort that still waits: it is turned off, or its chat is shut.
    pub fn give_up_waiting(&self, sort: &str, why: &str) {
        self.with(|db| db.execute("UPDATE outbox SET state='dropped', said=?1 WHERE sort=?2 AND state='wait'", [why, sort]));
    }

    /// Lets today's post at the top be made again: one given up stands in the way of the next no more, and with
    /// `sent` neither does one that went out.
    pub fn pin_anew(&self, sent: bool) {
        self.with(|db| db.execute("DELETE FROM outbox WHERE sort=?1 AND (state='dropped' OR ?2 AND state='sent')", params![PIN, sent]));
    }

    /// After a start: a letter that was on its way when the last server ended may have arrived. And rows too old to
    /// matter go.
    fn tidy(&self, now: u64) {
        let ago = |seconds: u64| now.saturating_sub(seconds) as f64;
        self.with(|db| {
            db.execute("UPDATE outbox SET state='unsure' WHERE state='going'", [])?;
            db.execute("DELETE FROM outbox WHERE state <> 'wait' AND made < CASE sort WHEN 'evening' THEN ?1 ELSE ?2 END", [ago(KEPT.1), ago(KEPT.0)])
        });
    }

    fn pictures_waiting(&self) -> Option<HashSet<String>> {
        self.with(|db| db.prepare("SELECT photo FROM outbox WHERE state='wait' AND photo <> ''")?.query_map([], |row| row.get(0))?.collect())
    }
}

/// What a refusal of Telegram's means for a letter.
#[derive(Debug, PartialEq, Eq)]
enum Verdict {
    /// The bot is to be silent for so many seconds, with everyone.
    Rest(u64),
    /// Not taken, and may be another time.
    Again,
    /// No word came back: it may have arrived.
    Unsure,
    /// This chat takes nothing from the bot any more.
    Shut,
    /// This letter will never be taken as it is.
    Bad,
}

fn verdict(said: &str) -> Verdict {
    let has = |words: &[&str]| words.iter().any(|word| said.contains(word));
    if let Some(seconds) = retry_after(said) {
        Verdict::Rest(seconds)
    } else if said == "timeout" {
        Verdict::Unsure
    } else if matches!(said, "network" | "not json") || has(&["Internal Server Error", "Bad Gateway", "Gateway Timeout"]) {
        Verdict::Again
    } else if has(&["Forbidden", "chat not found", "not enough rights", "need administrator rights", "CHAT_WRITE_FORBIDDEN", "PEER_ID_INVALID"]) {
        Verdict::Shut
    } else {
        Verdict::Bad
    }
}

/// The one who carries the letters.
pub struct Carrier {
    book: Arc<Book>,
    bot: Bot,
    origin: String,
    pictures: PathBuf,
    /// Telegram asked for silence until then.
    rest: Option<Instant>,
}

impl Carrier {
    #[must_use]
    pub fn new(book: Arc<Book>, bot: Bot, origin: &str, data: &Path) -> Self {
        Self { book, bot, origin: origin.to_owned(), pictures: pictures(data), rest: None }
    }

    /// Why a letter is not to go out after all.
    fn unfit(&self, row: &Row, now: u64) -> Option<&'static str> {
        if now as f64 > row.until {
            return Some("late");
        }
        match row.sort.as_str() {
            MOMENT | PIN if herald::open(&self.book).is_none_or(|channel| channel.id != row.chat) => Some("off"),
            // Between the choice and the turn the viewer may have come by, or asked for silence.
            EVENING if !push::on(&self.book) || !self.book.may_call(row.chat, now) => Some("off"),
            _ => None,
        }
    }

    fn drop_picture(&self, row: &Row) {
        if !row.photo.is_empty() {
            let _ = std::fs::remove_file(self.pictures.join(&row.photo));
        }
    }

    /// Sends the next letter whose time has come; false when there is none, or nothing may be sent just now.
    pub async fn carry(&mut self) -> bool {
        if self.rest.is_some_and(|until| Instant::now() < until) {
            return false;
        }
        let now = unix();
        let Some(mut row) = self.book.next_letter(now) else { return false };
        if let Some(why) = self.unfit(&row, now) {
            self.drop_picture(&row);
            return self.book.stands(&row, "dropped", why);
        }
        if !self.book.stands(&row, "going", "") {
            return false;   // the book takes no writes: a letter it cannot remember is not sent
        }
        let said = match self.send(&row).await {
            Ok(message) => {
                self.drop_picture(&row);
                self.book.mark(&row, |db| db.execute("UPDATE outbox SET state='sent', message=?1 WHERE id=?2", params![message, row.id]));
                return true;
            }
            Err(said) => said,
        };
        let verdict = verdict(&said);
        match verdict {
            Verdict::Rest(seconds) => {
                self.rest = Some(Instant::now() + Duration::from_secs(seconds));
                self.book.try_later(&row, now + seconds, row.tries, &said);
            }
            Verdict::Again => self.book.try_later(&row, now + (AGAIN.0 << row.tries.min(8)).min(AGAIN.1), row.tries + 1, &said),
            // A picture Telegram does not like is no reason to say nothing.
            Verdict::Bad if row.sort == MOMENT && !row.photo.is_empty() => {
                self.drop_picture(&row);
                row.photo.clear();
                self.book.try_later(&row, now, row.tries + 1, &said);
            }
            Verdict::Unsure => {
                self.drop_picture(&row);
                self.book.stands(&row, "unsure", &said);
            }
            Verdict::Shut | Verdict::Bad => {
                self.drop_picture(&row);
                self.book.stands(&row, "dropped", &said);
            }
        }
        if verdict == Verdict::Shut {
            match row.sort.as_str() {
                MOMENT | PIN => herald::shut(&self.book, &said),
                EVENING => self.book.may_write(row.chat, false),
                _ => {}
            }
        }
        if row.sort != EVENING || matches!(verdict, Verdict::Rest(_) | Verdict::Bad) {
            eprintln!("outbox: {} {}: {said}", row.sort, row.id);
        }
        true
    }

    fn markup(&self, row: &Row) -> Value {
        if row.sort == EVENING {
            return json!({"inline_keyboard": [[{"text": row.button, "web_app": {"url": format!("{}/?s={}", self.origin, if row.link.is_empty() { "dm" } else { &row.link })}}, {"text": "Тише", "callback_data": push::HUSH}]]});
        }
        let link = format!("{}{}", self.book.door().unwrap_or_default(), row.link.replace("{id}", &row.id.to_string()));
        json!({"inline_keyboard": [[{"text": row.button, "url": link}]]})
    }

    /// One call to Telegram: the number of the message it made, when it made one.
    async fn send(&self, row: &Row) -> Result<Option<i64>, String> {
        let mut body = json!({"chat_id": row.chat});
        if !row.button.is_empty() {
            body["reply_markup"] = self.markup(row);
        }
        let picture = if row.photo.is_empty() { None } else { tokio::fs::read(self.pictures.join(&row.photo)).await.ok() };
        if row.sort == PIN {
            return self.pin(row, body, picture.ok_or("its picture is gone")?).await;
        }
        let made = if let Some(picture) = picture {
            body["caption"] = json!(row.text);
            self.bot.upload("sendPhoto", &body, picture, WAITS.0).await?
        } else {
            body["text"] = json!(row.text);
            self.bot.call("sendMessage", body, WAITS.1).await?
        };
        Ok(made["message_id"].as_i64())
    }

    /// The post at the top of the channel: the one there is told anew, or a new one is made and put there.
    async fn pin(&self, row: &Row, mut body: Value, picture: Vec<u8>) -> Result<Option<i64>, String> {
        if let Some(message) = herald::pinned(&self.book, row.chat) {
            let mut change = body.clone();
            change["message_id"] = json!(message);
            change["media"] = json!({"type": "photo", "media": "attach://photo", "caption": row.text});
            let told = match self.bot.upload("editMessageMedia", &change, picture.clone(), WAITS.0).await {
                Ok(_) => true,
                Err(said) if said.contains("not modified") => true,
                // An admin took it away: another is made.
                Err(said) if ["message to edit not found", "can't be edited", "MESSAGE_ID_INVALID"].iter().any(|word| said.contains(word)) => false,
                Err(said) => return Err(said),
            };
            if told {
                // Not put at the top when it was made, it is tried again each time it is told anew.
                if !herald::loose(&self.book).is_empty() {
                    self.fasten(row.chat, message).await;
                }
                return Ok(Some(message));
            }
        }
        body["caption"] = json!(row.text);
        body["disable_notification"] = json!(true);
        let made = self.bot.upload("sendPhoto", &body, picture, WAITS.0).await?["message_id"].as_i64();
        if let Some(message) = made {
            herald::pin_is(&self.book, row.chat, message);
            self.fasten(row.chat, message).await;
        }
        Ok(made)
    }

    /// Puts a post at the top of its channel. Refused, the post stands all the same, and the admins read why.
    async fn fasten(&self, chat: i64, message: i64) {
        let said = self.bot.call("pinChatMessage", json!({"chat_id": chat, "message_id": message, "disable_notification": true}), WAITS.1).await.err().unwrap_or_default();
        if !said.is_empty() {
            eprintln!("outbox: the channel's post is made and could not be pinned: {said}");
        }
        herald::loose_is(&self.book, &said);
    }
}

/// Carries the letters for as long as the server runs.
pub async fn run(hub: Arc<Hub>, mut carrier: Carrier) {
    carrier.book.tidy(unix());
    // Pictures no letter waits for: of a server that fell between drawing one and sending it.
    if let Some(waiting) = carrier.book.pictures_waiting() {
        for file in std::fs::read_dir(&carrier.pictures).into_iter().flatten().flatten() {
            if !file.file_name().to_str().is_some_and(|name| waiting.contains(name)) {
                let _ = std::fs::remove_file(file.path());
            }
        }
    }
    let mut tidied = Instant::now();
    // A server that is stopping sends nothing new: the letter would be cut off half way.
    while !hub.stop.load(Ordering::Relaxed) {
        let pause = if carrier.carry().await { PACE } else { IDLE };
        tokio::time::sleep(pause).await;
        if tidied.elapsed() > Duration::from_secs(3600) {
            tidied = Instant::now();
            // Nothing is on its way here, so only old rows are touched.
            carrier.book.tidy(unix());
        }
    }
    std::future::pending().await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pay::tests::{shared, wait, Telegram};
    use std::sync::atomic::AtomicUsize;

    const CHANNEL: i64 = -1001;

    /// A book whose channel is open, and a folder for pictures; both gone with `clean`.
    fn ready(name: &str) -> (Arc<Book>, PathBuf, PathBuf) {
        let (book, path) = shared(&format!("outbox-{name}"));
        herald::hook(&book, CHANNEL, "Остров");
        assert!(book.set("door", "https://t.me/island_bot?startapp=") && herald::switch(&book, true));
        let data = path.with_extension("data");
        std::fs::create_dir_all(pictures(&data)).expect("a folder");
        (book, path, data)
    }

    fn clean(path: &Path, data: &Path) {
        let _ = std::fs::remove_file(path);
        let _ = std::fs::remove_dir_all(data);
    }

    fn moment(key: &str) -> Letter {
        Letter { key: key.to_owned(), sort: MOMENT, chat: CHANNEL, text: "Золотой век!".to_owned(), button: "Смотреть", link: "ch_{id}", until: unix() + 1800, ..Letter::default() }
    }

    fn row(book: &Book, id: i64) -> (String, u32, u64) {
        book.with(|db| db.query_row("SELECT state, tries, due FROM outbox WHERE id=?1", [id], |row| Ok((row.get(0)?, row.get(1)?, row.get::<_, f64>(2)? as u64)))).expect("a letter")
    }

    fn hurry(book: &Book) {
        book.with(|db| db.execute("UPDATE outbox SET due=0", [])).expect("sql");
    }

    #[test]
    fn a_letter_is_written_once_and_sent_once() {
        let (book, path, data) = ready("once");
        assert!(book.post(&moment("golden:1")) && !book.post(&moment("golden:1")), "the same is not written twice");
        wait(async {
            let telegram = Telegram::new(|_, _| Ok(json!({"message_id": 77}))).await;
            let mut carrier = Carrier::new(book.clone(), telegram.bot.clone(), "https://island.example", &data);
            assert!(carrier.carry().await && !carrier.carry().await);
            let sent = telegram.sent("sendMessage");
            assert_eq!(sent, [json!({"chat_id": CHANNEL, "text": "Золотой век!", "reply_markup": {"inline_keyboard": [[{"text": "Смотреть", "url": "https://t.me/island_bot?startapp=ch_1"}]]}})]);
            assert!(!book.post(&moment("golden:1")), "nor when it was sent long ago");
            // The server fell with one on its way: it may have arrived, and is not said again.
            assert!(book.post(&moment("hell:1")));
            book.with(|db| db.execute("UPDATE outbox SET state='going' WHERE key='hell:1'", [])).expect("sql");
            book.tidy(unix());
            assert!(!carrier.carry().await);
            assert_eq!(telegram.sent("sendMessage").len(), 1);
            // No answer at all is the same.
            let silent = Telegram::new(|_, _| Err("timeout".to_owned())).await;
            assert!(book.post(&moment("hell:2")));
            carrier.bot = silent.bot.clone();
            assert!(carrier.carry().await && !carrier.carry().await);
            assert_eq!(silent.sent("sendMessage").len(), 1);
        });
        clean(&path, &data);
    }

    #[test]
    fn what_was_not_taken_is_tried_later_and_later_until_it_is_old() {
        let (book, path, data) = ready("again");
        assert!(book.post(&moment("a")));
        wait(async {
            let telegram = Telegram::new(|_, _| Err("Internal Server Error".to_owned())).await;
            let mut carrier = Carrier::new(book.clone(), telegram.bot.clone(), "", &data);
            for (tries, later) in [(1, 5), (2, 10), (3, 20)] {
                assert!(carrier.carry().await);
                let (state, tried, due) = row(&book, 1);
                assert_eq!((state.as_str(), tried), ("wait", tries));
                assert!((later - 1..=later + 3).contains(&due.saturating_sub(unix())), "{later}: {due}");
                assert!(!carrier.carry().await, "not before its time");
                hurry(&book);
            }
            book.with(|db| db.execute("UPDATE outbox SET tries=60", [])).expect("sql");
            assert!(carrier.carry().await);
            assert!(row(&book, 1).2 <= unix() + AGAIN.1, "never later than that");
            book.with(|db| db.execute("UPDATE outbox SET until=1, due=0", [])).expect("sql");
            assert!(carrier.carry().await);
            assert_eq!((row(&book, 1).0.as_str(), telegram.sent("sendMessage").len()), ("dropped", 4));
        });
        clean(&path, &data);
    }

    #[test]
    fn told_to_wait_the_bot_is_silent_with_everyone() {
        let (book, path, data) = ready("rest");
        assert!(book.post(&moment("a")) && book.post(&moment("b")));
        wait(async {
            let calls = AtomicUsize::new(0);
            let telegram = Telegram::new(move |_, _| if calls.fetch_add(1, Ordering::Relaxed) == 0 { Err("Too Many Requests: retry after 2".to_owned()) } else { Ok(json!({"message_id": 1})) }).await;
            let mut carrier = Carrier::new(book.clone(), telegram.bot.clone(), "", &data);
            assert!(carrier.carry().await);
            assert_eq!((row(&book, 1).0.as_str(), row(&book, 1).1), ("wait", 0), "being asked to wait is no try of the letter's");
            assert!(!carrier.carry().await, "the other waits too");
            assert_eq!(telegram.sent("sendMessage").len(), 1);
            tokio::time::sleep(Duration::from_millis(2100)).await;
            hurry(&book);
            assert!(carrier.carry().await && carrier.carry().await && !carrier.carry().await);
            assert_eq!(telegram.sent("sendMessage").len(), 3);
        });
        clean(&path, &data);
    }

    #[test]
    fn a_picture_goes_with_its_post_and_without_one_the_post_still_goes() {
        let (book, path, data) = ready("picture");
        let file = pictures(&data).join("a.png");
        wait(async {
            let telegram = Telegram::new(|method, _| if method == "sendPhoto" { Err("Bad Request: IMAGE_PROCESS_FAILED".to_owned()) } else { Ok(json!({"message_id": 5})) }).await;
            let mut carrier = Carrier::new(book.clone(), telegram.bot.clone(), "", &data);
            std::fs::write(&file, b"\x89PNG and the rest").expect("a file");
            assert!(book.post(&Letter { photo: "a.png".to_owned(), ..moment("a") }));
            assert!(carrier.carry().await);
            let form = telegram.sent("sendPhoto")[0]["form"].as_str().unwrap_or_default().to_owned();
            for part in ["name=\"chat_id\"\r\n\r\n-1001\r\n", "name=\"caption\"\r\n\r\nЗолотой век!\r\n", "name=\"photo\"; filename=\"photo.png\"", "PNG and the rest\r\n--", "startapp=ch_1"] {
                assert!(form.contains(part), "{part}: {form}");
            }
            assert!(!file.exists(), "it is not kept once it is of no use");
            assert!(carrier.carry().await);
            assert_eq!((telegram.sent("sendMessage").len(), row(&book, 1).0.as_str()), (1, "sent"));
        });
        clean(&path, &data);
    }

    #[test]
    fn a_shut_channel_is_let_be_and_a_viewer_who_blocked_the_bot_is_not_written_to() {
        let (book, path, data) = ready("shut");
        assert!(book.post(&moment("a")) && book.post(&moment("b")));
        wait(async {
            let telegram = Telegram::new(|_, _| Err("Forbidden: bot is not a member of the channel chat".to_owned())).await;
            let mut carrier = Carrier::new(book.clone(), telegram.bot.clone(), "", &data);
            assert!(carrier.carry().await && !carrier.carry().await, "the rest of its posts are given up");
            assert_eq!(telegram.sent("sendMessage").len(), 1);
            assert!(herald::open(&book).is_none() && herald::trouble(&book).contains("not a member"));
            // Turned on again by an admin, it is tried again.
            assert!(herald::switch(&book, true) && herald::open(&book).is_some());
        });
        clean(&path, &data);
    }

    #[test]
    fn the_post_at_the_top_is_told_anew_and_made_again_when_it_is_gone() {
        let (book, path, data) = ready("pin");
        let pin = |key: &str| {
            std::fs::write(pictures(&data).join("p.png"), b"png").expect("a file");
            assert!(book.post(&Letter { photo: "p.png".to_owned(), sort: PIN, link: "ch_pin", ..moment(key) }));
        };
        wait(async {
            let gone = Arc::new(std::sync::atomic::AtomicBool::new(false));
            let is_gone = gone.clone();
            let made = AtomicUsize::new(40);
            let telegram = Telegram::new(move |method, _| match method {
                "editMessageMedia" if is_gone.load(Ordering::Relaxed) => Err("Bad Request: message to edit not found".to_owned()),
                "sendPhoto" => Ok(json!({"message_id": made.fetch_add(1, Ordering::Relaxed)})),
                _ => Ok(json!(true)),
            })
            .await;
            let mut carrier = Carrier::new(book.clone(), telegram.bot.clone(), "", &data);
            pin("pin:1");
            assert!(carrier.carry().await);
            assert_eq!(telegram.sent("pinChatMessage")[0]["message_id"], json!(40));
            pin("pin:2");
            assert!(carrier.carry().await);
            assert_eq!((telegram.sent("editMessageMedia").len(), telegram.sent("sendPhoto").len()), (1, 1), "the same post, told anew");
            assert!(telegram.sent("editMessageMedia")[0]["form"].as_str().is_some_and(|form| form.contains("name=\"message_id\"\r\n\r\n40\r\n") && form.contains("attach://photo")));
            gone.store(true, Ordering::Relaxed);
            pin("pin:3");
            assert!(carrier.carry().await);
            assert_eq!((telegram.sent("pinChatMessage").len(), herald::pinned(&book, CHANNEL)), (2, Some(41)));
        });
        clean(&path, &data);
    }

    #[test]
    fn a_right_given_later_puts_the_post_at_the_top_the_same_day() {
        let (book, path, data) = ready("rights");
        let pin = |key: &str| {
            std::fs::write(pictures(&data).join("p.png"), b"png").expect("a file");
            book.post(&Letter { photo: "p.png".to_owned(), sort: PIN, link: "ch_pin", ..moment(key) })
        };
        wait(async {
            // First the bot may not post, then it may post and not pin, then it may do both.
            let rights = Arc::new(AtomicUsize::new(0));
            let has = rights.clone();
            let telegram = Telegram::new(move |method, _| match (method, has.load(Ordering::Relaxed)) {
                (_, 0) => Err("Bad Request: need administrator rights in the channel chat".to_owned()),
                ("pinChatMessage", 1) => Err("Bad Request: not enough rights to manage pinned messages in the chat".to_owned()),
                ("sendPhoto", _) => Ok(json!({"message_id": 40})),
                _ => Ok(json!(true)),
            })
            .await;
            let mut carrier = Carrier::new(book.clone(), telegram.bot.clone(), "", &data);
            assert!(pin("pin:1") && carrier.carry().await);
            assert!(!herald::trouble(&book).is_empty() && !pin("pin:1"));
            rights.store(1, Ordering::Relaxed);
            assert!(herald::switch(&book, true) && !book.posted("pin:1"), "given up, it is not in the way of the next");
            assert!(pin("pin:1") && carrier.carry().await);
            assert!(herald::trouble(&book).is_empty() && herald::loose(&book).contains("not enough rights") && herald::open(&book).is_some(), "it stands, and why it is not at the top is told");
            // Telegram tells the bot of the right as the admin gives it.
            rights.store(2, Ordering::Relaxed);
            assert!(herald::hook(&book, CHANNEL, "Остров") && pin("pin:1") && carrier.carry().await);
            assert_eq!((herald::loose(&book).as_str(), telegram.sent("pinChatMessage").len(), telegram.sent("sendPhoto").len()), ("", 2, 2), "the same post, now at the top");
            assert!(herald::switch(&book, true) && !pin("pin:1"), "all is well: it is not told twice a day");
        });
        clean(&path, &data);
    }

    #[test]
    fn telegrams_words_are_read_for_what_they_mean() {
        for (said, meant) in [
            ("Too Many Requests: retry after 35", Verdict::Rest(35)),
            ("network", Verdict::Again),
            ("Bad Gateway", Verdict::Again),
            ("timeout", Verdict::Unsure),
            ("Forbidden: bot was blocked by the user", Verdict::Shut),
            ("Bad Request: need administrator rights in the channel chat", Verdict::Shut),
            ("Bad Request: chat not found", Verdict::Shut),
            ("Bad Request: message text is empty", Verdict::Bad),
        ] {
            assert_eq!(verdict(said), meant, "{said}");
        }
    }
}
