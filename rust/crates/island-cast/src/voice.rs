//! What the bot says to one viewer: the answers to its words, a meal given by a button, and the letters about their
//! own animal, all day and by the rules of `nudge`. Payments wait for nothing here.

use crate::clan::{self, HIDDEN};
use crate::faces::renamed;
use crate::hub::{Ask, Hub, unix};
use crate::nudge::{self, Told};
use crate::pay::Book;
use crate::tg::Bot;
use crate::wards::Tale;
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::oneshot;

/// What the button «Покормить» sends back, and seconds from one free meal to the next.
pub const FEED: &str = "feed";
pub const MEAL: u64 = 3 * 3600;
const HUSH: &str = "/quiet: больше не писать. /loud: писать снова.";
pub const CALL: &str = "Заходи на живой остров: спаси его или сожги дотла!";

/// Something that happened to a viewer's own animal, and the place of the page it is seen at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct News {
    pub kind: &'static str,
    pub text: String,
    pub thing: String,
}

/// Takes up how somebody is shown now, everywhere at once; what has been told already is told anew without the name.
pub fn hide(hub: &Hub, book: &Book, uid: i64, hidden: bool) -> Option<clan::Face> {
    let was = book.face(uid)?;
    let face = book.hide(uid, hidden)?;
    hub.faces.look(book, uid);
    if face.hidden && !was.hidden
        && let Ok(mut annals) = hub.annals.write()
    {
        annals.iter_mut().for_each(|note| {
            renamed(&mut note.text, &was.titled(), HIDDEN);
            renamed(&mut note.text, &was.name, HIDDEN);
        });
    }
    hub.praise(book);
    Some(face)
}

/// The link of somebody's own, by which their friends come; none before the bot is known.
#[must_use]
pub fn own_link(book: &Book, code: &str) -> Option<String> {
    book.door().map(|door| format!("{door}r_{code}"))
}

