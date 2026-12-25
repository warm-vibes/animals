//! The page, the feed and what viewers ask, over HTTP.
//!
//!     /                         the page, also the bot's Mini App
//!     /live/<n>/beat.json       two seconds of the world; /live/<n>/<x>_<y>.json one sector of it. Never changed.
//!     /now                      the world's numbers, the vote, the menu; made anew every second
//!     /tv/live.m3u8             the world as video, made while someone watches
//!     /art/…  /assets/<build>/… the game's pictures and the page's own files
//!     POST /api/…               a vote, a cheer, a ward, an invoice; for admins a gift and the stream addresses

use crate::art;
use crate::hub::{unix, Ask, Hub};
use crate::pay::{Book, Order};
use crate::tg::{Bot, Person};
use axum::body::Bytes;
use axum::extract::{Path as Route, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use island_core::Kind;
use island_world::Power;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, RwLock};
use tokio::sync::oneshot;

/// Who a preview's key lets in: nobody Telegram knows, and an admin there.
const DEV: i64 = -1;
const FOR_EVER: &str = "public, max-age=31536000, immutable";

pub struct App {
    pub hub: Arc<Hub>,
    pub book: Arc<Book>,
    pub bot: Bot,
    pub admins: HashSet<i64>,
    /// A key for trying the page with no Telegram, on a private preview only: `DEV_KEY`; empty, there is none.
    pub dev: String,
    pub data: PathBuf,
    /// The page's files and the game's pictures by their address, each with its kind.
    files: HashMap<String, (Vec<u8>, &'static str)>,
    index: Vec<u8>,
    build: String,
    /// The picture for a link's preview, drawn from the world now and then.
    pub preview: RwLock<Vec<u8>>,
    last: Mutex<HashMap<i64, u64>>,
}

fn kind_of(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()) {
        Some("js") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("wasm") => "application/wasm",
        Some("png") => "image/png",
        Some("svg") => "image/svg+xml",
        Some("json") => "application/json",
        _ => "application/octet-stream",
    }
}

fn read_all(folder: &Path, under: &str, into: &mut HashMap<String, (Vec<u8>, &'static str)>) {
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if let (true, Some(name), Ok(bytes)) = (path.is_file(), path.file_name().and_then(|n| n.to_str()), std::fs::read(&path)) {
            into.insert(format!("{under}{name}"), (bytes, kind_of(&path)));
        }
    }
}

impl App {
    /// The server's state, with the page's files read from `<game>/rust/web` and the pictures from the game.
    #[must_use]
    pub fn new(hub: Arc<Hub>, book: Arc<Book>, bot: Bot, admins: HashSet<i64>, origin: String, data: PathBuf, game: &Path) -> Self {
        let mut files = HashMap::new();
        let web = game.join("rust/web");
        read_all(&web.join("assets"), "assets/", &mut files);
        read_all(&game.join("assets/sprites"), "art/", &mut files);
        if let Ok(bytes) = std::fs::read(game.join("assets/tiles/props_atlas.png")) {
            files.insert("art/props_atlas.png".to_owned(), (bytes, "image/png"));
        }
        // The page's own files under a name that changes with them: a new version is asked for at once.
        let mut hash = Sha256::new();
        let mut names: Vec<&String> = files.keys().filter(|k| k.starts_with("assets/")).collect();
        names.sort();
        for name in names {
            hash.update(&files[name].0);
        }
        let build = hex::encode(&hash.finalize()[..6]);
        let index = String::from_utf8_lossy(&std::fs::read(web.join("index.html")).unwrap_or_default())
            .replace("/assets/", &format!("/assets/{build}/"))
            .replace("{origin}", &origin)
            .into_bytes();
        Self { hub, book, bot, admins, dev: String::new(), data, files, index, build, preview: RwLock::new(Vec::new()), last: Mutex::new(HashMap::new()) }
    }

