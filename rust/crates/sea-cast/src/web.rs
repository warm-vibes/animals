//! The page and the line to the sea, over HTTP.
//!
//!     /                     the page
//!     /assets/<build>/…     the page's own files
//!     /sea                  a websocket: see `play`
//!     /now                  how the sea stands, for whoever only asks
//!     /api/health           whether the sea moves
//!     POST /api/people        one's own sheet of friends and shares, and the hall of the most generous
//!     POST /api/hide, out, settle  to be shown or not, to ask for one's balance, and an admin's word on that
//!     POST /api/cast, order  an invoice for an act, or a gift of it; how an order of mine stands
//!
//! The page names all of these without a leading slash, so the whole can be put under any path of a site that ends
//! with a slash and is taken off before it is asked here.

use crate::clan;
use crate::gate::{Gate, Person, Refusal};
use crate::hub::{Ask, Hub, unix};
use crate::pay::{Book, DEED, Order, why};
use crate::tg::Bot;
use axum::{Json, Router};
use axum::body::Bytes;
use axum::extract::ws::WebSocketUpgrade;
use axum::extract::{DefaultBodyLimit, Path as Route, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use flate2::Compression;
use flate2::write::GzEncoder;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::Write;
use std::path::Path;
use sea_world::deed::Deed;
use sea_world::power::{Power, Refused, Target};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
use tokio::sync::oneshot;

const FOR_EVER: &str = "public, max-age=31536000, immutable";
/// Unpaid invoices a player may hold at once.
const BILLS: u32 = 20;
const ASLEEP: &str = "Вода задремала, попробуй через минуту";
const PAGE: [&str; 15] = ["silt.js", "grove.js", "living.js", "app.js", "app.css", "gl.js", "body.js", "cards.js", "acts.js", "self.js", "editor.js", "people.js", "land.js", "heights.js", "skins.js"];

/// A file as it is and as it is sent: packed once.
pub struct File {
    plain: Bytes,
    packed: Bytes,
}

impl File {
    fn new(plain: Vec<u8>) -> Self {
        let mut packer = GzEncoder::new(Vec::new(), Compression::new(6));
        let packed = packer.write_all(&plain).and_then(|()| packer.finish()).unwrap_or_default();
        Self { plain: plain.into(), packed: packed.into() }
    }
}

pub struct App {
    pub hub: Arc<Hub>,
    pub gate: Gate,
    pub bot: Bot,
    pub book: Arc<Book>,
    admins: Vec<i64>,
    name: OnceLock<String>,
    /// Visitors from the plain web, by the word their page made up, and when each first came.
    pub guests: Mutex<HashMap<String, u64>>,
    index: File,
    files: HashMap<String, (File, &'static str)>,
    build: String,
}

fn kind_of(name: &str) -> &'static str {
    match name.rsplit('.').next() {
        Some("js") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("png") => "image/png",
        Some("webp") => "image/webp",
        Some("jpg") => "image/jpeg",
        Some("woff2") => "font/woff2",
        Some("mp3") => "audio/mpeg",
        _ => "application/octet-stream",
    }
}

impl App {
    /// The server's state, with the page read from `web`. `open` writes the preview's key into the page itself.
    ///
    /// # Errors
    /// When any of the page's files is not there, or the key could break out of the page.
    pub fn new(hub: Arc<Hub>, (book, bot, admins): (Arc<Book>, Bot, Vec<i64>), (key, open): (String, bool), origin: &str, web: &Path) -> Result<Self, String> {
        if !key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
            return Err("web: SEA_DEV_KEY may have only letters, digits, - and _".into());
        }
        let mut read: Vec<(String, Vec<u8>)> = Vec::new();
        for entry in std::fs::read_dir(web.join("assets")).into_iter().flatten().flatten() {
            if let (Some(name), Ok(bytes)) = (entry.file_name().to_str(), std::fs::read(entry.path())) {
                read.push((name.to_owned(), bytes));
            }
        }
        read.sort();
        let absent: Vec<&str> = PAGE.into_iter().filter(|name| !read.iter().any(|(has, bytes)| has == name && !bytes.is_empty())).collect();
        if !absent.is_empty() {
            return Err(format!("web: not in {}: {}", web.join("assets").display(), absent.join(", ")));
        }
        let page = std::fs::read_to_string(web.join("index.html")).map_err(|e| format!("web: {}: {e}", web.join("index.html").display()))?;
        // Under a name that changes with them, so that a new version is asked for at once.
        let hash = read.iter().fold(Sha256::new(), |hash, (_, bytes)| hash.chain_update(bytes));
        let build = hex::encode(&hash.finalize()[..6]);
        let page = page.replace("{assets}", &format!("assets/{build}")).replace("{origin}", origin).replace("{dev}", if open { &key } else { "" });
        let files = read.into_iter().map(|(name, bytes)| (name.clone(), (File::new(bytes), kind_of(&name)))).collect();
        let gate = Gate::new(key).with(bot.clone(), admins.clone());
        Ok(Self { hub, gate, bot, book, admins, name: OnceLock::new(), guests: Mutex::default(), index: File::new(page.into_bytes()), files, build })
    }

    /// Says a word to somebody, on a task of its own.
    fn tell(&self, uid: i64, text: String) {
        if !self.bot.off() && uid > 0 {
            let bot = self.bot.clone();
            tokio::spawn(async move { bot.call("sendMessage", json!({"chat_id": uid, "text": text}), 10).await });
        }
    }

    fn tell_admins(&self, text: String) {
        self.admins.iter().for_each(|admin| self.tell(*admin, text.clone()));
    }

    /// The bot's name, once it is known: the way in from anywhere outside Telegram.
    #[must_use]
    pub fn named(&self) -> Option<String> {
        if self.name.get().is_none()
            && !self.bot.off()
            && let Some(name) = self.book.get("bot").filter(|name| !name.is_empty())
        {
            let _ = self.name.set(name);
        }
        self.name.get().cloned()
    }
}

