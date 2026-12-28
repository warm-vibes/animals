//! The sea on a server: one lagoon for any number of players.
//!
//!     sea-cast
//!
//! From the environment: `BOT_TOKEN`, the bot whose Mini App this is (without it nothing is sold and only guests and
//! developers play), `PUBLIC_ORIGIN`, the https address the page is opened at, needed with it, and `ADMIN_IDS`,
//! Telegram ids by commas, who may do every paid thing for nothing. Then `HOST` (127.0.0.1) and `PORT` (3000),
//! `DATA_DIR` (/data: the sea is kept there as `sea.bin`), `WEB_DIR` (the page: `index.html` and `assets/`), and for a
//! private preview `SEA_DEV_KEY`, a key that lets nine developers play, and `SEA_DEV_OPEN=1`, which writes that key
//! into the page so that a bare address is enough.

// The words told to a player are one long `json!`.
#![recursion_limit = "512"]

mod clan;
mod gate;
mod hub;
mod link;
mod nudge;
mod pay;
mod play;
mod run;
mod tg;
mod voice;
mod web;

use hub::Hub;
use std::error::Error;
use std::future::IntoFuture;
use std::net::IpAddr;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

/// How long pages still being answered are waited for once the server is told to stop, and how long the sea is
/// given to save itself: together well inside the ten seconds a container has before it is killed.
const DRAIN: Duration = Duration::from_secs(3);
const SEA_STOPS: Duration = Duration::from_secs(5);

/// Held by the sea's thread for as long as it lives. A sea that ends without being told to would leave a server
/// that answers and does nothing: the whole server ends instead, so that whatever keeps it starts it again.
struct Watch(Arc<Hub>);

impl Drop for Watch {
    fn drop(&mut self) {
        if !self.0.stopping() {
            eprintln!("sea: its thread ended; the server stops, to be started again");
            std::process::exit(1);
        }
    }
}

fn var(name: &str, or: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| or.to_owned())
}

/// The admins' Telegram ids. One written wrong stops the server: an admin left out silently would pay for a gift.
fn admins(ids: &str) -> Result<Vec<i64>, String> {
    let ids = ids.split([',', ' ']).map(str::trim).filter(|id| !id.is_empty());
    ids.map(|id| id.parse().map_err(|_| format!("ADMIN_IDS: '{id}' is not a Telegram id"))).collect()
}