    /// Who is asking, if Telegram vouches for them and they are not asking too often.
    fn person(&self, body: &Value) -> Result<Person, Response> {
        let init = body["init"].as_str().unwrap_or_default();
        let person = match init.strip_prefix("dev:") {
            Some(key) if !self.dev.is_empty() && Sha256::digest(key) == Sha256::digest(&self.dev) => Person { id: DEV, name: "Разработчик".to_owned() },
            _ => self.bot.person(init, unix()).ok_or_else(|| say(StatusCode::UNAUTHORIZED, "Открой остров в Telegram"))?,
        };
        let now = unix();
        let mut last = self.last.lock().map_err(|_| say(StatusCode::SERVICE_UNAVAILABLE, "Минуту"))?;
        if last.len() > 50_000 {
            last.retain(|_, at| now - *at < 60);
        }
        if last.insert(person.id, now) == Some(now) {
            return Err(say(StatusCode::TOO_MANY_REQUESTS, "Чуть медленнее"));
        }
        Ok(person)
    }
}

fn bytes(body: Vec<u8>, kind: &'static str, cache: &'static str) -> Response {
    ([(header::CONTENT_TYPE, kind), (header::CACHE_CONTROL, cache), (header::X_CONTENT_TYPE_OPTIONS, "nosniff")], body).into_response()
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

async fn index(State(app): State<Arc<App>>) -> Response {
    bytes(app.index.clone(), "text/html; charset=utf-8", "no-cache")
}

async fn file(State(app): State<Arc<App>>, Route(path): Route<String>, under: &'static str) -> Response {
    // An asset comes under its build's number; a picture under its own name.
    let name = if under == "assets/" { path.split_once('/').map_or(path.as_str(), |(_, name)| name) } else { path.as_str() };
    let versioned = under == "assets/" && path.starts_with(&app.build);
    app.files.get(&format!("{under}{name}")).map_or_else(missing, |(body, kind)| bytes(body.clone(), kind, if versioned { FOR_EVER } else { "public, max-age=600" }))
}

async fn live(State(app): State<Arc<App>>, Route((n, name)): Route<(u64, String)>) -> Response {
    let Some(stretch) = app.hub.stretch(n) else { return missing() };
    if name == "beat.json" {
        return bytes(stretch.beat_json.clone(), "application/json", FOR_EVER);
    }
    let sector = name.strip_suffix(".json").and_then(|s| s.split_once('_')).and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?)));
    sector.and_then(|s| stretch.patch_json.get(&s)).map_or_else(missing, |body| bytes(body.clone(), "application/json", FOR_EVER))
}

async fn now(State(app): State<Arc<App>>) -> Response {
    let Ok(state) = app.hub.now.read().map(|now| now.clone()) else { return missing() };
    let mut body = serde_json::to_value(&state).unwrap_or_default();
    body["live"] = json!(unix() as f64 - state.at < 15.0);
    body["bot"] = json!(app.book.get("bot").unwrap_or_default());
    body["watching"] = json!(app.hub.here(""));
    body["tv"] = json!(app.hub.tv_on.load(Ordering::Relaxed) == 1);
    body["kinds"] = json!(Kind::ALL.map(|k| json!({"art": k.life().art, "one": k.life().one, "many": k.life().many})));
    ([(header::CACHE_CONTROL, "public, max-age=1")], Json(body)).into_response()
}

async fn health(State(app): State<Arc<App>>) -> Response {
    let age = app.hub.now.read().map_or(f64::MAX, |now| unix() as f64 - now.at);
    let ok = age < 60.0;
    (if ok { StatusCode::OK } else { StatusCode::SERVICE_UNAVAILABLE }, Json(json!({"ok": ok, "world_age": age.min(1e6)}))).into_response()
}

async fn tv(State(app): State<Arc<App>>, Route(name): Route<String>) -> Response {
    app.hub.tv_wanted.store(unix(), Ordering::Relaxed);
    if !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.') {
        return missing();
    }
    let list = name.ends_with(".m3u8");
    match tokio::fs::read(app.data.join("hls").join(&name)).await {
        Ok(body) if list => bytes(body, "application/vnd.apple.mpegurl", "no-store"),
        Ok(body) => bytes(body, "video/mp2t", FOR_EVER),
        // The list is asked for before the first seconds of video are made: asked again in a moment.
        Err(_) if list => (StatusCode::SERVICE_UNAVAILABLE, [(header::RETRY_AFTER, "3"), (header::CACHE_CONTROL, "no-store")], "").into_response(),
        Err(_) => missing(),
    }
}

