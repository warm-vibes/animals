//! The page, the feed and what viewers ask, over HTTP.
//!
//!     /                         the page, also the bot's Mini App
//!     /live/<n>/beat.json       two seconds of the world; /live/<n>/<x>_<y>.json one sector of it. Never changed.
//!     /now                      the world's numbers, the vote, the menu, the living cards; made anew every second
//!     /call                     what the video says to its viewers, for a server that makes it by following this one
//!     /tv/live.m3u8             the world as video: while it goes to a platform, or, where the admins have
//!                               opened it, while a player asks for it
//!     /art/…  /assets/<build>/… the game's pictures and the page's own files
//!     /api/life/<id>            the life of one animal: its family, what it came through, its keeper's line
//!     POST /api/find            {id} or {x, y}: whether what the viewer touched is one of the world's secrets
//!     /qr/<link>.png            the square code of a link into the island, for a phone beside this screen
//!     /ton/<code>.png           the square code a wallet reads, for an order paid in TON
//!     POST /api/…               a vote, a cheer, a ward, an invoice; for admins a gift, the stream addresses, prices;
//!                               from the plain page an order paid in TON

use crate::art;
use crate::chat;
use crate::hub::{unix, Ask, Hub, Note, LATE};
use crate::pay::{is_deed, unfit_deed, Book, Order, DECK_RESTS, GONE};
use crate::people::{Seen, Step};
use crate::prices;
use crate::{herald, push, ton};
use crate::tg::{came_by, Bot, Person};
use crate::{clan, voice};
use axum::extract::{DefaultBodyLimit, Path as Route, State};
use axum::http::{header, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use island_core::{Kind, Sector, Vec2};
use island_world::deed::Deed;
use island_world::Power;
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};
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
const MANY_BILLS: &str = "Слишком много неоплаченных счетов подряд. Оплати открытый или загляни через десять минут";
/// The page's own files, without any one of which a viewer sees nothing.
const PAGE: [&str; 31] = [
    "assets/app.js", "assets/core.js", "assets/stage.js", "assets/pixel.js", "assets/view.js", "assets/feed.js", "assets/sound.js", "assets/tg.js", "assets/door.js", "assets/sheet.js",
    "assets/hud.js", "assets/animal.js", "assets/camera.js", "assets/deck.js", "assets/impact.js", "assets/offers.js", "assets/auction.js", "assets/patrons.js", "assets/admin.js",
    "assets/arrive.js", "assets/desk.js", "assets/bout.js", "assets/land.js", "assets/visit.js", "assets/letters.js", "assets/people.js", "assets/ton.js", "assets/app.css", "assets/ostrov.woff2", "assets/island_web.js", "assets/island_web_bg.wasm",
];

/// All that a page may ask for at `/api/`, but for its sign of life.
const ASKS: [&str; 19] = ["people", "hide", "out", "settle", "feed", "look", "move", "steps", "me", "mine", "push", "vote", "cheer", "adopt", "find", "invoice", "gift", "streams", "desk"];

/// An invoice a viewer asked for and has not paid yet: its order's number, and when it was asked for.
struct Bill {
    order: String,
    at: u64,
}

/// What came of a viewer's ask for an invoice.
#[derive(Debug, PartialEq, Eq)]
enum Billing {
    /// Its order is in the book and is held against them until it is paid or grows old.
    Made,
    /// They hold as many unpaid as a viewer may.
    Full,
    /// The book did not take the order.
    Failed,
}

