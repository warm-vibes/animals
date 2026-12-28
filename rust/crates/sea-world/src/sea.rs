//! The sea itself, step by step: who swims where, eats, bites, grows, gives birth and dies, and what the players hear.

use crate::body::{Cell, Edit, Genes, Kind, MOST, Part, Place, build, need, stage, whole};
use crate::draft::{Draft, Molt};
use crate::deck::Deck;
use crate::doom::{Doom, Fate};
use crate::evolve::{Laws, Tree};
use crate::chem::{Air, STEPS, Way, heat, income, keep, light, vents, worth};
use crate::form::{Form, told};
use crate::land::{Act, FIRST, Land};
use crate::kin::{Kinsman, Rank, nick};
use crate::mind::{Around, Habit, Will, eats, will};
use crate::power::{Mod, Power};
use crate::lab::{No, Past};
use crate::life::{self, Calling, Done, Life};
use crate::rise::{self, Deed, TOP};
use crate::silt::Silt;
use crate::space::{BAYS, Bay, DT, Luck, V, v};
use crate::swim::{Able, Motion, Turn, Water, able, swim};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};

/// The most crumbs there ever are.
pub const LARDER: usize = 2000;
/// Steps in a second.
pub const SECOND: u32 = 8;
/// How long a player's hand is off before their creature minds itself.
const HANDS_OFF: u32 = 6 * SECOND;
/// The young a line has at once, before any buds.
const YOUNG: usize = 2;
/// A player gone for this long takes their line out of the water; it is kept for them.
const GONE: u32 = 24 * 3600 * SECOND;
/// From one shared event to the next, and how long before it begins it is told of.
const EVERY: u32 = 200 * SECOND;
const AHEAD: u32 = 20 * SECOND;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Crumb {
    pub at: V,
    pub worth: f32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Creature {
    pub id: u16,
    /// The player whose line it is of, 0 for the wild.
    pub owner: i64,
    /// All that descend from one first strand; kin do not eat each other.
    pub line: u32,
    /// Its player's name, and its own.
    pub name: String,
    pub nick: String,
    pub parent: u16,
    pub age: u16,
    pub genes: Genes,
    pub cells: Vec<Cell>,
    /// How many its genes would have it have.
    pub full: u8,
    pub form: Form,
    pub able: Able,
    pub food: f32,
    pub hp: f32,
    pub go: Motion,
    pub want: V,
    pub prey: u16,
    pub foe: u16,
    /// Whose teeth it last felt.
    pub bitten: u16,
    /// And who last felt its own.
    pub struck: u16,
    /// Changes when it must be drawn anew.
    pub rev: u8,
    pub dies: u32,
    /// Steps left: until it bites, dashes, hunts again; of a chase, a dash, poison, glue, blindness, safety, soreness,
    /// until there is ink again.
    pub jaw: u16,
    pub tired: u16,
    pub rest: u16,
    pub chase: u16,
    /// How long it has been after the one it is after; and of a player, how long until anybody may be after them again.
    pub stalk: u16,
    pub respite: u16,
    pub dash: u16,
    pub poison: u16,
    pub glue: u16,
    pub blind: u16,
    pub safe: u16,
    /// Steps left of a beginner's first minutes, when no teeth are for them.
    pub tender: u16,
    pub sore: u16,
    pub ink: u16,
    /// Steps left of the fury of one come back: it bites three times as hard.
    pub fury: u16,
    /// Who was eaten and lives on within, green: see `chem`.
    pub green: bool,
    pub habit: Habit,
    /// What it has lived on of late, by `chem::Way`.
    pub earned: [f32; 6],
    /// How hard its muscles have worked.
    pub work: f32,
    /// How many times larger than its cells make it.
    pub big: f32,
    /// The rung of the ladder its player's line stands on, 0 for the wild and for the young nobody leads.
    pub rung: u8,
    /// Its life's way gave it a mouth before the rung that gives one to all; and steps left until it lunges again.
    pub fanged: bool,
    pub lunge: u16,
    /// The nitro of a creature a person holds: how much is left of 1, whether it burns, and how long it has been
    /// sliding aside in a turn, in seconds.
    pub nitro: f32,
    pub burn: bool,
    pub slide: f32,
    /// A guest of an event: it leaves with it.
    pub guest: bool,
    /// Of the wild: its species in `Tree`, and the player whose line it came from, 0 for none.
    pub species: u16,
    pub blood: i64,
    /// How much longer than wide it will be.
    pub long: f32,
}

/// How many times what a child costs one of the wild gathers before it stops: who finds more has more young.
pub(crate) const ENOUGH: f32 = 1.8;

impl Creature {
    #[must_use]
    pub fn need(&self) -> f32 {
        need(self.cells.len())
    }

    /// Lets it have so many cells of its genes at once, or as many as they make.
    pub fn raised(&mut self, cells: usize) {
        let hurt = if self.able.life > 0.0 { self.hp / self.able.life } else { 1.0 };
        self.cells = build(&self.genes, cells);
        let whole = build(&self.genes, MOST);
        self.full = whole.len() as u8;
        // The young are counted as what they will be.
        (self.form, self.long) = told(&self.genes, &whole);
        self.able = able(&self.cells, self.genes.rate);
        self.hp = self.able.life * hurt;
        self.rev = self.rev.wrapping_add(1);
    }

    /// A step of growth: a ring of rays needs room for all of it at once.
    fn grown(&mut self, most: usize) {
        if let Some(next) = self.next(most) {
            self.raised(next);
        }
    }

    /// How many cells it would have after one more step of growth, if any step still fits into `most`.
    fn next(&self, most: usize) -> Option<usize> {
        let have = self.cells.len();
        (have + 1..=most.min(have + 9)).map(|n| build(&self.genes, n).len()).find(|n| *n > have)
    }

    fn earn(&mut self, way: Way, much: f32) {
        self.food += much;
        self.earned[way as usize] += much;
    }

    /// What it mostly lives on.
    #[must_use]
    pub fn living(&self) -> Way {
        let best = (0..6).max_by(|a, b| self.earned[*a].total_cmp(&self.earned[*b])).unwrap_or(0);
        Way::ALL[best]
    }

    #[must_use]
    pub fn reach(&self) -> f32 {
        self.able.reach * self.big
    }

    fn seen(&self) -> Seen {
        Seen {
            id: self.id,
            line: self.line,
            parent: self.parent,
            at: self.go.at,
            vel: self.go.vel,
            head: self.go.turn.z,
            reach: self.reach(),
            bite: self.able.bite,
            cells: self.cells.len() as u16,
            big: self.big,
            // Below the rung that opens their eyes nobody hunts a player, however long they stay there.
            safe: self.safe > 0 || self.tender > 0 || self.rung > 0 && self.rung < rise::HUNTED,
            prey: self.prey,
            hurt: 1.0 - self.hp / self.able.life.max(1.0),
            speed: self.able.speed,
            thorn: self.able.thorn,
            life: self.able.life,
            image: 1.0,
            form: self.form,
            rung: self.rung,
            hunter: 0,
            spared: self.respite > 0,
        }
    }
}

/// A creature as the others see it during one step.
#[derive(Debug, Clone, Copy)]
pub struct Seen {
    pub id: u16,
    pub line: u32,
    pub parent: u16,
    pub at: V,
    pub vel: V,
    pub head: V,
    pub reach: f32,
    pub bite: f32,
    pub cells: u16,
    pub big: f32,
    pub safe: bool,
    pub prey: u16,
    /// 0 when whole, 1 when dying.
    pub hurt: f32,
    pub speed: f32,
    pub thorn: f32,
    pub life: f32,
    /// How well a hunter knows such a shape, up to 1: what it seldom meets it sees only from near.
    pub image: f32,
    pub form: Form,
    pub rung: u8,
    /// Who is after it already, and whether it has just got away: a player has one hunter at a time, and then none for
    /// a while.
    pub hunter: u16,
    pub spared: bool,
}

impl Seen {
    #[must_use]
    pub const fn kin(&self, other: &Self) -> bool {
        self.line == other.line
    }
}

/// Who is where, by squares of the lagoon as seen from above.
#[derive(Debug, Default)]
pub struct Grid(Vec<Vec<u16>>);

const SIDE: usize = 17;
const SQUARE: f32 = 20.0;

fn square(x: f32) -> usize {
    ((x + SIDE as f32 * SQUARE * 0.5) / SQUARE).clamp(0.0, SIDE as f32 - 1.0) as usize
}

impl Grid {
    fn fill(&mut self, all: impl Iterator<Item = (u16, V)>) {
        self.0.resize(SIDE * SIDE, Vec::new());
        self.0.iter_mut().for_each(Vec::clear);
        for (n, at) in all {
            self.0[square(at.z) * SIDE + square(at.x)].push(n);
        }
    }

    /// Calls for everyone who may be within `far`.
    pub fn near(&self, at: V, far: f32, mut each: impl FnMut(u16)) {
        for z in square(at.z - far)..=square(at.z + far) {
            for x in square(at.x - far)..=square(at.x + far) {
                self.0[z * SIDE + x].iter().copied().for_each(&mut each);
            }
        }
    }
}

/// Something seen where it happened: a bite, a birth. `a` did it, to `b` or as much as `b`.
#[derive(Debug, Clone, Copy)]
pub struct Flash {
    pub what: What,
    pub at: V,
    pub a: u16,
    pub b: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    Bite = 1,
    Death = 2,
    Birth = 3,
    Growth = 4,
    Ink = 5,
    Dash = 6,
    Thorn = 7,
    Light = 8,
    /// Of the land: a song and a dance, a gift, a growl, one pleased, one annoyed, one driven off.
    Song = 9,
    Dance = 10,
    Gift = 11,
    Roar = 12,
    Joy = 13,
    Anger = 14,
    Beaten = 15,
    Spit = 16,
    Lull = 17,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Player {
    pub name: String,
    pub creature: u16,
    pub line: u32,
    /// How many pages of theirs are open, and when the last was.
    #[serde(skip)]
    pub open: u32,
    pub seen: u32,
    #[serde(skip)]
    pub steer: V,
    #[serde(skip)]
    pub steered: u32,
    /// The most cells the line has had, its lives, and whom it has eaten.
    pub record: u16,
    pub grown: u32,
    /// The rung the line stands on, from 1; what has been eaten towards the next; how many times it has gone round;
    /// steps played, and at how many seconds of play each rung was reached.
    pub rung: u8,
    pub eaten: f32,
    pub rounds: u16,
    pub played: u32,
    pub reached: Vec<u32>,
    /// What was eaten since a child was last born.
    pub fed: f32,
    /// The way of this life, how it goes, and the DNA earned by living: it is never sold.
    pub calling: Calling,
    pub life: Life,
    pub gems: u32,
    /// Skins that are theirs for good, the one that is worn as `Genes::skin` has it, and when chance last dealt one.
    pub skins: Vec<u8>,
    /// When the shield of the editor was last put up.
    pub edited: u32,
    pub skin: u8,
    pub thrown: u32,
    /// Organs opened with them for good, and the body this life was planned to grow into: see `draft`.
    pub opened: Vec<Kind>,
    pub plan: Option<Genes>,
    #[serde(skip)]
    pub draft: Option<Draft>,
    #[serde(skip)]
    pub molt: Option<Molt>,
    /// Acts upon oneself that may be had for nothing: earned by living, never sold.
    pub gifts: u8,
    /// How far the deed of this rung is done.
    pub deed: u16,
    /// Bodies they had, the last at the end; those chance has shown them; and when they last went back, and last
    /// looked for nothing.
    pub past: Vec<Past>,
    pub mutants: Vec<Genes>,
    pub backed: u32,
    pub looked: u32,
    pub lives: u32,
    pub kills: u32,
    pub offer: Vec<Edit>,
    /// What has happened to them, the last few, each with its number.
    pub notes: VecDeque<(u32, String)>,
    pub noted: u32,
    pub guest: bool,
    /// The next cell is a gift: no food is taken for it.
    pub gift: bool,
    /// The body that was last lost, and where.
    pub fallen: Option<Fallen>,
    /// The line of one long gone, out of the water.
    pub asleep: Option<Genes>,
    pub family: Vec<Kinsman>,
    /// When a letter was last written to them; they may ask for none.
    pub wrote: u32,
    pub quiet: bool,
    /// The rank their stars gave them; when they last had a free meal, in seconds of the world outside; what they have
    /// eaten today, of which day, and up to where it was counted; and who took their record from them. See `people`.
    pub status: u8,
    pub meal: u64,
    pub today: f32,
    pub day: u32,
    pub mark: f32,
    pub beaten: String,
}

/// A body as it was when it was eaten.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Fallen {
    pub genes: Genes,
    pub cells: usize,
    pub at: V,
    pub when: u32,
    /// The rung they stood on, and what they had eaten towards the next.
    #[serde(default)]
    pub rung: u8,
    #[serde(default)]
    pub eaten: f32,
    /// Who did it, by number and line; 0 for hunger and sickness.
    #[serde(default)]
    pub by: u16,
    #[serde(default)]
    pub by_line: u32,
}

impl Player {
    pub(crate) fn note(&mut self, text: String) {
        self.noted += 1;
        self.notes.push_back((self.noted, text));
        while self.notes.len() > 4 {
            self.notes.pop_front();
        }
    }
}

/// What everybody meets at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kin {
    Giant,
    Current,
    Feast,
    Night,
}

