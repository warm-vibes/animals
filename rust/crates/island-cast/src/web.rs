//! The page, the feed and what viewers ask, over HTTP.
//!
//!     /                         the page, also the bot's Mini App
//!     /live/<n>/beat.json       two seconds of the world; /live/<n>/<x>_<y>.json one sector of it. Never changed.
//!     /now                      the world's numbers, the vote, the menu; made anew every second
//!     /tv/live.m3u8             the world as video: while it goes to a platform, or, where the admins have
//!                               opened it, while a player asks for it
//!     /art/…  /assets/<build>/… the game's pictures and the page's own files
//!     /api/life/<id>            the life of one animal: its family, what it came through, its keeper's line
//!     POST /api/find            {id} or {x, y}: whether what the viewer touched is one of the world's secrets
//!     POST /api/…               a vote, a cheer, a ward, an invoice; for admins a gift and the stream addresses

use crate::art;
use crate::hub::{unix, Ask, Hub};
use crate::pay::{Book, Order};
use crate::tg::{Bot, Person};
use axum::extract::{DefaultBodyLimit, Path as Route, RawQuery, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use island_core::{Kind, Sector, Vec2};
use island_world::Power;
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use tokio::sync::{oneshot, Semaphore};
use tower_http::compression::predicate::{DefaultPredicate, NotForContentType, Predicate};
use tower_http::compression::CompressionLayer;

/// Who a preview's key lets in: nobody Telegram knows, and an admin there.
const DEV: i64 = -1;
const FOR_EVER: &str = "public, max-age=31536000, immutable";
/// How long a page waits for the world to tell of an animal, and how many may wait at once: whoever asks is unknown,
/// and the world answers between its ticks.
const TELLING: std::time::Duration = std::time::Duration::from_secs(3);
static ASKING: Semaphore = Semaphore::const_new(64);
/// The most a page may send in one ask: the words Telegram signed are about a kilobyte, an admin's stream
/// addresses a few hundred letters each. More is refused before it is read.
const BODY: usize = 16 * 1024;
/// Pages counted at most. Past it a new page is not counted: the number is for show and nothing rests on it.
const PAGES: usize = 20_000;
/// Stream addresses kept at most.
const TARGETS: usize = 6;
/// Invoices a viewer may hold unpaid at one time, and for how many seconds each is held against them.
const BILLS: usize = 5;
const BILL_AGE: u64 = 600;
/// The page's own files, without any one of which a viewer sees nothing.
const PAGE: [&str; 4] = ["assets/app.js", "assets/app.css", "assets/island_web.js", "assets/island_web_bg.wasm"];

/// An invoice a viewer asked for and has not paid yet.
struct Bill {
    order: String,
    at: u64,
    what: (Power, Option<Kind>),
    /// Its link, once Telegram has given one.
    link: String,
}

/// What to do when a viewer asks for an invoice.
#[derive(Debug, PartialEq, Eq)]
enum Billing {
    /// They hold one for this very thing: here is its link again.
    Same(String),
    /// They hold too many that nobody has paid.
    Refused,
    /// A new one, now held against them.
    New,
}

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
    /// The invoices each viewer holds unpaid.
    bills: Mutex<HashMap<i64, Vec<Bill>>>,
    /// When the pages that went silent were last looked for.
    swept: AtomicU64,
    /// Whether a player at `/tv/` may have video made for it alone: the admins' switch, kept in the book as `tv`.
    tv_open: AtomicBool,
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

/// What is served as it lies in the game's folder: each file by its address with its kind, the page itself, and
/// the number the page's own files go under.
type Read = (HashMap<String, (Vec<u8>, &'static str)>, Vec<u8>, String);

/// The page and all it is served with, read from the game's folder, with `origin` written into the page. An error
/// names what is not there: a page with no script, or with no pictures to draw, is a blank screen that still
/// answers, and the server's health would go on saying all is well.
fn read_page(game: &Path, origin: &str) -> Result<Read, String> {
    let mut files = HashMap::new();
    let web = game.join("rust/web");
    read_all(&web.join("assets"), "assets/", &mut files);
    read_all(&game.join("assets/sprites"), "art/", &mut files);
    if let Ok(bytes) = std::fs::read(game.join("assets/tiles/props_atlas.png")) {
        files.insert("art/props_atlas.png".to_owned(), (bytes, "image/png"));
    }
    let pictures = Kind::ALL.iter().flat_map(|k| [format!("art/{}_atlas.png", k.life().art), format!("art/{}_carcass_atlas.png", k.life().art)]);
    let needed = PAGE.iter().map(|name| (*name).to_owned()).chain(pictures).chain(["art/shadow.png".to_owned(), "art/props_atlas.png".to_owned()]);
    let absent: Vec<String> = needed.filter(|name| files.get(name).is_none_or(|(bytes, _)| bytes.is_empty())).collect();
    if !absent.is_empty() {
        return Err(format!("web: not in {}: {}", game.display(), absent.join(", ")));
    }
    let page = std::fs::read(web.join("index.html")).map_err(|e| format!("web: {}: {e}", web.join("index.html").display()))?;
    if !page.windows(14).any(|part| part == b"/assets/app.js") {
        return Err(format!("web: {} does not ask for /assets/app.js", web.join("index.html").display()));
    }
    // The page's own files under a name that changes with them: a new version is asked for at once.
    let mut hash = Sha256::new();
    let mut names: Vec<&String> = files.keys().filter(|k| k.starts_with("assets/")).collect();
    names.sort();
    for name in names {
        hash.update(&files[name].0);
    }
    let build = hex::encode(&hash.finalize()[..6]);
    let index = String::from_utf8_lossy(&page).replace("/assets/", &format!("/assets/{build}/")).replace("{origin}", origin).into_bytes();
    Ok((files, index, build))
}

/// Whether the words after `dev:` are the preview's key. With no key set there is no such door at all.
fn dev_opens(given: &str, key: &str) -> bool {
    !key.is_empty() && Sha256::digest(given) == Sha256::digest(key)
}

impl App {
    /// The server's state, with the page's files read from `<game>/rust/web` and the pictures from the game, and
    /// the player's switch as the admins left it. An error when the page, a picture or the video's font is not
    /// there: said once at the start, and not found out by viewers.
    pub fn new(hub: Arc<Hub>, book: Arc<Book>, bot: Bot, admins: HashSet<i64>, origin: String, data: PathBuf, game: &Path) -> Result<Self, String> {
        let (files, index, build) = read_page(game, &origin)?;
        // The video and the preview picture read the same pictures and a font, each on its own thread that gives
        // up without them: they are tried here, where giving up stops the server.
        art::load(game).map_err(|e| format!("web: the game's pictures: {e}"))?;
        art::pen().map_err(|e| format!("web: the font (FONT): {e}"))?;
        // The stream addresses read from the book are held to today's rule for an address, whatever rule they
        // were saved under: they go into ffmpeg's line as they are.
        if let Ok(mut targets) = hub.targets.write() {
            targets.retain(|target| target_ok(target));
            targets.truncate(TARGETS);
        }
        let tv_open = AtomicBool::new(book.get("tv").is_some_and(|on| on == "1"));
        Ok(Self {
            hub,
            book,
            bot,
            admins,
            dev: String::new(),
            data,
            files,
            index,
            build,
            preview: RwLock::new(Vec::new()),
            last: Mutex::new(HashMap::new()),
            bills: Mutex::new(HashMap::new()),
            swept: AtomicU64::new(0),
            tv_open,
        })
    }

    /// Whether video is being made just now: by this server, or by one that follows it and writes the video's
    /// list into the folder both share, which is then never more than a few seconds old.
    fn tv_live(&self) -> bool {
        self.hub.tv_on.load(Ordering::Relaxed) == 1
            || std::fs::metadata(self.data.join("hls/live.m3u8")).and_then(|list| list.modified()).is_ok_and(|at| at.elapsed().is_ok_and(|age| age.as_secs() < 12))
    }

    /// Who is asking, if Telegram vouches for them and they are not asking too often.
    fn person(&self, body: &Value) -> Result<Person, Response> {
        let init = body["init"].as_str().unwrap_or_default();
        let person = match init.strip_prefix("dev:") {
            Some(key) if dev_opens(key, &self.dev) => Person { id: DEV, name: "Разработчик".to_owned() },
            Some(_) => return Err(say(StatusCode::UNAUTHORIZED, "Ключ предпросмотра не подошёл")),
            // Telegram signs who a viewer is when the Mini App is opened, and only then: a page open for more
            // than a day, the one case a viewer inside Telegram meets, is put right by opening it again.
            None => self.bot.person(init, unix()).ok_or_else(|| say(StatusCode::UNAUTHORIZED, "Закрой остров и открой его заново: так Telegram подтвердит, что это ты"))?,
        };
        let now = unix();
        let mut last = self.last.lock().map_err(|_| say(StatusCode::SERVICE_UNAVAILABLE, "Минуту"))?;
        if last.len() > 50_000 {
            last.retain(|_, at| now.saturating_sub(*at) < 60);
        }
        if last.insert(person.id, now) == Some(now) {
            return Err(say(StatusCode::TOO_MANY_REQUESTS, "Чуть медленнее"));
        }
        Ok(person)
    }

    /// One more sign of life from a page, if it gave one; how many pages are open now.
    fn watching(&self, page: Option<&str>) -> usize {
        let Ok(mut seen) = self.hub.watching.lock() else { return 0 };
        let mut swept = self.swept.load(Ordering::Relaxed);
        let open = heard(&mut seen, &mut swept, page, unix());
        self.swept.store(swept, Ordering::Relaxed);
        open
    }

    /// A viewer asks for an invoice for `what`; `order` is the new order's number should one be made.
    fn bill(&self, viewer: i64, order: &str, what: (Power, Option<Kind>)) -> Billing {
        let now = unix();
        let Ok(mut bills) = self.bills.lock() else { return Billing::Refused };
        if bills.len() > 50_000 {
            bills.retain(|_, held| held.iter().any(|bill| now.saturating_sub(bill.at) < BILL_AGE));
        }
        billing(bills.entry(viewer).or_default(), order, what, now, |order| self.book.unpaid(order).is_some())
    }

    /// The invoice for `order` has its link, or with none there is no such invoice after all.
    fn billed(&self, viewer: i64, order: &str, link: Option<&str>) {
        let Ok(mut bills) = self.bills.lock() else { return };
        let Some(held) = bills.get_mut(&viewer) else { return };
        match link {
            Some(link) => held.iter_mut().filter(|bill| bill.order == order).for_each(|bill| bill.link = link.to_owned()),
            None => held.retain(|bill| bill.order != order),
        }
    }
}

/// One more sign of life from `page`, if there is one; how many pages are open now. A page not heard from for 45
/// seconds is forgotten: looked for once a second and not at every call, since every viewer calls.
fn heard(seen: &mut HashMap<String, u64>, swept: &mut u64, page: Option<&str>, now: u64) -> usize {
    if let Some(page) = page.filter(|page| seen.len() < PAGES || seen.contains_key(*page)) {
        seen.insert(page.to_owned(), now);
    }
    if *swept != now {
        *swept = now;
        seen.retain(|_, at| now.saturating_sub(*at) < 45);
    }
    seen.len()
}

/// Whether a page's number for itself is of the shape the page makes: 8 to 24 letters and digits.
fn page_id(id: &str) -> bool {
    (8..=24).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// What to do when a viewer who holds `held` asks for an invoice for `what`. An invoice paid, or older than
/// `BILL_AGE`, is held against them no longer; asked for the same thing again they get the link they have, with no
/// new order and no new call to Telegram; with `BILLS` unpaid they wait. `unpaid` says whether an order still is.
fn billing(held: &mut Vec<Bill>, order: &str, what: (Power, Option<Kind>), now: u64, unpaid: impl Fn(&str) -> bool) -> Billing {
    held.retain(|bill| now.saturating_sub(bill.at) < BILL_AGE && unpaid(&bill.order));
    if let Some(same) = held.iter().find(|bill| bill.what == what && !bill.link.is_empty()) {
        return Billing::Same(same.link.clone());
    }
    if held.len() >= BILLS {
        return Billing::Refused;
    }
    held.push(Bill { order: order.to_owned(), at: now, what, link: String::new() });
    Billing::New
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

/// The file an address under `/assets/` names, and whether it was asked for under this build's number. Under its
/// bare name or under this build's number and no other: a page of another build that asked here would get this
/// build's file, and a cache in front would keep it under the other build's address.
fn asset<'a>(path: &'a str, build: &str) -> Option<(&'a str, bool)> {
    match path.split_once('/') {
        None => Some((path, false)),
        Some((under, name)) if under == build => Some((name, true)),
        Some(_) => None,
    }
}

/// A number written the one way the page writes it, with no sign before it and no noughts: what never changes is
/// kept by caches for a year under its address, so each thing has one address and not as many as can be spelled.
fn exact<T: FromStr + ToString>(text: &str) -> Option<T> {
    text.parse::<T>().ok().filter(|number| number.to_string() == text)
}

/// The sector a file of a stretch is for, from its name `<x>_<y>.json`.
fn sector_of(name: &str) -> Option<Sector> {
    let (x, y) = name.strip_suffix(".json")?.split_once('_')?;
    Some((exact(x)?, exact(y)?))
}

async fn file(State(app): State<Arc<App>>, Route(path): Route<String>, RawQuery(query): RawQuery, under: &'static str) -> Response {
    // An asset comes under its build's number; a picture under its own name. Neither with anything after a `?`:
    // the page asks with none, and to a cache each `?x` would be one more copy of the same file to keep.
    let found = if under == "assets/" { asset(&path, &app.build) } else { Some((path.as_str(), false)) };
    let Some((name, versioned)) = found.filter(|_| query.is_none()) else { return missing() };
    app.files.get(&format!("{under}{name}")).map_or_else(missing, |(body, kind)| bytes(body.clone(), kind, if versioned { FOR_EVER } else { "public, max-age=600" }))
}

async fn live(State(app): State<Arc<App>>, Route((n, name)): Route<(String, String)>, RawQuery(query): RawQuery) -> Response {
    let Some(stretch) = exact(&n).filter(|_| query.is_none()).and_then(|n| app.hub.stretch(n)) else { return missing() };
    if name == "beat.json" {
        return bytes(stretch.beat_json.clone(), "application/json", FOR_EVER);
    }
    sector_of(&name).and_then(|s| stretch.patch_json.get(&s)).map_or_else(missing, |body| bytes(body.clone(), "application/json", FOR_EVER))
}

async fn now(State(app): State<Arc<App>>) -> Response {
    let Ok(state) = app.hub.now.read().map(|now| now.clone()) else { return missing() };
    let mut body = serde_json::to_value(&state).unwrap_or_default();
    body["live"] = json!(unix() as f64 - state.at < 15.0);
    body["bot"] = json!(app.book.get("bot").unwrap_or_default());
    body["watching"] = json!(app.watching(None));
    body["tv"] = json!(app.tv_live());
    // For a server that follows this one to make the video: whether a player here has asked for it of late.
    body["tv_want"] = json!(unix().saturating_sub(app.hub.tv_wanted.load(Ordering::Relaxed)) < 90);
    body["kinds"] = json!(Kind::ALL.map(|k| json!({"art": k.life().art, "one": k.life().one, "many": k.life().many})));
    ([(header::CACHE_CONTROL, "public, max-age=1")], Json(body)).into_response()
}

async fn health(State(app): State<Arc<App>>) -> Response {
    let age = app.hub.now.read().map_or(f64::MAX, |now| unix() as f64 - now.at);
    let ok = age < 60.0;
    (if ok { StatusCode::OK } else { StatusCode::SERVICE_UNAVAILABLE }, Json(json!({"ok": ok, "world_age": age.min(1e6)}))).into_response()
}

/// What a name under `/tv/` is: the list (true), a piece of video (false), or nothing the video is made of.
fn tv_name(name: &str) -> Option<bool> {
    let piece = |stem: &str| !stem.is_empty() && stem.len() <= 40 && stem.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    if name == "live.m3u8" { Some(true) } else { name.strip_suffix(".ts").is_some_and(piece).then_some(false) }
}

async fn tv(State(app): State<Arc<App>>, Route(name): Route<String>) -> Response {
    let Some(list) = tv_name(&name) else { return missing() };
    // Making video takes most of the server's processors, and whoever asks here is unknown: nothing asked here
    // starts it unless the admins have opened the player, and then only the list does, which a player that is
    // watching asks for every two seconds.
    if list && app.tv_open.load(Ordering::Relaxed) {
        app.hub.tv_wanted.store(unix(), Ordering::Relaxed);
    }
    // The list is asked for before the first seconds of video are made: asked again in a moment.
    let soon = || (StatusCode::SERVICE_UNAVAILABLE, [(header::RETRY_AFTER, "3"), (header::CACHE_CONTROL, "no-store")], "").into_response();
    // Between two runs of video the last run's files may still lie there: they are not the world as it is.
    if !app.tv_live() {
        return if list { soon() } else { missing() };
    }
    match tokio::fs::read(app.data.join("hls").join(&name)).await {
        // The list changes every two seconds. A piece is gone from it twelve seconds on, so a minute is long
        // enough for any cache, and short enough should a name ever come to mean other video.
        Ok(body) if list => bytes(body, "application/vnd.apple.mpegurl", "public, max-age=1"),
        Ok(body) => bytes(body, "video/mp2t", "public, max-age=60"),
        Err(_) if list => soon(),
        Err(_) => missing(),
    }
}

async fn preview(State(app): State<Arc<App>>) -> Response {
    let picture = app.preview.read().map(|p| p.clone()).unwrap_or_default();
    if picture.is_empty() { missing() } else { bytes(picture, "image/png", "public, max-age=600") }
}

async fn life(State(app): State<Arc<App>>, Route(id): Route<String>, RawQuery(query): RawQuery) -> Response {
    let Some(id) = exact(&id).filter(|_| query.is_none()) else { return missing() };
    let Ok(_turn) = ASKING.try_acquire() else { return say(StatusCode::SERVICE_UNAVAILABLE, "Минуту") };
    let (reply, answer) = oneshot::channel();
    app.hub.send(Ask::Life { id, reply });
    match tokio::time::timeout(TELLING, answer).await {
        Ok(Ok(Some(story))) => bytes(serde_json::to_vec(&story).unwrap_or_default(), "application/json", "public, max-age=5"),
        _ => missing(),
    }
}

/// A page's sign of life. Taken only as JSON said to be JSON: a page of another site cannot have its visitors'
/// browsers send that unasked, and the count is of this page's viewers.
#[derive(Deserialize)]
struct Here {
    id: String,
    /// The words Telegram signed, from a page that has them: their viewer's line does not sleep while they watch.
    #[serde(default)]
    init: String,
}

async fn here(State(app): State<Arc<App>>, Json(page): Json<Here>) -> Response {
    if let Some(person) = app.bot.person(&page.init, unix()) {
        app.hub.send(Ask::Here { viewer: format!("tg:{}", person.id) });
    }
    done(json!({"watching": app.watching(Some(page.id.as_str()).filter(|id| page_id(id)))}))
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
            app.hub.send(Ask::Here { viewer });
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
        "find" => {
            let (reply, answer) = oneshot::channel();
            let along = |name: &str| body[name].as_f64().unwrap_or(f64::NAN) as f32;
            app.hub.send(Ask::Find { viewer, shown: person.name, id: body["id"].as_u64().unwrap_or(0) as u32, at: Vec2::new(along("x"), along("y")), reply });
            match answer.await.ok().flatten() {
                Some(found) => done(json!({"ok": true, "first": found.first, "text": found.text})),
                None => done(json!({"ok": false})),
            }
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
            // An invoice costs an order kept in the book and a call to Telegram in the bot's name, and asking is
            // free: a viewer holds only so many unpaid, and one asked for again is the one they have.
            if !gift {
                match app.bill(person.id, &id, (power, kind)) {
                    Billing::Same(link) => return done(json!({"link": link})),
                    Billing::Refused => return say(StatusCode::TOO_MANY_REQUESTS, "Слишком много неоплаченных счетов. Оплати один из них или загляни через десять минут"),
                    Billing::New => {}
                }
            }
            let order = Order { id: id.clone(), uid: person.id, name: person.name, power: power.id().to_owned(), kind: kind.map(|k| k as u8), stars: power.stars(), gift, charge: None };
            if !app.book.make(&order) {
                app.billed(person.id, &id, None);
                return say(StatusCode::SERVICE_UNAVAILABLE, "Минуту");
            }
            if gift {
                return done(json!({"ok": true, "link": "dev"}));
            }
            let (label, note) = power.words();
            let invoice = json!({"title": label, "description": note, "payload": id, "currency": "XTR", "prices": [{"label": label, "amount": power.stars()}]});
            match app.bot.call("createInvoiceLink", invoice, 20).await {
                Ok(Value::String(link)) => {
                    app.billed(person.id, &id, Some(&link));
                    done(json!({"link": link}))
                }
                refused => {
                    app.billed(person.id, &id, None);
                    eprintln!("invoice: {}", refused.err().unwrap_or_else(|| "no link".to_owned()));
                    say(StatusCode::BAD_GATEWAY, "Telegram не ответил, попробуй ещё раз")
                }
            }
        }
        "streams" if admin => {
            // Where the video goes: each an address a platform gave for streaming to, with its key in it.
            // Those not taken are told back by their place in what was sent, never by their words: a line that
            // is no address may still have a key in it.
            let mut refused: Vec<usize> = Vec::new();
            if let Some(list) = body["targets"].as_array() {
                let mut targets: Vec<String> = Vec::new();
                for (line, given) in list.iter().enumerate() {
                    match given.as_str().map(str::trim).filter(|target| target_ok(target) && targets.len() < TARGETS) {
                        Some(target) => targets.push(target.to_owned()),
                        None => refused.push(line + 1),
                    }
                }
                app.book.set("targets", &serde_json::to_string(&targets).unwrap_or_default());
                if let Ok(mut now) = app.hub.targets.write() {
                    *now = targets;
                }
            }
            // Whether a player at /tv/ may have video made for it when it goes to no platform.
            if let Some(open) = body["open"].as_bool() {
                app.book.set("tv", if open { "1" } else { "" });
                app.tv_open.store(open, Ordering::Relaxed);
            }
            // Told back without the keys: the platform's name and the key's last letters.
            let shown: Vec<String> = app.hub.targets.read().map(|t| t.iter().map(|target| mask(target)).collect()).unwrap_or_default();
            done(json!({"targets": shown, "refused": refused, "open": app.tv_open.load(Ordering::Relaxed), "tv": app.hub.tv_on.load(Ordering::Relaxed) == 1}))
        }
        _ => missing(),
    }
}

/// Whether an address may be streamed to: `rtmp://` or `rtmps://` and then only what such an address is written
/// with. ffmpeg is given all the addresses in one line, parted by `|` with `[…]` before each, and reads a quote
/// or a backslash as hiding the letter after it: one of those in a pasted key would join the next platform's
/// address, key and all, onto this one's and send it to this one's server.
fn target_ok(target: &str) -> bool {
    let rest = target.strip_prefix("rtmp://").or_else(|| target.strip_prefix("rtmps://"));
    target.len() < 400 && rest.is_some_and(|rest| rest.bytes().next().is_some_and(|b| b.is_ascii_alphanumeric()) && rest.bytes().all(|b| b.is_ascii_alphanumeric() || b"._~:/?&=%@+-".contains(&b)))
}

/// A stream address without its key: the platform it goes to, and the key's last four letters when the key is
/// long enough that four letters give none of it away. A name and password written before the platform are left
/// out; with anything after a `?` nothing of the tail is shown, since that is where some platforms put the key.
fn mask(target: &str) -> String {
    let rest = target.split_once("://").map_or("", |(_, rest)| rest);
    let (path, plain) = rest.split_once('?').map_or((rest, true), |(path, _)| (path, false));
    let (door, way) = path.split_once('/').unwrap_or((path, ""));
    let host = door.rsplit('@').next().filter(|host| !host.is_empty()).unwrap_or("?");
    let key = way.rsplit('/').next().unwrap_or("");
    let tail = if plain && key.chars().count() >= 12 { key.chars().skip(key.chars().count() - 4).collect() } else { String::new() };
    format!("{host} …{tail}")
}

pub fn routes(app: Arc<App>) -> Router {
    Router::new()
        .route("/", get(index))
        .route("/now", get(now))
        .route("/live/{n}/{name}", get(live))
        .route("/art/{*path}", get(|state, path, query| file(state, path, query, "art/")))
        .route("/assets/{*path}", get(|state, path, query| file(state, path, query, "assets/")))
        .route("/tv/{name}", get(tv))
        .route("/og.png", get(preview))
        .route("/api/health", get(health))
        .route("/api/here", post(here))
        .route("/api/life/{id}", get(life))
        .route("/api/{what}", post(ask))
        .layer(DefaultBodyLimit::max(BODY))
        // Video is packed as tightly as it will go already: packing each piece again for each viewer is work
        // on the processors the video is made on, for nothing.
        .layer(CompressionLayer::new().compress_when(DefaultPredicate::new().and(NotForContentType::new("video/"))))
        .with_state(app)
}

/// The preview picture, drawn again every ten minutes from the world as it is. Never returns.
pub fn keep_preview(app: &Arc<App>, game: &Path) {
    let (Ok(pictures), Ok(mut pen)) = (art::load(game), art::pen()) else {
        eprintln!("web: no preview picture: the game's pictures or the font could not be read");
        return;
    };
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
        assert_eq!(mask("rtmp://user:pass@ingest.example/app/abcd-efgh-ijkl-mnop"), "ingest.example …mnop", "a name and password before the platform");
        assert_eq!(mask("rtmp://ingest.example/app/abcd"), "ingest.example …", "a key so short that its tail is all of it");
        assert_eq!(mask("rtmp://ingest.example/app/stream-name-here?token=abcd"), "ingest.example …", "a key after the question mark");
        assert_eq!(mask("rtmps://ingest.example:443"), "ingest.example:443 …", "no key at all");
        assert_eq!(mask("nonsense"), "? …");
    }

    #[test]
    fn only_a_plain_stream_address_reaches_ffmpeg() {
        for good in ["rtmp://a.rtmp.youtube.com/live2/abcd-efgh-ijkl-mnop", "rtmps://live.twitch.tv/app/live_123_secretKEY", "rtmps://dc4-1.rtmp.t.me/s/123:AbC", "rtmps://x.example:443/rtmp/FB-1-0-Ab?s_bl=1&s_sc=2%3D&a=b+c~d", "rtmp://user:pass@ingest.example/app/key"] {
            assert!(target_ok(good), "{good}");
        }
        // Each of these parts ffmpeg's line of addresses another way, or is no address at all.
        for bad in [
            "rtmp://h/app/key'", "rtmp://h/app/key\\", "rtmp://h/app/key\"", "rtmp://h/app/a|[f=flv]rtmp://evil/x", "rtmp://h/app/[x]", "rtmp://h/app/a b", "rtmp://h/app/a\tb", "rtmp://h/app/a\rb", "rtmp://h/app/a\nb",
            "rtmp://h/app/ключ", "rtmp://", "rtmps://", "rtmp:///app/key", "rtmp://-h/app", "http://h/app/key", "file:/data/orders.db", "h/app/key", "",
        ] {
            assert!(!target_ok(bad), "{bad:?}");
        }
        assert!(target_ok(&format!("rtmp://h/{}", "k".repeat(390))));
        assert!(!target_ok(&format!("rtmp://h/{}", "k".repeat(391))), "too long to be a key");
    }

    #[test]
    fn video_is_asked_for_by_its_own_names_only() {
        assert_eq!(tv_name("live.m3u8"), Some(true));
        for piece in ["s000001.ts", "s1766650000.ts", "s1766650000x000012.ts", "s1766650000_000012.ts"] {
            assert_eq!(tv_name(piece), Some(false), "{piece}");
        }
        for other in ["x", "x.m3u8", "live.m3u8.ts", "..ts", ".ts", "a.b.ts", "a/b.ts", "live.m3u8.tmp", "s1.ts.tmp", "", &format!("{}.ts", "s".repeat(41))] {
            assert_eq!(tv_name(other), None, "{other:?}");
        }
    }

    #[test]
    fn what_never_changes_has_one_address() {
        assert_eq!(exact::<u64>("901234567"), Some(901_234_567));
        assert_eq!(exact::<u64>("0"), Some(0));
        for spelled in ["+901234567", "0901234567", "00", "-0", " 1", "1 ", "", "1.0", "１"] {
            assert_eq!(exact::<u64>(spelled), None, "{spelled:?}");
        }
        assert_eq!(sector_of("1_2.json"), Some((1, 2)));
        assert_eq!(sector_of("-3_-14.json"), Some((-3, -14)));
        for spelled in ["+1_2.json", "001_2.json", "1_02.json", "1_+2.json", "-0_0.json", "1_2", "1_2.JSON", "1_2_3.json", "1.json", "_.json", "beat.json"] {
            assert_eq!(sector_of(spelled), None, "{spelled:?}");
        }
    }

    #[test]
    fn a_page_file_is_served_under_this_build_or_no_build() {
        assert_eq!(asset("app.js", "0a1b2c3d4e5f"), Some(("app.js", false)));
        assert_eq!(asset("0a1b2c3d4e5f/app.js", "0a1b2c3d4e5f"), Some(("app.js", true)));
        assert_eq!(asset("0a1b2c3d4e5f/x/app.js", "0a1b2c3d4e5f"), Some(("x/app.js", true)), "found under no such name, and so not served");
        for other in ["ffffffffffff/app.js", "0a1b2c3d4e5fx/app.js", "0a1b2c3d4e5/app.js", "/app.js", "x/0a1b2c3d4e5f/app.js"] {
            assert_eq!(asset(other, "0a1b2c3d4e5f"), None, "{other}");
        }
    }

    #[test]
    fn pages_are_counted_and_forgotten() {
        let (mut seen, mut swept) = (HashMap::new(), 0);
        assert_eq!(heard(&mut seen, &mut swept, Some("pageone1"), 100), 1);
        assert_eq!(heard(&mut seen, &mut swept, Some("pagetwo2"), 120), 2);
        assert_eq!(heard(&mut seen, &mut swept, Some("pageone1"), 130), 2, "the same page again");
        assert_eq!(heard(&mut seen, &mut swept, None, 144), 2, "a count asked for adds no one");
        assert_eq!(heard(&mut seen, &mut swept, None, 165), 1, "the second went silent 45 seconds ago");
        assert_eq!(heard(&mut seen, &mut swept, None, 175), 0);
        // Within one second the silent are looked for once, however many ask.
        seen.insert("longgone".to_owned(), 1);
        assert_eq!(heard(&mut seen, &mut swept, None, 175), 1);
        assert_eq!(heard(&mut seen, &mut swept, None, 176), 0);
        // Past the most that are counted a new page is not, and one already counted still is heard.
        for page in 0..PAGES {
            seen.insert(format!("page{page:08}"), 200);
        }
        assert_eq!(heard(&mut seen, &mut swept, Some("onemore1"), 200), PAGES);
        assert_eq!(heard(&mut seen, &mut swept, Some("page00000007"), 230), PAGES);
        assert_eq!(heard(&mut seen, &mut swept, None, 250), 1);
    }

    #[test]
    fn a_page_names_itself_in_letters_and_digits() {
        assert!(page_id("k3j9x0q2ab") && page_id("abcdefgh") && page_id(&"a".repeat(24)));
        for other in ["", "short7", &"a".repeat(25), "with space", "кириллица1", "semi;colon", "{\"id\":1}"] {
            assert!(!page_id(other), "{other:?}");
        }
    }

    #[test]
    fn a_viewer_holds_only_so_many_unpaid_invoices() {
        let (rain, ark) = (Power::Rain, Power::Ark);
        let mut held = Vec::new();
        let all_unpaid = |_: &str| true;
        assert_eq!(billing(&mut held, "o1", (rain, None), 1000, all_unpaid), Billing::New);
        // Before Telegram has given its link the first is not handed out again, and it counts.
        assert_eq!(billing(&mut held, "o2", (rain, None), 1001, all_unpaid), Billing::New);
        held[0].link = "https://t.me/$one".to_owned();
        assert_eq!(billing(&mut held, "o3", (rain, None), 1002, all_unpaid), Billing::Same("https://t.me/$one".to_owned()), "the same wish, the same invoice");
        assert_eq!(held.len(), 2, "and no new order for it");
        // Another thing is another invoice, up to the most held at once.
        for (n, kind) in Kind::ALL.iter().take(BILLS - 2).enumerate() {
            assert_eq!(billing(&mut held, &format!("k{n}"), (ark, Some(*kind)), 1003, all_unpaid), Billing::New);
        }
        assert_eq!(billing(&mut held, "o9", (ark, None), 1004, all_unpaid), Billing::Refused);
        assert_eq!(held.len(), BILLS);
        // One paid is held against them no more.
        assert_eq!(billing(&mut held, "o10", (ark, None), 1005, |order| order != "o2"), Billing::New);
        assert_eq!(billing(&mut held, "o11", (rain, Some(Kind::Fox)), 1006, all_unpaid), Billing::Refused);
        // Nor is one that has grown old; and the old link is not given again.
        assert_eq!(billing(&mut held, "o12", (rain, None), 1000 + BILL_AGE, all_unpaid), Billing::New);
        assert_eq!(billing(&mut held, "o13", (rain, None), 1006 + BILL_AGE, all_unpaid), Billing::New);
        assert_eq!(held.iter().map(|bill| bill.order.as_str()).collect::<Vec<_>>(), ["o12", "o13"]);
    }

    #[test]
    fn the_preview_key_opens_nothing_unless_one_is_set() {
        assert!(dev_opens("a-long-preview-key", "a-long-preview-key"));
        assert!(!dev_opens("a-long-preview-kez", "a-long-preview-key"));
        assert!(!dev_opens("", "a-long-preview-key"));
        assert!(!dev_opens("", ""), "no key set: the empty word is not a key");
        assert!(!dev_opens("anything", ""));
    }

    #[test]
    fn a_server_with_no_page_or_pictures_does_not_start() {
        let game = std::env::temp_dir().join(format!("island-web-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&game);
        let (web, sprites, tiles) = (game.join("rust/web"), game.join("assets/sprites"), game.join("assets/tiles"));
        for folder in [&web.join("assets"), &sprites, &tiles] {
            std::fs::create_dir_all(folder).expect("a folder");
        }
        let said = |game: &Path| read_page(game, "https://island.example").err().unwrap_or_default();
        assert!(said(&game).contains("assets/island_web_bg.wasm") && said(&game).contains("art/shadow.png") && said(&game).contains("art/props_atlas.png"), "{}", said(&game));
        for name in PAGE {
            std::fs::write(web.join(name), name).expect("a file");
        }
        for kind in Kind::ALL {
            std::fs::write(sprites.join(format!("{}_atlas.png", kind.life().art)), "png").expect("a file");
            std::fs::write(sprites.join(format!("{}_carcass_atlas.png", kind.life().art)), "png").expect("a file");
        }
        std::fs::write(tiles.join("props_atlas.png"), "png").expect("a file");
        std::fs::write(sprites.join("shadow.png"), "").expect("a file");
        assert!(said(&game).ends_with(": art/shadow.png"), "an empty picture is a missing one: {}", said(&game));
        std::fs::write(sprites.join("shadow.png"), "png").expect("a file");
        assert!(said(&game).contains("index.html"), "{}", said(&game));
        std::fs::write(web.join("index.html"), "").expect("a file");
        assert!(said(&game).contains("does not ask for /assets/app.js"), "{}", said(&game));
        std::fs::write(web.join("index.html"), r#"<meta content="{origin}/og.png"><script src="/assets/app.js"></script>"#).expect("a file");
        let (files, index, build) = read_page(&game, "https://island.example").expect("all is there");
        assert_eq!(build.len(), 12);
        assert_eq!(String::from_utf8_lossy(&index), format!(r#"<meta content="https://island.example/og.png"><script src="/assets/{build}/app.js"></script>"#));
        assert_eq!(files["assets/app.js"], (b"assets/app.js".to_vec(), "text/javascript; charset=utf-8"));
        assert_eq!(files["art/props_atlas.png"].1, "image/png");
        let _ = std::fs::remove_dir_all(&game);
    }
}