/// A file, packed for whoever can unpack it.
fn send(file: &File, kind: &'static str, cache: &'static str, headers: &HeaderMap) -> Response {
    let takes = headers.get(header::ACCEPT_ENCODING).and_then(|v| v.to_str().ok()).is_some_and(|v| v.contains("gzip"));
    let common = [(header::CONTENT_TYPE, kind), (header::CACHE_CONTROL, cache), (header::VARY, "accept-encoding"), (header::X_CONTENT_TYPE_OPTIONS, "nosniff")];
    if takes && !file.packed.is_empty() {
        (common, [(header::CONTENT_ENCODING, "gzip")], file.packed.clone()).into_response()
    } else {
        (common, file.plain.clone()).into_response()
    }
}

fn say(status: StatusCode, error: &str) -> Response {
    (status, [(header::CACHE_CONTROL, "no-store")], Json(json!({"error": error}))).into_response()
}

fn done(body: Value) -> Response {
    ([(header::CACHE_CONTROL, "no-store")], Json(body)).into_response()
}

fn missing() -> Response {
    (StatusCode::NOT_FOUND, [(header::CACHE_CONTROL, "no-store")], "{}").into_response()
}

async fn index(State(app): State<Arc<App>>, headers: HeaderMap) -> Response {
    send(&app.index, "text/html; charset=utf-8", "no-cache", &headers)
}

async fn asset(State(app): State<Arc<App>>, Route((build, name)): Route<(String, String)>, headers: HeaderMap) -> Response {
    // Another build's page that asked here would get this build's file, and a cache would keep it under that address.
    if build != app.build {
        return missing();
    }
    app.files.get(&name).map_or_else(missing, |(file, kind)| send(file, kind, FOR_EVER, &headers))
}

async fn now(State(app): State<Arc<App>>) -> Response {
    ([(header::CONTENT_TYPE, "application/json"), (header::CACHE_CONTROL, "public, max-age=1")], app.hub.world().to_string()).into_response()
}