impl Kin {
    const ALL: [Self; 4] = [Self::Feast, Self::Giant, Self::Night, Self::Current];
    const fn lasts(self) -> u32 {
        match self {
            Self::Feast => 70 * SECOND,
            _ => 60 * SECOND,
        }
    }
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Giant => "giant",
            Self::Current => "current",
            Self::Feast => "feast",
            Self::Night => "night",
        }
    }
    /// What it is called, and what to do about it.
    #[must_use]
    pub const fn words(self) -> (&'static str, &'static str) {
        match self {
            Self::Giant => ("Идёт гигант", "Держись подальше от пасти: за ним сыплются крошки"),
            Self::Current => ("Течение повернуло", "Плыви по нему: оно несёт еду"),
            Self::Feast => ("Пир: тонет туша", "Еда на всех: успей к столу"),
            Self::Night => ("Ночь", "Не видно хищников. Свет приманивает еду"),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Show {
    pub kin: Kin,
    pub from: u32,
    pub till: u32,
    pub at: V,
    /// Which way the current runs.
    pub way: V,
}

/// What a page may ask of the sea.
#[derive(Debug, Clone)]
pub enum Ask {
    Enter { who: i64, name: String, guest: bool },
    Leave { who: i64 },
    Steer { who: i64, want: V },
    Dash { who: i64 },
    /// The nitro, for as long as it is held.
    Burn { who: i64, on: bool },
    /// Takes the hand off: its own instincts have it at once.
    Loose { who: i64 },
    /// Names the creature they are.
    Name { who: i64, name: String },
    /// Ends this life with its result and begins another, by the way chosen.
    Fresh { who: i64, calling: Calling },
    /// Begins the ladder anew, from the top of it.
    Again { who: i64 },
    /// Of one's own body, see `lab`: the last growth back, an old body, a look at new ones, and one of those.
    Undo { who: i64 },
    Bring { who: i64, n: usize },
    Look { who: i64 },
    Take { who: i64, n: usize },
    /// Stands a player on a rung, for looking at it on a preview; whoever asks is checked by the server.
    Stand { who: i64, rung: u8 },
    /// Out of the water onto the land, `free` at any rung for whoever tries things out; back; and what one does there.
    Shore { who: i64, free: bool },
    Water { who: i64 },
    Social { who: i64, act: Act },
    /// From the top of the land: another life, with something inherited.
    Heir { who: i64 },
    /// Whether they want letters.
    Quiet { who: i64, quiet: bool },
    /// A watcher with no creature says a word that means something here: `еда`, `свет`, `ночь`.
    Word { word: String },
    /// One of the cells offered, and where to grow it.
    Choose { who: i64, n: usize, place: Option<Place> },
}

/// How long a new strand is left alone at most: its line's fifth rung ends it.
const TENDER: u16 = 300 * SECOND as u16;

/// How long whoever goes on after a death is left alone: it is small yet, and would only be eaten again and again. Nor
/// does it bite anybody in that time.
const MOURNS: u16 = 60 * SECOND as u16;

/// How long a player sees who is after them before the first bite.
const WARNS: u16 = 3 * SECOND as u16;

/// How the wild hunt those led by a hand: seconds until such a hunter gives up, the least and the most of a whole life
/// that one bite of its takes, and for how many seconds nobody is after one who got away. A bite is bounded by the life
/// it is taken from, or else a frail body dies at every hunt and a stout one at none, and with it all who come after.
/// `which_teeth_kill_how_often` in the tests measures it.
#[derive(Debug, Clone, Copy)]
pub struct Fangs {
    pub stay: u16,
    pub least: f32,
    pub most: f32,
    pub respite: u16,
}

impl Default for Fangs {
    fn default() -> Self {
        Self { stay: 12, least: 0.2, most: 0.4, respite: 60 }
    }
}

/// A creature under a hand is never slower than this, and gets to where the hand turns it at this rate a second. The
/// page's `steer` has the same two numbers.
const CRUISE: f32 = 6.0;
pub(crate) const HELM_EASE: f32 = 6.0;
/// The nitro: how much of it burns and fills in a second, the hold on the water while it burns, and how far from its
/// front (as a cosine) it must be going for that to be a slide. The page has the same numbers.
pub(crate) const BURNS: f32 = 0.42;
pub(crate) const FILLS: f32 = 0.11;
/// The most free acts one can have waiting.
const GIFTS: u8 = 5;
pub(crate) const SLIDES: f32 = 2.2;
pub(crate) const ASIDE: f32 = 0.86;

/// How much life there is and how many ways it lives, counted every ten seconds.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Living {
    pub mass: usize,
    pub ways: [usize; 6],
}

impl Living {
    /// The ways that some, and not only one or two, live by.
    #[must_use]
    pub fn many(&self) -> usize {
        self.ways.iter().filter(|n| **n >= 4).count()
    }
}

/// Which way a kept sea was written; see `Sea::mend`.
const VERSION: u8 = 3;

#[derive(Serialize, Deserialize)]
pub struct Sea {
    #[serde(default)]
    version: u8,
    pub tick: u32,
    /// Which of the bays is open.
    pub level: u8,
    pub luck: Luck,
    pub all: Vec<Creature>,
    pub crumbs: Vec<Option<Crumb>>,
    pub players: HashMap<i64, Player>,
    next_id: u16,
    next_line: u32,
    pub show: Show,
    shows: usize,
    /// What the whole sea hears, the last few, each with its number.
    pub news: VecDeque<(u32, String)>,
    told: u32,
    pub air: Air,
    pub living: Living,
    /// The ways somebody has found already.
    found: [bool; 6],
    /// The last great moment: its number and its words.
    pub wonder: (u32, String),
    /// What goes on by somebody's will, and whose name the giant bears.
    pub mods: Vec<Mod>,
    /// Lives that ended, the last few thousand.
    #[serde(default)]
    pub done: Vec<Done>,
    pub patron: String,
    /// The last paid order carried out: it is done once, whatever is asked again.
    pub last_order: String,
    pub top: Vec<Rank>,
    heeded: u32,
    /// The island, and who has walked out onto it.
    #[serde(default)]
    pub land: Land,
    /// What is above the land: see `heights`.
    #[serde(default)]
    pub heights: crate::heights::Heights,
    /// The best of the day, and whose line holds the record.
    #[serde(default)]
    pub best: crate::people::Best,
    #[serde(default)]
    pub champion: i64,
    /// Who came from whom among the wild: see `evolve`.
    #[serde(default)]
    pub tree: Tree,
    #[serde(skip)]
    pub laws: Laws,
    /// The bottom: see `silt`.
    #[serde(default)]
    pub silt: Silt,
    /// Disasters: see `doom`.
    #[serde(default)]
    pub fate: Fate,
    /// The living cards: see `deck`.
    #[serde(default)]
    pub deck: Deck,
    /// The time outside, in seconds: told by whoever runs the sea.
    #[serde(skip)]
    pub clock: u64,
    /// Kept too: where a crumb lies says whose turn it is with chance.
    #[serde(default)]
    cursor: usize,
    #[serde(skip)]
    pub fresh: Vec<u16>,
    #[serde(skip)]
    pub gone: Vec<(u16, u16)>,
    #[serde(skip)]
    pub flashes: Vec<Flash>,
    #[serde(skip)]
    pub fangs: Fangs,
    /// How many of each of those are of the last step.
    #[serde(skip)]
    told_of: (usize, usize, usize),
    #[serde(skip)]
    grid: Grid,
    #[serde(skip)]
    larder: Grid,
    #[serde(skip)]
    seen: Vec<Seen>,
}

impl Sea {
    #[must_use]
    pub fn new(seed: u64) -> Self {
        let show = Show { kin: Kin::Feast, from: 90 * SECOND, till: 140 * SECOND, at: V::default(), way: v(1.0, 0.0, 0.0) };
        let mut sea = Self {
            version: VERSION,
            tick: 0,
            level: 0,
            luck: Luck(seed),
            all: Vec::new(),
            crumbs: vec![None; LARDER],
            players: HashMap::new(),
            next_id: 1,
            next_line: 1,
            show,
            shows: 1,
            news: VecDeque::new(),
            told: 0,
            air: Air::default(),
            living: Living::default(),
            found: [true, false, false, false, false, true],
            wonder: (0, String::new()),
            mods: Vec::new(),
            done: Vec::new(),
            patron: String::new(),
            last_order: String::new(),
            top: Vec::new(),
            heeded: 0,
            land: Land::default(),
            heights: crate::heights::Heights::default(),
            best: crate::people::Best::default(),
            champion: 0,
            tree: Tree::default(),
            laws: Laws::default(),
            silt: Silt::default(),
            fate: Fate::default(),
            deck: Deck::default(),
            clock: 0,
            cursor: 0,
            fresh: Vec::new(),
            gone: Vec::new(),
            flashes: Vec::new(),
            told_of: (0, 0, 0),
            fangs: Fangs::default(),
            grid: Grid::default(),
            larder: Grid::default(),
            seen: Vec::new(),
        };
        while sea.stock() < sea.bay().crumbs {
            sea.cloud();
        }
        // The founders, as many of each form, and a few of nobody's design.
        for n in 0..sea.bay().crowd * 3 / 4 {
            sea.founder(Form::FOUNDERS.get(n % 8).copied());
        }
        sea
    }

    /// The water as it is open now.
    #[must_use]
    pub fn bay(&self) -> &'static Bay {
        &BAYS[usize::from(self.level).min(BAYS.len() - 1)]
    }

    #[must_use]
    pub fn stock(&self) -> usize {
        self.crumbs.iter().flatten().count()
    }

    pub fn tell(&mut self, text: String) {
        self.told += 1;
        self.news.push_back((self.told, text));
        while self.news.len() > 6 {
            self.news.pop_front();
        }
    }

    /// A moment for everybody.
    pub fn marvel(&mut self, text: String) {
        self.wonder = (self.wonder.0 + 1, text.clone());
        self.tell(text);
    }

    /// Whether this one lives in a way nobody did before.
    fn discover(&mut self, id: u16) {
        let Some(c) = self.find(id) else { return };
        let who = if c.owner == 0 { "у диких".to_owned() } else { format!("в роду {}", c.name) };
        let new = (1..5).find(|n| c.genes.ways[*n] >= 0.25 && !self.found[*n]);
        if let Some(n) = new {
            self.found[n] = true;
            self.marvel(format!("Открытие {who}: {}!", Way::ALL[n].words()));
        }
    }

    #[must_use]
    pub fn find(&self, id: u16) -> Option<&Creature> {
        self.all.iter().find(|c| c.id == id && id > 0).or_else(|| self.land.body(id))
    }

    pub(crate) fn find_mut(&mut self, id: u16) -> Option<&mut Creature> {
        self.all.iter_mut().find(|c| c.id == id && id > 0).or_else(|| self.land.body_mut(id))
    }

    fn new_id(&mut self) -> u16 {
        loop {
            self.next_id = self.next_id.wrapping_add(1).max(1);
            if self.next_id < FIRST && self.find(self.next_id).is_none() {
                return self.next_id;
            }
        }
    }

    pub(crate) fn crumb(&mut self, at: V, worth: f32) {
        for _ in 0..LARDER {
            self.cursor = (self.cursor + 1) % LARDER;
            if self.crumbs[self.cursor].is_none() {
                // Never beyond the edge: there nobody can come to it, and what nobody eats takes the place of what they
                // would.
                let bay = self.bay();
                let k = ((bay.wide - 3.0) / at.x.hypot(at.z).max(1.0)).min(1.0);
                let at = v(at.x * k, at.y.clamp(1.2, bay.deep - 1.0), at.z * k);
                self.crumbs[self.cursor] = Some(Crumb { at, worth });
                self.fresh.push(self.cursor as u16);
                return;
            }
        }
    }

    /// A string of crumbs, as they hang in the water: one leads to the next.
    fn cloud(&mut self) {
        let (mut at, mut way) = (self.luck.place(self.bay()), self.luck.way());
        for _ in 0..5 + self.luck.below(5) {
            self.crumb(at, 1.0);
            way = (way + self.luck.way() * 0.6).unit();
            at = at + way * self.luck.between(2.4, 3.6);
        }
    }

    /// Lets a creature into the water.
    pub(crate) fn born(&mut self, mut c: Creature) -> u16 {
        c.id = self.new_id();
        self.settle_in(&mut c);
        c.big = if c.big > 0.0 { c.big } else if self.has(Power::Huge) { 1.9 } else { 1.0 };
        c.dies = self.tick + (480 + self.luck.below(600) as u32) * SECOND;
        c.go.phase = self.luck.part();
        c.go.at.y = c.go.at.y.clamp(1.0, self.bay().deep - 1.0);
        if c.line == 0 {
            self.next_line += 1;
            c.line = self.next_line;
        }
        if c.nick.is_empty() && !c.guest {
            c.nick = nick(&mut self.luck);
        }
        if let Some(player) = self.players.get_mut(&c.owner) {
            player.remember(Kinsman { id: c.id, parent: c.parent, name: c.nick.clone(), hue: c.genes.hue, cells: c.cells.len() as u16, born: self.tick, ..Kinsman::default() });
        }
        let id = c.id;
        if self.tree.drift.is_some() && c.owner == 0 && !c.guest {
            let bred = self.find(c.parent).is_some_and(|p| p.owner == 0);
            self.tree.came((!bred).then_some(&c.genes));
        }
        self.all.push(c);
        id
    }

    /// Lets one in from outside, grown, out of sight of those who play.
    pub(crate) fn let_in(&mut self, genes: Genes) {
        self.let_in_of(genes, 0);
    }

    pub(crate) fn let_in_of(&mut self, genes: Genes, species: u16) {
        let bay = self.bay();
        let mut at = self.luck.place(bay);
        for _ in 0..6 {
            if self.players.values().filter(|p| p.open > 0).filter_map(|p| self.find(p.creature)).all(|c| c.go.at.far(at) > 36.0) {
                break;
            }
            at = self.luck.place(bay);
        }
        let go = Motion { at, turn: Turn::to(self.luck.way()), ..Motion::default() };
        let mut c = Creature { genes, go, species, safe: 40, ..Creature::default() };
        c.raised(bay.cells);
        c.food = c.need() * 0.6;
        let id = self.born(c);
        self.discover(id);
    }

    /// Lets in one of the first, of a form or of none: only a new sea has them.
    fn founder(&mut self, of: Option<Form>) {
        let mut luck = self.luck;
        let genes = match of {
            Some(of) => Genes::founder(of, &mut luck),
            None => Genes::any(&mut luck),
        };
        let go = Motion { at: luck.place(self.bay()), turn: Turn::to(luck.way()), ..Motion::default() };
        self.luck = luck;
        let mut c = Creature { genes, go, ..Creature::default() };
        c.raised(self.bay().cells);
        c.food = c.need() * 0.6;
        let id = self.born(c);
        self.discover(id);
    }

    /// Brings a sea kept by an older server up to this one. Every player and all of every line stay as they were;
    /// before the second version there were no founders, so the wild are let in anew.
    pub fn mend(&mut self) {
        let most = self.bay().cells;
        if self.version < 2 {
            self.all.retain(|c| c.owner != 0);
            for c in &mut self.all {
                let have = c.cells.len();
                c.raised(have.min(most));
            }
            for n in 0..self.bay().crowd * 2 / 3 {
                self.founder(Form::FOUNDERS.get(n % 8).copied());
            }
        }
        // Crumbs that lay beyond the edge, from before they were kept within it.
        let wide = self.bay().wide;
        for c in &mut self.crumbs {
            *c = c.filter(|c| c.at.x.hypot(c.at.z) < wide);
        }
        // What a body can do is measured anew: a save from before a measure was thought of has nought for it.
        for c in &mut self.all {
            c.able = able(&c.cells, c.genes.rate);
            c.long = told(&c.genes, &build(&c.genes, MOST)).1;
        }
        if self.version < 3 {
            // Before the third there was no ladder: a line stands where its largest body would have brought it.
            for player in self.players.values_mut() {
                player.rung = rise::by_cells(player.record);
            }
        }
        for (who, id) in self.players.iter().map(|(who, p)| (*who, p.creature)).collect::<Vec<_>>() {
            self.crown(who, id);
        }
        // Before there was a tree the wild were of no species.
        for n in 0..self.all.len() {
            if self.all[n].owner == 0 && self.all[n].species == 0 {
                let mut c = std::mem::take(&mut self.all[n]);
                self.settle_in(&mut c);
                self.all[n] = c;
            }
        }
        self.version = VERSION;
        self.land_mend();
    }

    /// Lets the creature a player leads have what the line has reached.
    pub(crate) fn crown(&mut self, who: i64, id: u16) {
        let huge = self.has(Power::Huge);
        let Some(player) = self.players.get_mut(&who) else { return };
        player.rung = player.rung.clamp(1, TOP);
        // Every other stage of a life brings one, so beginning anew brings them again.
        let before = player.life.top.max(1);
        player.gifts = (player.gifts + (before + 1..=player.rung).filter(|rung| rung % 2 == 1).count() as u8).min(GIFTS);
        player.life.top = player.life.top.max(player.rung);
        let (rung, hunts, toothed) = (player.rung, player.calling == Calling::Hunter, player.opened.contains(&Kind::Jaw));
        if let Some(c) = self.find_mut(id).filter(|c| c.owner == who) {
            c.rung = rung;
            // A mouth opened with genes bites as early as a hunter's.
            c.fanged = (hunts || toothed && c.genes.parts.iter().any(|p| p.kind == Kind::Jaw)) && rung > 1;
            c.big = rise::large(rung) * if huge { 1.9 } else { 1.0 };
        }
    }

    /// Deeds of place, looked for once a second: feeding at a vent, and a small hunter that dares nothing.
    fn near_things(&mut self) {
        let vents = vents(self.level);
        let led: Vec<(i64, u8, V, f32, usize)> = self.players.iter().filter(|(_, p)| p.open > 0).filter_map(|(who, p)| self.find(p.creature).map(|c| (*who, p.rung, c.go.at, c.reach(), c.cells.len()))).collect();
        for (who, rung, at, reach, cells) in led {
            if rung == rise::DEEP && heat(at, &vents) > 0.3 {
                self.did(who, Deed::Vent, 1);
            }
            if rung == rise::LORD && self.all.iter().any(|c| c.owner == 0 && !c.guest && c.able.bite > 0.0 && c.cells.len() < cells && c.go.at.far(at) < reach + c.reach() + 6.0) {
                self.did(who, Deed::Awe, 1);
            }
        }
    }

    /// Something was done that may be the deed of a player's rung: done, it is worth a part of the rung.
    fn did(&mut self, who: i64, what: Deed, times: u16) {
        let Some(player) = self.players.get_mut(&who) else { return };
        let Some((words, need, _)) = rise::deed(player.rung).filter(|d| d.2 == what && player.deed < d.1) else { return };
        player.deed = player.deed.saturating_add(times).min(need);
        if player.deed == need {
            player.eaten += rise::of(player.rung).food * rise::WORTH;
            // Each rung's deed is paid for once in a life, however often one falls back to it.
            if player.rung > player.life.deeds {
                (player.life.deeds, player.gems) = (player.rung, player.gems + life::DEED);
            }
            player.note(format!("{words}: сделано!"));
            let id = player.creature;
            if let Some(at) = self.find(id).map(|c| c.go.at) {
                self.flashes.push(Flash { what: What::Light, at, a: id, b: need });
            }
        }
    }

    /// Takes a line up a rung: its gift is put on the body, everybody near sees it, and of those high up all are told.
    fn climb(&mut self, who: i64) {
        let Some(player) = self.players.get_mut(&who) else { return };
        if player.rung >= TOP {
            return;
        }
        player.rung += 1;
        if player.rung > player.life.top {
            player.gems += life::STAGE;
        }
        player.eaten = 0.0;
        player.deed = 0;
        player.reached.push(player.played / SECOND);
        let (rung, id, name) = (player.rung, player.creature, player.name.clone());
        let mut luck = self.luck;
        if let Some(c) = self.find_mut(id) {
            rise::adorn(&mut c.genes, rung, &mut luck);
            c.raised(rise::of(rung).cells.max(1));
            c.hp = c.able.life;
            if rung >= rise::HUNTED {
                c.tender = 0;
            }
            let (at, now) = (c.go.at, c.cells.len() as u16);
            self.flashes.push(Flash { what: What::Growth, at, a: id, b: now });
        }
        self.luck = luck;
        self.crown(who, id);
        if rung == TOP {
            self.marvel(format!("Новый Левиафан: {name}!"));
        } else if rung >= rise::HUNTER {
            self.tell(format!("{name}: ступень {rung}, {}", rise::of(rung).name));
        }
        if rung > 2 {
            self.bear(who);
        }
    }

    /// From the top a line may begin again: a strand once more, with all food worth more to it for good.
    fn again(&mut self, who: i64) {
        let Some(player) = self.players.get_mut(&who).filter(|p| p.rung == TOP) else { return };
        (player.rung, player.eaten, player.rounds, player.record) = (1, 0.0, player.rounds + 1, 0);
        (player.fallen, player.plan) = (None, None);
        player.reached.clear();
        player.past.clear();
        player.mutants.clear();
        let (id, rounds, name) = (player.creature, player.rounds, player.name.clone());
        // Who they were swims on as one of the line.
        if let Some(c) = self.find_mut(id) {
            (c.rung, c.big) = (0, 1.0);
        }
        self.room();
        self.strand(who);
        self.marvel(format!("{name} начинает круг {}", rounds + 1));
    }

    /// A child for a line that has room for one more.
    fn bear(&mut self, who: i64) {
        let Some(player) = self.players.get(&who) else { return };
        let id = player.creature;
        let flock = if player.rung >= rise::FLOCK { 2 } else { 0 };
        let young = self.all.iter().filter(|c| c.owner == who && c.id != id).count();
        let buds = self.find(id).map_or(0, |c| c.able.buds as usize);
        if young < (YOUNG + buds + flock).min(6) {
            self.child(id);
            if let Some(player) = self.players.get_mut(&who) {
                player.note("У тебя детёныш. Он продолжит род, если тебя съедят".into());
            }
        }
    }

    /// How many of the wild have each form.
    #[must_use]
    pub fn forms(&self) -> [usize; 8] {
        let mut many = [0; 8];
        for c in self.all.iter().filter(|c| c.owner == 0 && !c.guest) {
            many[c.form as usize] += 1;
        }
        many
    }

    /// A new strand for a player, far from teeth, with its first crumbs before it.
    pub(crate) fn strand(&mut self, who: i64) {
        let bay = self.bay();
        let mut luck = self.luck;
        // Of a few places the one from where the most kinds of bodies are seen, and no teeth are near.
        let (mut at, mut head, mut best) = (V::default(), v(1.0, 0.0, 0.0), -1.0);
        for _ in 0..24 {
            let place = luck.place(bay);
            let place = v(place.x * 0.7, place.y.clamp(12.0, bay.deep - 10.0), place.z * 0.7);
            let look = v(luck.between(-1.0, 1.0), 0.0, luck.between(-1.0, 1.0)).unit();
            let (mut kinds, mut teeth) = ([false; 8], 14.0f32);
            for c in &self.all {
                let far = c.go.at.far(place);
                if (12.0..38.0).contains(&far) && (c.go.at - place).unit().dot(look) > 0.75 {
                    kinds[c.form as usize] = true;
                }
                if c.able.bite > 0.0 {
                    teeth = teeth.min(far);
                }
            }
            let good = kinds.iter().filter(|k| **k).count() as f32 * 3.0 + teeth;
            if good > best {
                (at, head, best) = (place, look, good);
            }
        }
        let player = self.players.get(&who);
        let genes = player.and_then(|p| p.plan.clone()).unwrap_or_else(|| player.map_or(Calling::None, |p| p.calling).begin(&mut luck));
        self.luck = luck;
        let (mut on, mut way) = (at + head * 5.0, head);
        for _ in 0..14 {
            self.crumb(on, 1.0);
            way = (way + self.luck.way() * 0.45).unit();
            on = on + way * 4.6;
        }
        let Some(player) = self.players.get(&who) else { return };
        let mut c = Creature { owner: who, line: player.line, name: player.name.clone(), genes, go: Motion { at, turn: Turn::to(head), ..Motion::default() }, tender: if player.rung < rise::HUNTED { TENDER } else { MOURNS }, ..Creature::default() };
        c.raised(0);
        let (id, line) = (self.born(c), self.next_line);
        if let Some(player) = self.players.get_mut(&who) {
            player.creature = id;
            player.offer.clear();
            player.rung = player.rung.max(1);
            if player.line == 0 {
                player.line = line;
                player.note("Пока ты мала, тебя никто не тронет: ешь и расти".into());
            }
        }
        self.crown(who, id);
    }

    /// Gives a player a creature to be: the one they have, the nearest of their line, the line kept for them, or a
    /// new strand.
    fn embody(&mut self, who: i64, at: Option<V>) {
        let Some(player) = self.players.get(&who) else { return };
        if self.find(player.creature).is_some_and(|c| c.owner == who) {
            return;
        }
        let from = at.unwrap_or_default();
        let heir = self.all.iter().filter(|c| c.owner == who).min_by(|a, b| a.go.at.far(from).total_cmp(&b.go.at.far(from))).map(|c| c.id);
        if let Some(id) = heir {
            if let Some(c) = self.find_mut(id) {
                c.tender = MOURNS;
                c.food = c.food.max(1.0);
            }
            if let Some(player) = self.players.get_mut(&who) {
                player.creature = id;
                player.offer.clear();
            }
            self.crown(who, id);
            return;
        }
        let most = self.bay().cells;
        let kept = self.players.get_mut(&who).and_then(|p| p.asleep.take());
        self.room();
        self.strand(who);
        if let (Some(genes), Some(id)) = (kept, self.players.get(&who).map(|p| p.creature))
            && let Some(c) = self.find_mut(id)
        {
            c.genes = genes;
            c.raised(most);
        } else if let Some(id) = self.players.get(&who).map(|p| p.creature) {
            // The new strand remembers the body its line had, and grows it again at half the food.
            let had = self.players.get(&who).and_then(|p| p.fallen.as_ref()).map(|f| f.genes.clone());
            if let (Some(genes), Some(c)) = (had, self.find_mut(id)) {
                c.genes = genes;
                c.raised(0);
            }
        }
    }

    /// Brings a player back in the body they lost, where they lost it; who they are now stays, their child.
    pub(crate) fn back(&mut self, who: i64) {
        let Some(player) = self.players.get_mut(&who) else { return };
        let Some(fallen) = player.fallen.take() else { return };
        let (line, name) = (player.line, player.name.clone());
        self.room();
        let go = Motion { at: fallen.at, turn: Turn::to(self.luck.way()), ..Motion::default() };
        let mut c = Creature { owner: who, line, name, genes: fallen.genes, go, safe: 15 * SECOND as u16, fury: 60 * SECOND as u16, ..Creature::default() };
        c.raised(fallen.cells);
        let id = self.born(c);
        self.flashes.push(Flash { what: What::Light, at: fallen.at, a: id, b: 0 });
        if let Some(player) = self.players.get_mut(&who) {
            // As if it had not been: the rung and all that was eaten towards the next come back with the body.
            player.rung = player.rung.max(fallen.rung);
            player.eaten = player.eaten.max(fallen.eaten);
            player.creature = id;
            player.offer.clear();
        }
        self.crown(who, id);
    }

    /// Makes room for a player: of the wild out of everybody's sight the one with the least left to live goes, whoever
    /// it is.
    pub(crate) fn room(&mut self) {
        if self.all.len() < self.bay().crowd {
            return;
        }
        let led: Vec<V> = self.players.values().filter(|p| p.open > 0).filter_map(|p| self.find(p.creature)).map(|c| c.go.at).collect();
        let lone = |c: &Creature| led.iter().map(|at| at.far(c.go.at)).fold(60.0, f32::min);
        let far = self.all.iter().enumerate().filter(|(_, c)| c.owner == 0 && !c.guest).max_by(|a, b| lone(a.1).total_cmp(&lone(b.1)).then(b.1.dies.cmp(&a.1.dies))).map(|(n, _)| n);
        if let Some(n) = far {
            self.all.swap_remove(n);
            self.tree.lost();
        }
    }

    pub fn ask(&mut self, ask: Ask) {
        let tick = self.tick;
        match ask {
            Ask::Enter { who, name, guest } => {
                let status = self.players.get(&who).map_or(0, |p| p.status);
                self.face(who, &name, status);
                let player = self.players.entry(who).or_default();
                player.name = name;
                player.guest = guest;
                player.open += 1;
                player.seen = tick;
                // They lead it from the first moment: it does not swim off by itself under their eyes.
                player.steered = tick;
                self.embody(who, None);
            }
            Ask::Leave { who } => {
                let Some(player) = self.players.get_mut(&who) else { return };
                player.open = player.open.saturating_sub(1);
                player.seen = tick;
                player.steered = 0;
                if player.guest && player.open == 0 {
                    self.players.remove(&who);
                    for c in self.all.iter_mut().filter(|c| c.owner == who) {
                        c.owner = 0;
                        c.rev = c.rev.wrapping_add(1);
                        c.name.clear();
                    }
                }
            }
            Ask::Steer { who, want } => {
                if let Some(player) = self.players.get_mut(&who) {
                    player.steer = want.at_most_one();
                    player.steered = tick;
                }
            }
            Ask::Dash { who } | Ask::Burn { who, on: true } if self.land.has(who) => self.run(who, true),
            Ask::Burn { who, on: false } if self.land.has(who) => self.run(who, false),
            Ask::Shore { who, free } => self.ashore(who, free),
            Ask::Water { who } => self.afloat(who),
            Ask::Social { who, act } => self.social(who, act),
            Ask::Heir { who } => self.heir(who),
            Ask::Dash { who } => {
                let Some(id) = self.players.get(&who).map(|p| p.creature) else { return };
                if let Some(c) = self.find_mut(id).filter(|c| c.tired == 0 && c.rung >= rise::DASH) {
                    let long = if c.rung >= rise::LONG { 3 } else { 5 };
                    (c.dash, c.tired) = (7, long * SECOND as u16);
                    self.dashed(who, id);
                }
            }
            Ask::Burn { who, on } => {
                let Some(id) = self.players.get(&who).map(|p| p.creature) else { return };
                let Some(c) = self.find_mut(id) else { return };
                let lit = on && !c.burn && c.nitro > 0.12 && c.rung >= rise::DASH;
                c.burn = on && (lit || c.burn);
                if lit {
                    self.dashed(who, id);
                }
            }
            Ask::Loose { who } => {
                if let Some(player) = self.players.get_mut(&who) {
                    (player.steer, player.steered) = (V::default(), 0);
                }
            }
            Ask::Name { who, name } => {
                let Some(id) = self.players.get(&who).map(|p| p.creature) else { return };
                if let Some(c) = self.find_mut(id) {
                    c.nick = name;
                    c.rev = c.rev.wrapping_add(1);
                }
            }
            Ask::Quiet { who, quiet } => {
                if let Some(player) = self.players.get_mut(&who) {
                    player.quiet = quiet;
                }
            }
            Ask::Stand { who, rung } => {
                let Some(player) = self.players.get_mut(&who) else { return };
                (player.rung, player.eaten) = (rung.clamp(2, TOP) - 1, 0.0);
                let (id, mut luck) = (player.creature, self.luck);
                if let Some(c) = self.find_mut(id) {
                    for r in 2..rung {
                        rise::adorn(&mut c.genes, r, &mut luck);
                    }
                }
                self.luck = luck;
                self.climb(who);
            }
            Ask::Fresh { who, calling } => {
                self.afloat(who);
                self.fresh(who, calling);
            }
            Ask::Again { who } => {
                self.afloat(who);
                self.again(who);
            }
            Ask::Undo { who } => {
                let done = self.undo(who);
                self.refuse(who, done);
            }
            Ask::Bring { who, n } => {
                let done = self.bring(who, Some(n));
                self.refuse(who, done);
            }
            Ask::Look { who } => {
                let done = self.look(who, true);
                self.refuse(who, done);
            }
            Ask::Take { who, n } => {
                let done = self.take(who, n);
                self.refuse(who, done);
            }
            Ask::Word { word } => self.heed(&word),
            Ask::Choose { who, n, place } => self.choose(who, n, place),
        }
    }

    /// Tells a player why their body was not changed.
    fn refuse(&mut self, who: i64, done: Result<(), No>) {
        let Err(no) = done else { return };
        if let Some(player) = self.players.get_mut(&who) {
            player.note(match no {
                No::Chased => "Пока за тобой гонятся, тело не меняют".into(),
                No::Early(s) => format!("Рано: ещё {}:{:02}", s / 60, s % 60),
                No::Nothing => "Возвращаться пока не к чему".into(),
            });
        }
    }

    /// The door for those who only watch: a word of a chat moves the water a little, and no more than once in five
    /// seconds for all of them.
    fn heed(&mut self, word: &str) {
        if self.tick < self.heeded + 5 * SECOND {
            return;
        }
        match word.trim().to_lowercase().as_str() {
            "еда" | "корм" => (0..3).for_each(|_| self.cloud()),
            "свет" | "кислород" => self.air.shift(0.0002),
            "ночь" if self.tick + 60 * SECOND < self.show.from => {
                self.show = Show { kin: Kin::Night, from: self.tick + AHEAD, till: self.tick + AHEAD + Kin::Night.lasts(), ..self.show };
            }
            _ => return,
        }
        self.heeded = self.tick;
    }

    fn choose(&mut self, who: i64, n: usize, place: Option<Place>) {
        let Some(player) = self.players.get_mut(&who) else { return };
        let Some(edit) = player.offer.get(n).copied() else { return };
        let edit = match (edit, place) {
            (Edit::Add(kind, _), Some(place)) => Edit::Add(kind, place),
            _ => edit,
        };
        let (id, gift, rung) = (player.creature, player.gift, player.rung);
        player.gift = false;
        let offer = std::mem::take(&mut player.offer);
        let young = self.all.iter().filter(|c| c.owner == who && c.id != id).count();
        self.shelve(who, offer);
        let (mut luck, most) = (self.luck, rise::of(rung).cells);
        let Some(c) = self.find_mut(id) else { return };
        let have = c.cells.len();
        if have == 0 || have >= most || c.food < c.need() && !gift {
            return;
        }
        if !gift {
            c.food -= c.need();
        }
        // What was chosen grows: where it has no room as it is, one of its kind behind, and where even that has none
        // whatever chain can still take a cell. Nobody chooses and gets nothing.
        let mut ways = vec![edit];
        if let Edit::Add(kind, _) = edit {
            ways.extend([Edit::Add(kind, Place::Back), Edit::Add(kind, Place::Front)]);
        }
        ways.extend((0..c.genes.parts.len()).map(|n| Edit::Longer(n as u8)));
        let grown = ways.into_iter().find_map(|way| {
            let mut to = c.genes.clone();
            to.edit(way, &mut luck);
            (matches!(way, Edit::Way(_)) || build(&to, most).len() > have).then_some(to)
        });
        match grown {
            Some(to) => c.genes = to,
            None => c.genes.scale = (c.genes.scale * 1.05).min(1.8),
        }
        c.raised(most);
        let (at, now, buds, name) = (c.go.at, c.cells.len(), c.able.buds as usize, c.name.clone());
        self.luck = luck;
        self.flashes.push(Flash { what: What::Growth, at, a: id, b: now as u16 });
        if stage(now) != stage(have) && now >= 10 {
            self.tell(format!("{name}: теперь {}", stage(now)));
        }
        let Some(player) = self.players.get_mut(&who) else { return };
        player.record = player.record.max(now as u16);
        player.grown += 1;
        let births = player.rung > 2 && player.grown.is_multiple_of(4) && young < (YOUNG + buds).min(6);
        if births {
            player.note("У тебя детёныш. Он продолжит род, если тебя съедят".into());
            self.child(id);
        }
        self.did(who, Deed::Grow, 1);
        self.discover(id);
    }

    /// A child beside its parent, with its genes a little changed.
    pub(crate) fn child(&mut self, parent: u16) {
        // In a full sea a player's young still find room, and one of the wild gives it.
        if self.all.len() >= self.bay().crowd {
            if self.find(parent).is_none_or(|p| p.owner == 0) {
                return;
            }
            self.room();
        }
        let mut luck = self.luck;
        let Some(p) = self.find(parent) else { return };
        let at = p.go.at + luck.way() * (p.reach() + 1.5);
        let (genes, leap) = p.genes.copied(&mut luck);
        let mut c = Creature { owner: p.owner, line: p.line, name: p.name.clone(), parent, species: p.species, blood: p.blood, age: p.age.saturating_add(1), genes, go: Motion { at, turn: p.go.turn, ..Motion::default() }, safe: if p.owner == 0 { 40 } else { 45 * SECOND as u16 }, ..Creature::default() };
        let cells = (p.cells.len() / 2).max(1);
        self.luck = luck;
        c.raised(cells);
        let id = self.born(c);
        self.flashes.push(Flash { what: What::Birth, at, a: parent, b: id });
        // A leap in a player's line is news to everybody.
        if let Some(leap) = leap {
            let of = self.find(id).filter(|c| c.owner != 0).map(|c| c.name.clone());
            if let Some(name) = of {
                self.marvel(format!("Скачок в роду {name}: {leap}"));
            }
        }
        self.discover(id);
    }

    #[must_use]
    pub fn is_on(&self, kin: Kin) -> bool {
        self.show.kin == kin && (self.show.from..self.show.till).contains(&self.tick)
    }

    /// The shared events, one after another.
    fn event(&mut self) {
        let (tick, show) = (self.tick, self.show);
        if tick >= show.till {
            self.all.retain(|c| !c.guest);
            self.shows += 1;
            let kin = Kin::ALL[(self.shows - 1) % 4];
            let place = self.luck.place(self.bay());
            let at = v(place.x * 0.6, self.bay().deep * 0.5, place.z * 0.6);
            let from = show.till + EVERY;
            self.show = Show { kin, from, till: from + kin.lasts(), at, way: v(place.x, 0.0, place.z).unit() };
            return;
        }
        // The table is laid where somebody can come to it: near one of those who play, the smallest of them.
        if show.kin == Kin::Feast && tick + AHEAD == show.from {
            let smallest = self.players.values().filter(|p| p.open > 0).filter_map(|p| self.find(p.creature)).min_by_key(|c| c.cells.len()).map(|c| c.go.at);
            if let Some(near) = smallest {
                let way = self.luck.way();
                let at = near + v(way.x, 0.0, way.z).unit() * 24.0;
                let k = ((self.bay().wide - 14.0) / at.x.hypot(at.z).max(1.0)).min(1.0);
                self.show.at = v(at.x * k, self.bay().deep * 0.5, at.z * k);
            }
        }
        if tick == show.from {
            self.tell(show.kin.words().0.to_owned());
            if show.kin == Kin::Giant {
                let mut luck = self.luck;
                let mut genes = Genes::first(&mut luck);
                let trunk = |kind, long, times, along: f32, lean: f32, size: f32| Part { kind, along, lean, round: 0.3, times, long, size, taper: 0.9, sway: 0.3, lag: 0.7, ..Part::default() };
                genes.parts[0] = Part { long: 9, size: 1.3, taper: 0.93, sway: 0.2, lag: 0.6, ..genes.parts[0] };
                genes.parts.extend([trunk(Kind::Jaw, 1, 4, 0.0, 0.7, 0.8), trunk(Kind::Tail, 5, 1, 1.0, 3.1, 0.7), trunk(Kind::Fin, 4, 2, 0.35, 1.7, 0.8), trunk(Kind::Eye, 1, 2, 0.1, 1.2, 0.7)]);
                genes.rate = 2.2;
                self.luck = luck;
                let go = Motion { at: v(-show.way.x, 0.2, -show.way.z) * (self.bay().wide - 10.0), turn: Turn::to(show.way), ..Motion::default() };
                let mut c = Creature { genes, name: if self.patron.is_empty() { "Гигант".into() } else { std::mem::take(&mut self.patron) }, go, big: 2.6, guest: true, ..Creature::default() };
                c.raised(MOST);
                c.able.life *= 4.0;
                c.hp = c.able.life;
                self.born(c);
            }
        }
        if tick < show.from {
            return;
        }
        match show.kin {
            Kin::Feast if (tick - show.from).is_multiple_of(2) => {
                let sunk = 1.0 - (tick - show.from) as f32 / (show.till - show.from) as f32;
                let at = v(show.at.x, 6.0 + (self.bay().deep - 10.0) * sunk, show.at.z) + self.luck.way() * self.luck.between(1.0, 9.0);
                self.crumb(at, 2.0);
            }
            Kin::Giant if tick.is_multiple_of(2) => {
                if let Some(at) = self.all.iter().find(|c| c.guest).map(|c| c.go.at - c.go.turn.z * (c.reach() + 2.0)) {
                    let at = at + self.luck.way() * 3.0;
                    self.crumb(at, 1.0);
                }
            }
            Kin::Current if tick.is_multiple_of(2) => {
                let place = self.luck.place(self.bay());
                self.crumb(place, 1.0);
            }
            _ => {}
        }
    }

    /// Moves everything on by `DT`.
    pub fn step(&mut self) {
        self.tick += 1;
        // What was told of with the last step goes; what players have done since is told of with this one.
        let (fresh, gone, flashes) = self.told_of;
        self.fresh.drain(..fresh);
        self.gone.drain(..gone);
        self.flashes.drain(..flashes);
        self.event();
        self.fade();
        self.seen.clear();
        self.seen.extend(self.all.iter().map(Creature::seen));
        let after: HashMap<u16, u16> = self.all.iter().filter(|c| c.prey > 0 && !c.guest).map(|c| (c.prey, c.id)).collect();
        for s in self.seen.iter_mut().filter(|s| s.rung > 0) {
            s.hunter = after.get(&s.id).copied().unwrap_or(0);
        }
        let (forms, laws, many) = (self.forms(), self.laws, self.all.len().max(1) as f32);
        for (s, c) in self.seen.iter_mut().zip(&self.all).filter(|(_, c)| c.owner == 0 && !c.guest) {
            s.image = (laws.blind + laws.image * forms[s.form as usize] as f32 / many).min(1.0);
            if self.silt.hides(s.at, c.cells.len(), c.genes.bed) {
                s.image *= 0.3;
            }
        }
        // A player bites from the rung that gives it, and from then on with whatever mouth they have.
        for (s, c) in self.seen.iter_mut().zip(&self.all).filter(|(s, _)| s.rung > 0) {
            s.bite = if s.rung < rise::BITE && c.fury == 0 && !c.fanged { 0.0 } else { s.bite.max(2.2) * if s.rung >= rise::HUNTER { 2.0 } else { 1.0 } * if c.fury > 0 { 3.0 } else { 1.0 } };
        }
        if self.has(Power::Jaws) {
            // The toothless bite and the toothed do not.
            self.seen.iter_mut().for_each(|s| s.bite = if s.bite > 0.0 { 0.0 } else { 2.0 });
        }
        if self.has(Power::Blood) {
            // Everyone bites, with whatever mouth they have, and those with jaws twice as hard.
            self.seen.iter_mut().for_each(|s| s.bite = (s.bite * 2.0).max(2.0));
        }
        if self.has(Power::Murk) {
            self.all.iter_mut().for_each(|c| c.blind = c.blind.max(2));
        }
        self.grid.fill(self.seen.iter().enumerate().map(|(n, s)| (n as u16, s.at)));
        self.larder.fill(self.crumbs.iter().enumerate().filter_map(|(n, c)| Some((n as u16, c.as_ref()?.at))));
        self.decide();
        self.swim();
        self.graze();
        self.fight();
        self.bottom();
        self.live();
        self.molts();
        self.land_step();
        self.heights_step();
        if self.stock() < self.bay().crumbs && self.tick.is_multiple_of(3) && !self.has(Power::Famine) && !self.fate.coming.is_some_and(|c| c.doom == Doom::Hunger && self.tick >= c.from) {
            let more = self.laws.food + self.luck.part();
            (0..more as u8).for_each(|_| self.cloud());
        }
        if self.tick.is_multiple_of(3 * SECOND) {
            self.nourish();
            self.stock_prey();
        }
        if self.tick.is_multiple_of(SECOND) {
            self.shield();
            // Whoever goes on for a player wears the player's skin.
            let here: Vec<i64> = self.players.iter().filter(|(_, p)| p.open > 0 && p.skin > 0).map(|(who, _)| *who).collect();
            for who in here {
                self.dyed(who, None);
            }
        }
        if self.tick.is_multiple_of(SECOND) {
            self.near_things();
            self.air.settle();
            self.evolve();
        }
        if self.tick.is_multiple_of(10 * SECOND) {
            self.rank();
            self.daily();
            self.count();
        }
        if self.tick.is_multiple_of(60 * SECOND) {
            self.sleep();
        }
        self.deal();
        self.told_of = (self.fresh.len(), self.gone.len(), self.flashes.len());
    }

    /// Sees to it that whoever has just begun has something to eat before them.
    fn nourish(&mut self) {
        let small: Vec<Motion> = self.players.values().filter(|p| p.open > 0).filter_map(|p| self.find(p.creature)).filter(|c| c.cells.len() <= 3).map(|c| c.go).collect();
        for go in small {
            if self.crumbs.iter().flatten().filter(|c| c.at.far(go.at) < 13.0).count() >= 7 {
                continue;
            }
            let (mut at, mut way) = (go.at + go.turn.z * 7.0, go.turn.z);
            for _ in 0..6 {
                self.crumb(at, 1.0);
                way = (way + self.luck.way() * 0.5).unit();
                at = at + way * 3.0;
            }
        }
    }

    /// Prey for those who live by hunting and are small yet, a little way before them: young of the smallest who live.
    fn stock_prey(&mut self) {
        let hunters: Vec<(Motion, u32)> = self.players.values().filter(|p| p.open > 0 && p.calling == Calling::Hunter && (2..8).contains(&p.rung)).filter_map(|p| self.find(p.creature)).map(|c| (c.go, c.line)).collect();
        let small = |sea: &Self| sea.all.iter().filter(|c| c.owner == 0 && !c.guest && c.able.bite <= 0.0 && c.full > 0).min_by_key(|c| (c.full, c.id)).map(|c| (c.genes.clone(), c.species));
        for (go, line) in hunters {
            let near = self.all.iter().filter(|c| c.line != line && c.owner == 0 && c.cells.len() <= 2 && !c.cells.is_empty() && c.go.at.far(go.at) < 24.0).count();
            for _ in near..3 {
                self.room();
                let mut luck = self.luck;
                let (genes, species) = small(self).unwrap_or_else(|| (Genes::founder(Form::Fry, &mut luck), 0));
                let at = go.at + (go.turn.z + luck.way() * 0.7).unit() * luck.between(9.0, 15.0);
                self.luck = luck;
                let mut c = Creature { genes, species, go: Motion { at, turn: Turn::to(luck.way()), ..Motion::default() }, ..Creature::default() };
                c.raised(2);
                self.born(c);
            }
        }
    }

    /// Whether one could eat another now, as the hunters themselves judge it.
    #[must_use]
    pub fn may_eat(&self, a: &Creature, b: &Creature) -> bool {
        eats(&a.seen(), &b.seen(), a.guest || self.has(Power::Blood))
    }

    /// Counts the living, and opens the water when there is life enough for more of it.
    fn count(&mut self) {
        let mut living = Living::default();
        for c in self.all.iter().filter(|c| !c.guest) {
            living.mass += c.cells.len();
            if c.earned.iter().sum::<f32>() > 1.0 {
                living.ways[c.living() as usize] += 1;
            }
        }
        self.living = living;
        let Some(step) = STEPS.get(usize::from(self.level)) else { return };
        if self.air.mean() >= step.oxygen && living.mass >= step.mass && living.many() >= step.ways {
            self.open(self.level + 1);
        }
    }

    /// Opens the water to a bay: wider, deeper, with room for larger bodies.
    pub fn open(&mut self, level: u8) {
        self.level = level.min(BAYS.len() as u8 - 1);
        let bay = self.bay();
        self.marvel(format!("Вода открылась: {}. Тела теперь до {} клеток", bay.name, bay.cells));
    }

    /// Those long gone leave the water, and are kept.
    fn sleep(&mut self) {
        let tick = self.tick;
        let gone: Vec<(i64, u16)> = self.players.iter().filter(|(_, p)| p.open == 0 && p.asleep.is_none() && tick.saturating_sub(p.seen) > GONE).map(|(who, p)| (*who, p.creature)).collect();
        for (who, id) in gone {
            self.afloat(who);
            let genes = self.find(id).map(|c| c.genes.clone());
            if let Some(player) = self.players.get_mut(&who) {
                player.asleep = genes;
            }
            self.all.retain(|c| c.owner != who);
        }
    }

    fn decide(&mut self) {
        let bay = self.bay();
        let mut luck = self.luck;
        let (tick, night) = (self.tick, self.is_on(Kin::Night));
        let (fangs, mut away) = (self.fangs, Vec::<u16>::new());
        // Whom each leader of a flock has bitten, or been bitten by, a moment ago.
        let flocks: HashMap<i64, (u16, V)> = self.players.iter().filter(|(_, p)| p.rung >= rise::FLOCK).filter_map(|(who, p)| {
            let c = self.find(p.creature)?;
            let foe = self.find(if c.jaw > 0 { c.struck } else if c.sore > 0 { c.bitten } else { 0 })?;
            Some((*who, (foe.id, foe.go.at)))
        }).collect();
        for n in 0..self.all.len() {
            let c = &self.all[n];
            let lead = self.players.get(&c.owner).filter(|p| p.creature == c.id && p.open > 0);
            if let Some(p) = lead.filter(|p| tick.saturating_sub(p.steered) < HANDS_OFF) {
                let want = p.steer;
                let c = &mut self.all[n];
                (c.want, c.prey, c.foe) = (want, 0, 0);
                // With prey close before it the body lunges by itself: a hand sees others a third of a second late.
                if c.lunge == 0 && c.dash == 0 && self.seen[n].bite > 0.0 && (c.tender == 0 || c.rung < rise::HUNTED) && want.len() > 0.3 {
                    let (own, all) = (self.seen[n], &self.seen);
                    let mut near = false;
                    self.grid.near(own.at, own.reach + 12.0, |k| {
                        let it = &all[k as usize];
                        let to = it.at - own.at;
                        near |= it.line != own.line && !it.safe && it.cells > 0 && f32::from(it.cells) * it.big <= f32::from(own.cells) * own.big * 1.3 && it.thorn * 5.0 <= own.life && to.len() < own.reach + it.reach + 6.0 && to.unit().dot(want.unit()) > 0.7;
                    });
                    if near {
                        (c.dash, c.lunge) = (4, 3 * SECOND as u16);
                    }
                }
                continue;
            }
            if !(tick + n as u32).is_multiple_of(4) {
                continue;
            }
            let mut me = Will::default();
            if !c.guest {
                let around = Around { all: &self.seen, grid: &self.grid, crumbs: &self.crumbs, larder: &self.larder, bay, silt: &self.silt, light: light(c.go.at, bay, night), wild: self.has(Power::Blood) };
                me = will(c, n, &around, &mut luck);
            }
            // The young of a flock go for whom their leader fights.
            if self.all[n].owner != 0
                && let Some((foe, at)) = flocks.get(&self.all[n].owner)
            {
                me = Will { want: (*at - self.all[n].go.at).unit(), prey: *foe, foe: 0, kin: 0 };
            }
            let c = &mut self.all[n];
            if c.guest {
                // A giant goes straight through and turns for nobody, but its mouth is open.
                let (at, head) = (c.go.at, c.go.turn.z);
                me.want = (head + v(0.0, (16.0 - at.y) * 0.01, 0.0)).unit() * 0.8;
                if at.x.hypot(at.z) > bay.wide - 12.0 && head.dot(at) > 0.0 {
                    me.want = (v(-at.x, 0.0, -at.z).unit() + luck.way() * 0.3).unit();
                }
            }
            // Lost from sight, given up or gone after another: whoever was hunted has got away.
            if c.prey > 0 && me.prey != c.prey {
                away.push(c.prey);
            }
            c.stalk = if me.prey > 0 && me.prey == c.prey { c.stalk.saturating_add(4) } else { 0 };
            (c.want, c.prey, c.foe) = (me.want, me.prey, me.foe);
            c.habit.seen(&me, c.go.vel.len());
            if c.prey > 0 {
                c.chase += 4;
                // Nobody is hunted for ever, and one led by a hand gives up its hunters sooner.
                let long = if self.seen.iter().any(|s| s.id == c.prey && s.rung > 0) { fangs.stay } else if night { 20 } else { 12 };
                if c.chase > long * SECOND as u16 {
                    away.push(c.prey);
                    (c.chase, c.rest) = (0, 10 * SECOND as u16);
                }
            } else {
                c.chase = c.chase.saturating_sub(2);
            }
            if c.tired == 0 && !c.guest && (c.foe > 0 || c.prey > 0 && luck.part() < 0.3) {
                (c.dash, c.tired) = (7, 9 * SECOND as u16);
            }
        }
        let mut free: Vec<(i64, bool)> = Vec::new();
        for c in self.all.iter_mut().filter(|c| c.rung > 0 && away.contains(&c.id)) {
            c.respite = fangs.respite * SECOND as u16;
            free.push((c.owner, c.hp > c.able.life * 0.5));
        }
        for (who, sound) in free {
            self.did(who, Deed::Escape, 1);
            self.did(who, Deed::Survive, u16::from(sound));
        }
        self.luck = luck;
    }

    /// How many times its strength a creature has just now.
    fn force(&self, c: &Creature) -> f32 {
        // Breath makes the muscles hot.
        let hot = 0.45f32.mul_add(c.genes.ways[2] * (self.air.at(c.go.at, self.bay()) * 3.0).min(1.0), 1.0);
        c.big * hot * if c.dash > 0 { 3.4 } else { 1.0 }
    }

    /// How fast a creature can go just now.
    #[must_use]
    pub fn pace(&self, c: &Creature) -> f32 {
        c.able.speed * if c.rung >= rise::FINS { 1.2 } else { 1.0 } * if c.dash > 0 { 2.0 } else { 1.0 } * if c.glue > 0 { 0.4 } else { 1.0 }
    }

    /// What a dash is besides the speed: it is seen, it counts as a deed, and the largest throw the water about.
    fn dashed(&mut self, who: i64, id: u16) {
        let Some((at, top)) = self.find(id).map(|c| (c.go.at, c.rung == TOP)) else { return };
        self.flashes.push(Flash { what: What::Dash, at, a: id, b: 0 });
        let mut thrown = 0;
        if top {
            for other in self.all.iter_mut().filter(|o| o.owner != who && o.go.at.far(at) < 16.0) {
                let away = (other.go.at - at).unit();
                other.go.vel = other.go.vel + away * 26.0;
                (other.prey, other.rest, other.blind) = (0, 6 * SECOND as u16, 12);
                thrown += 1;
            }
        }
        self.did(who, Deed::Dash, 1);
        self.did(who, Deed::Throw, thrown);
    }

    /// The nitro burns and fills again. While it burns it counts as a dash, so all a dash does it does.
    fn burnt(&mut self) {
        for c in self.all.iter_mut().filter(|c| c.owner != 0) {
            if c.burn {
                c.nitro -= BURNS * DT;
                c.dash = c.dash.max(2);
                c.burn = c.nitro > 0.0;
            } else {
                c.nitro += if c.rung >= rise::LONG { 1.6 } else { 1.0 } * FILLS * DT;
            }
            c.nitro = c.nitro.clamp(0.0, 1.0);
        }
    }

    /// Takes one of a player's free acts; no, when there is none.
    pub fn spend(&mut self, who: i64) -> bool {
        let Some(player) = self.players.get_mut(&who).filter(|p| p.gifts > 0) else { return false };
        player.gifts -= 1;
        true
    }

    /// Whether the water is honey now, and holds everybody.
    #[must_use]
    pub fn thick(&self) -> bool {
        self.has(Power::Honey)
    }

    /// Where the water itself goes.
    #[must_use]
    pub fn flow(&self, at: V) -> V {
        let mut flow = if self.is_on(Kin::Current) { self.show.way * 4.5 } else { V::default() };
        if self.has(Power::Whirl) {
            // Round the middle, and in.
            let (out, mid) = (at.x.hypot(at.z).max(1.0), self.bay().deep * 0.5);
            flow = flow + v(-at.z, 0.0, at.x) * (9.0 / out.max(8.0)) + v(-at.x, (mid - at.y) * 0.6, -at.z) * (7.0 / out.max(8.0));
        }
        if self.has(Power::Float) {
            flow = flow + v((at.z * 0.2).sin() * 1.5, 3.2, (at.x * 0.2).cos() * 1.5);
        }
        flow
    }

    fn swim(&mut self) {
        let (bay, honey) = (self.bay(), self.has(Power::Honey));
        self.burnt();
        let flown: Vec<u16> = self.players.values().filter(|p| p.steered > 0 && self.tick.saturating_sub(p.steered) < HANDS_OFF).map(|p| p.creature).collect();
        for n in 0..self.all.len() {
            let (force, flow) = (self.force(&self.all[n]), self.flow(self.all[n].go.at));
            let pace = self.pace(&self.all[n]).max(CRUISE) * if honey { 0.35 } else { 1.0 };
            let c = &mut self.all[n];
            let was = c.go;
            let ground = c.go.at.y < c.reach() * 0.7 + 1.6;
            let water = Water { flow, thick: if honey { 6.0 } else if c.glue > 0 { 3.0 } else { 1.0 }, ground, want: c.want, force };
            if c.cells.is_empty() {
                // A strand is no body yet: it only goes where it wants.
                c.go.vel = c.go.vel + (c.want * (c.able.speed * water.force.min(2.0)) + flow - c.go.vel) * (2.6 * DT);
                c.go.at = c.go.at + c.go.vel * DT;
                c.go.phase = (c.go.phase + DT).fract();
                if c.go.vel.len() > 0.6 {
                    c.go.turn = Turn::to(c.go.turn.z + (c.go.vel.unit() - c.go.turn.z) * 0.4);
                }
            } else {
                c.work = (0..2).map(|_| swim(&c.cells, c.genes.rate, &mut c.go, &water, DT * 0.5)).sum::<f32>() * 0.5;
            }
            // Under a hand it goes where the hand says, whatever its shape: the shape decides how fast, and moves for the
            // eye. The page works its own creature out by the same law, and the two agree.
            if flown.contains(&c.id) {
                // Under nitro it has less hold on the water and slides aside in a turn. A slide held fills the nitro, and one
                // that ends after half a second throws it on, the harder the longer it was.
                let grip = if c.burn || c.slide > 0.0 { SLIDES } else { HELM_EASE };
                c.go.vel = was.vel + (c.want * pace + flow - was.vel) * (1.0 - (-grip * DT).exp());
                let (fast, way) = (c.go.vel.len(), c.want.unit());
                if (c.burn || c.slide > 0.0) && c.want.len() > 0.3 && fast > 7.0 && c.go.vel.unit().dot(way) < ASIDE {
                    c.slide = (c.slide + DT).min(1.6);
                    c.nitro = (c.nitro + 0.6 * DT).min(1.0);
                } else {
                    if c.slide >= 0.5 {
                        c.go.vel = c.go.vel + way * (pace * 0.5 * c.slide);
                    }
                    c.slide = 0.0;
                }
                c.go.at = was.at + c.go.vel * DT;
                // Going straight up or down, or standing, it keeps its front where it was.
                c.go.turn = if c.want.x.hypot(c.want.z) > 0.15 {
                    let face = v(c.want.x, c.want.y * 0.6, c.want.z).unit();
                    Turn::to(was.turn.z + (face - was.turn.z) * (1.0 - (-9.0 * DT).exp()))
                } else {
                    was.turn
                };
                c.go.spin = V::default();
            }
            let mut at = c.go.at;
            // Bodies do not pass through each other.
            let own = &self.seen[n];
            self.grid.near(at, 14.0, |k| {
                let it = &self.seen[k as usize];
                let (gap, room) = (it.at.far(at), (it.reach + own.reach) * 0.55);
                if it.id != own.id && gap < room && gap > 0.01 && it.big <= own.big * 2.0 {
                    at = at + (at - it.at).unit() * ((room - gap) * 0.2);
                }
            });
            let out = at.x.hypot(at.z);
            if out > bay.wide {
                let k = bay.wide / out;
                at = v(at.x * k, at.y, at.z * k);
            }
            let low = (c.able.reach * 0.45).min(4.0) + 0.5;
            c.go.at = v(at.x, at.y.clamp(low, bay.deep - 1.0), at.z);
            for left in [&mut c.jaw, &mut c.tired, &mut c.rest, &mut c.dash, &mut c.glue, &mut c.blind, &mut c.safe, &mut c.tender, &mut c.lunge, &mut c.respite, &mut c.fury, &mut c.sore, &mut c.ink] {
                *left = left.saturating_sub(1);
            }
        }
    }

    fn graze(&mut self) {
        let (night, bay, struck) = (self.is_on(Kin::Night), self.bay(), self.struck());
        let mut ate: Vec<(i64, u16)> = Vec::new();
        for c in self.all.iter_mut().filter(|c| !c.guest) {
            let lit = c.able.light.min(4.0) * if night { 1.6 } else { 0.8 } + if c.rung >= rise::LIGHT { 3.0 } else { 0.0 };
            let sifts = if c.owner == 0 { self.laws.mouth.mul_add(c.reach().min(5.0), 0.5) } else { 0.55f32.mul_add(c.reach().min(5.0), 2.3) };
            let (mouth, wide) = (c.go.at + c.go.turn.z * (c.able.reach * 0.3), sifts + lit);
            let oxygen = self.air.at(c.go.at, bay);
            // Who has learnt to breathe carries air enough for a meal.
            let oxygen = if c.rung >= rise::BREATH { oxygen.max(0.25) } else { oxygen };
            let value = worth(&c.genes.ways, oxygen) * (1.0 + c.able.belly.min(6.0) * 0.2);
            // Teeth are a poor sieve.
            let sieve = if c.owner == 0 && c.able.bite > 0.0 { 1.0 / (1.0 + self.laws.teeth * (2.0 + c.able.bite)) } else { 1.0 };
            // The more there are of a species the barer is what they all look for.
            let sieve = sieve / self.laws.bare.mul_add(self.tree.part(c.species), 1.0);
            let crumbs = &mut self.crumbs;
            let gone = &mut self.gone;
            let (id, mut got, mut meat) = (c.id, 0.0, 0.0);
            // The wild stop at enough: what they leave is there for the rest. A player never does: it is what they climb by.
            let led = c.rung > 0;
            let full = !led && c.food > c.need() * if c.owner == 0 { ENOUGH } else { 2.0 };
            if full {
                continue;
            }
            self.larder.near(mouth, wide, |n| {
                if let Some(crumb) = crumbs[n as usize].filter(|crumb| crumb.at.far(mouth) < wide) {
                    crumbs[n as usize] = None;
                    gone.push((n, id));
                    got += crumb.worth;
                    if crumb.worth > 1.5 {
                        meat += crumb.worth;
                    }
                }
            });
            if got > 0.0 {
                let breath = c.genes.ways[2] * (oxygen * 3.0).min(1.0);
                c.earn(Way::Hunt, meat * value * if c.owner == 0 && c.able.bite <= 0.0 { self.laws.carrion } else { 1.0 });
                c.earn(if breath > 0.3 { Way::Breath } else { Way::Ferment }, (got - meat) * value * sieve);
                if led {
                    c.food = c.food.min(c.need() * 2.0);
                }
                self.air.give(c.go.at, bay, -3e-4 * breath * got);
                // Food heals, but not while a disaster goes on.
                if c.owner != 0 || !struck {
                    c.hp = (c.hp + 0.4 * got).min(c.able.life);
                }
                if let Some(p) = self.players.get_mut(&c.owner).filter(|p| p.creature == id) {
                    let much = got * rise::round(p.rounds);
                    p.eaten += much;
                    p.life.eaten += much;
                    p.fed += much;
                    ate.push((c.owner, got as u16));
                }
            }
        }
        for (who, much) in ate {
            self.did(who, Deed::Eat, much);
        }
    }

    /// Whoever's jaw is at another's skin bites the cell it is at: a shell there takes most of it, a thorn beside it
    /// is felt, and a gland gives what it has.
    fn fight(&mut self) {
        let (swapped, blood) = (self.has(Power::Jaws), self.has(Power::Blood));
        let mut hits: Vec<(usize, usize, usize, f32, V, bool)> = Vec::new();
        for n in 0..self.all.len() {
            let (c, own) = (&self.all[n], &self.seen[n]);
            if c.jaw > 0 || own.bite <= 0.0 || own.safe && (c.safe > 20 * SECOND as u16 || c.tender > 0 && c.rung >= rise::HUNTED) {
                continue;
            }
            // A player's jaws take whatever they reach; an instinct bites what it is after.
            let led = self.players.get(&c.owner).is_some_and(|p| p.creature == c.id && p.open > 0);
            let mut best = (0.9, None);
            let bare = swapped || c.able.bite <= 0.0;
            self.grid.near(c.go.at, own.reach + 16.0, |k| {
                let it = &self.seen[k as usize];
                // Nobody led by a hand is bitten out of nowhere: they have seen who is after them for three seconds.
                let sudden = it.rung > 0 && own.rung == 0 && !c.guest && !blood && !(c.prey == it.id && c.stalk >= WARNS);
                if sudden || it.kin(own) && !blood || it.id == own.id || it.safe || it.cells == 0 || !(led || c.guest || c.prey == it.id || c.foe == it.id) || it.at.far(c.go.at) > it.reach + own.reach + 1.0 {
                    return;
                }
                // A player's jaws leave alone by themselves what would hurt them more than it feeds.
                if own.rung > 0 && it.thorn * 5.0 > own.life && !blood {
                    return;
                }
                let prey = &self.all[k as usize];
                for jaw in c.cells.iter().enumerate().filter(|(n, j)| if bare { *n == 0 } else { j.kind == Kind::Jaw }).map(|(_, j)| j) {
                    let mouth = c.go.at + c.go.turn.out(jaw.at + jaw.axis * jaw.r) * c.big;
                    for (m, cell) in prey.cells.iter().enumerate() {
                        // A player bites where they see it: where it was a third of a second ago, or is now.
                        let at = prey.go.at + prey.go.turn.out(cell.at) * prey.big;
                        let far = if led { at.far(mouth).min((at - prey.go.vel * 0.3).far(mouth)) - 0.7 } else { at.far(mouth) };
                        let gap = far - cell.r * prey.big - jaw.r * c.big * 0.6;
                        if gap < best.0 {
                            best = (gap, Some((k as usize, m, mouth, jaw.axis.z)));
                        }
                    }
                }
            });
            if let Some((k, cell, mouth, ahead)) = best.1 {
                // Biting ahead has the body's weight behind it.
                let bite = own.bite * if ahead > 0.4 { 1.0 } else { 0.5 } * if c.guest { 1.0 } else { own.big };
                let venom = c.rung >= rise::VENOM || c.cells.iter().any(|g| g.kind == Kind::Gland && g.axis.z > 0.4);
                hits.push((n, k, cell, bite, mouth, venom));
            }
        }
        for (n, k, cell, bite, mouth, venom) in hits {
            let (a, b) = (&self.all[n], &self.all[k]);
            let near = |kind: Kind, far: f32| b.cells.iter().filter(|c| c.kind == kind && c.at.far(b.cells[cell].at) < far * b.genes.scale).count() as f32;
            let harm = bite / 0.8f32.mul_add(near(Kind::Shell, 1.9), 1.0);
            let thorn = near(Kind::Spike, 2.6) * 1.6;
            let gland = |back: bool| b.cells.iter().any(|g| g.kind == Kind::Gland && (g.axis.z < -0.4) == back && g.axis.z <= 0.4);
            let (ink, glue) = ((b.rung >= rise::VENOM || gland(true)) && b.ink == 0, gland(false));
            let harm = if a.owner == 0 && b.owner == 0 && !a.guest { harm * self.laws.fangs } else { harm };
            let harm = if b.rung >= rise::SHELL { harm * 0.5 } else { harm };
            let harm = if b.rung > 0 && a.rung == 0 && !a.guest { (harm * 2.0).clamp(b.able.life * self.fangs.least, b.able.life * self.fangs.most) } else { harm };
            // A giant feels only the largest; and the largest swallow the small whole.
            let harm = if b.guest && a.rung < TOP { harm * 0.3 } else { harm };
            // What is no larger than a player falls in a bite or two.
            let harm = if a.rung > 0 && b.owner == 0 && b.cells.len() <= a.cells.len() { harm.max(b.able.life * 0.55) } else { harm };
            let harm = if a.rung >= rise::HUGE && b.cells.len() * 3 <= a.cells.len() { b.able.life * 2.0 } else { harm };
            let (hunter, victim, at) = (a.id, b.id, b.go.at);
            let a = &mut self.all[n];
            a.jaw = 6;
            a.struck = victim;
            let (biter, whole) = (if a.rung > 0 { a.owner } else { 0 }, a.rung >= rise::HUGE);
            let pack = if a.rung == 0 { a.owner } else { 0 };
            // A thorn teaches a player and does not kill them.
            a.hp = if a.rung > 0 { (a.hp - thorn).max((a.able.life * 0.2).min(a.hp)) } else { a.hp - thorn };
            if thorn > 0.0 {
                a.sore = 8;
                self.flashes.push(Flash { what: What::Thorn, at: mouth, a: victim, b: hunter });
            }
            if glue {
                a.glue = 24;
            }
            if ink {
                (a.blind, a.rest, a.prey) = (24, 40, 0);
                self.flashes.push(Flash { what: What::Ink, at, a: victim, b: hunter });
            }
            let b = &mut self.all[k];
            b.hp -= harm;
            b.sore = 24;
            b.bitten = hunter;
            if venom {
                b.poison = 32;
            }
            if ink {
                b.ink = 15 * SECOND as u16;
            }
            self.flashes.push(Flash { what: What::Bite, at: mouth, a: hunter, b: victim });
            let swallowed = whole && self.all[k].hp <= 0.0;
            if biter != 0 {
                self.did(biter, Deed::Bite, 1);
                if let Some(p) = self.players.get_mut(&biter) {
                    p.life.bitten += 1;
                }
                self.did(biter, Deed::Whole, u16::from(swallowed));
            }
            // One of the young of a flock beside its leader.
            if pack != 0 {
                self.did(pack, Deed::Pack, 1);
            }
        }
    }

    /// Hunger, healing, growth, births, and the end.
    fn live(&mut self) {
        let mut dead: Vec<u16> = Vec::new();
        let wide = self.bay().cells;
        for p in self.players.values_mut().filter(|p| p.open > 0) {
            p.played += 1;
            p.life.played += 1;
            // And so does time spent here.
            if p.life.played.is_multiple_of(4 * 60 * SECOND) {
                p.gifts = (p.gifts + 1).min(GIFTS);
            }
        }
        // Nobody has young while a disaster goes on.
        let struck = self.struck();
        let room = if struck { 0 } else { self.bay().crowd.saturating_sub(self.all.len()) };
        // The fuller the water, the dearer life is in it, to everybody alike.
        let dear = self.laws.tight * (self.all.len() as f32 / self.bay().crowd as f32).powi(2);
        let (cold, mut ripe) = (self.laws.cold, Vec::<(f32, u16)>::new());
        let mut strays: Vec<u16> = Vec::new();
        // The green stand in each other's light.
        let shade = 1.0 / 2.5f32.mul_add(self.living.ways[1] as f32 / self.all.len().max(1) as f32, 1.0);
        let (bay, night, vents) = (self.bay(), self.is_on(Kin::Night), vents(self.level));
        for c in &mut self.all {
            let (at, ways) = (c.go.at, c.genes.ways);
            let gains = income(&ways, c.able.skin, light(at, bay, night) * shade, heat(at, &vents), c.green);
            for (way, gain) in Way::ALL.into_iter().zip(gains) {
                if gain > 0.0 && c.food < c.need() * if c.owner == 0 { ENOUGH } else { 1.5 } {
                    c.earn(way, gain * DT * if c.owner == 0 { 1.0 } else { 0.5 });
                }
            }
            c.earned.iter_mut().for_each(|x| *x *= 0.9995);
            let green = gains[1] + gains[4];
            if green > 0.0 {
                self.air.give(at, bay, green * DT * 7e-4);
            }
            if c.poison > 0 {
                c.poison -= 1;
                c.hp -= 0.6 * DT;
            }
            if c.sore == 0 && c.poison == 0 {
                c.hp = (c.hp + (0.3 + 0.02 * c.able.life) * DT).min(c.able.life);
            }
            if c.owner == 0 && !c.guest {
                // Oxygen is poison to those who have not learnt to breathe it.
                let sour = 1.2f32.mul_add(self.air.at(at, bay) * (1.0 - ways[2]), 1.0);
                // The small lose their warmth sooner than the large, and the lean sooner than the fat.
                let chill = if cold > 0.0 { cold * 12.0 / (4.0 + c.cells.len() as f32) / (1.0 + 0.6 * c.able.belly) * (1.0 - heat(at, &vents)) } else { 0.0 };
                c.food -= (keep(&ways, c.cells.len(), c.work) * sour + dear + chill) * DT;
                if c.food < 0.0 {
                    c.food = 0.0;
                    c.hp -= 0.5 * DT;
                }
                if self.tick > c.dies {
                    (c.hp, c.bitten) = (0.0, 0);
                }
            }
            if c.hp <= 0.0 {
                // Dead of hunger, and not of an old bite.
                if c.sore == 0 && c.poison == 0 {
                    c.bitten = 0;
                }
                dead.push(c.id);
                continue;
            }
            // The first membrane closes by itself, a player's too.
            if c.cells.is_empty() && c.food >= c.need() {
                c.food = 0.0;
                c.raised(1);
                c.safe = c.safe.max(20 * SECOND as u16);
                self.flashes.push(Flash { what: What::Growth, at: c.go.at, a: c.id, b: 1 });
                if let Some(p) = self.players.get_mut(&c.owner) {
                    p.record = p.record.max(1);
                    p.note("Оболочка сомкнулась: ты клетка!".into());
                }
                continue;
            }
            let have = c.cells.len();
            // What the parents were comes back twice as fast as what is new.
            // How large a player's body grows is the rung's to say, and the bay's for all others.
            let most = self.players.get(&c.owner).filter(|p| p.creature == c.id).map_or(wide, |p| rise::of(p.rung).cells);
            let more = have > 0 && have < usize::from(c.full).min(most) && c.food >= c.need() * 0.5;
            if more && !c.guest && c.next(most).is_some() {
                c.food -= c.need() * 0.5;
                c.grown(most);
                if c.owner != 0 {
                    self.flashes.push(Flash { what: What::Growth, at: c.go.at, a: c.id, b: c.cells.len() as u16 });
                }
                continue;
            }
            if c.food < c.need() || have == 0 || c.guest {
                continue;
            }
            if let Some(p) = self.players.get_mut(&c.owner).filter(|p| p.creature == c.id && p.open > 0) {
                if have < most && p.offer.is_empty() {
                    let ways = &c.genes.ways;
                    let fits = [false, at.y > bay.deep * 0.5, self.air.at(at, bay) > 0.03, heat(at, &vents) > 0.1, c.able.bite > 0.0];
                    let way = (1..5).find(|n| fits[*n] && ways[*n] < 0.9 && self.luck.part() < if ways[*n] < 0.25 { 0.3 } else { 0.12 });
                    p.offer = offers(&c.genes, &c.cells, p.rung, p.calling, &mut self.luck);
                    if let Some(way) = way.filter(|_| have > 2) {
                        p.offer[1] = Edit::Way(way as u8);
                    }
                }
            } else if c.owner == 0 {
                if room > 0 {
                    ripe.push((c.food / c.need(), c.id));
                }
            } else if !struck {
                // The young of a player's line, and one left to itself, have young that go to the wild. They always find
                // room: else none would ever come into full water.
                c.food = c.need() * -2.0;
                strays.push(c.id);
            } else {
                c.food = c.need();
            }
        }
        // Room is given to those who have gathered the most, whoever they are.
        ripe.sort_unstable_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        for (_, parent) in ripe.into_iter().take(room) {
            if let Some(c) = self.find_mut(parent) {
                c.food -= c.need();
            }
            let buds = self.find(parent).map_or(0, |c| c.able.buds as usize).min(3);
            self.child(parent);
            // A bud is a chance of one more and no certainty.
            for _ in 0..buds {
                if self.luck.part() < 0.3 {
                    self.child(parent);
                }
            }
        }
        strays.into_iter().for_each(|id| self.stray(id));
        // Whoever has eaten enough goes up, once their first membrane has closed.
        let whole = |sea: &Self, p: &Player| sea.find(p.creature).is_some_and(|c| !c.cells.is_empty());
        let up: Vec<i64> = self.players.iter().filter(|(_, p)| p.rung < TOP && p.eaten >= rise::of(p.rung).food && whole(self, p)).map(|(who, _)| *who).collect();
        for who in up {
            self.climb(who);
        }
        let mut bear: Vec<i64> = Vec::new();
        for (who, p) in self.players.iter_mut().filter(|(_, p)| p.rung > 2 && p.fed > 70.0) {
            p.fed = 0.0;
            bear.push(*who);
        }
        for who in bear {
            self.bear(who);
        }
        for id in dead {
            self.die(id);
        }
    }

    fn die(&mut self, id: u16) {
        let Some(n) = self.all.iter().position(|c| c.id == id) else { return };
        let c = self.all.swap_remove(n);
        if c.owner == 0 && !c.guest {
            self.tree.lost();
        }
        self.flashes.push(Flash { what: What::Death, at: c.go.at, a: id, b: c.bitten });
        // What is not eaten of it falls.
        self.silt.feed(c.go.at, 0.02 + 0.012 * c.cells.len() as f32);
        let reach = c.reach();
        for _ in 0..(2 + c.cells.len() * 2 / 3).min(24) {
            let at = c.go.at + self.luck.way() * self.luck.between(0.5, reach + 1.5);
            self.crumb(at, 2.0);
        }
        let killer = self.find(c.bitten).map(|k| (k.owner, if k.owner == 0 && k.name.is_empty() { format!("дикий хищник ({})", stage(k.cells.len()).to_lowercase()) } else { k.name.clone() }));
        if c.genes.ways[1] > 0.25
            && let Some(k) = self.find_mut(c.bitten).filter(|k| k.genes.ways[4] > 0.05)
        {
            k.green = true;
        }
        // Whoever killed it eats first; the rest is for all.
        let meat = self.laws.meat;
        if let Some(k) = self.find_mut(c.bitten) {
            let much = 1.0 + c.cells.len() as f32 * 0.8;
            k.earn(Way::Hunt, much * if k.owner == 0 { meat } else { 1.0 });
            k.hp = (k.hp + much).min(k.able.life);
            let (owner, id) = (k.owner, k.id);
            if let Some(p) = self.players.get_mut(&owner).filter(|p| p.creature == id) {
                // Meat is worth the chase.
                let much = (much * 1.6 + 5.0) * rise::round(p.rounds);
                p.eaten += much;
                p.life.eaten += much;
                p.life.kills += 1;
                p.gems += life::prey(p.life.kills);
                p.fed += much;
            }
            self.did(owner, Deed::Kill, 1);
        }
        if let Some(p) = killer.as_ref().and_then(|(owner, _)| self.players.get_mut(owner)) {
            p.kills += 1;
        }
        // A great prey of the wild is told of; whom of the players somebody eats is told of below.
        if let Some((_, who)) = killer.as_ref().filter(|(owner, _)| *owner != 0 && c.owner == 0 && c.cells.len() >= crate::people::BIG) {
            self.tell(format!("{who}: крупная добыча, клеток {}", c.cells.len()));
        }
        let tick = self.tick;
        if let Some(p) = self.players.get_mut(&c.owner) {
            p.bury(id, c.cells.len(), tick, killer.as_ref().map_or_else(String::new, |(_, who)| who.clone()));
        }
        let Some(player) = self.players.get(&c.owner) else { return };
        if player.creature != id {
            if let Some(player) = self.players.get_mut(&c.owner) {
                player.note(killer.map_or_else(|| "Твой детёныш погиб".to_owned(), |(_, who)| format!("Твоего детёныша съел {who}")));
            }
            return;
        }
        let open = player.open > 0;
        let fallen = Fallen { genes: c.genes.clone(), cells: c.cells.len(), at: c.go.at, when: self.tick, rung: player.rung, eaten: player.eaten, by: c.bitten, by_line: self.find(c.bitten).map_or(0, |k| k.line) };
        if let Some((_, who)) = killer.as_ref().filter(|(owner, _)| *owner != 0) {
            self.tell(format!("{who} съедает {}", c.name));
        }
        let how = killer.map_or_else(|| "Твоё тело не выдержало".to_owned(), |(_, who)| format!("Тебя съел {who}"));
        if fallen.cells > 0
            && let Some(player) = self.players.get_mut(&c.owner)
        {
            player.fallen = Some(fallen);
        }
        self.embody(c.owner, Some(c.go.at));
        let next = self.players.get(&c.owner).and_then(|p| self.find(p.creature)).map_or(0, |c| c.cells.len());
        let then = match next {
            0 => "Детей не осталось, но новая нить помнит тело рода: оно отрастёт вдвое быстрее".to_owned(),
            1 => "Дальше живёт твой детёныш: одна клетка".to_owned(),
            n => format!("Дальше живёт твой детёныш, клеток: {n}"),
        };
        if let Some(player) = self.players.get_mut(&c.owner) {
            player.lives += 1;
            // What happens while they are away costs them nothing of the climb.
            if open {
                (player.rung, player.eaten) = rise::after(player.rung, player.eaten, next > 0);
            }
            player.note(format!("{how}. {then}"));
            player.steered = if open { self.tick } else { 0 };
            player.steer = V::default();
            let id = player.creature;
            self.crown(c.owner, id);
        }
    }

    /// What threatens a player's creature most: who, how far, and whether it is after them already.
    #[must_use]
    pub fn danger(&self, c: &Creature) -> Option<(u16, bool)> {
        let own = c.seen();
        let threat = self.all.iter().filter(|k| k.id != c.id).filter_map(|k| {
            let (it, far) = (k.seen(), k.go.at.far(c.go.at));
            let after = k.prey == c.id;
            (far < 42.0 && (after || far < 24.0 && eats(&it, &own, k.guest))).then_some((far - if after { 30.0 } else { 0.0 }, k.id, after))
        });
        threat.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, id, after)| (id, after))
    }
}

