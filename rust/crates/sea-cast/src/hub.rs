//! What the sea's thread and the pages share: the frames of each area as they are made, what each player is told of
//! themselves, what everybody is told, and the way to ask the sea for something.

use axum::body::Bytes;
use axum::extract::ws::Utf8Bytes;
use sea_world::deed::Deed;
use sea_world::people::{Fed, News};
use sea_world::power::{Done, Power, Refused, Target};
use sea_world::wire::AREAS;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, RwLock, mpsc};
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::sync::{broadcast, oneshot};

/// An area's frame, the same bytes for everyone in it; `key` is there when somebody new has asked for all of it.
#[derive(Debug, Clone)]
pub struct Packet {
    pub frame: Bytes,
    pub key: Option<Bytes>,
}

/// What a player is told of their own creature, and the area it is in.
#[derive(Debug, Clone)]
pub struct Mine {
    pub area: usize,
    pub words: Utf8Bytes,
}

/// What may be asked of the sea.
pub enum Ask {
    /// What a player does; it is not answered.
    Play(sea_world::Ask),
    /// To be carried out once, however often it is asked: `order` names it; with `thanks` its giver is thanked before all.
    Cast { order: String, power: Power, target: Target, by: String, thanks: bool, reply: oneshot::Sender<Result<Done, Refused>> },
    /// Whether it could be carried out just now.
    Fits { power: Power, target: Target, reply: oneshot::Sender<Result<(), Refused>> },
    /// The deed of a living card, for one about to buy it so strong, or of a stake of so many stars.
    Card { id: String, who: i64, strength: u8, stars: u32, reply: oneshot::Sender<Result<Deed, Refused>> },
    /// Whether a deed written into an order may still be paid for.
    Payable { deed: Deed, reply: oneshot::Sender<Result<(), Refused>> },
    /// A living card's deed to be carried out once, as `Cast` is.
    Carry { order: String, deed: Deed, by: String, thanks: bool, reply: oneshot::Sender<Result<Done, Refused>> },
    /// Takes one of a player's free acts.
    Spend { who: i64, reply: oneshot::Sender<bool> },
    /// What a player may do with their body: those they had, those chance shows, and how long until the next.
    Lab { who: i64, reply: oneshot::Sender<String> },
    /// One thing done in a player's editor; answered with the draft as it is after it.
    Edit { who: i64, act: sea_world::draft::Act, reply: oneshot::Sender<String> },
    /// Something done above the land, and what is seen there at a scale: see `heights`.
    Height { who: i64, act: sea_world::heights::Act, free: bool, view: u8, rev: u32, reply: oneshot::Sender<String> },
    /// Feeds a player's creature for nothing; or in how many seconds that may be.
    Feed { who: i64, reply: oneshot::Sender<Result<Fed, u64>> },
    /// How a player is shown from now on.
    Face { who: i64, name: String, status: u8 },
    /// A letter to them was sent.
    Wrote { who: i64 },
    /// Whether the last order carried out was this one.
    Carried { order: String, reply: oneshot::Sender<bool> },
}

/// When the sea was last seen to move, in seconds.
#[derive(Debug, Clone, Copy, Default)]
pub struct Now {
    pub at: f64,
}

pub struct Hub {
    pub areas: Vec<broadcast::Sender<Packet>>,
    pub wants: Vec<AtomicBool>,
    pub mine: RwLock<HashMap<i64, Arc<Mine>>>,
    /// The families of those who play, made anew every second or two.
    pub trees: RwLock<HashMap<i64, Utf8Bytes>>,
    /// The news of those away, for the bot to choose a letter from: made anew every minute.
    pub letters: Mutex<Vec<(i64, Vec<News>)>>,
    /// Whoever had a line in the sea when the server started: nobody of them is new.
    pub old: RwLock<Vec<(i64, String)>>,
    /// What everybody is told once a second.
    pub world: RwLock<Utf8Bytes>,
    ask: Mutex<mpsc::Sender<Ask>>,
    /// When the sea last moved, and what a step costs, in millionths of a second.
    pub now: RwLock<Now>,
    pub cost: AtomicU32,
    pub open: AtomicU32,
    pub stop: AtomicBool,
}

#[must_use]
pub fn unix() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl Hub {
    #[must_use]
    pub fn new(ask: mpsc::Sender<Ask>) -> Self {
        Self {
            areas: (0..AREAS).map(|_| broadcast::channel(16).0).collect(),
            wants: (0..AREAS).map(|_| AtomicBool::new(false)).collect(),
            mine: RwLock::default(),
            trees: RwLock::default(),
            letters: Mutex::default(),
            old: RwLock::default(),
            world: RwLock::new(Utf8Bytes::from_static("{}")),
            ask: Mutex::new(ask),
            now: RwLock::default(),
            cost: AtomicU32::new(0),
            open: AtomicU32::new(0),
            stop: AtomicBool::new(false),
        }
    }

    /// Tells the sea what a player does.
    pub fn play(&self, ask: sea_world::Ask) -> bool {
        self.send(Ask::Play(ask))
    }

    pub fn send(&self, ask: Ask) -> bool {
        self.ask.lock().is_ok_and(|sender| sender.send(ask).is_ok())
    }

    #[must_use]
    pub fn mine(&self, who: i64) -> Option<Arc<Mine>> {
        self.mine.read().ok()?.get(&who).cloned()
    }

    #[must_use]
    pub fn tree(&self, who: i64) -> Option<Utf8Bytes> {
        self.trees.read().ok()?.get(&who).cloned()
    }

    #[must_use]
    pub fn world(&self) -> Utf8Bytes {
        self.world.read().map_or_else(|_| Utf8Bytes::from_static("{}"), |w| w.clone())
    }

    /// Whether somebody had a line here before.
    #[must_use]
    pub fn knew(&self, who: i64) -> bool {
        self.old.read().is_ok_and(|old| old.iter().any(|(id, _)| *id == who))
    }

    pub fn stopping(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }
}
