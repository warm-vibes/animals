//! The island on a server: one world for any number of viewers.
//!
//!     island-cast                 the server: the world, its feed, the page, the bot, video
//!     island-cast poster <dir>    a preview picture and a bot's face from a world a minute old
//!
//! From the environment: `DATA_DIR` (where the world, the orders and the video's pieces are kept), `GAME_DIR`
//! (the game's folder: its pictures and `rust/web`), `PORT`, `BOT_TOKEN`, `ADMIN_IDS`, `PUBLIC_ORIGIN`.

mod art;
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
use std::sync::{mpsc, Arc};

fn var(name: &str, or: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| or.to_owned())
}

fn poster(game: &std::path::Path, out: &std::path::Path) -> Result<(), Box<dyn Error>> {
    use island_world::{director::Director, World, DT};
    let (asks, _) = mpsc::channel();
    let hub = Hub::new(asks);
    // A world a few minutes old, the camera where its director would have it, laid as a feed of one stretch.
    let mut world = World::new(20_261_225, 1);
    let mut director = Director::new(&world);
    for _ in 0..1500 {
        world.step();
        let events = std::mem::take(&mut world.events);
        director.update(&world, &events, DT);
    }
    run::snapshot(&hub, &mut world, &mut director);
    let line = art::timeline(&hub);
    let (pictures, mut pen) = (art::load(game)?, art::pen()?);
    std::fs::create_dir_all(out)?;
    let wide = art::poster(&line, &pictures, &mut pen, 1200, 630, ["ОСТРОВ", "спаси его или сожги дотла"]);
    std::fs::write(out.join("og.png"), art::encode(&wide, false))?;
    let face = art::poster(&line, &pictures, &mut pen, 640, 640, ["ОСТРОВ", "спаси или сожги"]);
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
    let origin = var("PUBLIC_ORIGIN", "").trim_end_matches('/').to_owned();
    let admins: HashSet<i64> = var("ADMIN_IDS", "").split(|c: char| !c.is_ascii_digit()).filter_map(|id| id.parse().ok()).collect();
    let bot = tg::Bot::new(var("BOT_TOKEN", ""));
    let (asks, asked) = mpsc::channel();
    let hub = Arc::new(Hub::new(asks));
    let book = Arc::new(pay::Book::open(&data.join("orders.db"))?);
    if let (Some(saved), Ok(mut targets)) = (book.get("targets"), hub.targets.write()) {
        *targets = serde_json::from_str(&saved).unwrap_or_default();
    }
    let app = Arc::new(web::App::new(hub.clone(), book.clone(), bot.clone(), admins, origin.clone(), data.clone(), &game));
    {
        let (hub, data) = (hub.clone(), data.clone());
        std::thread::Builder::new().name("world".into()).spawn(move || run::run(&hub, &asked, &data))?;
    }
    {
        let (hub, data, game) = (hub.clone(), data.clone(), game.clone());
        let invite = book.get("bot").filter(|name| !name.is_empty()).map_or_else(|| origin.clone(), |name| format!("https://t.me/{name}"));
        std::thread::Builder::new().name("video".into()).spawn(move || video::run(&hub, &data, &game, &invite))?;
    }
    {
        let (app, game) = (app.clone(), game.clone());
        std::thread::Builder::new().name("preview".into()).spawn(move || web::keep_preview(&app, &game))?;
    }
    let port: u16 = var("PORT", "3000").parse()?;
    tokio::runtime::Builder::new_multi_thread().enable_all().build()?.block_on(async move {
        tokio::spawn(pay::bot(hub.clone(), book.clone(), bot.clone(), origin));
        tokio::spawn(pay::settle(hub, book, bot));
        let listener = tokio::net::TcpListener::bind(("0.0.0.0", port)).await?;
        println!("web: port {port}");
        let stop = async {
            let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).ok();
            match term.as_mut() {
                Some(term) => {
                    term.recv().await;
                }
                None => std::future::pending().await,
            }
        };
        axum::serve(listener, web::routes(app)).with_graceful_shutdown(stop).await?;
        Ok::<(), Box<dyn Error>>(())
    })
}