/// Three ways to grow, no two alike: new parts, and once there is something to repeat, more of what there is.
fn offers(genes: &Genes, cells: &[Cell], rung: u8, calling: Calling, luck: &mut Luck) -> Vec<Edit> {
    let of = |kind: Kind| Edit::Add(kind, kind.best());
    if genes.parts.len() == 1 && cells.len() == 1 {
        return vec![of(Kind::Tail), of(Kind::Eye), of(Kind::Belly)];
    }
    let has = |kind: Kind| genes.parts.iter().any(|p| p.kind == kind);
    let mut kinds: Vec<Kind> = Vec::new();
    // Two of the three fit the way of this life.
    let fit: Vec<Kind> = calling.organs().iter().copied().filter(|k| Some(k) == calling.organs().first() || rise::grows(rung, *k)).collect();
    while !fit.is_empty() && kinds.len() < fit.len().min(2) {
        let kind = fit[luck.below(fit.len())];
        if !kinds.contains(&kind) {
            kinds.push(kind);
        }
    }
    // Without a jaw or a tail for long, one is offered.
    kinds.extend([Kind::Tail, Kind::Jaw].into_iter().filter(|k| calling == Calling::None && !has(*k) && rise::grows(rung, *k) && luck.part() < 0.6).take(1));
    while kinds.len() < 3 {
        let kind = Kind::GROWN[luck.below(12)];
        if !kinds.contains(&kind) && rise::grows(rung, kind) {
            kinds.push(kind);
        }
    }
    let mut three: Vec<Edit> = kinds.into_iter().map(of).collect();
    let n = luck.below(genes.parts.len());
    let part = &genes.parts[n];
    let rays = n > 0 && part.times < 8 && luck.part() < 0.5;
    let more = if rays { Edit::More(n as u8) } else { Edit::Longer(n as u8) };
    let mut would = genes.clone();
    would.edit(more, luck);
    if whole(&would) > cells.len() && luck.part() < 0.6 {
        three[2] = more;
    }
    three
}
