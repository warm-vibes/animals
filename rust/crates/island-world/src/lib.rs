//! The living world: grass, water, weather, and animals that graze, drink, flee, hunt, breed and die on a land
//! without an edge. Every animal is stepped every tick, wherever it is; nothing sleeps. The world is opened a
//! sector at a time, and what viewers do to it (`power`) can raise it to a golden age or burn it to its end.

pub mod animal;
pub mod crowd;
pub mod deck;
pub mod deed;
pub mod director;
pub mod gift;
pub mod power;
pub mod sky;
pub mod tell;
pub mod words;

use animal::{Animal, Body, Cause, Doing, Genes};
use island_core::land::Cell;
use island_core::{Ground, Kind, Land, Rng, Sector, Vec2, CELL, SECTOR, SECTOR_CELLS};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::hash::{BuildHasherDefault, Hasher};

pub use power::Power;

/// Seconds a tick, and ticks a second.
pub const DT: f32 = 0.1;
pub const TICKS: u64 = 10;
pub const SEASON: f32 = 120.0;
pub const YEAR: f32 = SEASON * 4.0;
/// The sward no animal can bite off, of a cell's full one.
pub const STUBBLE: f32 = 0.25;
const BUCKET: f32 = 300.0;
const FIRES_AT_MOST: usize = 420;
/// The most sectors a world opens, by a good year or for a viewer. A full sector carries about 70 animals and
/// every one is stepped every tick, so this is what keeps a tick, a save and a stretch of the feed their size
/// however long the world lives: about 2,000 animals at a millisecond or two a tick.
pub const SECTORS_AT_MOST: usize = 24;
/// The season turns a kind must have been without a pair before strays of it come out of the mist, and how
/// many come. Long enough that an Ark is still the way to have them back today.
const STRAYS_AFTER: u8 = 12;
const STRAYS: usize = 4;
/// Who does what no viewer did.
pub const NATURE: &str = "Природа";
pub const VOTE: &str = "Голосование";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stage {
    Calm,
    Golden,
    Hell,
}

/// What happened this tick, for whoever tells of it and points a camera at it.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Born { kind: Kind, at: Vec2, mother: u32, young: usize },
    Died { id: u32, kind: Kind, at: Vec2, cause: Cause, name: String, ward: Option<String> },
    Chase { hunter: u32, prey: u32, at: Vec2 },
    Cast { power: Power, kind: Option<Kind>, by: String, at: Vec2 },
    Stage(Stage),
    Gone(Kind),
    Back(Kind),
    NewLand { sector: Sector, by: Option<String> },
    VoteOpen,
    VoteWon(Power),
    Gift(Kind),
    Adopted { id: u32, by: String },
    /// A card of the living deck carried out.
    Deed { deed: Box<deed::Deed>, by: String, at: Vec2 },
    /// A card worth telling of came to the table; a card a viewer bought bore a new one.
    Dealt { name: String, reason: String, good: bool },
    Bred { name: String, by: String },
    /// A mutant born of itself; a breed grown large; a breed that was large and is gone.
    Mutant { id: u32, kind: Kind, gift: gift::Gift, at: Vec2 },
    Risen { kind: Kind, gift: gift::Gift },
    Faded { kind: Kind, gift: gift::Gift },
    End,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tally {
    pub born: u64,
    pub died: u64,
    pub kills: u64,
    pub good: u32,
    pub bad: u32,
}

/// How one animal looks to another this tick.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Seen {
    pub id: u32,
    pub kind: Kind,
    pub at: Vec2,
    pub group: u32,
    pub weak: bool,
    /// At a run: what it hunts sees it from twice as far.
    pub running: bool,
    /// Lying at rest: what it hunts lets it lie, and keeps only a short way off.
    pub resting: bool,
    pub grown_male: bool,
    pub sick: bool,
    pub gift: gift::Gift,
    /// Under a card's shelter: no hunter chooses it or strikes it.
    pub guarded: bool,
}

/// A hash for the small whole-number keys of the world's own maps, which are asked for every animal every tick.
/// The standard one is made to withstand keys chosen by an enemy and costs several times more; these keys are
/// ids and places the world made itself. It is also the same in every run, so nothing depends on chance.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Plain(u64);

impl Hasher for Plain {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.write_u32(u32::from(*byte));
        }
    }

    fn write_u32(&mut self, n: u32) {
        self.0 = (self.0.rotate_left(5) ^ u64::from(n)).wrapping_mul(0x517C_C1B7_2722_0A95);
    }

    fn write_i32(&mut self, n: i32) {
        self.write_u32(n as u32);
    }
}

type Map<K, V> = HashMap<K, V, BuildHasherDefault<Plain>>;

/// A place to drink at.
#[derive(Debug, Clone, Copy)]
struct Water {
    at: Vec2,
    /// The level of the lakes below which it is dry ground.
    dries_at: f32,
    /// The piece of land it lies in.
    isle: u32,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Scratch {
    pub seen: Vec<Seen>,
    buckets: Map<(i32, i32), Vec<u32>>,
    pub by_id: Map<u32, u32>,
    /// Each herd's or pack's kind, middle and size.
    pub groups: BTreeMap<u32, (Kind, Vec2, u32)>,
    /// What each pack is after.
    pub hunts: BTreeMap<u32, u32>,
    ground: Map<Sector, Vec<Ground>>,
    water: Map<Sector, Vec<Water>>,
    /// For each cell of the open land, the piece of land it is part of: cells with one number can be walked
    /// between without crossing sea or mist. 0 is sea.
    isles: Map<Sector, Vec<u32>>,
    /// Whether each piece of land, by its number, has water to drink in a usual year.
    watered: Vec<bool>,
    pub counts: [u32; 5],
    /// Of each kind, how many carry each gift.
    pub gifts: [[u32; 8]; 5],
    pub strikes: Vec<(u32, u32)>,
    pub land: f32,
}

/// What a save begins with, and the version of how it is written.
///
/// Version 2 is MessagePack with every field and every variant by its name, so a save outlives change: a field
/// added later with `#[serde(default)]` is filled in when an older save has none, and a variant added later
/// disturbs no older one. Nothing saved is ever renamed or removed, since its name is how it is found. An array
/// must keep its length too: `[u8; 5]` in a save is not read as `[u8; 6]`, so a sixth kind needs more than its name.
const SAVE_MARK: [u8; 4] = *b"ISLE";
const SAVE_VERSION: u16 = 2;
/// Version 1 was bare postcard, which knows a field only by its place. Fields have been added to what is saved
/// since (the gifts, the deck), so no server from here on can read it: a world still kept in it must be loaded and
/// saved once by a server from before the deck.
const SAVE_BY_PLACE: u16 = 1;

/// Why a save was not taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bad {
    /// Not a save of this layout.
    Version,
    /// Cut short, or not holding together.
    Broken,
    /// A whole world, most likely, of version 1, which only an earlier server can read: never to be given up for
    /// a new one.
    ByPlace,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct World {
    pub land: Land,
    /// The first world, or the one after so many ends.
    pub number: u32,
    pub rng: Rng,
    pub tick: u64,
    /// Seconds since the world began: wide enough to count them for centuries.
    pub time: f64,
    pub open: BTreeSet<Sector>,
    pub grass: BTreeMap<Sector, Vec<f32>>,
    /// Cells on fire and the seconds each has left; cells scorched and the seconds until each is green again.
    pub fires: BTreeMap<Cell, f32>,
    pub scorched: BTreeMap<Cell, f32>,
    pub animals: Vec<Animal>,
    pub bodies: Vec<Body>,
    next_id: u32,
    next_group: u32,
    pub sky: sky::Sky,
    /// Harmony: 0 hell, 100 a golden age.
    pub mood: f32,
    pub stage: Stage,
    stage_for: f32,
    lost: BTreeSet<Kind>,
    /// For each kind, the season turns in a row at which it had no female or no male: it cannot go on by itself.
    unpaired: [u8; 5],
    /// Until when the lightning of a hell strikes. A hell lasts while the mood is low, but its storm tires a year
    /// after it broke or after the last ill a viewer did, so that a world left alone in it can mend.
    storm_until: f64,
    season: u8,
    pub crowd: crowd::Crowd,
    pub ended: bool,
    pub tally: Tally,
    /// The paid order carried out last, kept with the world it changed: asked for again after a restart, it is
    /// not carried out twice.
    pub last_order: String,
    /// Mothers about to bear, and how many young each: kept with the world, so that what was promised is born.
    pub(crate) births: Vec<(u32, usize)>,
    /// The cards that live and change with the world. Kept as bytes of its own: one that cannot be read is an
    /// empty deck, and never a world lost.
    #[serde(default, with = "deck::kept")]
    pub deck: deck::Deck,
    #[serde(skip)]
    pub events: Vec<Event>,
    #[serde(skip)]
    pub(crate) scratch: Scratch,
}

impl World {
    /// A new world from a seed: the home sector and the land about it open, grass half grown, its founders.
    #[must_use]
    pub fn new(seed: u64, number: u32) -> Self {
        let land = Land { seed };
        let mut world = Self {
            land,
            number,
            rng: Rng::new(seed ^ 0x15_1A4D),
            tick: 0,
            time: f64::from(SEASON) * 0.1,
            open: BTreeSet::new(),
            grass: BTreeMap::new(),
            fires: BTreeMap::new(),
            scorched: BTreeMap::new(),
            animals: Vec::new(),
            bodies: Vec::new(),
            next_id: 1,
            next_group: 1,
            sky: sky::Sky::default(),
            mood: 60.0,
            stage: Stage::Calm,
            stage_for: 0.0,
            lost: BTreeSet::new(),
            unpaired: [0; 5],
            storm_until: 0.0,
            season: 0,
            crowd: crowd::Crowd::default(),
            ended: false,
            tally: Tally::default(),
            last_order: String::new(),
            births: Vec::new(),
            deck: deck::Deck::default(),
            events: Vec::new(),
            scratch: Scratch::default(),
        };
        let home = land.home();
        world.open_sector(home);
        // Nearest first, and only beside what is open already: a sector alone in the mist is land its founders
        // could never leave.
        for (dx, dy) in [(1, 0), (0, 1), (-1, 0), (0, -1), (1, 1), (-1, -1), (1, -1), (-1, 1), (2, 0), (0, 2), (-2, 0), (0, -2)] {
            let next = (home.0 + dx, home.1 + dy);
            let beside = [(1, 0), (0, 1), (-1, 0), (0, -1)].iter().any(|(x, y)| world.open.contains(&(next.0 + x, next.1 + y)));
            if beside && land.land_share(next) > 0.45 {
                world.open_sector(next);
            }
        }
        for kind in Kind::ALL {
            let count = (kind.life().founders * world.scratch.land).round().max(4.0) as usize;
            world.settle(kind, count, None);
        }
        world.look();
        world
    }