async fn health(State(app): State<Arc<App>>) -> Response {
    let age = app.hub.now.read().map_or(f64::MAX, |now| unix() as f64 - now.at).min(1e6);
    let status = if age < 30.0 { StatusCode::OK } else { StatusCode::SERVICE_UNAVAILABLE };
    (status, format!("{{\"ok\":{},\"sea_age\":{age}}}", age < 30.0)).into_response()
}

async fn sea(State(app): State<Arc<App>>, up: WebSocketUpgrade) -> Response {
    up.max_message_size(8 * 1024).on_upgrade(move |line| crate::play::play(app, line))
}

/// What is asked of the book, away from the threads that answer pages: a book may have to be waited for.
async fn aside<T: Send + 'static>(app: &Arc<App>, ask: impl FnOnce(&Book) -> T + Send + 'static) -> Option<T> {
    let book = app.book.clone();
    tokio::task::spawn_blocking(move || ask(&book)).await.ok()
}

/// Asks the sea, and waits for it a little: none when it says nothing.
async fn asked<T>(app: &Arc<App>, ask: impl FnOnce(oneshot::Sender<T>) -> Ask) -> Option<T> {
    let (reply, answer) = oneshot::channel();
    app.hub.send(ask(reply));
    tokio::time::timeout(Duration::from_secs(3), answer).await.ok()?.ok()
}

/// Something that may be sold just now: as the order keeps it, as the invoice says it, and whether it may be had
/// for one of a player's free acts.
struct Ware {
    power: String,
    deed: Option<Deed>,
    stars: u32,
    label: String,
    note: String,
    free: bool,
    target: Target,
}

/// What a page asks for, once the sea has said that it can be done now: a power, a living card so strong, or a stake.
async fn ware(app: &Arc<App>, who: i64, body: &Value) -> Result<Ware, Response> {
    let no = |refused: Option<Refused>| refused.map_or_else(|| say(StatusCode::SERVICE_UNAVAILABLE, ASLEEP), |refused| say(StatusCode::CONFLICT, refused.words()));
    if let Some(id) = body["card"].as_str().filter(|id| id.len() < 24) {
        let few = |key: &str| body[key].as_u64().and_then(|n| u32::try_from(n).ok()).unwrap_or(1);
        let (id, strength, stars) = (id.to_owned(), u8::try_from(few("strength")).unwrap_or(0), few("stars"));
        let deed = match asked(app, |reply| Ask::Card { id, who, strength, stars, reply }).await {
            Some(Ok(deed)) => deed,
            refused => return Err(no(refused.and_then(Result::err))),
        };
        let note = if deed.side.is_some() { "Ставка в споре. Больше звёзд: сбудется большое. Меньше: эта сторона получит малое".to_owned() } else { format!("{}. {}", deed.reason, deed.note()) };
        return Ok(Ware { power: DEED.to_owned(), stars: deed.stars(), label: deed.name.chars().take(32).collect(), note: note.chars().take(250).collect(), free: deed.own && deed.strength == 1, deed: Some(deed), target: Target { who, n: 0 } });
    }
    let Some(power) = body["power"].as_str().and_then(Power::of) else { return Err(say(StatusCode::BAD_REQUEST, "Такой силы нет")) };
    let target = Target { who, n: body["n"].as_u64().and_then(|n| u8::try_from(n).ok()).unwrap_or(0) };
    match asked(app, |reply| Ask::Fits { power, target, reply }).await {
        Some(Ok(())) => {}
        refused => return Err(no(refused.and_then(Result::err))),
    }
    let (_, note, hope) = power.words();
    Ok(Ware { power: power.id().to_owned(), deed: None, stars: power.price(target), label: power.title(target), note: format!("{note}. {hope}"), free: power.own() && !matches!(power, Power::Return | Power::Skin), target })
}

