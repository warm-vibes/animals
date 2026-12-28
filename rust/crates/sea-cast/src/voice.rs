//! What the bot says to one person: the answers to its words, a meal given by a button, and the letters about their
//! own creature. Nothing here is waited for by payments.

use crate::clan::{self, HIDDEN};
use crate::hub::{Ask, Hub, unix};
use crate::nudge;
use crate::pay::Book;
use crate::tg::Bot;
use sea_world::people::{Fed, News};
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::oneshot;

/// What the button «Покормить» sends back.
pub const FEED: &str = "feed";
const HUSH: &str = "/quiet: больше не писать. /loud: писать снова.";

/// The page's address, opened at a place of it.
#[must_use]
pub fn at(origin: &str, link: &str) -> String {
    if link.is_empty() { format!("{origin}/") } else { format!("{origin}/?s={link}") }
}

/// Shows somebody to all as the book has them now.
pub fn show(hub: &Hub, book: &Book, uid: i64) {
    if let Some(face) = book.face(uid) {
        hub.send(Ask::Face { who: uid, name: face.name, status: face.status });
    }
}

/// The link of somebody's own, by which their friends come; none before the bot is known.
#[must_use]
pub fn own_link(book: &Book, code: &str) -> Option<String> {
    book.get("door").filter(|door| !door.is_empty()).map(|door| format!("{door}r_{code}"))
}

pub const CALL: &str = "Заходи ко мне в лагуну: вырасти из нити в чудище!";

/// The answer to a word of the bot's own, but for those about money; none when it is no such word.
pub fn answer(hub: &Hub, book: &Book, uid: i64, text: &str) -> Option<Value> {
    let say = |text: &str| Some(json!({"chat_id": uid, "text": text}));
    match text.split([' ', '@']).next().unwrap_or_default() {
        "/quiet" => {
            hub.play(sea_world::Ask::Quiet { who: uid, quiet: true });
            say("Больше не пишу. Передумаешь: /loud")
        }
        "/loud" => {
            hub.play(sea_world::Ask::Quiet { who: uid, quiet: false });
            say("Снова буду рассказывать, как дела у твоего существа. Надоест: /quiet")
        }
        word @ ("/hide" | "/show") => {
            let Some(face) = book.hide(uid, word == "/hide") else { return say("Не получилось, попробуй ещё раз") };
            hub.send(Ask::Face { who: uid, name: face.name.clone(), status: face.status });
            if face.hidden { say(&format!("Теперь ты везде «{HIDDEN}». Вернуть имя: /show")) } else { say(&format!("Теперь тебя видят так: {}. Спрятаться: /hide", face.titled())) }
        }
        "/friends" => {
            let Some(me) = book.account(uid) else { return say("Сначала загляни в игру") };
            let Some(link) = me["code"].as_str().and_then(|code| own_link(book, code)) else { return say("Ссылка ещё готовится, спроси через минуту") };
            let n = |key: &str| me[key].as_i64().unwrap_or(0);
            let text = format!(
                "Твоя ссылка:\n{link}\n\nС каждой оплаты друга тебе {}%, друзей друга {}%, и ещё круг дальше {}%. Навсегда.\n\nПришли: {}, {} и {}. На счету {} ⭐, заработано {} ⭐.",
                clan::SHARES[0], clan::SHARES[1], clan::SHARES[2], me["invited"][0], me["invited"][1], me["invited"][2], clan::said(n("has").max(0)), clan::said(n("earned"))
            );
            Some(json!({"chat_id": uid, "text": text, "link_preview_options": {"is_disabled": true}, "reply_markup": {"inline_keyboard": [[{"text": "Позвать", "url": clan::hand_on(&link, CALL)}]]}}))
        }
        _ => None,
    }
}

/// How long to wait, in words.
fn wait(seconds: u64) -> String {
    let minutes = seconds.div_ceil(60);
    if minutes >= 60 { format!("{} ч {} мин", minutes / 60, minutes % 60) } else { format!("{minutes} мин") }
}

fn fed(said: Option<Result<Fed, u64>>) -> String {
    match said {
        Some(Ok(Fed { name, much, left: 0 })) => format!("{name} сыт: +{much}. Хватает на новую ступень!"),
        Some(Ok(Fed { name, much, left })) => format!("{name} сыт: +{much}. До новой ступени {left}. Следующий обед через 3 часа"),
        Some(Err(seconds)) => format!("Ещё не проголодался. Обед через {}", wait(seconds)),
        None => "Вода задремала, попробуй через минуту".to_owned(),
    }
}

/// A button under a letter was pressed: the meal is given, and Telegram told at once what came of it.
pub async fn pressed(hub: Arc<Hub>, book: Arc<Book>, bot: Bot, query: Value) {
    let (Some(uid), Some(id)) = (query["from"]["id"].as_i64(), query["id"].as_str()) else { return };
    let mut body = json!({"callback_query_id": id});
    if query["data"] == FEED {
        let (reply, answer) = oneshot::channel();
        hub.send(Ask::Feed { who: uid, reply });
        let said = tokio::time::timeout(Duration::from_secs(3), answer).await.ok().and_then(Result::ok);
        (body["text"], body["show_alert"]) = (json!(fed(said)), json!(true));
        let _ = tokio::task::spawn_blocking(move || book.pressed(uid)).await;
    }
    if let Err(said) = bot.call("answerCallbackQuery", body, 5).await {
        eprintln!("bot: answerCallbackQuery: {said}");
    }
}

/// The letter due to somebody now out of their news, and noted as written; none when there is none.
pub fn letter(book: &Book, origin: &str, uid: i64, news: &[News], now: u64) -> Option<Value> {
    let kinds: Vec<&str> = news.iter().map(|news| news.kind).collect();
    let (n, first) = book.nudge(uid, &kinds, now)?;
    let text = if first { format!("{}\n\n{HUSH}", news[n].text) } else { news[n].text.clone() };
    let open = json!({"text": "Открыть", "web_app": {"url": at(origin, &format!("bot-{}", news[n].thing))}});
    Some(json!({"chat_id": uid, "text": text, "reply_markup": {"inline_keyboard": [[{"text": "Покормить", "callback_data": FEED}, open]]}}))
}

/// Sends the letters that are due, one a second, for good. One that cannot be sent is not sent again; whoever has
/// shut the bot is written to no more.
pub async fn write_home(hub: Arc<Hub>, book: Arc<Book>, bot: Bot, origin: String) {
    loop {
        tokio::time::sleep(Duration::from_secs(1)).await;
        let next = hub.letters.lock().map(|mut all| std::mem::take(&mut *all)).unwrap_or_default();
        let from = Instant::now();
        for (uid, news) in next {
            if hub.stopping() {
                return;
            }
            // News older than a minute may be true no more: what comes after is told anew.
            if from.elapsed() > Duration::from_secs(60) {
                break;
            }
            let (kept, origin) = (book.clone(), origin.clone());
            let Ok(Some(body)) = tokio::task::spawn_blocking(move || letter(&kept, &origin, uid, &news, unix())).await else { continue };
            hub.send(Ask::Wrote { who: uid });
            if let Err(said) = bot.call("sendMessage", body, 10).await {
                eprintln!("letter to {uid}: {said}");
                if nudge::gone(&said) {
                    book.writes(uid, false);
                }
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    }
}