    /// From a save. A file of another version, or one that does not hold together, is refused and said to be so:
    /// whoever keeps it must set it aside, never write over it.
    ///
    /// # Errors
    /// `Bad::Version` for a save of another layout, `Bad::Broken` for one that cannot be read or is not whole,
    /// `Bad::ByPlace` for one that an earlier server must first save anew.
    pub fn load(bytes: &[u8]) -> Result<Self, Bad> {
        let body = bytes.strip_prefix(&SAVE_MARK).ok_or(Bad::Version)?;
        let (version, body) = body.split_first_chunk::<2>().ok_or(Bad::Broken)?;
        let mut world: Self = match u16::from_le_bytes(*version) {
            SAVE_VERSION => rmp_serde::from_slice(body).map_err(|_| Bad::Broken)?,
            SAVE_BY_PLACE => return Err(Bad::ByPlace),
            _ => return Err(Bad::Version),
        };
        let cells = (SECTOR_CELLS * SECTOR_CELLS) as usize;
        let whole = world.grass.len() == world.open.len() && world.grass.iter().all(|(sector, grass)| world.open.contains(sector) && grass.len() == cells);
        if !whole || world.animals.iter().any(|a| !a.at.is_finite()) {
            return Err(Bad::Broken);
        }
        let open: Vec<Sector> = world.open.iter().copied().collect();
        for sector in open {
            world.know(sector);
        }
        world.chart();
        world.look();
        Ok(world)
    }

    /// The world as bytes: a mark, the version, the world by its fields' names. Empty when it could not be written.
    #[must_use]
    pub fn save(&self) -> Vec<u8> {
        let mut out = SAVE_MARK.to_vec();
        out.extend(SAVE_VERSION.to_le_bytes());
        match rmp_serde::encode::write_named(&mut out, self) {
            Ok(()) => out,
            Err(_) => Vec::new(),
        }
    }

    /// Learns a sector's ground and where in it there is water to drink: in each cell the deepest of five places,
    /// if any of them is ever under a lake. A pond smaller than a cell, or one that is there only after rains, is
    /// found so; and what each place needs to be water is kept with it, so that asking costs no noise.
    fn know(&mut self, sector: Sector) {
        let ground = self.land.cells(sector);
        let mut water = Vec::new();
        for index in 0..ground.len() as i32 {
            let cell = (sector.0 * SECTOR_CELLS + index % SECTOR_CELLS, sector.1 * SECTOR_CELLS + index / SECTOR_CELLS);
            let middle = Land::middle_of(cell);
            let deepest = [(0.0, 0.0), (-0.25, -0.25), (0.25, -0.25), (-0.25, 0.25), (0.25, 0.25)]
                .into_iter()
                .filter_map(|(x, y)| {
                    let at = middle + Vec2::new(x, y) * CELL;
                    self.land.dries_at(at).filter(|dry| *dry < 1.0).map(|dry| (at, dry))
                })
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((at, dries_at)) = deepest {
                water.push(Water { at, dries_at, isle: 0 });
            }
        }
        self.scratch.land += ground.iter().filter(|g| !g.water()).count() as f32 / ground.len() as f32;
        self.scratch.ground.insert(sector, ground);
        self.scratch.water.insert(sector, water);
    }

    /// Numbers the pieces of the open land: cells that touch side to side and are not sea are one piece, a lake
    /// being part of the land about it. Mist ends a piece as the sea does. Done anew whenever land opens, since
    /// a new sector may join two pieces.
    fn chart(&mut self) {
        let cells = (SECTOR_CELLS * SECTOR_CELLS) as usize;
        let mut isles: Map<Sector, Vec<u32>> = self.open.iter().map(|sector| (*sector, vec![0; cells])).collect();
        let mut pieces = 0;
        let mut reached = Vec::new();
        for &sector in &self.open {
            for index in 0..cells as i32 {
                reached.push((sector.0 * SECTOR_CELLS + index % SECTOR_CELLS, sector.1 * SECTOR_CELLS + index / SECTOR_CELLS));
                let mut any = false;
                while let Some(cell) = reached.pop() {
                    let within = Land::sector_of_cell(cell);
                    let (Some(numbers), Some(ground)) = (isles.get_mut(&within), self.scratch.ground.get(&within)) else { continue };
                    let at = Self::cell_index(cell);
                    if numbers[at] != 0 || ground[at] == Ground::Sea {
                        continue;
                    }
                    if !any {
                        (any, pieces) = (true, pieces + 1);
                    }
                    numbers[at] = pieces;
                    reached.extend([(1, 0), (0, 1), (-1, 0), (0, -1)].map(|(x, y)| (cell.0 + x, cell.1 + y)));
                }
            }
        }
        self.scratch.isles = isles;
        let mut watered = vec![false; pieces as usize + 1];
        let mut water = std::mem::take(&mut self.scratch.water);
        for spot in water.values_mut().flatten() {
            spot.isle = self.isle_at(spot.at);
            watered[spot.isle as usize] |= spot.dries_at < 0.0;
        }
        watered[0] = false;
        self.scratch.water = water;
        self.scratch.watered = watered;
    }

    /// The piece of land a place is on; for a place in a cell of sea, as a strip of shore is, the piece beside
    /// it. 0 when there is none.
    fn isle_at(&self, p: Vec2) -> u32 {
        let cell = Land::cell_of(p);
        let number = |cell: Cell| self.scratch.isles.get(&Land::sector_of_cell(cell)).map_or(0, |numbers| numbers[Self::cell_index(cell)]);
        [(0, 0), (1, 0), (0, 1), (-1, 0), (0, -1)].into_iter().map(|(x, y)| number((cell.0 + x, cell.1 + y))).find(|n| *n != 0).unwrap_or(0)
    }

    /// Whether the land a place is on has water to drink: a herd put down where there is none is put down to die.
    fn watered(&self, p: Vec2) -> bool {
        self.scratch.watered.get(self.isle_at(p) as usize).copied().unwrap_or(false)
    }

