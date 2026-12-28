//! One page's line to the sea, a websocket. The page first says who it is; then it is sent the frames of the area its
//! creature is in, what is told of the creature, and once a second what is told to all. What it sends back is checked
//! here: a hand on the helm no more often than the sea itself moves, whatever the page does.
//!
//!     page: {"init": "...", "guest": "..."}   then {"s": [x, y, z]}, {"d": 1}, {"c": 0, "p": "back"}, {"hi": 1}

use crate::clan::Met;
use crate::gate::Person;
use crate::hub::{Packet, unix};
use crate::web::App;
use axum::extract::ws::{Message, Utf8Bytes, WebSocket};
use sea_world::draft::Act;
use sea_world::life::Calling;
use sea_world::{Ask, Kind, Place, V};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use tokio::sync::broadcast::{Receiver, error::RecvError};

/// How long a visitor from the plain web plays before they are asked to come in, in seconds.
pub const TASTE: u64 = 240;
/// Visitors at once, and pages of any kind.
const GUESTS: usize = 40;
const PAGES: u32 = 1500;
/// The least time from one turn of the helm to the next.
const HELM: Duration = Duration::from_millis(60);
const SILENT: Duration = Duration::from_secs(45);

/// A visitor nobody vouches for: a player for a short while, by a word their page made up.
fn guest(app: &App, word: &str) -> Option<Person> {
    if !(8..=24).contains(&word.len()) || !word.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return None;
    }
    let mut all = app.guests.lock().ok()?;
    let now = unix();
    all.retain(|_, from| now.saturating_sub(*from) < 6 * 3600);
    let playing = all.values().filter(|from| now.saturating_sub(**from) < TASTE).count();
    let known = all.get(word).copied();
    if known.map_or(playing >= GUESTS || all.len() > 20_000, |from| now.saturating_sub(from) >= TASTE) {
        return None;
    }
    all.entry(word.to_owned()).or_insert(now);
    let hash = Sha256::digest(word);
    let id = i64::from(u32::from_le_bytes([hash[0], hash[1], hash[2], hash[3]]));
    Some(Person { id: -1000 - id, name: format!("Гость {}", id % 900 + 100), ..Person::default() })
}

/// Leaves for whoever goes, however they go.
struct Seat {
    app: Arc<App>,
    who: Option<i64>,
}

impl Seat {
    fn rise(&mut self) {
        if let Some(who) = self.who.take() {
            self.app.hub.play(Ask::Leave { who });
        }
    }
}

impl Drop for Seat {
    fn drop(&mut self) {
        self.rise();
        self.app.hub.open.fetch_sub(1, Ordering::Relaxed);
    }
}

/// What a page asks of the editor, if it is anything: {"edit": "add", "kind": "tail"}, {"edit": "move", "n": 2, "to": "front"}.
/// Whether it may be done is the sea's to say.
fn act(ask: &Value) -> Option<Act> {
    let n = || ask["n"].as_u64().and_then(|n| u8::try_from(n).ok());
    let kind = || Kind::GROWN.into_iter().find(|k| ask["kind"] == k.id());
    // A spot of the body, in its own measure; nothing grows farther than that from the middle.
    let spot = || {
        let at = ask["at"].as_array().filter(|at| at.len() == 3)?;
        let mut to = [0_i16; 3];
        for (to, x) in to.iter_mut().zip(at) {
            *to = (x.as_f64()?.clamp(-30.0, 30.0) * 100.0) as i16;
        }
        Some(to)
    };
    Some(match ask["edit"].as_str()? {
        "open" => Act::Open(None),
        "new" => Act::Open(Some(Calling::ALL.into_iter().find(|c| ask["way"] == c.id())?)),
        "add" if ask["at"].is_array() => Act::Put(kind()?, spot()?),
        "add" => Act::Add(kind()?),
        "move" if ask["at"].is_array() => Act::Set(n()?, spot()?),
        "sell" => Act::Sell(n()?),
        "back" => Act::Back,
        "dress" => Act::Dress(n()?),
        "throw" => Act::Throw,
        "move" => Act::Move(n()?, Place::ALL.into_iter().find(|p| ask["to"] == p.id())?),
        "longer" => Act::Longer(n()?),
        "shorter" => Act::Shorter(n()?),
        "more" => Act::More(n()?),
        "fewer" => Act::Fewer(n()?),
        "drop" => Act::Drop(n()?),
        "buy" => Act::Buy(kind()?),
        "done" => Act::Done,
        "cancel" => Act::Cancel,
        _ => return None,
    })
}

