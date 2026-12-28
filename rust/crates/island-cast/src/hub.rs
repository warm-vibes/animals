//! What the parts of the server share: the stretches of the feed just written, the world's state for a page, and
//! the way to ask the world for something.

use crate::faces::Faces;
use crate::pay::Book;
use crate::prices::{price, Prices};
use crate::wards::Wards;
use island_core::feed::{Beat, Patch, Said};
use island_core::{Kind, Sector, Vec2};
use island_draw::kit::Face;
use island_world::bout::Peek;
use island_world::deed::Deed;
use island_world::lives::Story;
use island_world::secrets::Found;
use island_world::Power;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::sync::oneshot;

/// Stretches kept for viewers: two minutes of the world.
pub const KEPT: usize = 60;

/// Two seconds of the world as viewers fetch it, and as the video draws it.
pub struct Stretch {
    pub n: u64,
    pub beat: Beat,
    pub patches: Vec<(Sector, Patch)>,
    pub beat_json: Vec<u8>,
    pub patch_json: HashMap<Sector, Vec<u8>>,
}

/// A card found on the table, and whether it may be paid for now; why not, by the world's name for it.
pub type OnTable = (Box<Deed>, Result<(), String>);

/// A piece of news as it is kept, for whoever comes to look at it later.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Note {
    pub n: u64,
    pub world: u32,
    pub text: String,
    pub tone: String,
    pub place: Option<[i32; 2]>,
    pub who: u32,
    /// When it was told, in seconds since 1970.
    pub at: u64,
}

/// The most of them kept, and how many a page is given as it opens.
const NOTES: usize = 500;
pub const LATE: usize = 60;
/// So many viewers who look at one thing within a minute turn the common camera to it.
const LOOKERS: usize = 3;

/// What a viewer may ask of the world. Each is answered: done or not, and why not.
pub enum Ask {
    /// A paid power, under its order's name. Answered only once the world that carried it out is on the disk, and
    /// asked again under the same name it is not carried out again: an ask left without an answer may be repeated.
    Cast { order: String, power: Power, kind: Option<Kind>, by: String, thanks: bool, reply: oneshot::Sender<Result<(), String>> },
    /// Whether this order is the one the world carried out last. Left without an answer when it is and the world
    /// could not be put on the disk.
    Carried { order: String, reply: oneshot::Sender<bool> },
    /// The letter a viewer is known by, for an animal they took before they had one.
    Named { uid: i64, name: String },
    /// Feeds a viewer's own animal: its name, or none when they have none living.
    Feed { viewer: String, reply: oneshot::Sender<Option<String>> },
    Vote { viewer: String, choice: usize, reply: oneshot::Sender<bool> },
    Cheer { viewer: String, kind: Kind },
    /// A free choice in a round of a bout, for one side or the other: whether it was taken; and with none to make, only what
    /// the viewer may know of their side and of themselves.
    Move { viewer: String, shown: String, choice: Option<(usize, u8)>, reply: oneshot::Sender<(bool, Peek)> },
    /// Free steps in its last chance.
    Steps { viewer: String, shown: String, side: usize, steps: u32, reply: oneshot::Sender<bool> },
    /// To take an animal; with `swap`, in place of the one the viewer has.
    Adopt { viewer: String, shown: String, id: u32, swap: bool, reply: oneshot::Sender<bool> },
    /// A viewer is here: their line does not sleep, or wakes.
    Here { viewer: String },
    /// Viewers look at one thing: whether the common camera turns to it, the world's own story decides.
    Look { place: Option<Vec2>, who: u32 },
    /// The life of one animal, living or lately dead.
    Life { id: u32, reply: oneshot::Sender<Option<Story>> },
    /// A viewer touches an animal (0 for none) or a place: whether something hidden is there.
    Find { viewer: String, shown: String, id: u32, at: Vec2, reply: oneshot::Sender<Option<Found>> },
    /// A card of the living deck by its name, and whether it may be paid for now; None when it is gone.
    Deal { id: String, reply: oneshot::Sender<Option<OnTable>> },
    /// Whether a card an invoice was made for earlier may still be paid for.
    Fits { deed: Box<Deed>, reply: oneshot::Sender<Result<(), String>> },
    /// A paid card, under its order's name: answered and repeated as `Cast` is. One not `vetted` was paid for with no
    /// question asked first, and is carried out only if it may still be paid for.
    Enact { order: String, deed: Box<Deed>, by: String, vetted: bool, thanks: bool, reply: oneshot::Sender<Result<(), String>> },
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Item {
    pub id: &'static str,
    pub label: &'static str,
    pub note: &'static str,
    pub stars: u32,
    pub good: bool,
    pub of_a_kind: bool,
}

/// A card of the living deck as a page shows it. It has all that an `Item` has and is bought in the same way.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Offer {
    pub id: String,
    pub label: String,
    pub note: String,
    /// Why the card is here.
    pub reason: String,
    pub stars: u32,
    pub good: bool,
    /// Never: whom it is for is chosen already.
    pub of_a_kind: bool,
    pub rarity: u8,
    /// Seconds it stays on the table, if nothing changes.
    pub expires_in: u32,
    /// The picture to show on it, by a power's name where there is one like it.
    pub icon: &'static str,
    /// Whom it is for, by the kind's number, and the gift it is about; none and 0 for no one kind and no gift.
    pub kind: Option<u8>,
    pub gift: u8,
    /// What comes with it, by name; empty for nothing.
    pub twist: &'static str,
    /// The viewer whose purchase bred it; empty for no one.
    pub by: String,
}