async fn preview(State(app): State<Arc<App>>) -> Response {
    let picture = app.preview.read().map(|p| p.clone()).unwrap_or_default();
    if picture.is_empty() { missing() } else { bytes(picture, "image/png", "public, max-age=600") }
}

async fn here(State(app): State<Arc<App>>, body: Bytes) -> Response {
    let page = serde_json::from_slice::<Value>(&body).ok().and_then(|v| v["id"].as_str().map(str::to_owned)).unwrap_or_default();
    done(json!({"watching": app.hub.here(&page)}))
}

fn power_of(body: &Value) -> Result<(Power, Option<Kind>), Response> {
    let power = body["power"].as_str().and_then(Power::of).ok_or_else(|| say(StatusCode::BAD_REQUEST, "Такой силы нет"))?;
    let kind = body["kind"].as_u64().and_then(|k| Kind::of(k as usize));
    if power.of_a_kind() && kind.is_none() {
        return Err(say(StatusCode::BAD_REQUEST, "Выбери вид"));
    }
    Ok((power, kind.filter(|_| power.of_a_kind())))
}

/// What a viewer asks of the world; `what` names it.
async fn ask(State(app): State<Arc<App>>, Route(what): Route<String>, Json(body): Json<Value>) -> Response {
    let person = match app.person(&body) {
        Ok(person) => person,
        Err(refusal) => return refusal,
    };
    let viewer = format!("tg:{}", person.id);
    let dev = person.id == DEV;
    let admin = dev || app.admins.contains(&person.id);
    match what.as_str() {
        "me" => {
            let (stars, orders) = app.book.earned();
            let streams = app.hub.targets.read().map(|t| t.len()).unwrap_or(0);
            done(json!({"admin": admin, "name": person.name, "earned": if admin { json!({"stars": stars, "orders": orders}) } else { Value::Null }, "streams": if admin { json!(streams) } else { Value::Null }}))
        }
        "vote" => {
            let (reply, answer) = oneshot::channel();
            app.hub.send(Ask::Vote { viewer, choice: body["choice"].as_u64().unwrap_or(99) as usize, reply });
            if answer.await.unwrap_or(false) { done(json!({"ok": true})) } else { say(StatusCode::CONFLICT, "Голосование уже закрыто") }
        }
        "cheer" => match body["kind"].as_u64().and_then(|k| Kind::of(k as usize)) {
            Some(kind) => {
                app.hub.send(Ask::Cheer { viewer, kind });
                done(json!({"ok": true}))
            }
            None => say(StatusCode::BAD_REQUEST, "Такого вида нет"),
        },
        "adopt" => {
            let (reply, answer) = oneshot::channel();
            app.hub.send(Ask::Adopt { viewer, shown: person.name, id: body["id"].as_u64().unwrap_or(0) as u32, reply });
            if answer.await.unwrap_or(false) { done(json!({"ok": true})) } else { say(StatusCode::CONFLICT, "Не вышло: зверь уже под опекой или у тебя уже есть подопечный") }
        }
        "invoice" | "gift" => {
            let (power, kind) = match power_of(&body) {
                Ok(found) => found,
                Err(refusal) => return refusal,
            };
            // On a preview nothing is paid: an order is carried out as an admin's gift is.
            let gift = what == "gift" || dev;
            if gift && !admin {
                return say(StatusCode::FORBIDDEN, "Только для админов");
            }
            // What the world is sure to refuse is not sold: no stars are taken only to be given back.
            if let Some(why) = app.hub.now.read().ok().and_then(|now| crate::pay::unfit(&now, power, kind)) {
                return say(StatusCode::CONFLICT, why);
            }
            let id = hex::encode(&Sha256::digest(format!("{}{}{:?}", person.id, unix(), std::time::Instant::now()))[..8]);
            let order = Order { id: id.clone(), uid: person.id, name: person.name, power: power.id().to_owned(), kind: kind.map(|k| k as u8), stars: power.stars(), gift, charge: None };
            if !app.book.make(&order) {
                return say(StatusCode::SERVICE_UNAVAILABLE, "Минуту");
            }
            if gift {
                return done(json!({"ok": true, "link": "dev"}));
            }
            let (label, note) = power.words();
            let invoice = json!({"title": label, "description": note, "payload": id, "currency": "XTR", "prices": [{"label": label, "amount": power.stars()}]});
            match app.bot.call("createInvoiceLink", invoice, 20).await {
                Ok(link) => done(json!({"link": link})),
                Err(said) => {
                    eprintln!("invoice: {said}");
                    say(StatusCode::BAD_GATEWAY, "Telegram не ответил, попробуй ещё раз")
                }
            }
        }
        "streams" if admin => {
            // Where the video goes: each an address a platform gave for streaming to, with its key in it.
            if let Some(list) = body["targets"].as_array() {
                let targets: Vec<String> = list.iter().filter_map(Value::as_str).map(str::trim).filter(|t| t.starts_with("rtmp://") || t.starts_with("rtmps://")).filter(|t| t.len() < 400 && !t.contains(['|', '[', ']', ' ', '\n'])).map(str::to_owned).take(6).collect();
                app.book.set("targets", &serde_json::to_string(&targets).unwrap_or_default());
                if let Ok(mut now) = app.hub.targets.write() {
                    *now = targets;
                }
            }
            // Told back without the keys: the platform's name and the key's last letters.
            let shown: Vec<String> = app.hub.targets.read().map(|t| t.iter().map(|target| mask(target)).collect()).unwrap_or_default();
            done(json!({"targets": shown, "tv": app.hub.tv_on.load(Ordering::Relaxed) == 1}))
        }
        _ => missing(),
    }
}