pub struct App {
    pub hub: Arc<Hub>,
    pub book: Arc<Book>,
    pub bot: Bot,
    pub admins: HashSet<i64>,
    /// A key for trying the page with no Telegram, on a private preview only: `DEV_KEY`; empty, there is none.
    pub dev: String,
    /// The way to pay in TON; None when the owners gave no address for it.
    pub ton: Option<Arc<ton::Rail>>,
    pub data: PathBuf,
    /// The page's files and the game's pictures by their address, each with its kind.
    files: HashMap<String, (Vec<u8>, &'static str)>,
    index: Vec<u8>,
    build: String,
    /// The picture for a link's preview, drawn from the world now and then.
    pub preview: RwLock<Vec<u8>>,
    /// The same as a JPEG, eight times lighter: what a page shows while the island wakes.
    waking: RwLock<Vec<u8>>,
    /// When each viewer last asked for each of the things there are to ask for.
    last: Mutex<HashMap<(i64, &'static str), u64>>,
    /// Held by the admin who changes the prices, so that of two at once neither loses the other's.
    pricing: Mutex<()>,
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
        Some("woff2") => "font/woff2",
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
        let read = read_page(game, &origin)?;
        // The video and the preview picture read the same pictures and a font, each on its own thread that gives
        // up without them: they are tried here, where giving up stops the server.
        art::load(game).map_err(|e| format!("web: the game's pictures: {e}"))?;
        art::pen().map_err(|e| format!("web: the font (FONT): {e}"))?;
        Ok(Self::over(hub, book, bot, admins, data, read))
    }

    /// The server's state over a page already read.
    fn over(hub: Arc<Hub>, book: Arc<Book>, bot: Bot, admins: HashSet<i64>, data: PathBuf, (files, index, build): Read) -> Self {
        // The stream addresses read from the book are held to today's rule for an address, whatever rule they
        // were saved under: they go into ffmpeg's line as they are. One left out is said, by how many and never
        // by its words, or a platform would go dark at a restart with nothing to say why.
        if let Ok(mut targets) = hub.targets.write() {
            let saved = targets.len();
            targets.retain(|target| target_ok(target));
            targets.truncate(TARGETS);
            if targets.len() < saved {
                eprintln!("web: {} of the {saved} stream addresses saved are not streamed to: not written as an address is, or past the {TARGETS} kept", saved - targets.len());
            }
        }
        let tv_open = AtomicBool::new(book.get("tv").is_some_and(|on| on == "1"));
        Self {
            hub,
            book,
            bot,
            admins,
            dev: String::new(),
            ton: None,
            data,
            files,
            index,
            build,
            preview: RwLock::new(Vec::new()),
            waking: RwLock::new(Vec::new()),
            last: Mutex::new(HashMap::new()),
            pricing: Mutex::new(()),
            bills: Mutex::new(HashMap::new()),
            swept: AtomicU64::new(0),
            tv_open,
        }
    }

    /// Whether video is being made just now: by this server, or by one that follows it and writes the video's
    /// list into the folder both share, which is then never more than a few seconds old.
    fn tv_live(&self) -> bool {
        self.hub.tv_on.load(Ordering::Relaxed) == 1
            || std::fs::metadata(self.data.join("hls/live.m3u8")).and_then(|list| list.modified()).is_ok_and(|at| at.elapsed().is_ok_and(|age| age.as_secs() < 12))
    }

    /// Who is asking for `what`, if Telegram vouches for them and they are not asking for it too often.
    fn person(&self, what: &'static str, body: &Value) -> Result<Person, Response> {
        let init = body["init"].as_str().unwrap_or_default();
        let person = match init.strip_prefix("dev:") {
            Some(key) if dev_opens(key, &self.dev) => Person { id: DEV, name: "Разработчик".to_owned(), username: None, start: None, writes: false },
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
        if last.insert((person.id, what), now) == Some(now) {
            return Err(say(StatusCode::TOO_MANY_REQUESTS, "Чуть медленнее"));
        }
        Ok(person)
    }

    /// Says a word to somebody, on a task of its own.
    fn tell(&self, uid: i64, text: String) {
        if !self.bot.off() && uid > 0 {
            let bot = self.bot.clone();
            tokio::spawn(async move { bot.call("sendMessage", json!({"chat_id": uid, "text": text}), 10).await });
        }
    }

    /// Notes the first time a viewer came this far. One who came by the preview's key is nobody.
    fn step(&self, uid: i64, step: Step) {
        if uid != DEV {
            self.book.step(uid, step);
        }
    }

    /// One admin's word on prices, written into the book first and only then in force, all of it or none. The
    /// prices in force are not held while the book is written: the world's thread reads them every second.
    fn reprice(&self, admin: i64, set: &serde_json::Map<String, Value>) -> Result<(), Response> {
        let minute = || say(StatusCode::SERVICE_UNAVAILABLE, "Минуту");
        let _alone = self.pricing.lock().map_err(|_| minute())?;
        let was = self.hub.prices.read().map_err(|_| minute())?.clone();
        let new = prices::changed(&was, set).map_err(|why| say(StatusCode::BAD_REQUEST, &why))?;
        if new != was {
            if !self.book.set("prices", &serde_json::to_string(&new).unwrap_or_default()) {
                return Err(say(StatusCode::SERVICE_UNAVAILABLE, "Цены не записались и остались прежними. Попробуй ещё раз"));
            }
            println!("prices: {admin} set {new:?}, was {was:?}");
            *self.hub.prices.write().map_err(|_| minute())? = new;
        }
        Ok(())
    }

    /// Whether the admins have put the living deck away: `deck` in the book is `off`. No card is then shown or
    /// sold; what is paid for already is carried out all the same.
    pub(crate) fn deck_off(&self) -> bool {
        let off = self.book.deck_off();
        self.hub.deck_off.store(off, Ordering::Relaxed);
        off
    }

    /// One more sign of life from a page, if it gave one; how many pages are open now.
    fn watching(&self, page: Option<&str>) -> usize {
        let Ok(mut seen) = self.hub.watching.lock() else { return 0 };
        let mut swept = self.swept.load(Ordering::Relaxed);
        let open = heard(&mut seen, &mut swept, page, unix());
        self.swept.store(swept, Ordering::Relaxed);
        open
    }

    /// A viewer's order for an invoice goes into the book and is held against them, unless they hold too many
    /// unpaid. The order is written before it is counted, and both under the one lock: another ask of the same
    /// viewer's cannot come between the two, find the order not yet in the book and take it for one paid.
    fn bill(&self, order: &Order, deed: Option<&Deed>) -> Billing {
        let now = unix();
        let Ok(mut bills) = self.bills.lock() else { return Billing::Failed };
        if bills.len() > 50_000 {
            bills.retain(|_, held| held.iter().any(|bill| now.saturating_sub(bill.at) < BILL_AGE));
        }
        let held = bills.entry(order.uid).or_default();
        if !room(held, now, |id| self.book.unpaid(id).is_some()) {
            return Billing::Full;
        }
        if !self.book.write(order, deed) {
            return Billing::Failed;
        }
        held.push(Bill { order: order.id.clone(), at: now });
        Billing::Made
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

/// Whether a viewer who holds `held` may have one more invoice: with `BILLS` unpaid they wait. An invoice paid,
/// or older than `BILL_AGE`, is held against them no longer; `unpaid` says whether an order still is. Every ask
/// is an order of its own, also for the very thing they hold an invoice for: one link can be paid more than once,
/// and of two payments on one order only the first is carried out.
fn room(held: &mut Vec<Bill>, now: u64, unpaid: impl Fn(&str) -> bool) -> bool {
    held.retain(|bill| now.saturating_sub(bill.at) < BILL_AGE && unpaid(&bill.order));
    held.len() < BILLS
}

pub(crate) fn bytes(body: Vec<u8>, kind: &'static str, cache: &'static str) -> Response {
    ([(header::CONTENT_TYPE, kind), (header::CACHE_CONTROL, cache), (header::X_CONTENT_TYPE_OPTIONS, "nosniff")], body).into_response()
}

pub(crate) fn say(status: StatusCode, error: &str) -> Response {
    (status, [(header::CACHE_CONTROL, "no-store")], Json(json!({"error": error}))).into_response()
}

pub(crate) fn done(body: Value) -> Response {
    ([(header::CACHE_CONTROL, "no-store")], Json(body)).into_response()
}

pub(crate) fn missing() -> Response {
    (StatusCode::NOT_FOUND, [(header::CACHE_CONTROL, "no-store")], "{}").into_response()
}

/// Work on the book, away from the threads that answer: it may wait for the disk or for whoever has the book just
/// now, and the feed must not wait along with it. None when the work fell.
pub(crate) async fn aside<T: Send + 'static>(app: &Arc<App>, work: impl FnOnce(&App) -> T + Send + 'static) -> Option<T> {
    let app = app.clone();
    tokio::task::spawn_blocking(move || work(&app)).await.ok()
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

/// Whether an address was written the one way the page writes it: its path `path` letter for letter, and nothing
/// after a `?`. A handler is given the names in an address with every `%xx` already read, so `%39` for `9` or
/// `%2E` for `.` would pass each check here as the plain letter does; and to a cache in front each such spelling,
/// like each `?x`, is one more address to keep the same bytes under.
fn spelled(uri: &Uri, path: &str) -> bool {
    uri.path() == path && uri.query().is_none()
}

/// The sector a file of a stretch is for, from its name `<x>_<y>.json`.
fn sector_of(name: &str) -> Option<Sector> {
    let (x, y) = name.strip_suffix(".json")?.split_once('_')?;
    Some((exact(x)?, exact(y)?))
}

async fn file(State(app): State<Arc<App>>, Route(path): Route<String>, uri: Uri, under: &'static str) -> Response {
    // An asset comes under its build's number; a picture under its own name. Each at its one address.
    let found = if under == "assets/" { asset(&path, &app.build) } else { Some((path.as_str(), false)) };
    let Some((name, versioned)) = found.filter(|_| spelled(&uri, &format!("/{under}{path}"))) else { return missing() };
    app.files.get(&format!("{under}{name}")).map_or_else(missing, |(body, kind)| bytes(body.clone(), kind, if versioned { FOR_EVER } else { "public, max-age=600" }))
}

async fn live(State(app): State<Arc<App>>, Route((n, name)): Route<(String, String)>, uri: Uri) -> Response {
    let Some(stretch) = exact(&n).filter(|_| spelled(&uri, &format!("/live/{n}/{name}"))).and_then(|n| app.hub.stretch(n)) else { return missing() };
    if name == "beat.json" {
        return bytes(stretch.beat_json.clone(), "application/json", FOR_EVER);
    }
    sector_of(&name).and_then(|s| stretch.patch_json.get(&s)).map_or_else(missing, |body| bytes(body.clone(), "application/json", FOR_EVER))
}

async fn now(State(app): State<Arc<App>>) -> Response {
    let Ok(state) = app.hub.now.read().map(|now| now.clone()) else { return missing() };
    let mut body = serde_json::to_value(&state).unwrap_or_default();
    body["live"] = json!(unix() as f64 - state.at < 15.0);
    let (bot, door, deck_off) = aside(&app, |app| (app.book.get("bot"), app.book.door(), app.deck_off())).await.unwrap_or_default();
    if deck_off {
        body["deck"] = json!([]);
    }
    body["bot"] = json!(bot.unwrap_or_default());
    // What a link into the island begins with; where it is met, and what its follower wants, is put after it.
    body["door"] = json!(door.unwrap_or_default());
    body["watching"] = json!(app.watching(None));
    // What each power and each card on the table costs in TON, by its name, while the admins offer it: for the plain
    // page, which shows it outside Telegram only.
    let cards = state.deck.iter().filter(|_| !deck_off).map(|card| (card.id.clone(), card.stars));
    body["ton"] = app.ton.as_ref().map_or(Value::Null, |rail| rail.prices(Power::ALL.iter().map(|power| (power.id().to_owned(), app.hub.price(*power))).chain(cards)));
    body["tv"] = json!(app.tv_live());
    // For a server that follows this one to make the video: whether a player here has asked for it of late.
    body["tv_want"] = json!(unix().saturating_sub(app.hub.tv_wanted.load(Ordering::Relaxed)) < 90);
    body["kinds"] = json!(Kind::ALL.map(|k| json!({"art": k.life().art, "one": k.life().one, "many": k.life().many, "of_many": k.life().of_many})));
    ([(header::CACHE_CONTROL, "public, max-age=1")], Json(body)).into_response()
}

async fn call(State(app): State<Arc<App>>) -> Response {
    ([(header::CACHE_CONTROL, "public, max-age=1")], Json(app.hub.call())).into_response()
}

async fn health(State(app): State<Arc<App>>) -> Response {
    let age = app.hub.now.read().map_or(f64::MAX, |now| unix() as f64 - now.at);
    let video = unix().saturating_sub(app.hub.tv_at.load(Ordering::Relaxed)) as f64;
    // A server that only follows the feed is well while it makes the video that is wanted: the world being away
    // is not its fault, and to start it again for that would break the stream it is there to hold.
    let ok = if app.hub.follower.load(Ordering::Relaxed) { !app.hub.tv_wanted() || video < 60.0 } else { age < 60.0 };
    (if ok { StatusCode::OK } else { StatusCode::SERVICE_UNAVAILABLE }, Json(json!({"ok": ok, "world_age": age.min(1e6), "video_age": video.min(1e6)}))).into_response()
}

/// What a name under `/tv/` is: the list (true), a piece of video (false), or nothing the video is made of.
fn tv_name(name: &str) -> Option<bool> {
    let piece = |stem: &str| !stem.is_empty() && stem.len() <= 40 && stem.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    if name == "live.m3u8" { Some(true) } else { name.strip_suffix(".ts").is_some_and(piece).then_some(false) }
}

async fn tv(State(app): State<Arc<App>>, Route(name): Route<String>, uri: Uri) -> Response {
    // A piece is kept by a cache for a minute: it too has one address, and a player asks by no other.
    let Some(list) = tv_name(&name).filter(|_| spelled(&uri, &format!("/tv/{name}"))) else { return missing() };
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

/// The square code of a link into the island, by the link's last part, each part at its one address. None for a
/// part that is no such thing: this draws codes for our own door and for nothing else.
async fn qr(State(app): State<Arc<App>>, Route(name): Route<String>, uri: Uri) -> Response {
    let link = name.strip_suffix(".png").filter(|link| came_by(link).is_some() && spelled(&uri, &format!("/qr/{name}")));
    let code = link.zip(app.book.door()).and_then(|(link, door)| art::code(&format!("{door}{link}")));
    code.map_or_else(missing, |code| bytes(art::encode(&art::enlarged(&code, 8), false), "image/png", "public, max-age=3600"))
}

async fn preview(State(app): State<Arc<App>>) -> Response {
    let picture = app.preview.read().map(|p| p.clone()).unwrap_or_default();
    if picture.is_empty() { missing() } else { bytes(picture, "image/png", "public, max-age=600") }
}

async fn waking(State(app): State<Arc<App>>) -> Response {
    let picture = app.waking.read().map(|p| p.clone()).unwrap_or_default();
    if picture.is_empty() { missing() } else { bytes(picture, "image/jpeg", "public, max-age=600") }
}

/// The news of late, the newest first.
async fn annals(State(app): State<Arc<App>>) -> Response {
    let late: Vec<Note> = app.hub.annals.read().map(|annals| annals.iter().rev().take(LATE).cloned().collect()).unwrap_or_default();
    ([(header::CACHE_CONTROL, "public, max-age=5")], Json(late)).into_response()
}

/// One of them, for a link that leads to it.
async fn event(State(app): State<Arc<App>>, Route(n): Route<String>, uri: Uri) -> Response {
    let note = exact(&n).filter(|_| spelled(&uri, &format!("/api/event/{n}"))).and_then(|n| app.hub.note(n));
    note.map_or_else(missing, |note| ([(header::CACHE_CONTROL, "public, max-age=60")], Json(note)).into_response())
}

async fn life(State(app): State<Arc<App>>, Route(id): Route<String>, uri: Uri) -> Response {
    let Some(id) = exact(&id).filter(|_| spelled(&uri, &format!("/api/life/{id}"))) else { return missing() };
    let Ok(_turn) = ASKING.try_acquire() else { return say(StatusCode::SERVICE_UNAVAILABLE, "Минуту") };
    let (reply, answer) = oneshot::channel();
    app.hub.send(Ask::Life { id, reply });
    match tokio::time::timeout(TELLING, answer).await {
        Ok(Ok(Some(story))) => bytes(app.hub.faces.json(serde_json::to_vec(&story).unwrap_or_default()), "application/json", "public, max-age=5"),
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

pub(crate) fn power_of(body: &Value) -> Result<(Power, Option<Kind>), Response> {
    let power = body["power"].as_str().and_then(Power::of).ok_or_else(|| say(StatusCode::BAD_REQUEST, "Такой силы нет"))?;
    let kind = body["kind"].as_u64().and_then(|k| Kind::of(k as usize));
    if power.of_a_kind() && kind.is_none() {
        return Err(say(StatusCode::BAD_REQUEST, "Выбери вид"));
    }
    Ok((power, kind.filter(|_| power.of_a_kind())))
}

/// How long the world is waited for with a card's name: it answers between two ticks.
const DEALT_IN: Duration = Duration::from_secs(3);

/// An invoice for a card of the living deck, or the card carried out as an admin's gift. The page names the card
/// and nothing else: what it does, its words and its price are the world's, as they are at this moment, and are
/// written down with the order. Whatever becomes of the card from here on, this order does not change.
async fn sell_deed(app: &Arc<App>, person: Person, card: &str, (gift, own): (bool, bool)) -> Response {
    if !gift && aside(app, App::deck_off).await != Some(false) {
        return say(StatusCode::CONFLICT, DECK_RESTS);
    }
    let (reply, answer) = oneshot::channel();
    app.hub.send(Ask::Deal { id: card.to_owned(), reply });
    let deed = match tokio::time::timeout(DEALT_IN, answer).await {
        Ok(Ok(Some((deed, Ok(()))))) => deed,
        Ok(Ok(Some((deed, Err(refused))))) => return say(StatusCode::CONFLICT, unfit_deed(&refused, deed.verb)),
        Ok(Ok(None)) => return say(StatusCode::CONFLICT, GONE),
        _ => return say(StatusCode::SERVICE_UNAVAILABLE, "Минуту"),
    };
    let order = Order { id: order_id(&person), uid: person.id, name: person.name, power: deed.id.clone(), kind: None, stars: deed.price, gift, charge: None };
    let words = (deed.name.clone(), deed.effect.clone());
    sell(app, order, Some(deed), words, own).await
}

/// Writes an order down, a card's with its deed, and asks Telegram for its invoice under these words; an admin's gift
/// is paid already and needs none. The one way that powers and cards alike are sold for stars.
async fn sell(app: &Arc<App>, order: Order, deed: Option<Box<Deed>>, (label, note): (String, String), own: bool) -> Response {
    let (id, uid, stars, gift) = (order.id.clone(), order.uid, order.stars, order.gift);
    // Out of the viewer's own balance it is as good as paid, and nothing is asked of Telegram.
    if own {
        return match aside(app, move |app| app.book.spend(&order, deed.as_deref())).await.flatten() {
            Some(true) => done(json!({"ok": true, "order": id, "balance": true})),
            Some(false) => say(StatusCode::CONFLICT, "На счету столько нет. Зови друзей: с их оплат идёт твоя доля"),
            None => say(StatusCode::SERVICE_UNAVAILABLE, "Минуту"),
        };
    }
    // An invoice costs an order kept in the book and a call to Telegram in the bot's name, and asking is free: a viewer
    // holds only so many unpaid.
    let made = aside(app, move |app| match gift {
        true if app.book.write(&order, deed.as_deref()) => Billing::Made,
        true => Billing::Failed,
        false => app.bill(&order, deed.as_deref()),
    });
    match made.await.unwrap_or(Billing::Failed) {
        Billing::Made if gift => return done(json!({"ok": true, "link": "dev"})),
        Billing::Made => {}
        Billing::Full => return say(StatusCode::TOO_MANY_REQUESTS, MANY_BILLS),
        Billing::Failed => return say(StatusCode::SERVICE_UNAVAILABLE, "Минуту"),
    }
    let invoice = json!({"title": label, "description": note, "payload": id, "currency": "XTR", "prices": [{"label": label, "amount": stars}]});
    match app.bot.call("createInvoiceLink", invoice, 20).await {
        Ok(Value::String(link)) => {
            aside(app, move |app| app.step(uid, Step::Billed)).await;
            done(json!({"link": link}))
        }
        // The order stays in the book and stays held against them: while Telegram refuses or is slow, asking it again
        // and again is the very thing to be held back.
        refused => {
            eprintln!("invoice: {}", refused.err().unwrap_or_else(|| "no link".to_owned()));
            say(StatusCode::BAD_GATEWAY, "Telegram не ответил, попробуй ещё раз")
        }
    }
}

/// A new order's number, which no one can guess.
fn order_id(person: &Person) -> String {
    hex::encode(&Sha256::digest(format!("{}{}{:?}", person.id, unix(), std::time::Instant::now()))[..8])
}

/// What a viewer asks of the world; `what` names it.
async fn ask(State(app): State<Arc<App>>, Route(what): Route<String>, Json(body): Json<Value>) -> Response {
    let Some(what) = ASKS.into_iter().find(|known| *known == what) else { return missing() };
    let person = match app.person(what, &body) {
        Ok(person) => person,
        Err(refusal) => return refusal,
    };
    let viewer = format!("tg:{}", person.id);
    let (uid, dev) = (person.id, person.id == DEV);
    let admin = dev || app.admins.contains(&person.id);
    if !dev && !matches!(what, "me" | "move" | "steps" | "look") {
        // Whoever is on the island is not written to about it.
        aside(&app, move |app| app.book.here(uid)).await;
    }
    // The world knows a viewer by a letter that turns into their name as they wish to be shown: see `faces`.
    let shown = app.hub.faces.of(uid).unwrap_or_else(|| person.name.clone());
    match what {
        "people" => {
            let told = aside(&app, move |app| {
                let mut me = app.book.account(uid).unwrap_or_default();
                if let Some(link) = me["code"].as_str().and_then(|code| voice::own_link(&app.book, code)) {
                    (me["share"], me["link"]) = (json!(clan::hand_on(&link, voice::CALL)), json!(link));
                }
                let fed = app.book.with(|db| crate::pay::Book::told(db, uid)).map_or(0, |told| told.fed);
                me["meal"] = json!((fed + voice::MEAL).saturating_sub(unix()));
                json!({"me": me, "hall": app.book.hall(), "ranks": clan::RANKS, "asks": admin.then(|| app.book.asked_out())})
            });
            told.await.map_or_else(|| say(StatusCode::SERVICE_UNAVAILABLE, "Минуту"), done)
        }
        "hide" => {
            let hidden = body["on"] == json!(true);
            match aside(&app, move |app| voice::hide(&app.hub, &app.book, uid, hidden)).await.flatten() {
                Some(face) => done(json!({"hidden": face.hidden, "name": face.name, "status": face.status})),
                None => say(StatusCode::SERVICE_UNAVAILABLE, "Минуту"),
            }
        }
        // Only a request: the admins are told, and the server never sends anything.
        "out" => match aside(&app, move |app| app.book.ask_out(uid)).await.flatten() {
            Some(Some(stars)) => {
                app.admins.iter().for_each(|one| app.tell(*one, format!("Просят вывести {stars} ⭐: {} ({uid}). Решить можно на острове, «Друзья».", person.name)));
                done(json!({"ok": true, "stars": stars}))
            }
            Some(None) => say(StatusCode::CONFLICT, "Вывести можно от 100 звёзд и по одной заявке за раз"),
            None => say(StatusCode::SERVICE_UNAVAILABLE, "Минуту"),
        },
        "settle" if admin => {
            let (id, paid) = (body["id"].as_i64().unwrap_or(0), body["paid"] == json!(true));
            let Some((whose, stars)) = aside(&app, move |app| app.book.settle_out(id, paid, uid)).await.flatten() else { return say(StatusCode::CONFLICT, "Эта заявка уже решена") };
            println!("payout {id}: {stars} stars of {whose}, {} by {uid}", if paid { "paid by hand" } else { "declined" });
            app.tell(whose, if paid { format!("Заявка на {stars} ⭐ выплачена.") } else { format!("Заявку на {stars} ⭐ отклонили, звёзды снова на твоём счету.") });
            done(json!({"ok": true}))
        }
        "feed" => match voice::feed(&app.hub, &app.book, uid).await {
            Some(Ok(name)) => done(json!({"ok": true, "name": name})),
            Some(Err(left)) => say(StatusCode::CONFLICT, &format!("Ещё не проголодался. Обед через {} мин", left.div_ceil(60))),
            None => say(StatusCode::CONFLICT, "Сначала возьми зверя под опеку"),
        },
        "me" => {
            app.hub.send(Ask::Here { viewer });
            // The page asks this once, as it opens: the one place where a viewer is written down as come.
            let tz = body["tz"].as_i64();
            let told = aside(&app, move |app| {
                let code = if dev { None } else { app.book.seen(&Seen { uid, name: &person.name, start: person.start.as_deref(), writes: person.writes, tz, opened: true }) };
                if !dev {
                    app.book.tagged(uid, person.username.as_deref());
                    app.book.visited(uid);
                    if let Some(name) = app.hub.faces.look(&app.book, uid) {
                        app.hub.send(Ask::Named { uid, name });
                    }
                }
                // Whether the page is to ask, at a strong moment of their own animal, if the bot may write to them.
                let ask = !dev && push::on(&app.book) && app.book.letters(uid) == (false, false);
                let ward = app.hub.wards.lock().map_or(Value::Null, |wards| app.hub.faces.whole(wards.mine(uid)).0);
                let mut told = json!({"letters": {"ask": ask}, "admin": admin, "name": person.name, "code": code, "earned": null, "streams": null, "ward": ward});
                if admin {
                    let (stars, orders) = app.book.earned();
                    told["earned"] = json!({"stars": stars, "orders": orders});
                    told["streams"] = json!(app.hub.targets.read().map(|t| t.len()).unwrap_or(0));
                }
                told
            });
            told.await.map_or_else(|| say(StatusCode::SERVICE_UNAVAILABLE, "Минуту"), done)
        }
        // Said now and then by a page that is open: its viewer is here. And what has just happened to their animal.
        "mine" => {
            let (moment, danger) = app.hub.wards.lock().map_or((None, None), |wards| (wards.moment(person.id, unix()).map(str::to_owned), wards.danger(person.id)));
            let ward = app.hub.wards.lock().map_or(Value::Null, |wards| app.hub.faces.whole(wards.mine(person.id)).0);
            let mut told = json!({"moment": moment, "ward": ward});
            if let Some(danger) = danger {
                told["danger"] = json!(danger);
            }
            done(told)
        }
        "push" => {
            let Some(on) = body["on"].as_bool() else { return say(StatusCode::BAD_REQUEST, "Да или нет?") };
            let kept = aside(&app, move |app| {
                let kept = dev || app.book.hush(uid, !on);
                if kept && on && !dev {
                    // The page says that Telegram let the bot write. Were it not so, the first letter finds it out.
                    app.book.may_write(uid, true);
                }
                kept
            });
            if kept.await == Some(true) { done(json!({"on": on})) } else { say(StatusCode::SERVICE_UNAVAILABLE, "Минуту") }
        }
        "vote" => {
            let (reply, answer) = oneshot::channel();
            app.hub.send(Ask::Vote { viewer, choice: body["choice"].as_u64().unwrap_or(99) as usize, reply });
            if answer.await.unwrap_or(false) {
                aside(&app, move |app| app.step(uid, Step::Acted)).await;
                done(json!({"ok": true}))
            } else {
                say(StatusCode::CONFLICT, "Голосование уже закрыто")
            }
        }
        // A choice in a round, or with none only a look at one's own side and record.
        "move" => {
            let choice = body["side"].as_u64().zip(body["what"].as_u64()).map(|(side, what)| (side.min(9) as usize, what.min(9) as u8));
            let (reply, answer) = oneshot::channel();
            app.hub.send(Ask::Move { viewer, shown, choice, reply });
            let Ok((taken, peek)) = answer.await else { return say(StatusCode::SERVICE_UNAVAILABLE, "Минуту") };
            if choice.is_some() && !taken {
                return say(StatusCode::CONFLICT, "Раунд уже закрыт");
            }
            if taken && peek.reader.seen == 0 {
                aside(&app, move |app| app.step(uid, Step::Acted)).await;
            }
            let of = |n: u8| if n == u8::MAX { Value::Null } else { json!(n) };
            let reader = &peek.reader;
            done(json!({"ok": taken, "side": of(peek.side), "what": of(peek.what), "marks": peek.marks, "read": reader.read, "seen": reader.seen, "streak": reader.streak, "best": reader.best, "hit": reader.hit}))
        }
        "steps" => {
            let Some(side) = body["side"].as_u64().filter(|side| *side < 2) else { return say(StatusCode::BAD_REQUEST, "За кого?") };
            let (reply, answer) = oneshot::channel();
            app.hub.send(Ask::Steps { viewer, shown, side: side as usize, steps: body["steps"].as_u64().unwrap_or(1).min(9) as u32, reply });
            done(json!({"ok": answer.await.unwrap_or(false)}))
        }
        // They have gone to see one of the news: the common camera may follow, if several do.
        "look" => {
            if let Some(note) = body["n"].as_u64().and_then(|n| app.hub.note(n)) {
                app.hub.looks(uid, &note);
            }
            done(json!({"ok": true}))
        }
        "cheer" => match body["kind"].as_u64().and_then(|k| Kind::of(k as usize)) {
            Some(kind) => {
                app.hub.send(Ask::Cheer { viewer, kind });
                aside(&app, move |app| app.step(uid, Step::Acted)).await;
                done(json!({"ok": true}))
            }
            None => say(StatusCode::BAD_REQUEST, "Такого вида нет"),
        },
        "adopt" => {
            let (reply, answer) = oneshot::channel();
            app.hub.send(Ask::Adopt { viewer, shown, id: body["id"].as_u64().unwrap_or(0) as u32, swap: body["swap"].as_bool() == Some(true), reply });
            if answer.await.unwrap_or(false) {
                aside(&app, move |app| app.step(uid, Step::Acted)).await;
                done(json!({"ok": true}))
            } else {
                say(StatusCode::CONFLICT, "Этого зверя уже взяли. Выбери другого")
            }
        }
        "find" => {
            let (reply, answer) = oneshot::channel();
            let along = |name: &str| body[name].as_f64().unwrap_or(f64::NAN) as f32;
            app.hub.send(Ask::Find { viewer, shown, id: body["id"].as_u64().unwrap_or(0) as u32, at: Vec2::new(along("x"), along("y")), reply });
            match answer.await.ok().flatten() {
                Some(found) => done({
                    let mut text = found.text;
                    app.hub.faces.reveal(&mut text);
                    json!({"ok": true, "first": found.first, "text": text})
                }),
                None => done(json!({"ok": false})),
            }
        }
        "invoice" | "gift" if body["power"].as_str().is_some_and(is_deed) => {
            let gift = what == "gift" || dev;
            if gift && !admin {
                return say(StatusCode::FORBIDDEN, "Только для админов");
            }
            sell_deed(&app, person, body["power"].as_str().unwrap_or_default(), (gift, !gift && body["balance"] == json!(true))).await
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
            // The price is this moment's, for the order and its invoice alike: one changed later is not theirs.
            let stars = app.hub.price(power);
            let order = Order { id: order_id(&person), uid: person.id, name: person.name, power: power.id().to_owned(), kind: kind.map(|k| k as u8), stars, gift, charge: None };
            let (label, note) = power.words();
            sell(&app, order, None, (label.to_owned(), note.to_owned()), !gift && body["balance"] == json!(true)).await
        }
        "streams" if admin => {
            // Where the video goes: each an address a platform gave for streaming to, with its key in it.
            // The page sends its field line by line, the empty lines too, so that one not taken is told back
            // by its number in the field, never by its words: a line that is no address may still have a key in it.
            let mut refused: Vec<usize> = Vec::new();
            if let Some(list) = body["targets"].as_array() {
                let mut targets: Vec<String> = Vec::new();
                for (line, given) in list.iter().enumerate() {
                    let given = given.as_str().map(str::trim);
                    if given == Some("") {
                        continue;
                    }
                    match given.filter(|target| target_ok(target) && targets.len() < TARGETS) {
                        Some(target) => targets.push(target.to_owned()),
                        None => refused.push(line + 1),
                    }
                }
                // With one line not taken nothing is changed: to save the rest would end the broadcast to the
                // platform whose line had the slip in it.
                if refused.is_empty() {
                    app.book.set("targets", &serde_json::to_string(&targets).unwrap_or_default());
                    if let Ok(mut now) = app.hub.targets.write() {
                        *now = targets;
                    }
                }
            }
            // Whether a player at /tv/ may have video made for it when it goes to no platform.
            if let Some(open) = body["open"].as_bool() {
                app.book.set("tv", if open { "1" } else { "" });
                app.tv_open.store(open, Ordering::Relaxed);
            }
            // Told back without the keys: the platform's name and the key's last letters.
            let shown: Vec<String> = app.hub.targets.read().map(|t| t.iter().map(|target| mask(target)).collect()).unwrap_or_default();
            done(json!({"targets": shown, "refused": refused, "open": app.tv_open.load(Ordering::Relaxed), "tv": app.tv_live()}))
        }
        "desk" if admin => {
            if let Some(set) = body["prices"].as_object()
                && let Err(refusal) = app.reprice(person.id, set)
            {
                return refusal;
            }
            if let Some(given) = body["chat"].as_str() {
                let Some(channel) = chat::channel_of(given) else { return say(StatusCode::BAD_REQUEST, "Это не похоже на канал Twitch: нужно его имя латиницей") };
                if !app.book.set("chat", &channel) {
                    return say(StatusCode::SERVICE_UNAVAILABLE, "Минуту");
                }
                if let Ok(mut now) = app.hub.chat.write() {
                    *now = channel;
                }
            }
            if let Err(refusal) = newspaper(&app, &body).await {
                return refusal;
            }
            let rail = match ton::told(&app, &body) {
                Ok(said) => ton::desk(&app, said),
                Err(refusal) => return refusal,
            };
            let (places, all) = app.book.funnel();
            let powers = Power::ALL.map(|power| json!({"id": power.id(), "label": power.words().0, "stars": app.hub.price(power), "own": power.stars()}));
            done(json!({"prices": powers, "chat": app.hub.channel(), "chat_on": app.hub.chat_on.load(Ordering::Relaxed), "places": places, "all": all, "herald": herald_of(&app.book), "push": push_of(&app.book), "ton": rail}))
        }
        _ => missing(),
    }
}

/// How the channel is, for the admins: which it is, whether the island posts there, what stands in the way, and
/// how many posts it made in a week.
fn herald_of(book: &Book) -> Value {
    let channel = herald::channel(book);
    let posts = book.lately(crate::outbox::MOMENT, unix().saturating_sub(7 * 86_400)).map_or(0, |posts| posts.len());
    json!({"on": herald::on(book), "channel": channel.as_ref().map(|channel| if channel.title.is_empty() { channel.id.to_string() } else { channel.title.clone() }), "trouble": herald::trouble(book), "loose": herald::loose(book), "posts": posts})
}

/// How the evening letters are: whether they go out, how many viewers they could go to, how many went in a day.
fn push_of(book: &Book) -> Value {
    let (may, sent) = book.reach();
    json!({"on": push::on(book), "may": may, "sent": sent})
}

/// An admin's word on the channel and on the evening letters: which channel, and each of the two on or off.
async fn newspaper(app: &App, body: &Value) -> Result<(), Response> {
    let minute = || say(StatusCode::SERVICE_UNAVAILABLE, "Минуту");
    if let Some(given) = body["channel"].as_str() {
        let name = given.trim().trim_start_matches("https://").trim_start_matches("t.me/").trim_start_matches('@');
        let kept = if name.is_empty() {
            herald::unhook(&app.book)
        } else {
            let chat = if name.parse::<i64>().is_ok() { name.to_owned() } else { format!("@{name}") };
            let found = app.bot.call("getChat", json!({"chat_id": chat}), 10).await.ok().filter(|found| found["type"] == "channel");
            let Some((id, title)) = found.and_then(|found| Some((found["id"].as_i64()?, found["title"].as_str().unwrap_or_default().to_owned()))) else {
                return Err(say(StatusCode::BAD_REQUEST, "Telegram не показывает боту такой канал. Сделай бота его админом и попробуй ещё раз"));
            };
            herald::hook(&app.book, id, &title)
        };
        if !kept {
            return Err(minute());
        }
    }
    if let Some(on) = body["herald"].as_bool()
        && !herald::switch(&app.book, on)
    {
        return Err(minute());
    }
    if let Some(on) = body["push"].as_bool()
        && !push::switch(&app.book, on)
    {
        return Err(minute());
    }
    Ok(())
}

/// Whether an address may be streamed to: `rtmp://` or `rtmps://` and then only what such an address is written
/// with. ffmpeg is given all the addresses in one line, parted by `|` with `[…]` before each, and reads a quote
/// or a backslash as hiding the letter after it: one of those in a pasted key would join the next platform's
/// address, key and all, onto this one's and send it to this one's server.
pub fn target_ok(target: &str) -> bool {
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
        .route("/call", get(call))
        .route("/live/{n}/{name}", get(live))
        .route("/art/{*path}", get(|state, path, uri| file(state, path, uri, "art/")))
        .route("/assets/{*path}", get(|state, path, uri| file(state, path, uri, "assets/")))
        .route("/tv/{name}", get(tv))
        .route("/qr/{name}", get(qr))
        .route("/og.png", get(preview))
        .route("/og.jpg", get(waking))
        .route("/api/health", get(health))
        .route("/api/here", post(here))
        .route("/api/life/{id}", get(life))
        .route("/api/annals", get(annals))
        .route("/api/event/{n}", get(event))
        .route("/ton/{name}", get(ton::picture))
        .route("/api/ton", post(ton::order))
        .route("/api/purse", post(ton::purse))
        .route("/api/{what}", post(ask))
        .layer(DefaultBodyLimit::max(BODY))
        // Video is packed as tightly as it will go already: packing each piece again for each viewer is work
        // on the processors the video is made on, for nothing.
        .layer(CompressionLayer::new().compress_when(DefaultPredicate::new().and(NotForContentType::new("video/"))))
        .with_state(app)
}

/// The preview picture, drawn again every ten minutes from the world as it is; and between, one at a time, the
/// cards asked for the channel's posts. Never returns.
pub fn keep_preview(app: &Arc<App>, game: &Path, cards: &Receiver<herald::Card>) {
    let (Ok(pictures), Ok(mut pen)) = (art::load(game), art::pen()) else {
        eprintln!("web: no preview picture: the game's pictures or the font could not be read");
        return;
    };
    let next = || Instant::now() + Duration::from_secs(if app.preview.read().is_ok_and(|p| p.is_empty()) { 8 } else { 600 });
    let mut due = next();
    loop {
        match cards.recv_timeout(due.saturating_duration_since(Instant::now())) {
            Ok(card) => {
                // A picture for a post is not worth the server, which a fall of this thread would stop: the post
                // then goes without one.
                let drawn = catch_unwind(AssertUnwindSafe(|| art::card(&pictures, &mut pen, art::latest(&app.hub), card.spot, &card.title, &card.note).map(|frame| art::encode(&frame, false))));
                if let Ok(Some(png)) = drawn {
                    let _ = card.reply.send(png);
                }
                continue;
            }
            Err(RecvTimeoutError::Timeout) => {}
            // A server that only follows posts nothing.
            Err(RecvTimeoutError::Disconnected) => std::thread::sleep(due.saturating_duration_since(Instant::now())),
        }
        due = next();
        let line = art::timeline(&app.hub);
        if line.looks.len() < 2 {
            continue;
        }
        let frame = art::emblem(&pictures, &mut pen, 1200, 630, ["ОСТРОВ", "спаси его или сожги дотла"], &art::note(&line));
        if let Ok(mut preview) = app.preview.write() {
            *preview = art::encode(&frame, false);
        }
        if let Ok(mut waking) = app.waking.write() {
            *waking = art::encode(&frame, true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hub::Stretch;
    use axum::body::Body;
    use axum::http::{HeaderMap, Request};
    use island_core::feed::Beat;
    use tower::ServiceExt;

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
        let bill = |order: &str, at: u64| Bill { order: order.to_owned(), at };
        let all_unpaid = |_: &str| true;
        let mut held = Vec::new();
        for n in 0..BILLS as u64 {
            assert!(room(&mut held, 1000 + n, all_unpaid), "the {n}th");
            held.push(bill(&format!("o{n}"), 1000 + n));
        }
        assert!(!room(&mut held, 1010, all_unpaid), "one more than a viewer may hold");
        assert_eq!(held.len(), BILLS);
        // One paid is held against them no more.
        assert!(room(&mut held, 1011, |order| order != "o2"));
        held.push(bill("o9", 1011));
        assert!(!room(&mut held, 1012, all_unpaid));
        // Nor is one that has grown old.
        assert!(!room(&mut held, 999 + BILL_AGE, all_unpaid));
        assert!(room(&mut held, 1000 + BILL_AGE, all_unpaid));
        assert_eq!(held.iter().map(|bill| bill.order.as_str()).collect::<Vec<_>>(), ["o1", "o3", "o4", "o9"]);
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

    /// A game's folder with all that a server reads as it starts, each picture a few letters.
    fn laid(name: &str) -> PathBuf {
        let game = std::env::temp_dir().join(format!("island-web-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&game);
        let (web, sprites, tiles) = (game.join("rust/web"), game.join("assets/sprites"), game.join("assets/tiles"));
        for folder in [&web.join("assets"), &sprites, &tiles, &game.join("hls")] {
            std::fs::create_dir_all(folder).expect("a folder");
        }
        for name in PAGE {
            std::fs::write(web.join(name), name).expect("a file");
        }
        for kind in Kind::ALL {
            std::fs::write(sprites.join(format!("{}_atlas.png", kind.life().art)), "png").expect("a file");
            std::fs::write(sprites.join(format!("{}_carcass_atlas.png", kind.life().art)), "png").expect("a file");
        }
        for picture in [sprites.join("shadow.png"), tiles.join("props_atlas.png")] {
            std::fs::write(picture, "png").expect("a file");
        }
        std::fs::write(web.join("index.html"), r#"<script src="/assets/app.js"></script>"#).expect("a file");
        game
    }

    /// A server over that folder, which is also where it keeps its data: a book of its own, no bot, and a world
    /// that answers nothing.
    fn served(game: &Path) -> App {
        let (asks, _) = std::sync::mpsc::channel();
        let book = Arc::new(Book::open(&game.join("orders.db")).expect("a book"));
        let page = read_page(game, "https://island.example").expect("a page");
        App::over(Arc::new(Hub::new(asks)), book, Bot::new(String::new()), HashSet::new(), game.to_path_buf(), page)
    }

    /// What the server answers to one request: its status, its headers, its body.
    async fn answer(app: &Arc<App>, request: Request<Body>) -> (StatusCode, HeaderMap, Vec<u8>) {
        let answer = routes(app.clone()).oneshot(request).await.expect("an answer");
        let (status, headers) = (answer.status(), answer.headers().clone());
        (status, headers, axum::body::to_bytes(answer.into_body(), usize::MAX).await.expect("a body").to_vec())
    }

    fn get(path: &str) -> Request<Body> {
        Request::builder().uri(path).body(Body::empty()).expect("a request")
    }

    /// A viewer's ask as the page sends it, or with no word of what its body is.
    fn post(path: &str, json: bool, body: &str) -> Request<Body> {
        let request = Request::builder().method("POST").uri(path);
        let request = if json { request.header(header::CONTENT_TYPE, "application/json") } else { request };
        request.body(Body::from(body.to_owned())).expect("a request")
    }

    fn said(headers: &HeaderMap, name: header::HeaderName) -> &str {
        headers.get(name).and_then(|value| value.to_str().ok()).unwrap_or("")
    }

    #[tokio::test]
    async fn what_is_kept_for_a_year_answers_at_one_address() {
        let game = laid("address");
        let app = Arc::new(served(&game));
        app.hub.push(Stretch { n: 901_234_567, beat: Beat::default(), patches: Vec::new(), beat_json: b"{}".to_vec(), patch_json: HashMap::from([((1, 2), b"[]".to_vec())]) });
        let build = app.build.clone();
        let short = "public, max-age=600";
        for (path, kept) in [("/live/901234567/beat.json".to_owned(), FOR_EVER), ("/live/901234567/1_2.json".to_owned(), FOR_EVER), (format!("/assets/{build}/app.js"), FOR_EVER), ("/assets/app.js".to_owned(), short), ("/art/shadow.png".to_owned(), short)] {
            let (status, headers, _) = answer(&app, get(&path)).await;
            assert_eq!((status, said(&headers, header::CACHE_CONTROL)), (StatusCode::OK, kept), "{path}");
        }
        // The same things spelled another way: a letter as %xx, a nought before the number, a word after a `?`.
        let spelled = [
            "/live/%3901234567/beat.json".to_owned(),
            "/live/901234567/b%65at.json".to_owned(),
            "/live/901234567/beat%2Ejson".to_owned(),
            "/live/901234567/%31_2.json".to_owned(),
            "/live/0901234567/beat.json".to_owned(),
            "/live/901234567/beat.json?x=1".to_owned(),
            format!("/assets/{build}/app%2Ejs"),
            format!("/assets/{build}%2Fapp.js"),
            format!("/assets/{build}/app.js?v=2"),
            "/assets/app%2ejs".to_owned(),
            "/art/shadow%2Epng".to_owned(),
            "/art/shadow.png?x".to_owned(),
        ];
        for path in spelled {
            let (status, headers, _) = answer(&app, get(&path)).await;
            assert_eq!((status, said(&headers, header::CACHE_CONTROL)), (StatusCode::NOT_FOUND, "no-store"), "{path}");
        }
        let _ = std::fs::remove_dir_all(&game);
    }

    #[tokio::test]
    async fn video_is_made_for_no_one_who_merely_asks() {
        let game = laid("video");
        let app = Arc::new(served(&game));
        std::fs::write(game.join("hls/live.m3u8"), "#EXTINF:2.0,\ns1.ts\n".repeat(200)).expect("a file");
        std::fs::write(game.join("hls/s1.ts"), "v".repeat(4000)).expect("a file");
        let list_from = |age: u64| {
            let list = std::fs::File::options().write(true).open(game.join("hls/live.m3u8")).expect("the list");
            list.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(age)).expect("its time");
        };
        list_from(60);
        let wanted = || app.hub.tv_wanted.load(Ordering::Relaxed);
        // The player is shut, as it is until an admin opens it, and no video is being made: a run's files left on
        // the disk are not served, and whatever is asked no video is wanted.
        let (status, headers, _) = answer(&app, get("/tv/live.m3u8")).await;
        assert_eq!((status, said(&headers, header::RETRY_AFTER)), (StatusCode::SERVICE_UNAVAILABLE, "3"));
        for path in ["/tv/s1.ts", "/tv/x", "/tv/x.m3u8"] {
            assert_eq!(answer(&app, get(path)).await.0, StatusCode::NOT_FOUND, "{path}");
        }
        assert_eq!(wanted(), 0);
        // Video made for a platform is there for a player too, each thing at its one address and a piece not
        // packed a second time; and still nothing asked here keeps it going.
        app.hub.tv_on.store(1, Ordering::Relaxed);
        let packed = |path: &str| Request::builder().uri(path).header(header::ACCEPT_ENCODING, "gzip").body(Body::empty()).expect("a request");
        let (status, headers, _) = answer(&app, packed("/tv/live.m3u8")).await;
        assert_eq!((status, said(&headers, header::CACHE_CONTROL), said(&headers, header::CONTENT_ENCODING)), (StatusCode::OK, "public, max-age=1", "gzip"));
        let (status, headers, body) = answer(&app, packed("/tv/s1.ts")).await;
        assert_eq!((status, said(&headers, header::CACHE_CONTROL), said(&headers, header::CONTENT_TYPE)), (StatusCode::OK, "public, max-age=60", "video/mp2t"));
        assert_eq!((said(&headers, header::CONTENT_ENCODING), body.len()), ("", 4000), "video is sent as it is");
        for path in ["/tv/s1%2Ets", "/tv/s1.ts?x=1", "/tv/live%2Em3u8", "/tv/s2.ts", "/tv/x"] {
            assert_eq!(answer(&app, get(path)).await.0, StatusCode::NOT_FOUND, "{path}");
        }
        assert_eq!(wanted(), 0);
        // Nor is this server's own video needed for that: one that follows it writes the list both can see.
        app.hub.tv_on.store(0, Ordering::Relaxed);
        list_from(0);
        assert_eq!(answer(&app, get("/tv/live.m3u8")).await.0, StatusCode::OK);
        list_from(60);
        // The player opened: its list, and nothing else asked for, says that video is wanted.
        app.tv_open.store(true, Ordering::Relaxed);
        for path in ["/tv/s1.ts", "/tv/x", "/tv/live%2Em3u8", "/tv/live.m3u8?x=1"] {
            assert_eq!(answer(&app, get(path)).await.0, StatusCode::NOT_FOUND, "{path}");
        }
        assert_eq!(wanted(), 0);
        assert_eq!(answer(&app, get("/tv/live.m3u8")).await.0, StatusCode::SERVICE_UNAVAILABLE, "asked for before the first seconds are made");
        assert!(wanted() > 0);
        let _ = std::fs::remove_dir_all(&game);
    }

    #[tokio::test]
    async fn a_page_is_counted_only_when_it_says_so_as_the_page_does() {
        let game = laid("here");
        let app = Arc::new(served(&game));
        let watching = || app.hub.watching.lock().map_or(0, |seen| seen.len());
        // As a page of another site could have its visitors send it: with no word that it is JSON.
        let (status, _, _) = answer(&app, post("/api/here", false, r#"{"id":"k3j9x0q2ab"}"#)).await;
        assert_eq!((status, watching()), (StatusCode::UNSUPPORTED_MEDIA_TYPE, 0));
        let (status, _, body) = answer(&app, post("/api/here", true, r#"{"id":"k3j9x0q2ab"}"#)).await;
        assert_eq!((status, body, watching()), (StatusCode::OK, br#"{"watching":1}"#.to_vec(), 1));
        // A number no page makes is answered and not counted; more than a page ever sends is not read.
        let (status, _, _) = answer(&app, post("/api/here", true, r#"{"id":"no page's"}"#)).await;
        assert_eq!((status, watching()), (StatusCode::OK, 1));
        let (status, _, _) = answer(&app, post("/api/here", true, &format!(r#"{{"id":"{}"}}"#, "a".repeat(BODY)))).await;
        assert_eq!((status, watching()), (StatusCode::PAYLOAD_TOO_LARGE, 1));
        let (status, _, _) = answer(&app, post("/api/me", true, &format!(r#"{{"init":"{}"}}"#, "a".repeat(BODY)))).await;
        assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
        let _ = std::fs::remove_dir_all(&game);
    }

    #[tokio::test]
    async fn the_preview_key_does_all_that_an_admin_does() {
        let game = laid("preview");
        let mut app = served(&game);
        app.dev = "a-long-preview-key".to_owned();
        let app = Arc::new(app);
        // One viewer is heard once a second: between two asks of this test that second is forgotten.
        let ask = async |what: &str, body: Value| {
            app.last.lock().expect("the asks").clear();
            let (status, _, told) = answer(&app, post(&format!("/api/{what}"), true, &body.to_string())).await;
            (status, serde_json::from_slice::<Value>(&told).unwrap_or_default())
        };
        let key = "dev:a-long-preview-key";
        let (status, me) = ask("me", json!({"init": key})).await;
        assert_eq!((status, &me["admin"], &me["name"]), (StatusCode::OK, &json!(true), &json!("Разработчик")));
        // A power is had for nothing, as an admin's gift is, and none is held as an invoice not paid.
        for what in ["invoice", "gift"] {
            assert_eq!(ask(what, json!({"init": key, "power": "rain"})).await, (StatusCode::OK, json!({"ok": true, "link": "dev"})), "{what}");
        }
        assert_eq!((app.book.in_state("paid").len(), app.bills.lock().expect("the bills").len()), (2, 0));
        assert_eq!(ask("cheer", json!({"init": key, "kind": 0})).await, (StatusCode::OK, json!({"ok": true})));
        // The streams and the player's switch. An empty line is passed over and keeps its number.
        let lines = ["", "rtmp://a.example/live2/abcd-efgh-ijkl-mnop", "", "  rtmps://b.example/app/k  "];
        let (status, told) = ask("streams", json!({"init": key, "targets": lines})).await;
        assert_eq!((status, &told["targets"], &told["refused"], &told["open"]), (StatusCode::OK, &json!(["a.example …mnop", "b.example …"]), &json!([]), &json!(false)));
        // One line that is no address, and nothing is changed: the streams go on where they went.
        let (_, told) = ask("streams", json!({"init": key, "targets": ["rtmp://c.example/app/key", "", "", "nonsense"]})).await;
        assert_eq!((&told["targets"], &told["refused"]), (&json!(["a.example …mnop", "b.example …"]), &json!([4])));
        let (_, told) = ask("streams", json!({"init": key, "open": true})).await;
        assert_eq!((&told["targets"], &told["open"], app.book.get("tv").as_deref()), (&json!(["a.example …mnop", "b.example …"]), &json!(true), Some("1")), "the switch by itself leaves the streams");
        let (_, told) = ask("streams", json!({"init": key, "targets": []})).await;
        assert_eq!((&told["targets"], &told["open"]), (&json!([]), &json!(true)));
        // Another key, or the same words where no key is set, is nobody.
        let (status, told) = ask("me", json!({"init": "dev:another-key"})).await;
        assert_eq!((status, &told["error"]), (StatusCode::UNAUTHORIZED, &json!("Ключ предпросмотра не подошёл")));
        assert_eq!(ask("streams", json!({"init": "", "open": false})).await.0, StatusCode::UNAUTHORIZED);
        let shut = Arc::new(served(&game));
        let (status, _, _) = answer(&shut, post("/api/me", true, &json!({"init": key}).to_string())).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        let _ = std::fs::remove_dir_all(&game);
    }

    #[tokio::test]
    async fn the_admins_desk_sets_prices_and_names_the_chat() {
        let game = laid("desk");
        let mut app = served(&game);
        app.dev = "a-long-preview-key".to_owned();
        let app = Arc::new(app);
        let desk = async |body: Value| {
            app.last.lock().expect("the asks").clear();
            let mut body = body;
            body["init"] = json!("dev:a-long-preview-key");
            let (status, _, told) = answer(&app, post("/api/desk", true, &body.to_string())).await;
            (status, serde_json::from_slice::<Value>(&told).unwrap_or_default())
        };
        let rain = |told: &Value| told["prices"].as_array().and_then(|all| all.iter().find(|one| one["id"] == "rain").cloned()).unwrap_or_default();
        let (status, told) = desk(json!({})).await;
        assert_eq!((status, rain(&told), &told["chat"]), (StatusCode::OK, json!({"id": "rain", "label": "Ливень", "stars": 25, "own": 25}), &json!("")));
        let (_, told) = desk(json!({"prices": {"rain": 30}})).await;
        assert_eq!((rain(&told)["stars"].as_u64(), app.hub.price(Power::Rain)), (Some(30), 30));
        // One that cannot be, and nothing is changed; what is in force is what the book keeps for the next start.
        let (status, _) = desk(json!({"prices": {"rain": 40, "fire": 0}})).await;
        assert_eq!((status, app.hub.price(Power::Rain)), (StatusCode::BAD_REQUEST, 30));
        assert_eq!(prices::read(&app.book.get("prices").unwrap_or_default()), *app.hub.prices.read().expect("the prices"));
        let (_, told) = desk(json!({"chat": "https://www.twitch.tv/Island_Live"})).await;
        assert_eq!((&told["chat"], app.hub.channel().as_str(), app.book.get("chat").as_deref()), (&json!("island_live"), "island_live", Some("island_live")));
        assert_eq!(desk(json!({"chat": "остров"})).await.0, StatusCode::BAD_REQUEST);
        assert_eq!(app.hub.channel(), "island_live");
        let (_, told) = desk(json!({"chat": ""})).await;
        assert_eq!((&told["chat"], app.book.get("chat").as_deref()), (&json!(""), Some("")), "turned off, and off after a restart too");
        assert_eq!(app.book.funnel().1.came, 0, "one who came by the preview's key is counted nowhere");
        // What the video says is told to the server that makes it, at an address of its own.
        *app.hub.calls.write().expect("the calls") = vec!["Последние волки. Спаси".to_owned()];
        assert_eq!(answer(&app, get("/call")).await.2, r#"["Последние волки. Спаси"]"#.as_bytes());
        let _ = std::fs::remove_dir_all(&game);
    }

    #[tokio::test]
    async fn a_viewer_is_followed_from_the_link_to_the_invoice_whose_price_stays() {
        let game = laid("funnel");
        // Telegram on this machine: every invoice asked of it is kept.
        let asked: Arc<Mutex<Vec<Value>>> = Arc::default();
        let kept = asked.clone();
        let telegram = move |Json(body): Json<Value>| {
            kept.lock().expect("the invoices").push(body);
            async { Json(json!({"ok": true, "result": "https://t.me/$link"})) }
        };
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await.expect("a port");
        let address = listener.local_addr().expect("an address");
        tokio::spawn(axum::serve(listener, Router::new().fallback(telegram)).into_future());
        let mut app = served(&game);
        app.bot = Bot::of_a_test(format!("http://{address}"));
        // Kept to the end, so that the world is there to be asked, though it says nothing.
        let (asks, _asked_of_the_world) = std::sync::mpsc::channel();
        app.hub = Arc::new(Hub::new(asks));
        let app = Arc::new(app);
        let init = crate::tg::tests::signed_from("123:abc", 10, unix(), r#"{"id":42,"first_name":"Аня"}"#, Some("ch_12-p_rain"));
        let ask = async |what: &str, body: Value| {
            let mut body = body;
            body["init"] = json!(init);
            let (status, _, told) = answer(&app, post(&format!("/api/{what}"), true, &body.to_string())).await;
            (status, serde_json::from_slice::<Value>(&told).unwrap_or_default())
        };
        let how_far = || {
            let (places, all) = app.book.funnel();
            (places.first().map(|place| place.src.clone()), [all.opened, all.acted, all.billed, all.paid])
        };
        let (status, me) = ask("me", json!({"tz": 180})).await;
        assert_eq!((status, &me["admin"], how_far()), (StatusCode::OK, &json!(false), (Some("ch_12".to_owned()), [1, 0, 0, 0])));
        assert_eq!(me["code"].as_str().map(str::len), Some(10));
        // In the same second another thing may be asked for, the same thing may not; and nothing there is not.
        assert_eq!(ask("cheer", json!({"kind": 0})).await.0, StatusCode::OK);
        app.last.lock().expect("the asks").insert((42, "me"), unix());
        assert_eq!(ask("me", json!({})).await.0, StatusCode::TOO_MANY_REQUESTS);
        assert_eq!((ask("other", json!({})).await.0, ask("desk", json!({"prices": {"rain": 5}})).await.0), (StatusCode::NOT_FOUND, StatusCode::NOT_FOUND));
        assert_eq!(how_far().1, [1, 1, 0, 0]);
        app.hub.prices.write().expect("the prices").insert("rain".to_owned(), 30);
        assert_eq!(ask("invoice", json!({"power": "rain"})).await, (StatusCode::OK, json!({"link": "https://t.me/$link"})));
        app.hub.prices.write().expect("the prices").insert("rain".to_owned(), 45);
        let invoice = asked.lock().expect("the invoices")[0].clone();
        assert_eq!(invoice["prices"][0]["amount"], json!(30));
        assert_eq!(app.book.unpaid(invoice["payload"].as_str().unwrap_or_default()).map(|order| order.stars), Some(30), "raised since, the price of an invoice is the one it was made at");
        assert_eq!(how_far().1, [1, 1, 1, 0]);
        let _ = std::fs::remove_dir_all(&game);
    }

    #[tokio::test]
    async fn the_channel_and_the_letters_are_the_admins_to_turn_on() {
        let game = laid("herald");
        // Telegram knows one channel; whatever else is asked for is not there.
        let telegram = crate::pay::tests::Telegram::new(|_, body| if body["chat_id"] == "@island_live" { Ok(json!({"id": -1001, "type": "channel", "title": "Остров"})) } else { Err("Bad Request: chat not found".to_owned()) }).await;
        let mut app = served(&game);
        (app.bot, app.dev) = (telegram.bot.clone(), "a-long-preview-key".to_owned());
        let app = Arc::new(app);
        let init = crate::tg::tests::signed_from("123:abc", 10, unix(), r#"{"id":42,"first_name":"Аня"}"#, None);
        let ask = async |init: &str, what: &str, body: Value| {
            app.last.lock().expect("the asks").clear();
            let mut body = body;
            body["init"] = json!(init);
            let (status, _, told) = answer(&app, post(&format!("/api/{what}"), true, &body.to_string())).await;
            (status, serde_json::from_slice::<Value>(&told).unwrap_or_default())
        };
        let admin = "dev:a-long-preview-key";
        let (_, told) = ask(admin, "desk", json!({})).await;
        assert_eq!((&told["herald"], &told["push"]), (&json!({"on": false, "channel": null, "trouble": "", "loose": "", "posts": 0}), &json!({"on": false, "may": 0, "sent": 0})), "dark until an admin says so");
        assert_eq!(ask(&init, "me", json!({})).await.1["letters"], json!({"ask": false}), "and no one is asked for letters that are not sent");
        assert_eq!(ask(admin, "desk", json!({"channel": "@other"})).await.0, StatusCode::BAD_REQUEST);
        let (_, told) = ask(admin, "desk", json!({"channel": "https://t.me/island_live", "herald": true, "push": true})).await;
        assert_eq!((&told["herald"]["on"], &told["herald"]["channel"], &told["push"]["on"]), (&json!(true), &json!("Остров"), &json!(true)));
        assert_eq!(ask(&init, "desk", json!({"push": false})).await.0, StatusCode::NOT_FOUND, "a viewer's word changes nothing");
        // Now a viewer who has not let the bot write is asked at a moment of their animal's, until they said yes or no.
        assert_eq!(ask(&init, "me", json!({})).await.1["letters"], json!({"ask": true}));
        assert_eq!(ask(&init, "mine", json!({})).await, (StatusCode::OK, json!({"moment": null, "ward": null})));
        assert_eq!(ask(&init, "push", json!({"on": true})).await, (StatusCode::OK, json!({"on": true})));
        assert_eq!((app.book.letters(42), ask(&init, "me", json!({})).await.1["letters"].clone()), ((true, false), json!({"ask": false})));
        assert_eq!(ask(&init, "push", json!({"on": false})).await.0, StatusCode::OK);
        assert_eq!(app.book.letters(42), (true, true));
        assert_eq!(ask(&init, "push", json!({})).await.0, StatusCode::BAD_REQUEST);
        let (_, told) = ask(admin, "desk", json!({"channel": "", "herald": false, "push": false})).await;
        assert_eq!((&told["herald"]["on"], &told["herald"]["channel"], &told["push"]["on"]), (&json!(false), &Value::Null, &json!(false)));
        let _ = std::fs::remove_dir_all(&game);
    }

    #[tokio::test]
    async fn a_power_is_paid_for_in_ton_from_the_plain_page_and_only_while_the_owners_take_it() {
        let game = laid("ton");
        let mut app = served(&game);
        app.dev = "a-long-preview-key".to_owned();
        let opened = |app: &App| ton::Rail::open(&app.book, ton::tests::ADDRESS, "http://127.0.0.1:9", String::new()).map(Arc::new);
        let mut app = Arc::new(app);
        let ask = async |app: &Arc<App>, what: &str, body: Value| {
            app.last.lock().expect("the asks").clear();
            let (status, _, told) = answer(app, post(&format!("/api/{what}"), true, &body.to_string())).await;
            (status, serde_json::from_slice::<Value>(&told).unwrap_or_default())
        };
        let offered = async |app: &Arc<App>| serde_json::from_slice::<Value>(&answer(app, get("/now")).await.2).unwrap_or_default()["ton"].clone();
        let (rain, admin) = (json!({"init": "", "power": "rain", "name": "  Аня "}), "dev:a-long-preview-key");
        // With no address there is no such thing here at all; with one, it waits for a rate.
        assert_eq!((ask(&app, "ton", rain.clone()).await.0, ask(&app, "purse", json!({})).await.0, offered(&app).await), (StatusCode::NOT_FOUND, StatusCode::NOT_FOUND, Value::Null));
        assert_eq!(ask(&app, "desk", json!({"init": admin, "ton": 250})).await.1["ton"], Value::Null);
        let rail = opened(&app);
        Arc::get_mut(&mut app).expect("no one else has it").ton = rail;
        assert_eq!((ask(&app, "ton", rain.clone()).await.0, offered(&app).await), (StatusCode::NOT_FOUND, Value::Null));
        for bad in [json!(-1), json!(1.5), json!("250"), json!(100_001)] {
            assert_eq!(ask(&app, "desk", json!({"init": admin, "ton": bad})).await.0, StatusCode::BAD_REQUEST);
        }
        let (_, told) = ask(&app, "desk", json!({"init": admin, "ton": 250})).await;
        assert_eq!((&told["ton"]["rate"], &told["ton"]["got"], &told["ton"]["lost"]), (&json!(250), &json!("0"), &json!([])));
        // Each price is the one in stars by the rate, an admin's own price too.
        assert_eq!((&offered(&app).await["rain"], &offered(&app).await["meteor"]), (&json!("0.1"), &json!("1")));
        app.hub.prices.write().expect("the prices").insert("rain".to_owned(), 50);
        assert_eq!(offered(&app).await["rain"], json!("0.2"));
        // Not within Telegram, and not under a name that is an address.
        assert_eq!(ask(&app, "ton", json!({"init": "query_id=1", "power": "rain"})).await.0, StatusCode::FORBIDDEN);
        for refused in [json!({"power": "aurora"}), json!({"power": "ark"}), json!({"power": "rain", "name": "t.me/casino"})] {
            assert_eq!(ask(&app, "ton", refused.clone()).await.0, StatusCode::BAD_REQUEST, "{refused}");
        }
        let (status, bill) = ask(&app, "ton", rain.clone()).await;
        let (code, key) = (bill["code"].as_str().unwrap_or_default().to_owned(), bill["key"].as_str().unwrap_or_default().to_owned());
        assert_eq!((status, &bill["ton"], &bill["price"], key.len()), (StatusCode::OK, &json!("0.2"), &json!("0.2"), 32));
        assert_eq!(bill["link"], json!(format!("ton://transfer/{}?amount=200000000&text={code}", ton::tests::ADDRESS)));
        let (status, headers, body) = answer(&app, get(&format!("/ton/{code}.png"))).await;
        assert_eq!((status, said(&headers, header::CONTENT_TYPE), said(&headers, header::CACHE_CONTROL), body.starts_with(b"\x89PNG")), (StatusCode::OK, "image/png", "no-store", true));
        for path in ["/ton/ISL-000000.png".to_owned(), format!("/ton/{code}"), "/ton/.png".to_owned()] {
            assert_eq!(answer(&app, get(&path)).await.0, StatusCode::NOT_FOUND, "{path}");
        }
        // Everyone can read the code on the chain: without the key it tells nothing.
        let (_, told) = ask(&app, "purse", json!({"key": key, "code": code})).await;
        assert_eq!((&told["credit"], &told["order"], &told["got"], &told["fresh"]), (&json!("0"), &json!("wait"), &json!("0"), &json!(false)));
        for other in [json!({"code": code}), json!({"key": "0".repeat(32), "code": code}), json!({"key": code, "code": code})] {
            assert_eq!(ask(&app, "purse", other).await.1, json!({"credit": "0", "fresh": false}));
        }
        // Credit covers the next one: it is paid at once, under the name typed.
        assert!(app.book.with(|db| db.execute("INSERT INTO ton_ledger SELECT 'in:h', purse, 250000000, 1 FROM ton_codes", [])).is_some());
        let mut again = rain.clone();
        again["key"] = json!(key);
        assert_eq!(ask(&app, "ton", again.clone()).await, (StatusCode::OK, json!({"key": key, "paid": true})));
        let paid = app.book.in_state("paid");
        assert_eq!((paid.len(), paid[0].name.as_str(), paid[0].uid, paid[0].stars), (1, "Аня", 0, 50));
        assert_eq!(ask(&app, "purse", json!({"key": key})).await.1["credit"], json!("0.05"));
        // What is left goes towards the next.
        let (_, bill) = ask(&app, "ton", again).await;
        assert_eq!((&bill["ton"], &bill["price"]), (&json!("0.15"), &json!("0.2")));
        // The key is in a cookie too, and with that alone the page is told its key again.
        let with = |path: &str, cookie: &str, body: Value| {
            let mut request = post(path, true, &body.to_string());
            request.headers_mut().insert(header::COOKIE, cookie.parse().expect("a cookie"));
            request
        };
        let (_, headers, told) = answer(&app, with("/api/purse", &format!("a=b; purse={key}"), json!({}))).await;
        assert_eq!(serde_json::from_slice::<Value>(&told).unwrap_or_default(), json!({"credit": "0.05", "fresh": false, "key": key}));
        let cookie = said(&headers, header::SET_COOKIE);
        assert!(cookie.starts_with(&format!("purse={key}; Path=/api/;")) && cookie.contains("HttpOnly") && cookie.contains("Secure") && cookie.contains("SameSite=Strict"), "{cookie}");
        assert!(said(&answer(&app, post("/api/purse", true, "{}")).await.1, header::SET_COOKIE).is_empty(), "no key, no cookie");
        // In another browser the key typed opens the same purse; one that was never here opens nothing.
        let (status, told) = ask(&app, "purse", json!({"join": format!(" {} ", key.to_uppercase())})).await;
        assert_eq!((status, &told["credit"], &told["key"]), (StatusCode::OK, &json!("0.05"), &json!(key)));
        assert_eq!((ask(&app, "purse", json!({"join": "1".repeat(32)})).await.0, ask(&app, "purse", json!({"join": code})).await.0), (StatusCode::NOT_FOUND, StatusCode::BAD_REQUEST));
        // An answer lost on its way is asked for again by the same number: one order, one payment.
        assert!(app.book.with(|db| db.execute("INSERT INTO ton_ledger SELECT 'in:h2', purse, 400000000, 1 FROM ton_codes WHERE code=?1", [&code])).is_some());
        let mut wish = rain.clone();
        (wish["key"], wish["once"]) = (json!(key), json!("0123456789abcdef"));
        for _ in 0..8 {
            assert_eq!(ask(&app, "ton", wish.clone()).await, (StatusCode::OK, json!({"key": key, "paid": true})), "however often: it is no new order");
        }
        assert_eq!((app.book.in_state("paid").len(), &ask(&app, "purse", json!({"key": key})).await.1["credit"]), (2, &json!("0.25")));
        // Its half hour over, it is not called too late before the chain was read so far.
        assert!(app.book.with(|db| db.execute("UPDATE ton_codes SET made=made - 1900 WHERE code=?1", [&code])).is_some());
        assert_eq!(ask(&app, "purse", json!({"key": key, "code": code})).await.1["order"], json!("look"));
        // An admin is shown two purses before one is moved into the other.
        let (_, stranger) = ask(&app, "ton", rain.clone()).await;
        let pair = |sure: bool| json!({"init": admin, "ton_move": {"from": code, "to": stranger["code"], "sure": sure}});
        assert_eq!(ask(&app, "desk", pair(false)).await.1["ton"]["pair"], json!({"credit": "0.25", "same": false}));
        assert_eq!(ask(&app, "desk", pair(true)).await.1["ton"]["pair"], json!({"moved": "0.25"}));
        assert_eq!((&ask(&app, "purse", json!({"key": key})).await.1["credit"], &ask(&app, "purse", json!({"key": stranger["key"]})).await.1["credit"]), (&json!("0"), &json!("0.25")));
        assert_eq!(ask(&app, "desk", json!({"init": admin, "ton_move": {"from": "вася", "to": code}})).await.0, StatusCode::BAD_REQUEST);
        assert_eq!(ask(&app, "desk", json!({"init": admin, "ton_give": {"hash": "ab".repeat(32), "code": code}})).await.0, StatusCode::NOT_FOUND);
        assert_eq!(ask(&app, "desk", pair(false)).await.1["ton"]["pair"], json!({"credit": "0", "same": false}));
        // Turned off, nothing more is sold, and what a donor has is still told.
        let (_, told) = ask(&app, "desk", json!({"init": admin, "ton": 0})).await;
        assert_eq!((&told["ton"]["rate"], &told["ton"]["credit"], offered(&app).await), (&json!(0), &json!("0.25"), Value::Null));
        assert_eq!((ask(&app, "ton", rain).await.0, ask(&app, "purse", json!({"key": key})).await.1["credit"].clone()), (StatusCode::NOT_FOUND, json!("0")));
        let _ = std::fs::remove_dir_all(&game);
    }

    #[tokio::test]
    async fn a_code_is_drawn_for_our_own_door_only() {
        let game = laid("qr");
        let app = Arc::new(served(&game));
        assert_eq!(answer(&app, get("/qr/web.png")).await.0, StatusCode::NOT_FOUND, "no bot yet, no door");
        assert!(app.book.set("door", "https://t.me/island_bot?startapp="));
        for path in ["/qr/web.png", "/qr/web-p_ark_2.png"] {
            let (status, headers, body) = answer(&app, get(path)).await;
            assert_eq!((status, said(&headers, header::CONTENT_TYPE)), (StatusCode::OK, "image/png"), "{path}");
            assert!(body.starts_with(b"\x89PNG"), "{path}");
        }
        for path in ["/qr/web", "/qr/.png", "/qr/web.png?x=1", "/qr/w%65b.png", "/qr/we%26b.png", "/qr/WEB.png"] {
            assert_eq!(answer(&app, get(path)).await.0, StatusCode::NOT_FOUND, "{path}");
        }
        let _ = std::fs::remove_dir_all(&game);
    }

    #[test]
    fn an_invoice_is_an_order_in_the_book_and_only_so_many_wait() {
        let game = laid("bills");
        let app = served(&game);
        let order = |n: usize, uid: i64| Order { id: format!("o{uid}n{n}"), uid, name: "Вася".to_owned(), power: Power::Rain.id().to_owned(), kind: None, stars: Power::Rain.stars(), gift: false, charge: None };
        for n in 0..BILLS {
            assert_eq!(app.bill(&order(n, 7), None), Billing::Made, "the {n}th");
            assert!(app.book.unpaid(&format!("o7n{n}")).is_some());
        }
        // One more is refused before anything is written, and another viewer is not held to this one's count.
        assert_eq!(app.bill(&order(BILLS, 7), None), Billing::Full);
        assert!(app.book.unpaid(&format!("o7n{BILLS}")).is_none());
        assert_eq!(app.bill(&order(0, 8), None), Billing::Made);
        // An order the book does not take, here one it has already, is not counted.
        assert_eq!(app.bill(&order(0, 8), None), Billing::Failed);
        assert_eq!(app.bills.lock().expect("the bills")[&8].len(), 1);
        let _ = std::fs::remove_dir_all(&game);
    }

    #[tokio::test]
    async fn every_thing_a_page_asks_for_is_known_here() {
        let game = laid("asks");
        let mut app = served(&game);
        app.dev = "a-long-preview-key".to_owned();
        let app = Arc::new(app);
        for what in ASKS {
            let (status, ..) = answer(&app, post(&format!("/api/{what}"), true, r#"{"init": "dev:a-long-preview-key"}"#)).await;
            assert_ne!(status, StatusCode::NOT_FOUND, "{what}");
        }
        let _ = std::fs::remove_dir_all(&game);
    }

    /// A world standing by with cards on its table, that answers what the server asks of it; and the card to buy.
    fn dealt(game: &Path) -> (App, Deed, Arc<Mutex<island_world::World>>) {
        let mut world = island_world::World::new(7, 1);
        (0..300).for_each(|_| world.step());
        let card = world.offers().next().cloned().expect("a card");
        let world = Arc::new(Mutex::new(world));
        let (asks, asked) = std::sync::mpsc::channel();
        let theirs = world.clone();
        std::thread::spawn(move || {
            for ask in asked {
                let world = theirs.lock().expect("the world");
                if let Ask::Deal { id, reply } = ask {
                    let _ = reply.send(world.deck.find(&id).map(|deed| (Box::new(deed.clone()), world.payable(deed).map_err(|refused| format!("{refused:?}")))));
                }
            }
        });
        let mut app = served(game);
        app.hub = Arc::new(Hub::new(asks));
        (app, card, world)
    }

    /// Telegram as far as an invoice goes: it keeps what it was asked for, and gives a link.
    async fn telegram(kept: Arc<Mutex<Vec<Value>>>) -> Bot {
        let answer = move |Json(body): Json<Value>| {
            let kept = kept.clone();
            async move {
                kept.lock().expect("the bills").push(body);
                Json(json!({"ok": true, "result": "https://t.me/$bill"}))
            }
        };
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await.expect("a port");
        let address = listener.local_addr().expect("an address");
        tokio::spawn(axum::serve(listener, Router::new().fallback(answer)).into_future());
        Bot::of_a_test(format!("http://{address}"))
    }

    #[tokio::test]
    async fn a_cards_invoice_is_the_card_as_the_world_has_it_and_stays_so() {
        let game = laid("cards");
        let (mut app, card, world) = dealt(&game);
        let bills: Arc<Mutex<Vec<Value>>> = Arc::default();
        app.bot = telegram(bills.clone()).await;
        let app = Arc::new(app);
        let told = async |app: &Arc<App>, id: &str, gift: bool| {
            let answer = sell_deed(app, Person { id: 7, name: "Вася".to_owned(), username: None, start: None, writes: false }, id, (gift, false)).await;
            let status = answer.status();
            let body = axum::body::to_bytes(answer.into_body(), usize::MAX).await.expect("a body");
            (status, serde_json::from_slice::<Value>(&body).unwrap_or_default())
        };
        assert_eq!(told(&app, &card.id, false).await, (StatusCode::OK, json!({"link": "https://t.me/$bill"})));
        let bill = bills.lock().expect("the bills")[0].clone();
        assert_eq!((&bill["title"], &bill["description"], &bill["currency"]), (&json!(card.name), &json!(card.effect), &json!("XTR")));
        assert_eq!(bill["prices"], json!([{"label": card.name, "amount": card.price}]));
        let id = bill["payload"].as_str().expect("an order").to_owned();
        let order = app.book.unpaid(&id).expect("in the book");
        assert_eq!((order.stars, order.power.as_str(), order.kind), (card.price, card.id.as_str(), None));
        let frozen = app.book.deed(&id).expect("read").expect("a deed");
        // The card goes from the table, its line changes: what was sold is as it was.
        {
            let mut world = world.lock().expect("the world");
            world.enact(&card, "Петя").expect("bought by another");
            (0..700).for_each(|_| world.step());
        }
        assert_eq!(app.book.deed(&id), Some(Some(frozen.clone())));
        assert_eq!(Deed { expires_at: card.expires_at, ..frozen }, card);
        // Gone from the table for good, or never there: no invoice, whatever else a page may say of it.
        for id in [card.id.as_str(), "deed-ffffffff", "deed-"] {
            let (status, body) = told(&app, id, false).await;
            assert_eq!((status, &body["error"]), (StatusCode::CONFLICT, &json!(GONE)), "{id}");
        }
        assert_eq!(bills.lock().expect("the bills").len(), 1);
        // The admins put the deck away: nothing is sold and nothing is shown, and a gift is still given.
        let another = world.lock().expect("the world").offers().next().cloned().expect("a card");
        if let Ok(mut now) = app.hub.now.write() {
            now.deck = vec![crate::hub::Offer { id: another.id.clone(), ..crate::hub::Offer::default() }];
        }
        let shown = async |app: &Arc<App>| serde_json::from_slice::<Value>(&answer(app, get("/now")).await.2).unwrap_or_default()["deck"].as_array().map(Vec::len);
        assert_eq!(shown(&app).await, Some(1));
        assert!(app.book.set("deck", "off"));
        assert_eq!((shown(&app).await, app.hub.deck_off.load(Ordering::Relaxed)), (Some(0), true));
        assert_eq!(told(&app, &another.id, false).await.0, StatusCode::CONFLICT);
        assert_eq!(told(&app, &another.id, true).await, (StatusCode::OK, json!({"ok": true, "link": "dev"})));
        let paid = app.book.in_state("paid");
        assert_eq!((paid.len(), paid[0].power.as_str(), paid[0].gift), (1, another.id.as_str(), true));
        let _ = std::fs::remove_dir_all(&game);
    }

    #[tokio::test]
    async fn a_card_costs_what_it_was_dealt_at_in_ton_too_whatever_the_admins_ask_for_powers() {
        let game = laid("cardton");
        let (mut app, card, _) = dealt(&game);
        assert!(app.book.set("ton_rate", "100"));
        app.ton = ton::Rail::open(&app.book, ton::tests::ADDRESS, "http://127.0.0.1:9", String::new()).map(Arc::new);
        app.hub.prices.write().expect("the prices").extend(Power::ALL.iter().map(|power| (power.id().to_owned(), 9999)));
        app.hub.now.write().expect("now").deck = vec![crate::hub::Offer { id: card.id.clone(), stars: card.price, ..crate::hub::Offer::default() }];
        let app = Arc::new(app);
        let sold = async |power: &str| {
            let (status, _, body) = answer(&app, post("/api/ton", true, &json!({"init": "", "power": power, "name": "Аня", "stars": 1}).to_string())).await;
            (status, serde_json::from_slice::<Value>(&body).unwrap_or_default())
        };
        let offered = async || serde_json::from_slice::<Value>(&answer(&app, get("/now")).await.2).unwrap_or_default()["ton"].clone();
        let (status, bill) = sold(&card.id).await;
        assert_eq!((status, &bill["price"]), (StatusCode::OK, &offered().await[&card.id]));
        let price: f64 = bill["price"].as_str().and_then(|price| price.parse().ok()).expect("a price");
        assert_eq!(((price * 100.0).round() as u32, &offered().await["rain"]), (card.price, &json!("99.99")), "a hundred stars a TON");
        let id: String = app.book.with(|db| db.query_row("SELECT order_id FROM ton_codes WHERE code=?1", [bill["code"].as_str()], |row| row.get(0))).expect("an order");
        assert_eq!((app.book.unpaid(&id).map(|order| order.stars), app.book.deed(&id)), (Some(card.price), Some(Some(card.clone()))));
        assert_eq!(sold("deed-ffffffff").await, (StatusCode::CONFLICT, json!({"error": GONE})));
        assert!(app.book.set("deck", "off"));
        assert_eq!((sold(&card.id).await.0, offered().await.get(&card.id)), (StatusCode::CONFLICT, None));
        let _ = std::fs::remove_dir_all(&game);
    }

    #[tokio::test]
    async fn a_page_names_a_card_and_nothing_else_of_it_is_heard() {
        let game = laid("named");
        let (mut app, card, _) = dealt(&game);
        app.dev = "a-long-preview-key".to_owned();
        let app = Arc::new(app);
        let asked = json!({"init": "dev:a-long-preview-key", "power": card.id, "stars": 1, "price": 1, "name": "Даром", "many": 9999, "strength": 9});
        let (status, _, _) = answer(&app, post("/api/invoice", true, &asked.to_string())).await;
        assert_eq!(status, StatusCode::OK);
        let order = &app.book.in_state("paid")[0];
        let kept = app.book.deed(&order.id).expect("read").expect("a deed");
        assert_eq!((order.stars, kept.name, kept.many, kept.strength), (card.price, card.name, card.many, card.strength));
        // The gift is an admin's to give, of cards as of powers; and the twelve sell as before.
        let shut = Arc::new(served(&game));
        assert_eq!(answer(&shut, post("/api/gift", true, &asked.to_string())).await.0, StatusCode::UNAUTHORIZED);
        app.last.lock().expect("the asks").clear();
        let (status, _, _) = answer(&app, post("/api/invoice", true, &json!({"init": "dev:a-long-preview-key", "power": "rain"}).to_string())).await;
        assert_eq!((status, app.book.in_state("paid").len()), (StatusCode::OK, 2));
        let _ = std::fs::remove_dir_all(&game);
    }
}