/// Sells a power or a card, or takes it as a gift of whoever may give. The price, what it does and whose it is are
/// written into the order before the invoice is made, and are what is carried out.
async fn cast(app: &Arc<App>, person: Person, body: &Value) -> Response {
    let Ware { power, deed, stars, label, note, free, target } = match ware(app, person.id, body).await {
        Ok(ware) => ware,
        Err(said) => return said,
    };
    let mut gift = person.dev || person.admin && body["gift"] == json!(true);
    // What only helps oneself may be had for nothing now and then; what turns the water over is paid for.
    if !gift && free && body["gift"] == json!(true) {
        if asked(app, |reply| Ask::Spend { who: person.id, reply }).await != Some(true) {
            return say(StatusCode::CONFLICT, "Подарки кончились: новый даёт каждая вторая ступень и четыре минуты жизни");
        }
        gift = true;
    }
    let own = !gift && body["balance"] == json!(true);
    if !gift && !own && app.bot.off() {
        return say(StatusCode::CONFLICT, "Пока здесь ничего не продаётся");
    }
    let uid = person.id;
    let id = hex::encode(&Sha256::digest(format!("{uid}{}{:?}{power}", unix(), std::time::Instant::now()))[..8]);
    let order = Order { id: id.clone(), uid, name: person.name, username: person.username, power, target: Some(target), deed, stars, gift, charge: None };
    if own {
        return match aside(app, move |book| book.spend(&order)).await.flatten() {
            Some(true) => done(json!({"ok": true, "order": id, "balance": true})),
            Some(false) => say(StatusCode::CONFLICT, "На счету столько нет. Зови друзей: с их оплат идёт твоя доля"),
            None => say(StatusCode::SERVICE_UNAVAILABLE, ASLEEP),
        };
    }
    let written = aside(app, move |book| {
        if !gift && book.held(uid)? >= BILLS {
            return Some(false);
        }
        book.write(&order).then_some(true)
    });
    match written.await.flatten() {
        Some(true) if gift => return done(json!({"ok": true, "order": id, "gift": true})),
        Some(true) => {}
        Some(false) => return say(StatusCode::TOO_MANY_REQUESTS, "Слишком много неоплаченных счетов. Попробуй через полчаса"),
        None => return say(StatusCode::SERVICE_UNAVAILABLE, ASLEEP),
    }
    let invoice = json!({"title": label, "description": note, "payload": id, "currency": "XTR", "prices": [{"label": label, "amount": stars}]});
    match app.bot.call("createInvoiceLink", invoice, 20).await {
        Ok(Value::String(link)) => done(json!({"ok": true, "order": id, "link": link})),
        refused => {
            eprintln!("invoice: {}", refused.err().unwrap_or_else(|| "no link".to_owned()));
            say(StatusCode::BAD_GATEWAY, "Telegram не ответил, попробуй ещё раз")
        }
    }
}

/// How an order of the viewer's own stands: `wait`, `done`, or `back` with why.
async fn order(app: &Arc<App>, person: &Person, body: &Value) -> Response {
    let (id, uid) = (body["id"].as_str().unwrap_or_default().to_owned(), person.id);
    let standing = aside(app, move |book| book.standing(&id, uid)).await.flatten();
    let Some((state, reason)) = standing else { return missing() };
    done(match state.as_str() {
        "done" => json!({"state": "done"}),
        "back" | "refunded" => json!({"state": "back", "why": why(&reason)}),
        _ => json!({"state": "wait"}),
    })
}

/// The sheet of friends and shares, and the hall: the hall is anybody's to see.
async fn people(app: &Arc<App>, person: Option<Person>) -> Response {
    let told = aside(app, move |book| {
        let mut me = person.as_ref().and_then(|p| book.account(p.id)).unwrap_or_default();
        if let Some(link) = me["code"].as_str().and_then(|code| crate::voice::own_link(book, code)) {
            (me["share"], me["link"]) = (json!(clan::hand_on(&link, crate::voice::CALL)), json!(link));
        }
        json!({"me": me, "hall": book.hall(), "asks": person.filter(|p| p.admin).map(|_| book.asked_out())})
    });
    told.await.map_or_else(|| say(StatusCode::SERVICE_UNAVAILABLE, ASLEEP), done)
}