    /// Whether there is room for one more sector.
    #[must_use]
    pub fn can_grow(&self) -> bool {
        self.open.len() < SECTORS_AT_MOST
    }

    /// Opens a sector: its mist lifts and its grass is counted from now.
    pub fn open_sector(&mut self, sector: Sector) -> bool {
        if !self.open.insert(sector) {
            return false;
        }
        self.know(sector);
        self.chart();
        let grass = self.scratch.ground[&sector]
            .iter()
            .map(|g| if g.water() { 0.0 } else { g.fertility() * self.rng.between(0.45, 0.8) })
            .collect();
        self.grass.insert(sector, grass);
        true
    }

    /// The best closed sector beside the open land: the most land, then the nearest to home.
    #[must_use]
    pub fn frontier(&self) -> Option<Sector> {
        let mut best: Option<(Sector, f32)> = None;
        for &(x, y) in &self.open {
            for (dx, dy) in [(1, 0), (0, 1), (-1, 0), (0, -1)] {
                let next = (x + dx, y + dy);
                if self.open.contains(&next) {
                    continue;
                }
                let worth = self.land.land_share(next);
                if worth > 0.2 && best.is_none_or(|(_, b)| worth > b) {
                    best = Some((next, worth));
                }
            }
        }
        best.map(|(sector, _)| sector)
    }

    /// How many of a kind the open land carries.
    #[must_use]
    pub fn room(&self, kind: Kind) -> f32 {
        kind.life().per_sector * self.scratch.land * if self.stage == Stage::Golden { 1.25 } else { 1.0 }
    }

    #[must_use]
    pub fn count(&self, kind: Kind) -> u32 {
        self.scratch.counts[kind.index()]
    }

    #[must_use]
    pub fn counts(&self) -> [u32; 5] {
        self.scratch.counts
    }

    #[must_use]
    pub fn ground(&self, p: Vec2) -> Ground {
        self.land.ground(p, self.sky.level)
    }

    /// Whether an animal may stand there: open land, not water.
    #[must_use]
    pub fn walkable(&self, p: Vec2) -> bool {
        self.open.contains(&Land::sector_of(p)) && !self.land.is_water(p, self.sky.level)
    }

    /// Whether there is a lake to drink from within `reach` of a place, looked for ring by ring as land is.
    #[must_use]
    pub fn water_within(&self, near: Vec2, reach: f32) -> bool {
        let wet = |p: Vec2| self.open.contains(&Land::sector_of(p)) && self.land.is_lake(p, self.sky.level);
        wet(near) || (1..=(reach / 30.0) as i32).any(|ring| (0..16).any(|turn| wet(near + Vec2::from_angle(turn as f32 * std::f32::consts::FRAC_PI_8) * (ring as f32 * 30.0))))
    }

    fn cell_index(cell: Cell) -> usize {
        (cell.1.rem_euclid(SECTOR_CELLS) * SECTOR_CELLS + cell.0.rem_euclid(SECTOR_CELLS)) as usize
    }

    #[must_use]
    pub fn grass_at(&self, cell: Cell) -> f32 {
        self.grass.get(&Land::sector_of_cell(cell)).map_or(0.0, |g| g[Self::cell_index(cell)])
    }

    pub(crate) fn graze(&mut self, cell: Cell, bite: f32) -> bool {
        let Some(grass) = self.grass.get_mut(&Land::sector_of_cell(cell)) else { return false };
        let sward = &mut grass[Self::cell_index(cell)];
        if *sward <= STUBBLE + 0.01 {
            return false;
        }
        *sward = (*sward - bite).max(STUBBLE);
        true
    }

    /// The open land nearest a place, looked for ring by ring out to `reach`, with no chance in it.
    #[must_use]
    pub fn nearest_land(&self, near: Vec2, reach: f32) -> Option<Vec2> {
        if self.walkable(near) {
            return Some(near);
        }
        for ring in 1..=(reach / 60.0) as i32 {
            for turn in 0..16 {
                let p = near + Vec2::from_angle(turn as f32 * std::f32::consts::FRAC_PI_8) * (ring as f32 * 60.0);
                if self.walkable(p) {
                    return Some(p);
                }
            }
        }
        None
    }

    /// A place on open land about `near`, within `reach`; the nearest land when chance finds none, and failing
    /// that anywhere at all that is open.
    pub fn land_near(&mut self, near: Vec2, reach: f32) -> Vec2 {
        for attempt in 0..24 {
            let spread = reach * (0.2 + attempt as f32 * 0.05);
            let p = near + Vec2::new(self.rng.between(-spread, spread), self.rng.between(-spread, spread));
            if self.walkable(p) {
                return p;
            }
        }
        self.nearest_land(near, reach.max(600.0)).unwrap_or_else(|| self.anywhere())
    }

    /// A place about `near` as `land_near` finds, on the same piece of land: not across a strait from it.
    fn beside(&mut self, near: Vec2, reach: f32) -> Vec2 {
        let isle = self.isle_at(near);
        for _ in 0..6 {
            let p = self.land_near(near, reach);
            if self.isle_at(p) == isle {
                return p;
            }
        }
        near
    }

    /// About the place asked for, but not on a rock in the sea beside it with nothing to drink.
    fn land_with_water(&mut self, near: Vec2) -> Vec2 {
        for _ in 0..8 {
            let p = self.land_near(near, 500.0);
            if self.watered(p) {
                return p;
            }
        }
        self.anywhere()
    }

    /// Anywhere on open land that has water to drink; on any open land when chance finds none such.
    pub(crate) fn anywhere(&mut self) -> Vec2 {
        let sectors: Vec<Sector> = self.open.iter().copied().collect();
        for attempt in 0..260 {
            let (x, y) = sectors[self.rng.below(sectors.len())];
            let p = Vec2::new((x as f32 + self.rng.unit()) * SECTOR, (y as f32 + self.rng.unit()) * SECTOR);
            if self.walkable(p) && (attempt >= 200 || self.watered(p)) {
                return p;
            }
        }
        Vec2::new((sectors[0].0 as f32 + 0.5) * SECTOR, (sectors[0].1 as f32 + 0.5) * SECTOR)
    }

    /// A place at the rim of the open land, where the mist begins, on land with water: strays come from there.
    fn rim(&mut self) -> Vec2 {
        let mut sides = Vec::new();
        for &(x, y) in &self.open {
            for (dx, dy) in [(1, 0), (0, 1), (-1, 0), (0, -1)] {
                if !self.open.contains(&(x + dx, y + dy)) {
                    sides.push(((x, y), Vec2::new(dx as f32, dy as f32)));
                }
            }
        }
        for _ in 0..80 {
            let ((x, y), out) = sides[self.rng.below(sides.len())];
            let (along, inward) = (self.rng.between(-0.45, 0.45), self.rng.between(60.0, 420.0));
            let p = (Vec2::new(x as f32 + 0.5, y as f32 + 0.5) + out * 0.5 + out.perp() * along) * SECTOR - out * inward;
            if self.walkable(p) && self.watered(p) {
                return p;
            }
        }
        self.anywhere()
    }

    /// How many of a kind keep together as one herd or pack when put down; a herd grown past twice that parts.
    const fn together(kind: Kind) -> usize {
        match kind.life().company {
            island_core::kinds::Company::Herd => if matches!(kind, Kind::Deer) { 18 } else { 7 },
            island_core::kinds::Company::Pack => 6,
            island_core::kinds::Company::Alone => 1,
        }
    }

    /// A herd or pack grown too large parts in two, down its middle. The young stay in their mother's herd, so
    /// without this a kind would in time be one herd of hundreds, all drawn to one middle: a heap, not a herd.
    fn part_herds(&mut self) {
        let Some((&group, &(_, middle, _))) = self.scratch.groups.iter().find(|(_, (kind, _, size))| *size as usize > 2 * Self::together(*kind)) else { return };
        let across = Vec2::from_angle(group as f32);
        let mut side: Vec<(f32, u32)> = self.animals.iter().filter(|a| a.group == group).map(|a| ((a.at - middle).dot(across), a.id)).collect();
        side.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let leaving: BTreeSet<u32> = side[side.len() / 2..].iter().map(|(_, id)| *id).collect();
        let new = self.new_group();
        for a in self.animals.iter_mut().filter(|a| leaving.contains(&a.id)) {
            a.group = new;
        }
    }