/// The answer to a word of the bot's own, but for those about money; none when it is no such word.
pub fn answer(hub: &Hub, book: &Book, uid: i64, text: &str) -> Option<Value> {
    let say = |text: &str| Some(json!({"chat_id": uid, "text": text}));
    match text.split([' ', '@']).next().unwrap_or_default() {
        word @ ("/quiet" | "/loud" | "/push") => match (book.hush(uid, word == "/quiet"), word == "/quiet") {
            (false, _) => say("Не получилось, попробуй ещё раз"),
            (true, true) => say("Больше не пишу. Передумаешь: /loud"),
            // Not promised while the letters go to no one.
            (true, false) if !on(book) && !crate::push::on(book) => say("Запомнил! Как только письма начнутся, напишу, как дела у твоего зверя."),
            (true, false) => say("Снова буду рассказывать, как дела у твоего зверя. Надоест: /quiet"),
        },
        word @ ("/hide" | "/show") => match hide(hub, book, uid, word == "/hide") {
            None => say("Не получилось, попробуй ещё раз"),
            Some(face) if face.hidden => say(&format!("Теперь ты везде «{HIDDEN}». Вернуть имя: /show")),
            Some(face) => say(&format!("Теперь тебя видят так: {}. Спрятаться: /hide", face.titled())),
        },
        "/friends" => {
            let Some(me) = book.account(uid) else { return say("Сначала загляни на остров") };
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

/// Feeds a viewer's own animal for nothing, once in three hours: its name, or in how many seconds that may be; none
/// when they have no living animal, and then nothing is counted. May wait for the world and the book.
pub async fn feed(hub: &Hub, book: &Arc<Book>, uid: i64) -> Option<Result<String, u64>> {
    let (kept, now) = (book.clone(), unix());
    // The meal is taken before it is given: two presses at once must not make two.
    let taken = tokio::task::spawn_blocking(move || {
        kept.retold(uid, |told| {
            told.missed = 0;
            let left = (told.fed + MEAL).saturating_sub(now);
            if left > 0 {
                return Err(left);
            }
            Ok(std::mem::replace(&mut told.fed, now))
        })
    });
    let before = match taken.await.ok().flatten()? {
        Ok(before) => before,
        Err(left) => return Some(Err(left)),
    };
    let (reply, answer) = oneshot::channel();
    hub.send(Ask::Feed { viewer: format!("tg:{uid}"), reply });
    match tokio::time::timeout(Duration::from_secs(3), answer).await {
        Ok(Ok(Some(name))) => Some(Ok(name)),
        // The world dropped it or has no such animal: the meal is still there. One it may yet give is counted.
        Ok(_) => {
            let kept = book.clone();
            let _ = tokio::task::spawn_blocking(move || kept.retold(uid, |told| told.fed = before)).await;
            None
        }
        Err(_) => None,
    }
}

/// A button under a letter was pressed: the meal is given, and Telegram told at once what came of it.
pub async fn pressed(hub: Arc<Hub>, book: Arc<Book>, bot: Bot, query: Value) {
    let (Some(uid), Some(id)) = (query["from"]["id"].as_i64(), query["id"].as_str()) else { return };
    let text = match feed(&hub, &book, uid).await {
        Some(Ok(name)) => format!("{name}: сыт и доволен! Следующий обед через 3 часа"),
        Some(Err(left)) => format!("Ещё не проголодался. Обед через {} ч {} мин", left.div_ceil(60) / 60, left.div_ceil(60) % 60),
        None => "Сейчас кормить некого. Загляни на остров и выбери зверя".to_owned(),
    };
    if let Err(said) = bot.call("answerCallbackQuery", json!({"callback_query_id": id, "text": text, "show_alert": true}), 5).await {
        eprintln!("bot: answerCallbackQuery: {said}");
    }
}

/// The news of a viewer's animal since they were last written to, the weightiest first. All of it is so.
pub fn news_of(tale: &Tale, told: &Told, away: u64, now: u64) -> Vec<News> {
    let name = &tale.name;
    let same = told.mark[0] == tale.id;
    let born = tale.young.saturating_sub(if told.mark == [0; 3] { tale.young } else { told.mark[1] });
    let she = |hers: &'static str, his: &'static str| tale.she(hers, his);
    // Another wording each half an hour, and not the same for every animal.
    let turn = (now / 1800) as usize + tale.id as usize;
    let mut all = Vec::new();
    let mut say = |kind, words: [String; 3]| {
        let thing = if tale.alive { format!("a_{}_{}", tale.world, tale.id) } else { "me".to_owned() };
        all.push(News { kind, thing, text: words.into_iter().nth(turn % 3).unwrap_or_default() });
    };
    if !tale.alive {
        if told.mark != [tale.id, tale.young, u32::MAX] {
            let end = crate::push::end_of(tale);
            say("ended", [format!("{end}. Острову нужен твой новый зверь."), format!("Грустная весть. {end}. Выберешь, кого опекать дальше?"), format!("{end}. Но на острове есть кому о тебе мечтать.")]);
        }
        return all;
    }
    if tale.hunted {
        say("hunter", [format!("Прямо сейчас {name} спасается от хищника!"), format!("{name} бежит со всех ног: хищник рядом. Успеешь помочь?"), format!("Тревога! За {name} погоня.")]);
    }
    if tale.sick || tale.weak {
        let how = if tale.sick { she("заболела", "заболел") } else { she("совсем ослабла", "совсем ослаб") };
        say("weak", [format!("{name} {how}. Загляни скорее!"), format!("Плохо дело: {name} {how}. Одна кормёжка уже поможет."), format!("{name} {how} и ждёт тебя.")]);
    }
    if told.mark != [0; 3] && !same && tale.heirs > told.mark[2] {
        say("heir", [format!("Твой род ведёт новый зверь: {name}. Познакомишься?"), format!("Смена поколений! Теперь за старшего {name}."), format!("{name} теперь под твоей опекой и осматривается.")]);
    }
    if born > 0 {
        say("born", [format!("Пополнение! Детёнышей у {name}: +{born}."), format!("У {name} праздник: родились детёныши, {born}. Глянь на них!"), format!("Род растёт: новых детёнышей {born}. {name} гордится.")]);
    }
    let meal = told.fed + MEAL <= now;
    if tale.hungry && meal {
        say("hungry", [format!("{name} {} и смотрит на тебя. Покормишь? Это даром.", she("проголодалась", "проголодался")), format!("В животе у {name} урчит на весь остров. Есть бесплатный обед!"), format!("{name} ищет еду. Одна кнопка, и {} {}.", she("она", "он"), she("сыта", "сыт"))]);
    }
    if tale.young >= 10 {
        say("famous", [format!("{name} из знаменитого рода: детёнышей уже {}!", tale.young), format!("О твоём роде шепчется весь остров: {} детёнышей.", tale.young), format!("{name} важничает: в роду уже {} детёнышей.", tale.young)]);
    }
    if meal {
        say("meal", [format!("Кормёжка снова бесплатна. {name} уже {} место у миски.", she("заняла", "занял")), format!("Обед для {name} готов, осталось подать. Даром!"), format!("{name} бродит кругами: пора подкрепиться, угощение бесплатное.")]);
    }
    if away >= 86_400 {
        say("away", [format!("{name} скучает: дней без тебя уже {}.", away / 86_400), format!("Давно не виделись! {name} всё ещё узнаёт твои шаги."), format!("Остров меняется, а {name} ждёт. Заглянешь на минутку?")]);
    }
    all
}

/// The letter due to somebody now, and noted as written; none when there is none.
pub fn letter(book: &Book, origin: &str, uid: i64, tale: &Tale, now: u64) -> Option<Value> {
    let (told, last) = book.with(|db| Ok((Book::told(db, uid)?, db.query_row("SELECT last FROM people WHERE uid=?1", [uid], |row| row.get::<_, f64>(0))? as u64)))?;
    let news = news_of(tale, &told, now.saturating_sub(last), now);
    let kinds: Vec<&str> = news.iter().map(|news| news.kind).collect();
    let (n, first) = book.nudge(uid, &kinds, now)?;
    let news = &news[n];
    book.retold(uid, |told| told.mark = [tale.id, tale.young, if tale.alive { tale.heirs } else { u32::MAX }]);
    let text = if first { format!("{}\n\n{HUSH}", news.text) } else { news.text.clone() };
    let open = json!({"text": "Открыть", "web_app": {"url": format!("{origin}/?s=dm-{}", news.thing)}});
    let keys = if tale.alive { json!([[{"text": "Покормить", "callback_data": FEED}, open]]) } else { json!([[open]]) };
    Some(json!({"chat_id": uid, "text": text, "reply_markup": {"inline_keyboard": keys}}))
}

/// Sends the letters that are due, one a second, for good. The admins turn them off by `nudges` = 0 in the book.
pub async fn write_home(hub: Arc<Hub>, book: Arc<Book>, bot: Bot, origin: String) {
    loop {
        tokio::time::sleep(Duration::from_secs(30)).await;
        hub.praise(&book);
        // Of a world that is silent or has just died nothing true can be said.
        let lives = hub.now.read().is_ok_and(|now| !now.ended && unix() as f64 - now.at < 20.0);
        if !lives || !on(&book) {
            continue;
        }
        let all = hub.wards.lock().map(|wards| wards.all()).unwrap_or_default();
        let from = Instant::now();
        for (uid, tale) in all {
            // News older than a minute may be true no more: what comes after is told anew.
            if hub.stop.load(std::sync::atomic::Ordering::Relaxed) || from.elapsed() > Duration::from_secs(60) {
                break;
            }
            let (kept, origin) = (book.clone(), origin.clone());
            let Ok(Some(body)) = tokio::task::spawn_blocking(move || letter(&kept, &origin, uid, &tale, unix())).await else { continue };
            if let Err(said) = bot.call("sendMessage", body, 10).await {
                eprintln!("letter to {uid}: {said}");
                if nudge::gone(&said) {
                    book.may_write(uid, false);
                }
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    }
}

/// Whether the letters of the day go out; the evening one is for when they do not.
#[must_use]
pub fn on(book: &Book) -> bool {
    book.get("nudges").as_deref() != Some("0")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::people::Seen;
    use island_core::Kind;

    #[test]
    fn a_letter_is_true_never_the_same_twice_and_leads_to_the_animal() {
        let path = std::env::temp_dir().join(format!("voice-{}", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let book = Book::open(&path).unwrap();
        let noon = 20_000 * 86_400 + 9 * 3600;
        let mut tale = Tale { id: 3, world: 1, kind: Kind::Deer, name: "Ласка".to_owned(), female: true, alive: true, cause: None, ended: false, young: 2, heirs: 0, hungry: true, sick: false, weak: false, hunted: false, moment: None };
        book.seen(&Seen { uid: 7, name: "Аня", start: None, writes: true, tz: None, opened: true });
        assert!(letter(&book, "https://i.example", 7, &tale, noon).is_none(), "was here a moment ago by the book");
        let away = |at: u64| book.with(|db| db.execute("UPDATE people SET last=?1", [at as f64])).unwrap();
        away(noon - 7200);
        let first = letter(&book, "https://i.example", 7, &tale, noon).unwrap();
        assert!(first["text"].as_str().unwrap().contains("Ласка") && first["text"].as_str().unwrap().contains("/quiet"));
        assert_eq!(first["reply_markup"]["inline_keyboard"][0][1]["web_app"]["url"], json!("https://i.example/?s=dm-a_1_3"));
        assert_eq!(first["reply_markup"]["inline_keyboard"][0][0]["callback_data"], json!(FEED));
        assert!(letter(&book, "", 7, &tale, noon + 60).is_none());
        tale.young = 5;
        let told = book.with(|db| Book::told(db, 7)).unwrap();
        let kinds = |tale: &Tale, told: &Told| news_of(tale, told, 0, noon + 9000).iter().map(|n| n.kind).collect::<Vec<_>>();
        assert_eq!((told.last.as_str(), kinds(&tale, &told)), ("hungry", vec!["born", "hungry", "meal"]));
        book.hush(7, true);
        assert!(letter(&book, "", 7, &tale, noon + 9000).is_none(), "asked for silence");
        book.hush(7, false);
        assert!(letter(&book, "", 7, &tale, noon + 9000).is_some());
        // An animal that died is told of once, and no meal is offered to it.
        tale.alive = false;
        assert!(letter(&book, "", 7, &tale, noon + 18_000).unwrap()["reply_markup"]["inline_keyboard"][0].as_array().unwrap().len() == 1);
        assert!(letter(&book, "", 7, &tale, noon + 27_000).is_none());
        let _ = std::fs::remove_file(&path);
    }
}