async fn hide(app: &Arc<App>, person: &Person, body: &Value) -> Response {
    let (uid, hidden) = (person.id, body["on"] == json!(true));
    let Some(face) = aside(app, move |book| book.hide(uid, hidden)).await.flatten() else { return say(StatusCode::SERVICE_UNAVAILABLE, ASLEEP) };
    app.hub.send(Ask::Face { who: uid, name: face.name.clone(), status: face.status });
    done(json!({"hidden": face.hidden, "name": face.name, "status": face.status}))
}

/// Asks for a balance to be paid out. The server writes that down and tells the admins, and never sends anything.
async fn out(app: &Arc<App>, person: &Person) -> Response {
    let uid = person.id;
    match aside(app, move |book| book.ask_out(uid)).await.flatten() {
        Some(Some(stars)) => {
            app.tell_admins(format!("Просят вывести {stars} ⭐: {} ({uid}). Решить можно в игре, «Друзья».", person.name));
            done(json!({"ok": true, "stars": stars}))
        }
        Some(None) => say(StatusCode::CONFLICT, "Вывести можно от 100 звёзд и по одной заявке за раз"),
        None => say(StatusCode::SERVICE_UNAVAILABLE, ASLEEP),
    }
}

async fn settle(app: &Arc<App>, person: &Person, body: &Value) -> Response {
    if !person.admin {
        return missing();
    }
    let (id, paid, admin) = (body["id"].as_i64().unwrap_or(0), body["paid"] == json!(true), person.id);
    let Some((uid, stars)) = aside(app, move |book| book.settle_out(id, paid, admin)).await.flatten() else { return say(StatusCode::CONFLICT, "Эта заявка уже решена") };
    println!("payout {id}: {stars} stars of {uid}, {} by {admin}", if paid { "paid by hand" } else { "declined" });
    app.tell(uid, if paid { format!("Заявка на {stars} ⭐ выплачена.") } else { format!("Заявку на {stars} ⭐ отклонили, звёзды снова на твоём счету.") });
    done(json!({"ok": true}))
}

/// What a player asks for by name.
async fn ask(State(app): State<Arc<App>>, Route(what): Route<String>, Json(body): Json<Value>) -> Response {
    if !matches!(what.as_str(), "cast" | "order" | "people" | "hide" | "out" | "settle") {
        return missing();
    }
    if what == "people" {
        let person = app.gate.known(body["init"].as_str().unwrap_or_default(), unix());
        return people(&app, person).await;
    }
    let person = match app.gate.person(body["init"].as_str().unwrap_or_default(), &what, unix()) {
        Ok(person) => person,
        Err(Refusal::Hurry) => return say(StatusCode::TOO_MANY_REQUESTS, "Чуть медленнее"),
        Err(Refusal::Stranger) => return say(StatusCode::UNAUTHORIZED, "Это можно в Telegram"),
    };
    match what.as_str() {
        "cast" => cast(&app, person, &body).await,
        "hide" => hide(&app, &person, &body).await,
        "out" => out(&app, &person).await,
        "settle" => settle(&app, &person, &body).await,
        _ => order(&app, &person, &body).await,
    }
}

/// The acts as the page shows them; none when nobody could ask for them.
pub fn menu(app: &App) -> Vec<Value> {
    let open = app.gate.preview() || !app.bot.off();
    let shown = |p: &Power| json!({"id": p.id(), "label": p.words().0, "note": p.words().1, "hope": p.words().2, "own": p.own(), "of": p.of_place(), "stars": p.stars()});
    Power::ALL.iter().filter(|_| open).map(shown).collect()
}

pub fn routes(app: Arc<App>) -> Router {
    Router::new()
        .route("/", get(index))
        .route("/now", get(now))
        .route("/sea", get(sea))
        .route("/assets/{build}/{name}", get(asset))
        .route("/api/health", get(health))
        .route("/api/{what}", post(ask))
        .layer(DefaultBodyLimit::max(8 * 1024))
        .with_state(app)
}