    /// `count` grown animals of a kind put down: in herds or packs as the kind keeps, about `near` or anywhere.
    pub fn settle(&mut self, kind: Kind, count: usize, near: Option<Vec2>) {
        let life = kind.life();
        let together = Self::together(kind);
        let mut left = count;
        while left > 0 {
            let size = left.min(together);
            let middle = match near {
                Some(p) => self.land_with_water(p),
                None => self.anywhere(),
            };
            let group = if together > 1 { self.new_group() } else { 0 };
            for n in 0..size {
                let at = self.beside(middle, 60.0 + 12.0 * size as f32);
                let age = self.rng.between(life.grown_at, life.old_at * 0.7);
                let genes = Genes::first(&mut self.rng);
                self.spawn(kind, at, age, group, genes, (left + n).is_multiple_of(2));
            }
            left -= size;
        }
    }

    fn new_group(&mut self) -> u32 {
        self.next_group += 1;
        self.next_group
    }

    pub(crate) fn spawn(&mut self, kind: Kind, at: Vec2, age: f32, group: u32, genes: Genes, female: bool) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        let breed_in = self.rng.between(0.2, 1.0) * kind.life().breeds_every;
        self.animals.push(Animal::new(id, kind, female, at, age, group, genes, breed_in));
        id
    }

    /// Everyone as the others see them this tick, by place, by number and by herd.
    pub(crate) fn look(&mut self) {
        let s = &mut self.scratch;
        s.seen.clear();
        s.by_id.clear();
        s.groups.clear();
        s.hunts.clear();
        s.counts = [0; 5];
        s.gifts = [[0; 8]; 5];
        for list in s.buckets.values_mut() {
            list.clear();
        }
        for (index, a) in self.animals.iter().enumerate() {
            let life = a.kind.life();
            s.seen.push(Seen {
                id: a.id,
                kind: a.kind,
                at: a.at,
                group: a.group,
                running: matches!(a.doing, Doing::Hunt) && a.velocity.length_squared() > life.walk * life.walk * 1.4,
                resting: a.doing == Doing::Rest,
                weak: a.age < life.grown_at || a.age > life.old_at || a.health < 50.0 || a.sick_until > self.time,
                grown_male: !a.female && a.age >= life.grown_at,
                sick: a.sick_until > self.time,
                gift: a.genes.gift,
                guarded: self.deck.guards(a.kind, a.genes.gift, self.time),
            });
            s.by_id.insert(a.id, index as u32);
            s.counts[a.kind.index()] += 1;
            s.gifts[a.kind.index()][a.genes.gift as usize] += 1;
            let bucket = ((a.at.x / BUCKET).floor() as i32, (a.at.y / BUCKET).floor() as i32);
            s.buckets.entry(bucket).or_default().push(index as u32);
            if a.group != 0 {
                let entry = s.groups.entry(a.group).or_insert((a.kind, Vec2::ZERO, 0));
                entry.1 += a.at;
                entry.2 += 1;
                if let (Doing::Hunt, Some(prey)) = (a.doing, a.prey) {
                    s.hunts.insert(a.group, prey);
                }
            }
        }
        for group in s.groups.values_mut() {
            group.1 /= group.2 as f32;
        }
    }

    /// Calls `each` with every animal within `reach` of `p`.
    pub(crate) fn near(&self, p: Vec2, reach: f32, mut each: impl FnMut(&Seen)) {
        let from = ((p.x - reach) / BUCKET).floor() as i32..=((p.x + reach) / BUCKET).floor() as i32;
        for y in ((p.y - reach) / BUCKET).floor() as i32..=((p.y + reach) / BUCKET).floor() as i32 {
            for x in from.clone() {
                for &index in self.scratch.buckets.get(&(x, y)).map_or(&[][..], Vec::as_slice) {
                    let seen = &self.scratch.seen[index as usize];
                    if seen.at.distance_squared(p) <= reach * reach {
                        each(seen);
                    }
                }
            }
        }
    }

    /// Whether the straight way between two places is free of sea and mist. A lake on it is no harm to one
    /// going to drink.
    fn way(&self, from: Vec2, to: Vec2) -> bool {
        (1..=4).all(|n| {
            let p = from.lerp(to, n as f32 / 5.0);
            self.open.contains(&Land::sector_of(p)) && !self.land.is_sea(p)
        })
    }

    /// Water for the animal `who` standing at `p`: a place that is water now, on its own piece of land, near
    /// it and with the straight way to it free. Each animal likes the places a little differently, so that a
    /// herd drinks along a shore and not at one point of it. Places in `shun` it has given up on. This sector
    /// and the ones about it are looked through first, then all the open land.
    pub(crate) fn water_near(&self, p: Vec2, who: u32, shun: &[(Vec2, f64)]) -> Option<Vec2> {
        let (isle, level) = (self.isle_at(p), self.sky.level);
        let (sx, sy) = Land::sector_of(p);
        // The three nearest to its liking, nearest first; equal ones in the order of their places, so that the
        // answer does not hang on the order the land was opened in.
        let mut best: [Option<(f32, Vec2)>; 3] = [None; 3];
        let offer = |best: &mut [Option<(f32, Vec2)>; 3], spot: &Water| {
            if level <= spot.dries_at || (isle != 0 && spot.isle != isle) {
                return;
            }
            let straight = spot.at.distance_squared(p);
            if best[2].is_some_and(|(worst, _)| straight >= worst) || shun.iter().any(|(given_up, _)| given_up.distance_squared(spot.at) < 200.0 * 200.0) {
                return;
            }
            let cell = Land::cell_of(spot.at);
            let liking = 1.0 + 0.6 * island_core::rng::unit(island_core::rng::at(u64::from(who), cell.0, cell.1));
            let mut entry = (straight * liking, spot.at);
            for held in best {
                let nearer = held.is_none_or(|h| (entry.0, entry.1.x, entry.1.y) < (h.0, h.1.x, h.1.y));
                if nearer {
                    match held.replace(entry) {
                        Some(pushed) => entry = pushed,
                        None => break,
                    }
                }
            }
        };
        for y in sy - 1..=sy + 1 {
            for x in sx - 1..=sx + 1 {
                for spot in self.scratch.water.get(&(x, y)).into_iter().flatten() {
                    offer(&mut best, spot);
                }
            }
        }
        if best[0].is_none() {
            for spot in self.scratch.water.values().flatten() {
                offer(&mut best, spot);
            }
        }
        let found = best.iter().flatten().map(|(_, at)| *at);
        found.clone().find(|at| self.way(p, *at)).or_else(|| found.clone().next())
    }

    /// Where an animal would go to drink now, if it has water within its reach.
    #[must_use]
    pub fn water_for(&self, a: &Animal) -> Option<Vec2> {
        self.water_near(a.at, a.id, &[])
    }

    /// One tick of the world.
    pub fn step(&mut self) {
        if self.ended {
            return;
        }
        self.tick += 1;
        self.time += f64::from(DT);
        let second = self.tick.is_multiple_of(TICKS);
        self.sky.step(self.time, &mut self.rng);
        let season = sky::Sky::season(self.time).0;
        if season != self.season {
            self.season = season;
            self.nature(season);
        }
        if second {
            self.grow();
            self.crowd_step();
            self.deck.calm(self.time);
        }
        if self.tick.is_multiple_of(5) {
            self.burn();
        }
        // Everyone was looked at as the last tick ended, and again by whatever has put animals down since. Only
        // a list changed behind the world's back is looked at once more: looking costs as much as a tick's steps.
        if self.scratch.seen.len() != self.animals.len() {
            self.look();
        }
        let rates = self.sky.rates(self.time);
        let mut animals = std::mem::take(&mut self.animals);
        for a in &mut animals {
            self.act(a, &rates);
        }
        self.animals = animals;
        self.settle_strikes();
        if second {
            self.spread_sickness();
        }
        self.settle_births();
        // From here the dead are gone and who stands where in the list has changed.
        self.bury();
        if second {
            self.feel();
        }
        // Who lives has changed: the counts and herds are taken again, for whoever asks between ticks.
        self.look();
        if self.tick % deck::DEAL_EVERY == deck::DEAL_AT {
            self.deal();
        }
    }