/// A stream address without its key: where it goes and the key's last four letters.
fn mask(target: &str) -> String {
    let host = target.split("://").nth(1).and_then(|rest| rest.split('/').next()).unwrap_or("?");
    let tail: String = target.chars().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect();
    format!("{host} …{tail}")
}

pub fn routes(app: Arc<App>) -> Router {
    Router::new()
        .route("/", get(index))
        .route("/now", get(now))
        .route("/live/{n}/{name}", get(live))
        .route("/art/{*path}", get(|state, path| file(state, path, "art/")))
        .route("/assets/{*path}", get(|state, path| file(state, path, "assets/")))
        .route("/tv/{name}", get(tv))
        .route("/og.png", get(preview))
        .route("/api/health", get(health))
        .route("/api/here", post(here))
        .route("/api/{what}", post(ask))
        .layer(tower_http::compression::CompressionLayer::new())
        .with_state(app)
}

/// The preview picture, drawn again every ten minutes from the world as it is. Never returns.
pub fn keep_preview(app: &Arc<App>, game: &Path) {
    let (Ok(pictures), Ok(mut pen)) = (art::load(game), art::pen()) else { return };
    loop {
        std::thread::sleep(std::time::Duration::from_secs(if app.preview.read().is_ok_and(|p| p.is_empty()) { 8 } else { 600 }));
        let line = art::timeline(&app.hub);
        if line.looks.len() < 2 {
            continue;
        }
        let frame = art::emblem(&pictures, &mut pen, 1200, 630, ["ОСТРОВ", "спаси его или сожги дотла"], &art::note(&line));
        if let Ok(mut preview) = app.preview.write() {
            *preview = art::encode(&frame, false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stream_address_is_shown_without_its_key() {
        assert_eq!(mask("rtmp://a.rtmp.youtube.com/live2/abcd-efgh-ijkl-mnop"), "a.rtmp.youtube.com …mnop");
        assert!(!mask("rtmps://live.twitch.tv/app/live_123_secretKEY").contains("secret"));
    }
}