/// The world for a page that has just opened or wants its numbers: made anew every second.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Now {
    pub at: f64,
    pub seq: u64,
    pub first: u64,
    pub seed: u64,
    pub number: u32,
    pub counts: [u32; 5],
    pub mood: f32,
    pub stage: u8,
    pub season: u8,
    pub year: u32,
    /// A vote that is open: seconds left, and each choice's name and votes. Else seconds until the next.
    pub vote: Option<(f32, Vec<(String, usize)>)>,
    pub next_vote: f32,
    pub menu: Vec<Item>,
    /// The living cards, beside the menu: only those that can be carried out at this moment.
    pub deck: Vec<Offer>,
    pub sectors: usize,
    /// The breeds alive with their numbers, the largest first.
    pub breeds: Vec<String>,
    /// The world has died and is shown a while before the next begins: nothing can be done to it.
    pub ended: bool,
    /// What is written over it then: by whose hand it died.
    pub title: String,
    /// It stands on the brink: harmony is low, or a fall has begun.
    pub brink: bool,
    /// A chase is on, and cards of the chase may be laid.
    pub chase: bool,
}

pub struct Hub {
    pub stretches: RwLock<VecDeque<Arc<Stretch>>>,
    pub now: RwLock<Now>,
    pub ask: Mutex<mpsc::Sender<Ask>>,
    /// When video was last wanted by someone watching it here, in seconds since 1970.
    pub tv_wanted: AtomicU64,
    /// Whether video is being made just now.
    pub tv_on: AtomicU64,
    /// When a frame of video was last made here, in seconds since 1970.
    pub tv_at: AtomicU64,
    /// This server keeps no world and only makes video of another's feed: its health is the video's.
    pub follower: AtomicBool,
    /// Where else the video goes: stream addresses, as the admins set them.
    pub targets: RwLock<Vec<String>>,
    /// The admins' own prices for powers; what is not in them costs what the game says.
    pub prices: RwLock<Prices>,
    /// The Twitch channel whose chat votes, by its name; empty for none. And whether it is being read just now.
    pub chat: RwLock<String>,
    pub chat_on: AtomicBool,
    /// What the video's viewers, who cannot tap, are called to do just now, then how to take part from a platform's
    /// chat while one is read. Made anew every second, and by a server that follows asked of the one it follows.
    pub calls: RwLock<Vec<String>>,
    /// The cards that may be played now, the living ones first, as the video shows them; told and asked as `calls` is.
    pub table: RwLock<Vec<Face>>,
    /// The news of late, the newest last.
    pub annals: RwLock<VecDeque<Note>>,
    /// Who looks at which of them, since when.
    pub looking: Mutex<HashMap<u64, (u64, HashSet<i64>)>>,
    /// Who is watching, by a number their page made up, and when each was last heard.
    pub watching: Mutex<HashMap<String, u64>>,
    /// What became of each viewer's own animal, as the world's thread notes it.
    pub wards: Mutex<Wards>,
    /// How each viewer is shown just now, by the letter the world knows them by.
    pub faces: Faces,
    /// The most generous of the day, as the video names them; empty for nobody.
    pub hall: RwLock<String>,
    /// What the other world of the stream has said, for the video of a server that follows.
    pub lagoon: crate::lagoon::Lagoon,
    /// The server has been told to stop: the world saves itself and ends its thread.
    pub stop: AtomicBool,
    /// The admins have put the living deck away: no page shows it, so no card may be held to have been seen,
    /// nor is any told of.
    pub deck_off: AtomicBool,
}