    /// What the land does to itself as a season turns: fire and drought in a summer, a hard frost in a winter,
    /// sickness in a kind grown crowded. Left alone the world wavers; it takes care to keep it well.
    fn nature(&mut self, season: u8) {
        self.strays(season);
        let anywhere = if self.animals.is_empty() { Vec2::ZERO } else { self.animals[self.rng.below(self.animals.len())].at };
        match season {
            1 => {
                if self.rng.chance(0.3) {
                    let _ = self.cast(Power::Drought, None, NATURE, anywhere);
                }
                if self.rng.chance(0.35) {
                    let _ = self.cast(Power::Fire, None, NATURE, anywhere);
                }
            }
            3 if self.rng.chance(0.3) => {
                let _ = self.cast(Power::Frost, None, NATURE, anywhere);
            }
            _ => {
                for kind in Kind::ALL {
                    if self.count(kind) as f32 > 0.88 * self.room(kind) && self.rng.chance(0.3) {
                        let _ = self.cast(Power::Plague, Some(kind), NATURE, anywhere);
                        break;
                    }
                }
            }
        }
    }

    /// The quiet way back for a kind that cannot go on by itself, died out or left with one sex: when it has
    /// been so for years, a few strays of it walk in out of the mist with a spring. Not into a storm.
    fn strays(&mut self, season: u8) {
        for kind in Kind::ALL {
            let (mut females, mut males) = (false, false);
            for a in self.animals.iter().filter(|a| a.kind == kind) {
                females |= a.female;
                males |= !a.female;
            }
            let waited = &mut self.unpaired[kind.index()];
            *waited = if females && males { 0 } else { waited.saturating_add(1) };
        }
        if season != 0 || self.storm() {
            return;
        }
        for kind in Kind::ALL {
            if self.unpaired[kind.index()] >= STRAYS_AFTER {
                self.unpaired[kind.index()] = 0;
                let from = self.rim();
                self.settle(kind, STRAYS, Some(from));
                self.look();
            }
        }
    }

    /// Whether the lightning of a hell strikes now.
    fn storm(&self) -> bool {
        self.stage == Stage::Hell && self.time < self.storm_until
    }

    /// The grass of every open cell a second on, and the scorched ground a second nearer green.
    fn grow(&mut self) {
        let rates = self.sky.rates(self.time);
        let golden = if self.stage == Stage::Golden { 1.3 } else { 1.0 };
        for (sector, grass) in &mut self.grass {
            let ground = &self.scratch.ground[sector];
            for (index, sward) in grass.iter_mut().enumerate() {
                let fertility = ground[index].fertility();
                if fertility > 0.0 {
                    let top = 0.35 + 0.65 * fertility;
                    *sward += 0.012 * rates.growth * golden * fertility * sward.max(0.05) * (top - *sward).max(0.0) / top;
                    // Grass lifted past what its ground bears, as a bloom lifts it on sand, sinks back to that.
                    if *sward > top {
                        *sward = (*sward - 0.004).max(top);
                    }
                    *sward = (*sward - rates.wilt).clamp(0.02, 1.0);
                }
            }
        }
        self.scorched.retain(|_, left| {
            *left -= 1.0;
            *left > 0.0
        });
        if rates.growth > 3.0 {
            self.scorched.retain(|_, left| {
                *left -= 4.0;
                *left > 0.0
            });
        }
    }

    /// Fire: each burning cell may light the ones beside it, and burns out to scorched ground.
    fn burn(&mut self) {
        if self.fires.is_empty() {
            return;
        }
        let rates = self.sky.rates(self.time);
        let burning: Vec<Cell> = self.fires.keys().copied().collect();
        for cell in burning {
            for (dx, dy) in [(1, 0), (0, 1), (-1, 0), (0, -1)] {
                let next = (cell.0 + dx, cell.1 + dy);
                if self.fires.len() >= FIRES_AT_MOST || self.fires.contains_key(&next) || self.scorched.contains_key(&next) {
                    continue;
                }
                let sector = Land::sector_of_cell(next);
                let Some(ground) = self.scratch.ground.get(&sector).filter(|_| self.open.contains(&sector)) else { continue };
                let kind = ground[Self::cell_index(next)];
                let damp = if kind == Ground::Swamp { 0.3 } else { 1.0 };
                let catches = 0.11 * (self.grass_at(next) * 1.7).min(1.0) * rates.fire * damp * kind.fertility().min(0.8);
                if self.rng.chance(catches) {
                    self.fires.insert(next, self.rng.between(7.0, 12.0));
                }
            }
        }
        let mut out = Vec::new();
        for (cell, left) in &mut self.fires {
            *left -= 0.5 * if rates.fire < 0.2 { 6.0 } else { 1.0 };
            if *left <= 0.0 {
                out.push(*cell);
            }
        }
        for cell in out {
            self.fires.remove(&cell);
            self.scorched.insert(cell, 170.0);
            if let Some(grass) = self.grass.get_mut(&Land::sector_of_cell(cell)) {
                grass[Self::cell_index(cell)] = 0.02;
            }
        }
    }

    /// Lights the land cell at or nearest `p`; false when there is none within reach.
    pub fn ignite(&mut self, p: Vec2) -> bool {
        let Some(at) = self.nearest_land(p, 300.0) else { return false };
        let cell = Land::cell_of(at);
        self.scorched.remove(&cell);
        self.fires.insert(cell, 12.0);
        true
    }

    fn settle_strikes(&mut self) {
        let strikes = std::mem::take(&mut self.scratch.strikes);
        for (hunter, prey) in strikes {
            let Some(&index) = self.scratch.by_id.get(&prey) else { continue };
            let victim = &mut self.animals[index as usize];
            if victim.health > 0.0 {
                victim.health = 0.0;
                victim.cause = Cause::Killed;
                self.tally.kills += 1;
                let (at, venom) = (victim.at, victim.genes.gift == gift::Gift::Venom);
                if let Some(&h) = self.scratch.by_id.get(&hunter) {
                    let hunter = &mut self.animals[h as usize];
                    hunter.doing = Doing::Eat;
                    hunter.goal = at;
                    hunter.prey = None;
                    // Ill for less than would kill one that is well.
                    if venom && hunter.immune_until < self.time {
                        (hunter.sick_until, hunter.immune_until) = (self.time + 40.0, self.time + 400.0);
                    }
                }
            }
        }
    }

    fn settle_births(&mut self) {
        let births = std::mem::take(&mut self.births);
        for (mother, young) in births {
            let Some(&index) = self.scratch.by_id.get(&mother) else { continue };
            let m = self.animals[index as usize].clone();
            let mut father = m.genes.clone();
            self.near(m.at, 2600.0, |seen| {
                if seen.kind == m.kind
                    && seen.grown_male
                    && let Some(&f) = self.scratch.by_id.get(&seen.id)
                {
                    father = self.animals[f as usize].genes.clone();
                }
            });
            for _ in 0..young {
                let at = self.beside(m.at, 50.0);
                let mut genes = Genes::child(&m.genes, &father, &mut self.rng);
                let female = self.rng.chance(0.5);
                genes.gift = self.handed(m.kind, m.genes.gift, father.gift);
                let changed = if genes.gift == gift::Gift::Plain { self.mutate(m.kind, m.at) } else { gift::Gift::Plain };
                if changed != gift::Gift::Plain {
                    genes.gift = changed;
                }
                let id = self.spawn(m.kind, at, 0.0, m.group, genes, female);
                if changed != gift::Gift::Plain {
                    self.events.push(Event::Mutant { id, kind: m.kind, gift: changed, at });
                }
            }
            self.tally.born += young as u64;
            self.events.push(Event::Born { kind: m.kind, at: m.at, mother, young });
        }
    }

    /// The dead leave the living: a body where each fell, and the news of it.
    fn bury(&mut self) {
        let time = self.time;
        let mut index = 0;
        while index < self.animals.len() {
            let a = &self.animals[index];
            if a.health > 0.0 {
                index += 1;
                continue;
            }
            let a = self.animals.swap_remove(index);
            self.tally.died += 1;
            let meat = a.kind.life().meat * a.size() * if a.cause == Cause::Killed { 1.0 } else { 0.45 };
            if a.cause != Cause::Fire {
                self.bodies.push(Body { at: a.at, kind: a.kind, meat, whole: meat, until: time + 90.0 });
            }
            self.events.push(Event::Died {
                id: a.id,
                kind: a.kind,
                at: a.at,
                cause: a.cause,
                name: a.name().to_owned(),
                ward: a.ward.map(|w| w.1),
            });
        }
        self.bodies.retain(|b| b.meat > 1.0 && b.until > time);
    }