fn main() -> Result<(), Box<dyn Error>> {
    let data = PathBuf::from(var("DATA_DIR", "/data"));
    std::fs::create_dir_all(&data)?;
    let probe = data.join(".writable");
    std::fs::write(&probe, b"").and_then(|()| std::fs::remove_file(&probe)).map_err(|e| format!("{} cannot be written: {e}", data.display()))?;
    let (asks, asked) = mpsc::channel();
    let hub = Arc::new(Hub::new(asks));
    let web = PathBuf::from(var("WEB_DIR", "/room/web-sea"));
    let open = var("SEA_DEV_OPEN", "0") == "1";
    let (bot, origin) = (tg::Bot::new(var("BOT_TOKEN", "").trim().to_owned()), var("PUBLIC_ORIGIN", "").trim().trim_end_matches('/').to_owned());
    if !bot.off() && !origin.starts_with("https://") {
        return Err("PUBLIC_ORIGIN must be the https address of the page: Telegram opens no other in a Mini App".into());
    }
    let admins = admins(&var("ADMIN_IDS", ""))?;
    // A book that takes no writes stops the server here: it would let payments through and keep none of them.
    let book = Arc::new(pay::Book::open(&data.join("orders.db"))?);
    let app = Arc::new(web::App::new(hub.clone(), (book.clone(), bot.clone(), admins.clone()), (var("SEA_DEV_KEY", ""), open), &origin, &web)?);
    let host: IpAddr = var("HOST", "127.0.0.1").parse().map_err(|_| "HOST is not an address, as 127.0.0.1 is")?;
    if app.gate.preview() {
        println!("web: a preview; whoever has its key plays and pays for nothing");
        if open {
            eprintln!("web: WARNING: SEA_DEV_OPEN=1 has written the key into the page: whoever opens {host} is a developer");
        }
    }
    let sea = {
        let (hub, data) = (hub.clone(), data.clone());
        std::thread::Builder::new().name("sea".into()).spawn(move || {
            let _watch = Watch(hub.clone());
            run::run(&hub, &asked, &data);
        })?
    };
    // Nobody is taken for new before the sea has said who was in it.
    let until = Instant::now() + SEA_STOPS;
    while hub.now.read().is_ok_and(|now| now.at == 0.0) && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(10));
    }
    let old = hub.old.read().map(|old| old.clone()).unwrap_or_default();
    book.old_ones(&old);
    let port: u16 = var("PORT", "3000").parse()?;
    tokio::runtime::Builder::new_multi_thread().enable_all().build()?.block_on(async move {
        let listener = tokio::net::TcpListener::bind((host, port)).await?;
        println!("web: {host}, port {port}");
        tokio::spawn(pay::settle(hub.clone(), book.clone(), bot.clone(), admins.clone()));
        tokio::spawn(pay::bot(hub.clone(), book, bot, origin, admins));
        let stop = {
            let hub = hub.clone();
            async move {
                let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).ok();
                let told = async {
                    match term.as_mut() {
                        Some(term) => {
                            term.recv().await;
                        }
                        None => std::future::pending().await,
                    }
                };
                tokio::select! {
                    () = told => {}
                    _ = tokio::signal::ctrl_c() => {}
                }
                // At once, not after the pages are let go: the save must not wait behind them.
                hub.stop.store(true, Ordering::Relaxed);
            }
        };
        let drained = async {
            while !hub.stopping() {
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
            tokio::time::sleep(DRAIN).await;
        };
        tokio::select! {
            served = axum::serve(listener, web::routes(app)).with_graceful_shutdown(stop).into_future() => served?,
            () = drained => println!("web: pages were still being answered; stopping all the same"),
        }
        Ok::<(), Box<dyn Error>>(())
    })?;
    let until = Instant::now() + SEA_STOPS;
    while !sea.is_finished() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(20));
    }
    if !sea.is_finished() {
        return Err("the sea did not stop in time; its last minute may not be saved".into());
    }
    sea.join().map_err(|_| "the sea fell while it was stopping")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The whole way: a sea that lives, two pages that play in it over the line, and an act over HTTP.
    #[test]
    fn two_pages_play_in_one_sea_and_a_gift_is_seen_by_both() {
        use futures_util::{SinkExt, StreamExt};
        use serde_json::{Value, json};
        use tokio_tungstenite::tungstenite::Message;

        let folder = std::env::temp_dir().join(format!("sea-whole-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(folder.join("web/assets")).unwrap();
        for name in ["silt.js", "grove.js", "living.js", "app.js", "app.css", "gl.js", "body.js", "cards.js", "acts.js", "self.js", "editor.js", "people.js", "land.js", "heights.js", "skins.js"] {
            std::fs::write(folder.join("web/assets").join(name), name).unwrap();
        }
        std::fs::write(folder.join("web/index.html"), "{assets}/app.js {dev}").unwrap();
        let (asks, asked) = mpsc::channel();
        let hub = Arc::new(Hub::new(asks));
        let (book, bot) = (Arc::new(pay::Book::open(&folder.join("orders.db")).unwrap()), tg::Bot::new(String::new()));
        let app = Arc::new(web::App::new(hub.clone(), (book.clone(), bot.clone(), Vec::new()), ("key".into(), true), "https://sea.example", &folder.join("web")).unwrap());
        let sea = {
            let (hub, data) = (hub.clone(), folder.clone());
            std::thread::spawn(move || run::run(&hub, &asked, &data))
        };
        tokio::runtime::Runtime::new().unwrap().block_on(async {
            let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
            let port = listener.local_addr().unwrap().port();
            tokio::spawn(pay::settle(hub.clone(), book, bot, Vec::new()));
            tokio::spawn(async move { axum::serve(listener, web::routes(app)).await });
            let page = reqwest::get(format!("http://127.0.0.1:{port}/")).await.unwrap().text().await.unwrap();
            assert!(page.ends_with("/app.js key"), "{page}");
            let mut lines = Vec::new();
            for hello in [json!({"init": "dev:key:1"}), json!({"init": "", "guest": "abcdefgh12"})] {
                let (mut line, _) = tokio_tungstenite::connect_async(format!("ws://127.0.0.1:{port}/sea")).await.unwrap();
                line.send(Message::Text(hello.to_string().into())).await.unwrap();
                lines.push(line);
            }
            let mut ids = Vec::new();
            for (n, line) in lines.iter_mut().enumerate() {
                let (mut you, mut key, mut first, mut last) = (Value::Null, false, None, Value::Null);
                line.send(Message::Text(json!({"s": [1.0, 0.0, 0.0]}).to_string().into())).await.unwrap();
                let until = Instant::now() + Duration::from_secs(4);
                while let Ok(Some(Ok(said))) = tokio::time::timeout_at(until.into(), line.next()).await {
                    match said {
                        Message::Text(text) => {
                            let value: Value = serde_json::from_str(&text).unwrap();
                            if value.get("you").is_some() {
                                you = value["you"].clone();
                                assert_eq!(value["menu"].as_array().unwrap().len(), sea_world::power::Power::ALL.len());
                            }
                            if value.get("me").is_some() {
                                last = value["me"].clone();
                            }
                        }
                        Message::Binary(bytes) => {
                            assert!(bytes[0] == 1 && (key || bytes[1] == 1), "all of an area comes first");
                            key = true;
                            first.get_or_insert(bytes.len());
                        }
                        _ => {}
                    }
                }
                assert!(key && first.unwrap() > 1000);
                assert_eq!((you["guest"].as_bool(), you["admin"].as_bool()), (Some(n == 1), Some(n == 0)));
                assert_eq!((last["cells"].as_u64(), last["auto"].as_bool(), last["stage"].as_str()), (Some(0), Some(false), Some("Нить")), "{last}");
                ids.push(last["id"].as_u64().unwrap());
            }
            assert_ne!(ids[0], ids[1]);
            let client = reqwest::Client::new();
            let ask = |what: &str, body: Value| client.post(format!("http://127.0.0.1:{port}/api/{what}")).json(&body).send();
            assert_eq!(ask("cast", json!({"init": "dev:no", "power": "rain"})).await.unwrap().status(), 401);
            assert_eq!(ask("cast", json!({"init": "dev:key:1", "power": "nothing"})).await.unwrap().status(), 400);
            tokio::time::sleep(Duration::from_millis(1100)).await;
            let gift: Value = ask("cast", json!({"init": "dev:key:1", "power": "huge"})).await.unwrap().json().await.unwrap();
            assert_eq!(gift["ok"], json!(true), "{gift}");
            // A living card of the world's, had by an admin for nothing, from the page to the sea and back.
            assert_eq!(ask("cast", json!({"init": "dev:key:2", "card": "c999999", "strength": 2})).await.unwrap().status(), 409, "no such card");
            for line in &mut lines {
                let until = Instant::now() + Duration::from_secs(8);
                let mut seen = false;
                while let Ok(Some(Ok(said))) = tokio::time::timeout_at(until.into(), line.next()).await {
                    if let Message::Text(text) = said
                        && serde_json::from_str::<Value>(&text).unwrap()["world"]["mods"][0]["by"] == "Разработчик 1"
                    {
                        seen = true;
                        break;
                    }
                }
                assert!(seen, "both see whose doing it is");
            }
            assert_eq!(reqwest::get(format!("http://127.0.0.1:{port}/api/health")).await.unwrap().status(), 200);
        });
        hub.stop.store(true, Ordering::Relaxed);
        sea.join().unwrap();
        assert!(folder.join("sea.bin").exists());
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// Prints a few seconds of a sea that has lived for a while, as the pages are sent it: for looking at the page.
    #[test]
    #[ignore = "prints a recording"]
    fn record() {
        let mut sea = sea_world::Sea::new(21);
        let mut wire = sea_world::wire::Wire::default();
        (0..45 * 60 * 8).for_each(|_| sea.step());
        for n in 0..48 {
            sea.step();
            let (frame, key) = wire.frame(&sea, 5, n == 0);
            println!("FRAME {}", hex::encode(key.unwrap_or(frame)));
        }
    }

    #[test]
    fn admins_are_read_whole_or_not_at_all() {
        assert_eq!(admins(" 12, 345 ,").unwrap(), [12, 345]);
        assert!(admins("").unwrap().is_empty() && admins("12,me").is_err());
    }
}
