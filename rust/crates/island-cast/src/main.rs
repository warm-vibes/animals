//! The island on a server: one world for any number of viewers.
//!
//!     island-cast                 the server: the world, its feed, the page, the bot, video
//!     island-cast poster <dir>    a preview picture and a bot's face
//!
//! From the environment: `DATA_DIR` (where the world, the orders and the video's pieces are kept), `GAME_DIR`
//! (the game's folder: its pictures and `rust/web`), `PORT`, `BOT_TOKEN`, `ADMIN_IDS`, `PUBLIC_ORIGIN`.
//!
//! Video may be made by a second server that only follows the first, so that a stream lives through the first
//! one's restarts: the world's server is started with `VIDEO=off`, the other with `FOLLOW=<the first's address>`
//! and the same `DATA_DIR`. A follower keeps no world, takes no payments and speaks to no bot.

mod art;
mod follow;
mod hub;
mod pay;
mod run;
mod tg;
mod video;
mod web;

use hub::Hub;
use std::collections::HashSet;
use std::error::Error;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

/// How long pages still being answered are waited for once the server is told to stop, and how long the world
/// is given to save itself: together well inside the ten seconds a container has before it is killed.
const DRAIN: Duration = Duration::from_secs(4);
const WORLD_STOPS: Duration = Duration::from_secs(5);

/// How long after its thread has fallen video is begun again, on a server that has a world to keep besides.
const VIDEO_AGAIN: Duration = Duration::from_secs(30);

/// Held for as long as it lives by the thread a server is there for: the world's, or a follower's video, and
/// named by it. One that ends without the server being told to stop (a panic, since it does not return
/// otherwise) would leave a server that answers and does nothing, with paid orders waiting for ever or a stream
/// that never comes back: the whole server ends instead, with an error, so that whatever keeps it starts it
/// again.
struct Watch(Arc<Hub>, &'static str);

impl Drop for Watch {
    fn drop(&mut self) {
        if !self.0.stop.load(Ordering::Relaxed) {
            eprintln!("{}: its thread ended; the server stops, to be started again", self.1);
            std::process::exit(1);
        }
    }
}

fn var(name: &str, or: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| or.to_owned())
}