    fn spread_sickness(&mut self) {
        let time = self.time;
        let mut caught = Vec::new();
        for a in &self.animals {
            if a.sick_until > time {
                self.near(a.at, 90.0, |seen| {
                    if seen.kind == a.kind && !seen.sick && seen.id != a.id {
                        caught.push(seen.id);
                    }
                });
            }
        }
        // Beside a healer the sick of its kind get well.
        let mut mended = Vec::new();
        for a in self.animals.iter().filter(|a| a.genes.gift == gift::Gift::Healer) {
            self.near(a.at, 140.0, |seen| {
                if seen.kind == a.kind && seen.sick {
                    mended.push(seen.id);
                }
            });
        }
        for id in mended {
            if let Some(&index) = self.scratch.by_id.get(&id)
                && self.rng.chance(0.2)
            {
                self.animals[index as usize].sick_until = 0.0;
            }
        }
        for id in caught {
            if let Some(&index) = self.scratch.by_id.get(&id) {
                let a = &mut self.animals[index as usize];
                if a.immune_until < time && self.rng.chance(0.12) {
                    a.sick_until = time + 55.0;
                    a.immune_until = time + 400.0;
                }
            }
        }
    }

    /// The world's mood from what lives in it, and what a mood held long enough brings.
    fn feel(&mut self) {
        self.part_herds();
        let counts: Vec<u32> = Kind::ALL.iter().map(|k| self.animals.iter().filter(|a| a.kind == *k).count() as u32).collect();
        let mut health = 0.0;
        for kind in Kind::ALL {
            let n = counts[kind.index()];
            health += (n as f32 / (0.72 * kind.life().per_sector * self.scratch.land)).min(1.0);
            if n == 0 && self.lost.insert(kind) {
                self.events.push(Event::Gone(kind));
            } else if n > 0 && self.lost.remove(&kind) {
                self.events.push(Event::Back(kind));
            }
        }
        let rates = self.sky.rates(self.time);
        let sick = self.animals.iter().filter(|a| a.sick_until > self.time).count() as f32 / self.animals.len().max(1) as f32;
        let now = 100.0 * health / 5.0 - 35.0 * (self.fires.len() as f32 / 90.0).min(1.0) - 30.0 * sick - rates.gloom;
        self.mood += (now.clamp(0.0, 100.0) - self.mood) * 0.04;
        let wanted = if self.mood >= 86.0 {
            Stage::Golden
        } else if self.mood <= 27.0 {
            Stage::Hell
        } else {
            Stage::Calm
        };
        let holds = match self.stage {
            Stage::Golden => self.mood >= 78.0,
            Stage::Hell => self.mood <= 36.0,
            Stage::Calm => false,
        };
        if wanted == self.stage || holds {
            self.stage_for = 0.0;
        } else {
            self.stage_for += 1.0;
            if wanted == Stage::Calm || self.stage_for >= 30.0 {
                self.stage = wanted;
                self.stage_for = 0.0;
                self.events.push(Event::Stage(wanted));
                if wanted == Stage::Hell {
                    self.storm_until = self.time + f64::from(YEAR);
                }
            }
        }
        if self.storm() && self.tick.is_multiple_of(TICKS * 14) && !self.animals.is_empty() {
            let struck = self.animals[self.rng.below(self.animals.len())].at;
            self.ignite(struck);
        }
        // A good year opens new land of itself, while there is room for more.
        if self.tick.is_multiple_of((YEAR as u64) * TICKS)
            && self.stage == Stage::Golden
            && self.can_grow()
            && let Some(sector) = self.frontier()
        {
            self.open_sector(sector);
            self.events.push(Event::NewLand { sector, by: None });
        }
        if self.animals.is_empty() {
            self.ended = true;
            self.events.push(Event::End);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn years(world: &mut World, years: f32) {
        for _ in 0..(years * YEAR / DT) as u64 {
            world.step();
        }
    }

    #[test]
    fn the_same_seed_lives_the_same_life_and_a_save_goes_on_as_it_was() {
        let (mut a, mut b) = (World::new(11, 1), World::new(11, 1));
        years(&mut a, 0.3);
        years(&mut b, 0.3);
        assert_eq!(a.save(), b.save());
        let mut c = World::load(&a.save()).expect("a save");
        years(&mut a, 0.2);
        years(&mut c, 0.2);
        assert_eq!(a.counts(), c.counts());
        assert_eq!(a.save(), c.save());
        assert_eq!(World::load(b"junk").err(), Some(Bad::Version));
        let mut saved = a.save();
        saved[4] ^= 0xFF;
        assert_eq!(World::load(&saved).err(), Some(Bad::Version), "a save of another layout is not read as this one");
        let saved = a.save();
        assert_eq!(World::load(&saved[..saved.len() / 2]).err(), Some(Bad::Broken));
    }

    /// A save as it was written before version 2; of the present world, so that the two ways can be compared.
    fn saved_by_place(world: &World) -> Vec<u8> {
        let mut out = SAVE_MARK.to_vec();
        out.extend(SAVE_BY_PLACE.to_le_bytes());
        postcard::to_extend(world, out).expect("a save by place")
    }

    /// A world with something in every part of it that is saved: fire, sickness, forces, votes, wards, an order.
    fn a_full_world() -> World {
        let mut world = World::new(11, 1);
        years(&mut world, 0.6);
        let at = world.animals[0].at;
        assert!(world.adopt("tg:1", "Маша", world.animals[0].id));
        world.cheer("tg:2", Kind::Wolf);
        world.crowd.vote = Some(crowd::Vote { choices: vec![Power::Rain, Power::Frost], closes: world.time + 60.0, ballots: BTreeMap::new() });
        assert!(world.vote("tg:3", 1));
        for (power, kind) in [(Power::Fire, None), (Power::Frost, None), (Power::Plague, Some(Kind::Deer)), (Power::Litter, Some(Kind::Hare))] {
            world.cast(power, kind, "Вася", at).expect("cast");
        }
        world.last_order = "order-7".to_owned();
        world.lost.insert(Kind::Grouse);
        // Cells and sectors on both sides of nought, and one of each map whatever the fire did.
        world.fires.insert((-5, 3), 2.5);
        world.scorched.insert((-70, -1), 9.0);
        world.bodies.push(Body { at, kind: Kind::Fox, meat: 3.0, whole: 5.0, until: world.time + 20.0 });
        world.events.clear();
        assert!(!world.births.is_empty() && !world.sky.forces.is_empty() && world.animals.iter().any(|a| a.sick_until > world.time));
        world
    }

    #[test]
    fn a_save_from_before_the_names_is_known_for_one_and_a_named_one_lives_on() {
        let mut world = a_full_world();
        assert_eq!(World::load(&saved_by_place(&world)).err(), Some(Bad::ByPlace), "not broken, and not to be set aside");
        let new = world.save();
        assert_eq!(new[..6], *b"ISLE\x02\x00");
        // It lives on as it would have without having been saved.
        let mut named = World::load(&new).expect("a save of version 2");
        let ward = |world: &World| world.animals.iter().find_map(|a| a.ward.clone());
        assert_eq!(ward(&named), Some(("tg:1".to_owned(), "Маша".to_owned())));
        for world in [&mut world, &mut named] {
            years(world, 0.1);
        }
        assert_eq!(named.save(), world.save());
    }

    #[test]
    fn a_save_keeps_every_part_of_the_world() {
        let world = a_full_world();
        let back = World::load(&world.save()).expect("a save");
        // Compared by the other way of writing, so that a fault of this one could not hide itself.
        assert_eq!(saved_by_place(&back), saved_by_place(&world));
        assert_eq!((back.fires.get(&(-5, 3)), back.scorched.get(&(-70, -1))), (Some(&2.5), Some(&9.0)));
        assert_eq!(back.open, world.open);
    }

    /// A thing that is saved, as it is before a change and after it.
    mod before {
        use super::*;

        #[derive(Serialize, Deserialize)]
        pub enum Mood {
            Calm,
            Afraid { of: u32 },
        }

        #[derive(Serialize, Deserialize)]
        pub struct Beast {
            pub name: String,
            pub moods: Vec<Mood>,
            pub places: BTreeMap<Cell, f32>,
        }
    }

    mod after {
        use super::*;

        #[derive(Debug, PartialEq, Serialize, Deserialize)]
        pub enum Mood {
            Calm,
            Afraid { of: u32 },
            InLove(String),
        }

        #[derive(Debug, PartialEq, Serialize, Deserialize)]
        pub struct Beast {
            pub name: String,
            /// Added in the middle, where a save by place would be thrown out of step.
            #[serde(default)]
            pub songs: Vec<String>,
            pub moods: Vec<Mood>,
            pub places: BTreeMap<Cell, f32>,
        }
    }

    #[test]
    fn a_save_outlives_a_field_and_a_variant_added_after_it() {
        let places = BTreeMap::from([((-3, 4), 0.5), ((7, -8), 1.5)]);
        let beast = before::Beast { name: "Искра".to_owned(), moods: vec![before::Mood::Calm, before::Mood::Afraid { of: 9 }], places: places.clone() };
        let old = rmp_serde::to_vec_named(&beast).expect("written");
        let mut beast: after::Beast = rmp_serde::from_slice(&old).expect("the older save");
        let moods = vec![after::Mood::Calm, after::Mood::Afraid { of: 9 }];
        assert_eq!(beast, after::Beast { name: "Искра".to_owned(), songs: Vec::new(), moods, places });
        // And what only the newer one knows is kept by it.
        beast.songs.push("у-у".to_owned());
        beast.moods.push(after::Mood::InLove("Уголёк".to_owned()));
        let new = rmp_serde::to_vec_named(&beast).expect("written");
        assert_eq!(rmp_serde::from_slice::<after::Beast>(&new).expect("the newer save"), beast);
    }

    /// Anything a save may hold, whatever it means: for taking out of one what an older server never wrote.
    #[derive(Serialize, Deserialize)]
    #[serde(untagged)]
    enum Any {
        Yes(bool),
        Whole(u64),
        Signed(i64),
        Number(f64),
        Text(String),
        Fields(Fields),
        List(Vec<Any>),
        // Last: an empty map would pass for nothing.
        Nothing(()),
    }

    struct Fields(Vec<(Any, Any)>);

    impl Serialize for Fields {
        fn serialize<S: serde::Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
            to.collect_map(self.0.iter().map(|(name, value)| (name, value)))
        }
    }

    impl<'de> Deserialize<'de> for Fields {
        fn deserialize<D: serde::Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
            struct Pairs;
            impl<'de> serde::de::Visitor<'de> for Pairs {
                type Value = Fields;

                fn expecting(&self, to: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                    to.write_str("fields by their names")
                }

                fn visit_map<M: serde::de::MapAccess<'de>>(self, mut map: M) -> Result<Fields, M::Error> {
                    let mut pairs = Vec::new();
                    while let Some(pair) = map.next_entry()? {
                        pairs.push(pair);
                    }
                    Ok(Fields(pairs))
                }
            }
            from.deserialize_map(Pairs)
        }
    }

    fn take_out(from: &mut Any, names: &[&str]) -> usize {
        match from {
            Any::Fields(Fields(pairs)) => {
                let before = pairs.len();
                pairs.retain(|(name, _)| !matches!(name, Any::Text(name) if names.contains(&name.as_str())));
                before - pairs.len() + pairs.iter_mut().map(|(_, value)| take_out(value, names)).sum::<usize>()
            }
            Any::List(list) => list.iter_mut().map(|one| take_out(one, names)).sum(),
            _ => 0,
        }
    }

    #[test]
    fn a_save_from_before_the_deck_and_the_gifts_is_read_and_a_spoiled_deck_is_an_empty_one() {
        let mut world = a_full_world();
        world.animals[1].genes.gift = gift::Gift::Ember;
        assert!(!world.deck.cards.is_empty());
        let saved = world.save();
        let as_kept = |all: &Any| {
            let mut out = saved[..6].to_vec();
            rmp_serde::encode::write_named(&mut out, all).expect("written");
            out
        };
        let mut all: Any = rmp_serde::from_slice(&saved[6..]).expect("the save as it is");
        // Of every animal its gift, and of the world its deck.
        assert_eq!(take_out(&mut all, &["gift", "deck"]), world.animals.len() + 1);
        let mut back = World::load(&as_kept(&all)).expect("an older save");
        assert_eq!((back.counts(), back.time, back.animals[0].ward.clone()), (world.counts(), world.time, world.animals[0].ward.clone()));
        assert!(back.animals.iter().all(|a| a.genes.gift == gift::Gift::Plain) && back.deck == deck::Deck::default());
        seconds(&mut back, 30.0);
        assert!(back.offers().count() > 0, "a card within half a minute");
        // A deck that makes no sense, and gifts of a later server: the world is whole all the same.
        let mut all: Any = rmp_serde::from_slice(&saved[6..]).expect("the save as it is");
        if let Any::Fields(Fields(pairs)) = &mut all {
            for (name, value) in pairs.iter_mut() {
                match name {
                    Any::Text(name) if name == "deck" => *value = Any::List((0..40).map(Any::Whole).collect()),
                    Any::Text(name) if name == "animals" => strange_gifts(value),
                    _ => {}
                }
            }
        }
        let back = World::load(&as_kept(&all)).expect("a save with a spoiled deck");
        assert!(back.deck == deck::Deck::default() && back.animals.iter().all(|a| a.genes.gift == gift::Gift::Plain));
        assert_eq!((back.counts(), back.animals[0].ward.clone()), (world.counts(), world.animals[0].ward.clone()));
        // And a server from before both reads what this one saves.
        #[derive(Deserialize)]
        struct Genes {
            coat: [f32; 3],
        }
        #[derive(Deserialize)]
        struct Beast {
            id: u32,
            genes: Genes,
        }
        #[derive(Deserialize)]
        struct Earlier {
            number: u32,
            animals: Vec<Beast>,
        }
        let earlier: Earlier = rmp_serde::from_slice(&saved[6..]).expect("read by an earlier server");
        assert_eq!((earlier.number, earlier.animals.len()), (world.number, world.animals.len()));
        assert!(earlier.animals.iter().zip(&world.animals).all(|(was, is)| was.id == is.id && was.genes.coat == is.genes.coat));
    }

    fn strange_gifts(from: &mut Any) {
        match from {
            Any::Fields(Fields(pairs)) => {
                for (name, value) in pairs {
                    if matches!(name, Any::Text(name) if name == "gift") { *value = Any::Whole(77) } else { strange_gifts(value) }
                }
            }
            Any::List(list) => list.iter_mut().for_each(strange_gifts),
            _ => {}
        }
    }

    #[test]
    fn a_save_with_names_in_it_stays_small() {
        let mut world = World::new(3, 1);
        while world.animals.len() < 600 {
            world.settle(Kind::ALL[world.animals.len() % 5], 1, None);
        }
        world.look();
        seconds(&mut world, 5.0);
        let begun = std::time::Instant::now();
        let named = world.save();
        let took = begun.elapsed();
        let by_place = saved_by_place(&world);
        println!("{} animals, {} sectors: {} bytes by place, {} with names, written in {took:?}", world.animals.len(), world.open.len(), by_place.len(), named.len());
        assert!(named.len() < by_place.len() * 4 && named.len() < 1_000_000, "{} bytes, {} by place", named.len(), by_place.len());
    }

    #[test]
    fn a_world_left_alone_keeps_all_its_kinds() {
        let mut world = World::new(3, 1);
        let begun = world.counts();
        assert!(begun.iter().all(|n| *n >= 4), "{begun:?}");
        years(&mut world, 3.0);
        for kind in Kind::ALL {
            let n = world.count(kind) as f32;
            assert!(n >= 2.0 && n <= world.room(kind) * 1.6 + 6.0, "{kind:?}: {n} of {}", world.room(kind));
        }
        assert!(!world.ended && world.tally.born > 20 && world.tally.kills > 0);
    }

    /// A world with one deer in it and nothing to frighten it, the deer put where the test wants it.
    fn one_deer(seed: u64, at: Vec2) -> World {
        let mut world = World::new(seed, 1);
        world.animals.clear();
        let genes = Genes::first(&mut world.rng);
        world.spawn(Kind::Deer, at, 300.0, 0, genes, true);
        world.look();
        world
    }

    fn seconds(world: &mut World, seconds: f32) {
        for _ in 0..(seconds / DT) as u32 {
            world.step();
        }
    }

    /// A place in a lake as the lakes stand, the shore nearest it, and one step from the shore out over the land.
    fn a_shore(world: &World) -> (Vec2, Vec2, Vec2) {
        let level = world.sky.level;
        for sector in &world.open {
            for spot in &world.scratch.water[sector] {
                let Some(land) = world.nearest_land(spot.at, 600.0).filter(|_| level > spot.dries_at + 0.3) else { continue };
                let inland = (land - spot.at).normalize();
                // The last water on the straight way from the lake to the land.
                let Some(edge) = (0..600).map(|n| spot.at + inland * n as f32).take_while(|p| !world.walkable(*p)).last() else { continue };
                let whole = (1..=20).all(|n| world.walkable(edge + inland * (1.0 + n as f32 * 10.0))) && world.land.is_lake(edge - inland * 10.0, level);
                if whole && world.land.is_lake(edge, level) {
                    return (spot.at, edge, inland);
                }
            }
        }
        panic!("no lake with a plain shore");
    }

    #[test]
    fn an_animal_the_water_rose_about_wades_ashore_and_drinks_on_the_way() {
        let lake = a_shore(&World::new(7, 1)).0;
        let mut world = one_deer(7, lake);
        assert_eq!(world.ground(lake), Ground::Lake);
        world.animals[0].thirst = 90.0;
        seconds(&mut world, 30.0);
        let deer = &world.animals[0];
        assert!(world.walkable(deer.at), "still in the water at {}, {:?}", deer.at, deer.doing);
        assert!(deer.thirst < 62.0 && deer.health > 99.0, "thirst {} health {}", deer.thirst, deer.health);
        // And a whole world after a downpour: the lakes rise over those at the shore, and none is left standing in one.
        let mut world = World::new(7, 1);
        seconds(&mut world, 60.0);
        let at = world.animals[0].at;
        world.cast(Power::Rain, None, "Маша", at).expect("rain");
        assert!(world.sky.level > 0.5);
        seconds(&mut world, 60.0);
        let afloat = world.animals.iter().filter(|a| !world.walkable(a.at)).count();
        assert_eq!(afloat, 0, "of {}", world.animals.len());
    }

    #[test]
    fn a_thirsty_animal_drinks_at_a_shore_that_is_close_to_its_water() {
        let (_, edge, inland) = a_shore(&World::new(7, 1));
        // The water it goes to is 10 units inside the shore: nearer than where an animal used to stop and wait.
        let mut world = one_deer(7, edge + inland * 181.0);
        let deer = &mut world.animals[0];
        (deer.thirst, deer.doing, deer.goal) = (80.0, Doing::Drink, edge - inland * 10.0);
        let mut drank_at = None;
        for _ in 0..120 {
            let before = world.animals[0].thirst;
            world.step();
            let deer = &world.animals[0];
            if deer.thirst < before && drank_at.is_none() {
                drank_at = Some(deer.at);
            }
        }
        let deer = &world.animals[0];
        assert!(deer.thirst < 30.0, "thirst {} at {} from the shore, {:?}", deer.thirst, deer.at.distance(edge), deer.doing);
        let from = drank_at.expect("it drank");
        assert!(world.walkable(from) && from.distance(edge) < 30.0, "it drinks from the bank: {} from the shore", from.distance(edge));
        // Left to find water itself it does as well.
        let mut world = one_deer(7, edge + inland * 181.0);
        world.animals[0].thirst = 80.0;
        seconds(&mut world, 60.0);
        assert!(world.animals[0].thirst < 62.0, "thirst {}", world.animals[0].thirst);
    }

    #[test]
    fn grass_out_of_reach_is_given_up_for_the_grass_underfoot() {
        let mut world = World::new(9, 1);
        let mut coast = None;
        'search: for sector in world.open.clone() {
            for n in 0..(SECTOR_CELLS * SECTOR_CELLS) {
                let p = Land::middle_of((sector.0 * SECTOR_CELLS + n % SECTOR_CELLS, sector.1 * SECTOR_CELLS + n / SECTOR_CELLS));
                for turn in 0..8 {
                    let out = Vec2::from_angle(turn as f32 * std::f32::consts::FRAC_PI_4);
                    if world.walkable(p) && (2..=12).all(|n| world.land.is_sea(p + out * (n as f32 * 40.0))) {
                        coast = Some((p, out));
                        break 'search;
                    }
                }
            }
        }
        let (at, out) = coast.expect("a coast");
        for grass in world.grass.values_mut() {
            grass.iter_mut().filter(|sward| **sward > 0.03).for_each(|sward| *sward = 0.9);
        }
        world.animals.clear();
        let genes = Genes::first(&mut world.rng);
        world.spawn(Kind::Deer, at, 300.0, 0, genes, true);
        world.look();
        let deer = &mut world.animals[0];
        (deer.hunger, deer.thirst, deer.doing, deer.goal) = (50.0, 0.0, Doing::Graze, at + out * 480.0);
        seconds(&mut world, 30.0);
        let deer = &world.animals[0];
        assert!(deer.hunger < 30.0 && world.walkable(deer.at), "hunger {} doing {:?}", deer.hunger, deer.doing);
    }

    #[test]
    fn founders_stand_on_land_with_water_and_the_land_is_one() {
        for seed in [1, 2, 3, 4, 5, 6] {
            let world = World::new(seed, 1);
            for a in &world.animals {
                assert!(world.watered(a.at), "seed {seed}: {:?} at {} has no water on its land", a.kind, a.at);
                let water = world.water_near(a.at, a.id, &[]).expect("water");
                assert_eq!(world.isle_at(water), world.isle_at(a.at), "seed {seed}");
            }
            for &(x, y) in &world.open {
                let beside = [(1, 0), (0, 1), (-1, 0), (0, -1)].iter().any(|(dx, dy)| world.open.contains(&(x + dx, y + dy)));
                assert!(beside || world.open.len() == 1, "seed {seed}: sector {x}, {y} is open alone in the mist");
            }
        }
    }

    #[test]
    fn the_land_stops_growing_at_its_most() {
        let mut world = World::new(21, 1);
        let at = world.animals[0].at;
        while world.can_grow() {
            world.cast(Power::NewLand, None, "Вася", at).expect("land beside");
        }
        assert_eq!(world.open.len(), SECTORS_AT_MOST);
        assert_eq!(world.cast(Power::NewLand, None, "Вася", at), Err(power::Refused::NoLand));
        // A golden year opens none either.
        (world.stage, world.tick) = (Stage::Golden, YEAR as u64 * TICKS - 1);
        world.step();
        assert_eq!(world.open.len(), SECTORS_AT_MOST);
    }

    #[test]
    fn a_kind_that_died_out_comes_back_by_itself_in_time_but_not_into_a_storm() {
        let mut world = World::new(5, 1);
        world.animals.retain(|a| a.kind != Kind::Wolf && (a.kind != Kind::Fox || a.female));
        world.look();
        let mut back = false;
        for _ in 0..(f32::from(STRAYS_AFTER + 5) * SEASON / DT) as u32 {
            world.step();
            back |= world.events.drain(..).any(|event| event == Event::Back(Kind::Wolf));
        }
        assert!(back && world.count(Kind::Wolf) >= 2, "{:?}", world.counts());
        for kind in [Kind::Wolf, Kind::Fox] {
            let males = world.animals.iter().filter(|a| a.kind == kind && !a.female).count();
            assert!(males > 0, "{kind:?}: no male came");
        }
        // The lightning of a hell tires a year after it broke; ill done by a viewer keeps it up.
        (world.stage, world.storm_until) = (Stage::Hell, world.time + 5.0);
        assert!(world.storm());
        world.time += 6.0;
        assert!(!world.storm());
        let at = world.animals[0].at;
        world.cast(Power::Frost, None, "Петя", at).expect("frost");
        assert!(world.storm());
        world.unpaired = [STRAYS_AFTER; 5];
        let before = world.animals.len();
        world.strays(0);
        assert_eq!(world.animals.len(), before, "strays walked into a storm");
    }

    #[test]
    fn a_herd_is_seen_as_its_animals() {
        let mut world = World::new(3, 1);
        let (mut looked, mut heaped) = (0, 0);
        for _ in 0..24 {
            seconds(&mut world, 20.0);
            for a in world.animals.iter().filter(|a| a.kind == Kind::Deer && !matches!(a.doing, Doing::Flee)) {
                looked += 1;
                heaped += u32::from(world.animals.iter().any(|b| b.id != a.id && b.kind == a.kind && b.at.distance(a.at) < 12.0));
            }
        }
        assert!(looked > 1000 && heaped * 50 < looked, "{heaped} of {looked} deer stood on top of another");
    }
}
