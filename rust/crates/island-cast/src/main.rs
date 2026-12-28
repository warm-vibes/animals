//! The island on a server: one world for any number of viewers.
//!
//!     island-cast                 the server: the world, its feed, the page, the bot, video
//!     island-cast poster <dir>    a preview picture and a bot's face
//!     island-cast renew <a> <b>   a save of version 1, which the server does not take up, written anew as `b`
//!
//! From the environment: `DATA_DIR` (where the world, the orders and the video's pieces are kept), `GAME_DIR`
//! (the game's folder: its pictures and `rust/web`), `PORT`, `BOT_TOKEN`, `ADMIN_IDS`, `PUBLIC_ORIGIN`;
//! `OMENS_OFF`, the world's rare events that are not to happen, by name with commas between (`fate::Omen`);
//! `TWITCH_CHANNEL`, the channel whose chat votes, and `CHANNEL_ID`, the Telegram channel the bot posts to, each
//! until the admins name one in the «Эфир» sheet; `TON_ADDRESS`, the owners' TON address, with which the plain page
//! also takes TON once the admins set a rate, and `TON_API` and `TON_API_KEY`, the indexer that is asked what came
//! there (toncenter's, with no key, unless named).
//!
//! Video may be made by a second server that only follows the first, so that a stream lives through the first
//! one's restarts: the world's server is started with `VIDEO=off`, the other with `FOLLOW=<the first's address>`
//! and the same `DATA_DIR`. A follower keeps no world, takes no payments and speaks to no bot: it opens the book
//! only to read it, and a token given to it is not used. With `LAGOON=ws://<its server>/sea` its video goes between
//! the island and the lagoon.

mod art;
mod call;
mod chat;
mod clan;
mod faces;
mod follow;
mod herald;
mod hub;
mod lagoon;
mod link;
mod nudge;
mod outbox;
mod pay;
mod people;
mod prices;
mod push;
mod run;
mod tg;
mod ton;
mod video;
mod voice;
mod wards;
mod web;

use hub::Hub;
use std::collections::HashSet;
use std::error::Error;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};
use tokio::signal::unix::{signal, SignalKind};
use tokio::sync::Notify;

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

/// Held by a thread the server can live without for a moment, the preview's. Should it fall, no one would know:
/// the page and the health check go on answering while its picture grows old. The server is told to stop
/// instead, as a signal tells it, so that the world is saved first; it then ends with an error and is started
/// again. A thread that only returns (its pictures or its font are not there, as on a preview without them) is no
/// fall: that is said in the log and the rest of the server goes on. The video, which costs a world's own server
/// no restart, is begun again by itself.
struct Side(&'static str, Arc<Notify>);

impl Drop for Side {
    fn drop(&mut self) {
        if std::thread::panicking() {
            eprintln!("{}: its thread fell; the server stops, to be started again", self.0);
            // Kept until it is waited for, so a fall before the server listens is not lost.
            self.1.notify_one();
        } else {
            eprintln!("{}: its thread ended and is not started again; the rest of the server goes on", self.0);
        }
    }
}

/// A signal of this kind, once; never when it cannot be listened for.
async fn signalled(kind: SignalKind) {
    match signal(kind) {
        Ok(mut heard) => {
            heard.recv().await;
        }
        Err(_) => std::future::pending().await,
    }
}

fn var(name: &str, or: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| or.to_owned())
}