#[must_use]
pub fn unix() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl Hub {
    #[must_use]
    pub fn new(ask: mpsc::Sender<Ask>) -> Self {
        Self {
            stretches: RwLock::new(VecDeque::new()),
            now: RwLock::new(Now::default()),
            ask: Mutex::new(ask),
            tv_wanted: AtomicU64::new(0),
            tv_on: AtomicU64::new(0),
            tv_at: AtomicU64::new(0),
            follower: AtomicBool::new(false),
            targets: RwLock::new(Vec::new()),
            prices: RwLock::new(Prices::new()),
            chat: RwLock::new(String::new()),
            chat_on: AtomicBool::new(false),
            calls: RwLock::new(Vec::new()),
            table: RwLock::new(Vec::new()),
            annals: RwLock::new(VecDeque::new()),
            looking: Mutex::new(HashMap::new()),
            watching: Mutex::new(HashMap::new()),
            wards: Mutex::new(Wards::default()),
            faces: Faces::default(),
            hall: RwLock::default(),
            lagoon: crate::lagoon::Lagoon::default(),
            stop: AtomicBool::new(false),
            deck_off: AtomicBool::new(false),
        }
    }

    pub fn send(&self, ask: Ask) -> bool {
        self.ask.lock().is_ok_and(|sender| sender.send(ask).is_ok())
    }

    /// Takes up from the book who gave the most today.
    pub fn praise(&self, book: &Book) {
        let first = &book.hall()["today"][0];
        let line = first["name"].as_str().map(|name| format!("Герой дня: {} {name}, {} ⭐", crate::clan::rank_name(first["status"].as_u64().unwrap_or(0) as u8), first["stars"]).replace("  ", " "));
        if let Ok(mut hall) = self.hall.write() {
            *hall = line.unwrap_or_default();
        }
    }

    #[must_use]
    pub fn stretch(&self, n: u64) -> Option<Arc<Stretch>> {
        self.stretches.read().ok()?.iter().find(|s| s.n == n).cloned()
    }

    #[must_use]
    pub fn after(&self, n: u64) -> Vec<Arc<Stretch>> {
        self.stretches.read().map(|all| all.iter().filter(|s| s.n > n).cloned().collect()).unwrap_or_default()
    }

    pub fn push(&self, stretch: Stretch) {
        if let Ok(mut annals) = self.annals.write() {
            let now = unix();
            for said in &stretch.beat.said {
                if let Said::News { text, tone, place, who, n, .. } = said
                    && *n > 0
                {
                    annals.push_back(Note { n: *n, world: stretch.beat.number, text: text.clone(), tone: tone.clone(), place: *place, who: *who, at: now });
                }
            }
            while annals.len() > NOTES {
                annals.pop_front();
            }
        }
        if let Ok(mut all) = self.stretches.write() {
            all.push_back(Arc::new(stretch));
            while all.len() > KEPT {
                all.pop_front();
            }
        }
    }

    /// One of the news by its number.
    #[must_use]
    pub fn note(&self, n: u64) -> Option<Note> {
        self.annals.read().ok()?.iter().rev().find(|note| note.n == n).cloned()
    }

    /// A viewer looks at one of the news. Several within a minute, and the common camera is asked to turn to it, once.
    pub fn looks(&self, viewer: i64, note: &Note) {
        let (now, Ok(mut looking)) = (unix(), self.looking.lock()) else { return };
        looking.retain(|_, (since, _)| now.saturating_sub(*since) < 60);
        let (_, who) = looking.entry(note.n).or_insert_with(|| (now, HashSet::new()));
        if who.len() < LOOKERS && who.insert(viewer) && who.len() == LOOKERS {
            self.send(Ask::Look { place: note.place.map(|[x, y]| Vec2::new(x as f32, y as f32)), who: note.who });
        }
    }

    /// What a power costs now, in Telegram Stars.
    #[must_use]
    pub fn price(&self, power: Power) -> u32 {
        self.prices.read().map_or_else(|_| power.stars(), |prices| price(&prices, power))
    }

    #[must_use]
    pub fn channel(&self) -> String {
        self.chat.read().map(|name| name.clone()).unwrap_or_default()
    }

    /// What the video says to its viewers just now.
    #[must_use]
    pub fn call(&self) -> Vec<String> {
        self.calls.read().map(|calls| calls.clone()).unwrap_or_default()
    }

    /// How many pages are open and heard from of late.
    #[must_use]
    pub fn pages(&self) -> usize {
        let now = unix();
        self.watching.lock().map_or(0, |seen| seen.values().filter(|at| now.saturating_sub(**at) < 45).count())
    }

    /// Whether anyone wants video: a stream address is set, or someone watched it here in the last 90 seconds.
    #[must_use]
    pub fn tv_wanted(&self) -> bool {
        self.targets.read().is_ok_and(|t| !t.is_empty()) || unix().saturating_sub(self.tv_wanted.load(Ordering::Relaxed)) < 90
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_news_are_kept_and_three_who_look_at_one_turn_the_camera_once() {
        let (asks, asked) = mpsc::channel();
        let hub = Hub::new(asks);
        let news = |n: u64| Said::News { at: 0.0, text: format!("news {n}"), tone: "good".into(), ring: 0, log: true, place: Some([30, -40]), who: 7, n };
        for n in 1..=600 {
            hub.push(Stretch { n, beat: Beat { number: 3, said: vec![news(n)], ..Beat::default() }, patches: Vec::new(), beat_json: Vec::new(), patch_json: HashMap::new() });
        }
        assert_eq!(hub.annals.read().expect("the news").len(), NOTES);
        assert!(hub.note(1).is_none(), "the old are let go");
        let note = hub.note(600).expect("the newest");
        assert_eq!((note.world, note.place, note.who), (3, Some([30, -40]), 7));
        for viewer in [1, 1, 2, 2, 1] {
            hub.looks(viewer, &note);
        }
        assert!(asked.try_recv().is_err(), "one who looks again is still one");
        for viewer in [3, 4, 5] {
            hub.looks(viewer, &note);
        }
        assert!(matches!(asked.try_recv(), Ok(Ask::Look { place: Some(place), who: 7 }) if place == Vec2::new(30.0, -40.0)));
        assert!(asked.try_recv().is_err(), "once");
        // Kept in a file, they are the same after a restart.
        let whole = serde_json::to_vec(&*hub.annals.read().expect("the news")).expect("json");
        assert_eq!(serde_json::from_slice::<VecDeque<Note>>(&whole).expect("json"), *hub.annals.read().expect("the news"));
    }
}