fn join(app: &App, area: usize) -> Receiver<Packet> {
    let rx = app.hub.areas[area].subscribe();
    app.hub.wants[area].store(true, Ordering::Relaxed);
    rx
}

pub async fn play(app: Arc<App>, mut line: WebSocket) {
    app.hub.open.fetch_add(1, Ordering::Relaxed);
    let mut seat = Seat { app: app.clone(), who: None };
    if app.hub.open.load(Ordering::Relaxed) > PAGES {
        return;
    }
    let Ok(Some(Ok(Message::Text(first)))) = tokio::time::timeout(Duration::from_secs(15), line.recv()).await else { return };
    let hello: Value = serde_json::from_str(&first).unwrap_or_default();
    let known = app.gate.known(hello["init"].as_str().unwrap_or_default(), unix());
    let visits = known.is_none();
    let dev = known.as_ref().is_some_and(|p| p.dev);
    let free = known.as_ref().is_some_and(|p| p.dev || p.admin);
    let person = known.or_else(|| guest(&app, hello["guest"].as_str().unwrap_or_default()));
    let from = Instant::now();
    // Whom Telegram vouches for is written down, bound to the friend whose link they came by, and shown as they wish.
    let face = match person.clone().filter(|_| !visits) {
        Some(p) => {
            let (book, old) = (app.book.clone(), app.hub.knew(p.id));
            let met = move || {
                let friend = p.start.as_deref().and_then(crate::link::read).and_then(|link| link.friend);
                let face = book.met(&Met { uid: p.id, name: &p.name, username: p.username.as_deref(), friend: friend.as_deref(), old, writes: p.writes });
                book.visited(p.id);
                face
            };
            tokio::task::spawn_blocking(met).await.ok().flatten()
        }
        None => None,
    };
    let you = person.as_ref().map(|p| json!({"id": p.id, "name": p.name, "admin": p.admin, "dev": p.dev, "guest": visits, "hidden": face.as_ref().is_some_and(|f| f.hidden), "status": face.as_ref().map_or(0, |f| f.status)}));
    // An admin is told what the acts have earned: stars, and orders.
    let earned = if person.as_ref().is_some_and(|p| p.admin) {
        let book = app.book.clone();
        tokio::task::spawn_blocking(move || book.earned()).await.ok()
    } else {
        None
    };
    if line.send(Message::Text(json!({"earned": earned, "you": you, "bot": app.named(), "door": app.book.get("door"), "ranks": crate::clan::RANKS, "taste": TASTE, "menu": crate::web::menu(&app), "ladder": sea_world::rise::RUNGS, "ways": Calling::ALL.map(|c| json!([c.id(), c.words().0, c.words().1]))}).to_string().into())).await.is_err() {
        return;
    }
    if let Some(p) = person {
        let name = face.as_ref().map_or(p.name, |face| face.name.clone());
        app.hub.play(Ask::Enter { who: p.id, name: name.clone(), guest: visits });
        app.hub.send(crate::hub::Ask::Face { who: p.id, name, status: face.map_or(0, |face| face.status) });
        seat.who = Some(p.id);
    }
    let mut area = 5;
    let mut frames = join(&app, area);
    // Until all of an area has been sent, its changes mean nothing.
    let (mut keyed, mut heard) = (false, Instant::now());
    let (mut helm, mut turned) = (None, Instant::now());
    let (mut told, mut world) = (None, Utf8Bytes::default());
    let mut tree = false;
    loop {
        tokio::select! {
            packet = frames.recv() => {
                let packet = match packet {
                    Ok(packet) => packet,
                    Err(RecvError::Lagged(_)) => {
                        // A slow line misses frames and is sent all anew.
                        keyed = false;
                        app.hub.wants[area].store(true, Ordering::Relaxed);
                        continue;
                    }
                    Err(RecvError::Closed) => return,
                };
                let bytes = if keyed { Some(packet.frame) } else { packet.key };
                if let Some(bytes) = bytes {
                    keyed = true;
                    if line.send(Message::Binary(bytes)).await.is_err() { return }
                } else {
                    app.hub.wants[area].store(true, Ordering::Relaxed);
                }
                if let Some(who) = seat.who {
                    if visits && from.elapsed().as_secs() > TASTE {
                        seat.rise();
                        if line.send(Message::Text(Utf8Bytes::from_static("{\"over\":1}"))).await.is_err() { return }
                        continue;
                    }
                    if helm.is_some() && turned.elapsed() >= HELM {
                        turned = Instant::now();
                        app.hub.play(Ask::Steer { who, want: helm.take().unwrap_or_default() });
                    }
                    if let Some(mine) = app.hub.mine(who).filter(|mine| told.as_ref().is_none_or(|was| !Arc::ptr_eq(was, mine))) {
                        if line.send(Message::Text(mine.words.clone())).await.is_err() { return }
                        if mine.area != area {
                            area = mine.area;
                            frames = join(&app, area);
                            keyed = false;
                        }
                        told = Some(mine);
                    }
                }
                if std::mem::take(&mut tree)
                    && let Some(words) = seat.who.and_then(|who| app.hub.tree(who))
                    && line.send(Message::Text(words)).await.is_err()
                {
                    return;
                }
                let now = app.hub.world();
                if now != world {
                    world = now;
                    if line.send(Message::Text(world.clone())).await.is_err() { return }
                }
                if heard.elapsed() > SILENT || app.hub.stopping() { return }
            }
            said = line.recv() => {
                let Some(Ok(said)) = said else { return };
                heard = Instant::now();
                let Message::Text(text) = said else { continue };
                let (Some(who), Ok(ask)) = (seat.who, serde_json::from_str::<Value>(&text)) else { continue };
                if let Some(way) = ask["s"].as_array() {
                    let x = |n: usize| way.get(n).and_then(Value::as_f64).map_or(0.0, |x| x.clamp(-1.0, 1.0) as f32);
                    let want = V { x: x(0), y: x(1), z: x(2) };
                    // At once when it may be; if not, with the next frame.
                    if turned.elapsed() >= HELM {
                        (turned, helm) = (Instant::now(), None);
                        app.hub.play(Ask::Steer { who, want });
                    } else {
                        helm = Some(want);
                    }
                } else if ask["tree"].is_number() {
                    tree = true;
                } else if ask["lab"].is_number() {
                    let (reply, answer) = tokio::sync::oneshot::channel();
                    app.hub.send(crate::hub::Ask::Lab { who, reply });
                    if let Ok(Ok(words)) = tokio::time::timeout(Duration::from_secs(2), answer).await
                        && line.send(Message::Text(words.into())).await.is_err()
                    {
                        return;
                    }
                } else if let Some(act) = sea_world::heights::Act::read(&ask).filter(|_| !visits) {
                    let (reply, answer) = tokio::sync::oneshot::channel();
                    let n = |key: &str| ask[key].as_u64().unwrap_or(0) as u32;
                    app.hub.send(crate::hub::Ask::Height { who, act, free, view: n("at").min(3) as u8, rev: n("rev"), reply });
                    if let Ok(Ok(words)) = tokio::time::timeout(Duration::from_secs(2), answer).await
                        && line.send(Message::Text(words.into())).await.is_err()
                    {
                        return;
                    }
                } else if ask["feed"].is_number() {
                    let (reply, answer) = tokio::sync::oneshot::channel();
                    app.hub.send(crate::hub::Ask::Feed { who, reply });
                    let fed = tokio::time::timeout(Duration::from_secs(2), answer).await.ok().and_then(Result::ok).and_then(Result::ok);
                    if line.send(Message::Text(json!({"fed": fed.map(|fed| json!([fed.name, fed.much, fed.left]))}).to_string().into())).await.is_err() {
                        return;
                    }
                } else if ask["edit"].is_string() {
                    // Each is waited for, so that no page asks for more bodies than the sea has steps.
                    let Some(act) = act(&ask) else { continue };
                    let (reply, answer) = tokio::sync::oneshot::channel();
                    app.hub.send(crate::hub::Ask::Edit { who, act, reply });
                    if let Ok(Ok(words)) = tokio::time::timeout(Duration::from_secs(2), answer).await
                        && line.send(Message::Text(words.into())).await.is_err()
                    {
                        return;
                    }
                } else if let Some(rung) = ask["stand"].as_u64().filter(|_| dev) {
                    // Only on a preview: nobody else is a developer.
                    app.hub.play(Ask::Stand { who, rung: rung.min(17) as u8 });
                } else if let Some(on) = ask["land"].as_bool() {
                    app.hub.play(if on { Ask::Shore { who, free } } else { Ask::Water { who } });
                } else if let Some(act) = ask["act"].as_str().and_then(|id| sea_world::land::Act::ALL.into_iter().find(|a| a.id() == id)) {
                    app.hub.play(Ask::Social { who, act });
                } else if ask["heir"].is_number() {
                    app.hub.play(Ask::Heir { who });
                } else if let Some(calling) = ask["fresh"].as_str().and_then(|id| Calling::ALL.into_iter().find(|c| c.id() == id)) {
                    app.hub.play(Ask::Fresh { who, calling });
                } else if ask["again"].is_number() {
                    app.hub.play(Ask::Again { who });
                } else if ask["undo"].is_number() {
                    app.hub.play(Ask::Undo { who });
                } else if ask["look"].is_number() {
                    app.hub.play(Ask::Look { who });
                } else if let Some(n) = ask["bring"].as_u64().and_then(|n| usize::try_from(n).ok()) {
                    app.hub.play(Ask::Bring { who, n });
                } else if let Some(n) = ask["take"].as_u64().and_then(|n| usize::try_from(n).ok()) {
                    app.hub.play(Ask::Take { who, n });
                } else if let Some(name) = ask["name"].as_str() {
                    if let Some(name) = crate::tg::plain(name) {
                        app.hub.play(Ask::Name { who, name: name.chars().take(14).collect() });
                    }
                } else if let Some(quiet) = ask["quiet"].as_bool() {
                    app.hub.play(Ask::Quiet { who, quiet });
                } else if let Some(on) = ask["b"].as_bool() {
                    app.hub.play(Ask::Burn { who, on });
                } else if ask["l"].is_number() {
                    helm = None;
                    app.hub.play(Ask::Loose { who });
                } else if ask["d"].is_number() {
                    app.hub.play(Ask::Dash { who });
                } else if let Some(n) = ask["c"].as_u64().filter(|n| *n < 3) {
                    let place = Place::ALL.into_iter().find(|p| ask["p"] == p.id());
                    app.hub.play(Ask::Choose { who, n: n as usize, place });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn garbage_from_a_page_is_nothing_to_the_editor() {
        for bad in [json!({"edit": 1}), json!({"edit": "add"}), json!({"edit": "add", "kind": "flesh"}), json!({"edit": "add", "kind": "gun"}), json!({"edit": "move", "n": 1, "to": "moon"}), json!({"edit": "drop", "n": -1}), json!({"edit": "longer", "n": 1e9}), json!({"edit": "drop", "n": 256}), json!({"edit": "new", "way": "none"}), json!({"edit": "parts", "parts": []}), json!({"edit": "add", "kind": "tail", "at": [1, 2]}), json!({"edit": "move", "n": 1, "at": ["x", 0, 0]}), json!({"edit": "sell"}), json!([]), Value::Null] {
            assert_eq!(act(&bad), None, "{bad}");
        }
        assert_eq!(act(&json!({"edit": "move", "n": 2, "to": "front"})), Some(Act::Move(2, Place::Front)));
    }
}