/// What a server has to do with money by: the book, the bot, and a preview's key. A server that follows another
/// has the book to read only, a bot with no token, and no key: nobody is anybody at its address, so nothing can
/// be ordered there, and what is paid is settled by the server it follows and by no other.
fn till(follow: &str, book: &std::path::Path, token: String, dev: String) -> rusqlite::Result<(pay::Book, tg::Bot, String)> {
    if follow.is_empty() {
        Ok((pay::Book::open(book)?, tg::Bot::new(token), dev))
    } else {
        Ok((pay::Book::followed(book)?, tg::Bot::new(String::new()), String::new()))
    }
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

/// Makes a save of today out of one of version 1. The old file is only read, and no file that is there is written over:
/// which of the two the server is to go on with is for a person to say.
fn renew(old: &std::path::Path, new: &std::path::Path) -> Result<(), Box<dyn Error>> {
    let world = island_world::World::of_version_one(&std::fs::read(old)?).map_err(|bad| format!("{}: {bad:?}", old.display()))?;
    std::io::Write::write_all(&mut std::fs::File::create_new(new)?, &world.save())?;
    println!("world №{} with {} animals is in {}", world.number, world.animals.len(), new.display());
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let game = PathBuf::from(var("GAME_DIR", "/game"));
    if let [command, old, new] = args.as_slice() {
        return if command == "renew" { renew(&PathBuf::from(old), &PathBuf::from(new)) } else { Err(format!("no such command: {command}").into()) };
    }
    if let [command, out] = args.as_slice() {
        return if command == "poster" { poster(&game, &PathBuf::from(out)) } else { Err(format!("no such command: {command}").into()) };
    }
    let data = PathBuf::from(var("DATA_DIR", "/data"));
    std::fs::create_dir_all(&data)?;
    // A folder that takes no writes keeps neither the world nor the orders: the server does not start on it.
    // Two servers may share the folder: each tries it with a file of its own.
    let follow = var("FOLLOW", "");
    let probe = data.join(if follow.is_empty() { ".writable" } else { ".writable-follower" });
    std::fs::write(&probe, b"").and_then(|()| std::fs::remove_file(&probe)).map_err(|e| format!("{} cannot be written: {e}", data.display()))?;
    let origin = var("PUBLIC_ORIGIN", "").trim_end_matches('/').to_owned();
    let admins: HashSet<i64> = var("ADMIN_IDS", "").split(|c: char| !c.is_ascii_digit()).filter_map(|id| id.parse().ok()).collect();
    let (asks, asked) = mpsc::channel();
    let hub = Arc::new(Hub::new(asks));
    let orders = data.join("orders.db");
    let (book, bot, dev) = till(&follow, &orders, var("BOT_TOKEN", ""), var("DEV_KEY", "")).map_err(|e| format!("{}: {e}", orders.display()))?;
    let book = Arc::new(book);
    if let (Some(saved), Ok(mut targets)) = (book.get("targets"), hub.targets.write()) {
        *targets = serde_json::from_str(&saved).unwrap_or_default();
    }
    // Known before the world begins, or it would tell of cards that nobody can see until the first page asks.
    hub.deck_off.store(book.deck_off(), Ordering::Relaxed);
    if let (Some(saved), Ok(mut prices)) = (book.get("prices"), hub.prices.write()) {
        *prices = prices::read(&saved);
    }
    if let Ok(mut channel) = hub.chat.write() {
        // An empty name in the book is an admin's word too: they turned the chat off.
        *channel = book.get("chat").or_else(|| chat::channel_of(&var("TWITCH_CHANNEL", ""))).unwrap_or_default();
    }
    if follow.is_empty() {
        herald::hook_env(&book, &var("CHANNEL_ID", ""));
        hub.faces.load(&book);
        if let Ok(mut wards) = hub.wards.lock() {
            *wards = wards::Wards::from(book.tales());
        }
    }
    // A follower has no part in money, this kind included.
    let rail = if follow.is_empty() { ton::Rail::open(&book, &var("TON_ADDRESS", ""), &var("TON_API", ""), var("TON_API_KEY", "")).map(Arc::new) } else { None };
    let told: Vec<i64> = admins.iter().copied().collect();
    let (cards, asked_for) = mpsc::sync_channel(4);
    let mut app = web::App::new(hub.clone(), book.clone(), bot.clone(), admins, origin.clone(), data.clone(), &game)?;
    app.dev = dev;
    app.ton = rail.clone();
    if !app.dev.is_empty() {
        println!("web: a preview, its key lets anyone in as an admin and nothing is paid");
    }
    let app = Arc::new(app);
    let fallen = Arc::new(Notify::new());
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
        // Asked while video runs, not once here: the way in is in the book only after the bot's first word with
        // Telegram, which is later than this.
        // The code leads into the Mini App, to the very thing on the screen; with no bot there is only the page itself.
        let invite = move |thing: &str| book.door().map(|door| format!("{door}tv-{thing}")).or_else(|| ton::way(&book, &origin, hub::unix())).unwrap_or_else(|| origin.clone());
        let following = !follow.is_empty();
        std::thread::Builder::new().name("video".into()).spawn(move || {
            let _watch = following.then(|| Watch(hub.clone(), "video"));
            loop {
                // A panic has said what it was by itself; its senders and its encoder are stopped as it unwinds.
                let ended = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| video::run(&hub, &data, &game, &invite)));
                hub.tv_on.store(0, Ordering::Relaxed);
                if following {
                    return;
                }
                if ended.is_ok() {
                    // Its pictures or its font are not there, as on a preview without them: trying again finds no more.
                    eprintln!("video: its thread ended and is not started again; the rest of the server goes on");
                    return;
                }
                eprintln!("video: its thread fell; it begins again in {} s", VIDEO_AGAIN.as_secs());
                std::thread::sleep(VIDEO_AGAIN);
            }
        })?;
    }
    {
        let (app, game, fallen) = (app.clone(), game.clone(), fallen.clone());
        std::thread::Builder::new().name("preview".into()).spawn(move || {
            let _side = Side("preview", fallen);
            web::keep_preview(&app, &game, &asked_for);
        })?;
    }
    let port: u16 = var("PORT", "3000").parse()?;
    let fell = tokio::runtime::Builder::new_multi_thread().enable_all().build()?.block_on(async move {
        // A follower's one task is to follow, and it is over only by a fall; it has no part in money.
        let (mut speaking, mut settling) = if follow.is_empty() {
            // Votes from a chat are no part of what must not fall: without them the rest goes on.
            tokio::spawn(chat::run(hub.clone()));
            // Nor are the letters and the channel's posts.
            tokio::spawn(push::run(hub.clone(), book.clone()));
            if let Some(rail) = rail {
                tokio::spawn(ton::run(book.clone(), rail));
            }
            if !bot.off() {
                tokio::spawn(herald::run(herald::Herald::new(hub.clone(), book.clone(), cards, &data)));
                tokio::spawn(outbox::run(hub.clone(), outbox::Carrier::new(book.clone(), bot.clone(), &origin, &data)));
            }
            (tokio::spawn(pay::bot(hub.clone(), book.clone(), bot.clone(), origin, told.clone())), tokio::spawn(pay::settle(hub.clone(), book, bot, told)))
        } else {
            // Without the lagoon the video is of the island alone.
            let lagoon = var("LAGOON", "");
            if lagoon.starts_with("ws://") {
                tokio::spawn(lagoon::run(hub.clone(), lagoon));
            }
            (tokio::spawn(std::future::pending::<()>()), tokio::spawn(follow::run(hub.clone(), book, follow)))
        };
        let listener = tokio::net::TcpListener::bind(("0.0.0.0", port)).await?;
        println!("web: port {port}");
        let fell = Arc::new(AtomicBool::new(false));
        let stop = {
            let (hub, fell) = (hub.clone(), fell.clone());
            async move {
                // Money is taken and given back on these two tasks. Should either fall, or the preview's thread,
                // the server stops with an error and is started again, not left running with payments
                // unanswered or a picture that grows old. The bot's task ends by itself only when there is no
                // token, which is no fall. Stopped from a terminal, a preview saves its world as a container
                // told to stop does.
                tokio::select! {
                    () = signalled(SignalKind::terminate()) => {}
                    () = signalled(SignalKind::interrupt()) => {}
                    Err(_) = &mut speaking => fell.store(true, Ordering::Relaxed),
                    _ = &mut settling => fell.store(true, Ordering::Relaxed),
                    () = fallen.notified() => fell.store(true, Ordering::Relaxed),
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
        return Err("a part of the server fell: the bot, the orders, the video or the preview".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_save_of_version_1_is_written_anew_beside_and_is_not_touched() {
        let folder = std::env::temp_dir().join(format!("island-renew-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        let (old, new) = (folder.join("world.bin"), folder.join("new.bin"));
        let bytes = include_bytes!("../../island-world/tests/version1.bin");
        std::fs::write(&old, bytes).expect("written");
        renew(&old, &new).expect("read");
        let world = island_world::World::load(&std::fs::read(&new).expect("the new save")).expect("a save of today");
        assert_eq!((world.number, world.animals.len()), (3, 2));
        assert_eq!(std::fs::read(&old).expect("the old save"), bytes);
        assert!(renew(&old, &new).is_err() && renew(&new, &folder.join("b")).is_err(), "nothing is written over, and a save of today is not one of then");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_server_that_follows_is_given_nothing_to_deal_with_money_by() {
        let path = std::env::temp_dir().join(format!("island-till-{}", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let given = |follow: &str| till(follow, &path, "123:abc".to_owned(), "a-preview-key".to_owned());
        assert!(given("http://island:3000").is_err(), "it makes no book of its own");
        let (book, bot, dev) = given("").expect("a book");
        assert!(!bot.off() && book.set("bot", "island") && dev == "a-preview-key");
        let (book, bot, dev) = given("http://island:3000").expect("the book");
        assert_eq!(book.get("bot").as_deref(), Some("island"));
        assert!(bot.off() && !book.set("bot", "other") && dev.is_empty());
        let _ = std::fs::remove_file(&path);
    }
}