fn poster(game: &std::path::Path, out: &std::path::Path) -> Result<(), Box<dyn Error>> {
    let (pictures, mut pen) = (art::load(game)?, art::pen()?);
    std::fs::create_dir_all(out)?;
    let wide = art::emblem(&pictures, &mut pen, 1200, 630, ["ОСТРОВ", "спаси его или сожги дотла"], "");
    std::fs::write(out.join("og.png"), art::encode(&wide, false))?;
    let face = art::emblem(&pictures, &mut pen, 640, 640, ["ОСТРОВ", "спаси или сожги"], "");
    std::fs::write(out.join("avatar.jpg"), art::encode(&face, true))?;
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let game = PathBuf::from(var("GAME_DIR", "/game"));
    if let [command, out] = args.as_slice() {
        return if command == "poster" { poster(&game, &PathBuf::from(out)) } else { Err(format!("no such command: {command}").into()) };
    }
    let data = PathBuf::from(var("DATA_DIR", "/data"));
    std::fs::create_dir_all(&data)?;
    // A folder that takes no writes keeps neither the world nor the orders: the server does not start on it.
    let probe = data.join(".writable");
    std::fs::write(&probe, b"").and_then(|()| std::fs::remove_file(&probe)).map_err(|e| format!("{} cannot be written: {e}", data.display()))?;
    let origin = var("PUBLIC_ORIGIN", "").trim_end_matches('/').to_owned();
    let admins: HashSet<i64> = var("ADMIN_IDS", "").split(|c: char| !c.is_ascii_digit()).filter_map(|id| id.parse().ok()).collect();
    let bot = tg::Bot::new(var("BOT_TOKEN", ""));
    let (asks, asked) = mpsc::channel();
    let hub = Arc::new(Hub::new(asks));
    let book = Arc::new(pay::Book::open(&data.join("orders.db"))?);
    if let (Some(saved), Ok(mut targets)) = (book.get("targets"), hub.targets.write()) {
        *targets = serde_json::from_str(&saved).unwrap_or_default();
    }
    let told: Vec<i64> = admins.iter().copied().collect();
    let mut app = web::App::new(hub.clone(), book.clone(), bot.clone(), admins, origin.clone(), data.clone(), &game)?;
    app.dev = var("DEV_KEY", "");
    if !app.dev.is_empty() {
        println!("web: a preview, its key lets anyone in as an admin and nothing is paid");
    }
    let app = Arc::new(app);
    let follow = var("FOLLOW", "");
    let world = if follow.is_empty() {
        let (hub, data) = (hub.clone(), data.clone());
        Some(std::thread::Builder::new().name("world".into()).spawn(move || {
            let _watch = Watch(hub.clone(), "world");
            run::run(&hub, &asked, &data);
        })?)
    } else {
        None
    };
    if var("VIDEO", "on") != "off" {
        let (hub, data, game, book, origin) = (hub.clone(), data.clone(), game.clone(), book.clone(), origin.clone());
        // Asked each time video starts, not once here: the bot's name is in the book only after the bot's first
        // word with Telegram, which is later than this.
        let invite = move || book.get("bot").filter(|name| !name.is_empty()).map_or_else(|| origin.clone(), |name| format!("https://t.me/{name}"));
        let following = !follow.is_empty();
        std::thread::Builder::new().name("video".into()).spawn(move || {
            let _watch = following.then(|| Watch(hub.clone(), "video"));
            loop {
                // A panic has said what it was by itself; its senders and its encoder are stopped as it unwinds.
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| video::run(&hub, &data, &game, &invite)));
                hub.tv_on.store(0, Ordering::Relaxed);
                if following {
                    return;
                }
                eprintln!("video: its thread ended; it begins again in {} s", VIDEO_AGAIN.as_secs());
                std::thread::sleep(VIDEO_AGAIN);
            }
        })?;
    }
    {
        let (app, game) = (app.clone(), game.clone());
        std::thread::Builder::new().name("preview".into()).spawn(move || web::keep_preview(&app, &game))?;
    }
    let port: u16 = var("PORT", "3000").parse()?;
    let fell = tokio::runtime::Builder::new_multi_thread().enable_all().build()?.block_on(async move {
        // A follower's one task is to follow; it has no part in money.
        let (mut speaking, mut settling) = if follow.is_empty() {
            (tokio::spawn(pay::bot(hub.clone(), book.clone(), bot.clone(), origin)), tokio::spawn(pay::settle(hub.clone(), book, bot, told)))
        } else {
            (tokio::spawn(follow::run(hub.clone(), book, follow)), tokio::spawn(std::future::pending::<()>()))
        };
        let listener = tokio::net::TcpListener::bind(("0.0.0.0", port)).await?;
        println!("web: port {port}");
        let fell = Arc::new(AtomicBool::new(false));
        let stop = {
            let (hub, fell) = (hub.clone(), fell.clone());
            async move {
                let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).ok();
                let asked = async {
                    match term.as_mut() {
                        Some(term) => {
                            term.recv().await;
                        }
                        None => std::future::pending().await,
                    }
                };
                // Money is taken and given back on these two tasks. Should either fall, the server stops with an
                // error and is started again, not left running with payments unanswered. The bot's task ends
                // by itself only when there is no token, which is no fall.
                tokio::select! {
                    () = asked => {}
                    Err(_) = &mut speaking => fell.store(true, Ordering::Relaxed),
                    _ = &mut settling => fell.store(true, Ordering::Relaxed),
                }
                // Raised the moment the server is told to stop, not after the pages are let go: the world's
                // save must not wait behind them.
                hub.stop.store(true, Ordering::Relaxed);
            }
        };
        let drained = async {
            while !hub.stop.load(Ordering::Relaxed) {
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
            tokio::time::sleep(DRAIN).await;
        };
        tokio::select! {
            served = axum::serve(listener, web::routes(app)).with_graceful_shutdown(stop).into_future() => served?,
            () = drained => println!("web: pages were still being answered; stopping all the same"),
        }
        Ok::<bool, Box<dyn Error>>(fell.load(Ordering::Relaxed))
    })?;
    // The world saves itself when told to stop, and the server does not leave before it has.
    if let Some(world) = world {
        let until = Instant::now() + WORLD_STOPS;
        while !world.is_finished() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
        if !world.is_finished() {
            return Err("the world did not stop in time; its last minute may not be saved".into());
        }
        world.join().map_err(|_| "the world fell while it was stopping")?;
    }
    if fell {
        return Err("the bot's or the orders' task fell".into());
    }
    Ok(())
}
