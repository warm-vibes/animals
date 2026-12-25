//! The living world: grass, water, weather, and animals that graze, drink, flee, hunt, breed and die on a land
//! without an edge. Every animal is stepped every tick, wherever it is; nothing sleeps. The world is opened a
//! sector at a time, and what viewers do to it (`power`) can raise it to a golden age or burn it to its end.

pub mod animal;
pub mod crowd;
pub mod director;
pub mod power;
pub mod sky;
pub mod tell;

use animal::{Animal, Body, Cause, Doing, Genes};
use island_core::land::Cell;
use island_core::{Ground, Kind, Land, Rng, Sector, Vec2, SECTOR, SECTOR_CELLS};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};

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
    pub grown_male: bool,
    pub sick: bool,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Scratch {
    pub seen: Vec<Seen>,
    buckets: HashMap<(i32, i32), Vec<u32>>,
    pub by_id: HashMap<u32, u32>,
    /// Each herd's or pack's kind, middle and size.
    pub groups: BTreeMap<u32, (Kind, Vec2, u32)>,
    /// What each pack is after.
    pub hunts: BTreeMap<u32, u32>,
    ground: HashMap<Sector, Vec<Ground>>,
    water: HashMap<Sector, Vec<Vec2>>,
    pub counts: [u32; 5],
    pub strikes: Vec<(u32, u32)>,
    pub land: f32,
}

/// What a save begins with, and the version of its layout: raised whenever anything saved changes its shape, with
/// the old shape kept to be read and turned into the new one.
const SAVE_MARK: [u8; 4] = *b"ISLE";
const SAVE_VERSION: u16 = 1;

/// Why a save was not taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bad {
    /// Not a save of this layout.
    Version,
    /// Cut short, or not holding together.
    Broken,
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
    season: u8,
    pub crowd: crowd::Crowd,
    pub ended: bool,
    pub tally: Tally,
    /// The paid order carried out last, kept with the world it changed: asked for again after a restart, it is
    /// not carried out twice.
    pub last_order: String,
    /// Mothers about to bear, and how many young each: kept with the world, so that what was promised is born.
    pub(crate) births: Vec<(u32, usize)>,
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
            season: 0,
            crowd: crowd::Crowd::default(),
            ended: false,
            tally: Tally::default(),
            last_order: String::new(),
            births: Vec::new(),
            events: Vec::new(),
            scratch: Scratch::default(),
        };
        let home = land.home();
        world.open_sector(home);
        for (dx, dy) in [(1, 0), (0, 1), (-1, 0), (0, -1), (1, 1), (-1, -1), (1, -1), (-1, 1), (2, 0), (0, 2), (-2, 0), (0, -2)] {
            let next = (home.0 + dx, home.1 + dy);
            if land.land_share(next) > 0.45 {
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
    /// `Bad::Version` for a save of another layout, `Bad::Broken` for one that cannot be read or is not whole.
    pub fn load(bytes: &[u8]) -> Result<Self, Bad> {
        let body = bytes.strip_prefix(&SAVE_MARK).ok_or(Bad::Version)?;
        let (version, body) = body.split_first_chunk::<2>().ok_or(Bad::Broken)?;
        if u16::from_le_bytes(*version) != SAVE_VERSION {
            return Err(Bad::Version);
        }
        let mut world: Self = postcard::from_bytes(body).map_err(|_| Bad::Broken)?;
        let cells = (SECTOR_CELLS * SECTOR_CELLS) as usize;
        let whole = world.grass.len() == world.open.len() && world.grass.iter().all(|(sector, grass)| world.open.contains(sector) && grass.len() == cells);
        if !whole || world.animals.iter().any(|a| !a.at.is_finite()) {
            return Err(Bad::Broken);
        }
        let open: Vec<Sector> = world.open.iter().copied().collect();
        for sector in open {
            world.know(sector);
        }
        world.look();
        Ok(world)
    }

    /// The world as bytes: a mark, the layout's version, the world. Empty when it could not be written.
    #[must_use]
    pub fn save(&self) -> Vec<u8> {
        let mut out = SAVE_MARK.to_vec();
        out.extend(SAVE_VERSION.to_le_bytes());
        postcard::to_extend(self, out).unwrap_or_default()
    }

    fn know(&mut self, sector: Sector) {
        let ground = self.land.cells(sector);
        let mut water = Vec::new();
        for (index, _) in ground.iter().enumerate().filter(|(_, g)| **g == Ground::Lake) {
            let cell = (sector.0 * SECTOR_CELLS + index as i32 % SECTOR_CELLS, sector.1 * SECTOR_CELLS + index as i32 / SECTOR_CELLS);
            water.push(Land::middle_of(cell));
        }
        self.scratch.land += ground.iter().filter(|g| !g.water()).count() as f32 / ground.len() as f32;
        self.scratch.ground.insert(sector, ground);
        self.scratch.water.insert(sector, water);
    }

    /// Opens a sector: its mist lifts and its grass is counted from now.
    pub fn open_sector(&mut self, sector: Sector) -> bool {
        if !self.open.insert(sector) {
            return false;
        }
        self.know(sector);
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
        self.open.contains(&Land::sector_of(p)) && !self.ground(p).water()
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

    pub(crate) fn anywhere(&mut self) -> Vec2 {
        let sectors: Vec<Sector> = self.open.iter().copied().collect();
        for _ in 0..200 {
            let (x, y) = sectors[self.rng.below(sectors.len())];
            let p = Vec2::new((x as f32 + self.rng.unit()) * SECTOR, (y as f32 + self.rng.unit()) * SECTOR);
            if self.walkable(p) {
                return p;
            }
        }
        Vec2::new((sectors[0].0 as f32 + 0.5) * SECTOR, (sectors[0].1 as f32 + 0.5) * SECTOR)
    }

    /// `count` grown animals of a kind put down: in herds or packs as the kind keeps, about `near` or anywhere.
    pub fn settle(&mut self, kind: Kind, count: usize, near: Option<Vec2>) {
        let life = kind.life();
        let together = match life.company {
            island_core::kinds::Company::Herd => if kind == Kind::Deer { 18 } else { 7 },
            island_core::kinds::Company::Pack => 6,
            island_core::kinds::Company::Alone => 1,
        };
        let mut left = count;
        while left > 0 {
            let size = left.min(together);
            let middle = match near {
                Some(p) => self.land_near(p, 500.0),
                None => self.anywhere(),
            };
            let group = if together > 1 { self.new_group() } else { 0 };
            for n in 0..size {
                let at = self.land_near(middle, 60.0 + 12.0 * size as f32);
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
                weak: a.age < life.grown_at || a.age > life.old_at || a.health < 50.0 || a.sick_until > self.time,
                grown_male: !a.female && a.age >= life.grown_at,
                sick: a.sick_until > self.time,
            });
            s.by_id.insert(a.id, index as u32);
            s.counts[a.kind.index()] += 1;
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

    /// The nearest water that is water now, in this sector or the ones about it.
    pub(crate) fn water_near(&self, p: Vec2) -> Option<Vec2> {
        let (sx, sy) = Land::sector_of(p);
        let mut best: Option<(Vec2, f32)> = None;
        for y in sy - 1..=sy + 1 {
            for x in sx - 1..=sx + 1 {
                for &spot in self.scratch.water.get(&(x, y)).map_or(&[][..], Vec::as_slice) {
                    let far = spot.distance_squared(p);
                    if best.is_none_or(|(_, b)| far < b) && self.land.fields(spot).lake_depth(self.sky.level) > 0.0 {
                        best = Some((spot, far));
                    }
                }
            }
        }
        best.map(|(spot, _)| spot)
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
        }
        if self.tick.is_multiple_of(5) {
            self.burn();
        }
        self.look();
        let mut animals = std::mem::take(&mut self.animals);
        for a in &mut animals {
            self.act(a);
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
    }

    /// What the land does to itself as a season turns: fire and drought in a summer, a hard frost in a winter,
    /// sickness in a kind grown crowded. Left alone the world wavers; it takes care to keep it well.
    fn nature(&mut self, season: u8) {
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
                let at = victim.at;
                if let Some(&h) = self.scratch.by_id.get(&hunter) {
                    let hunter = &mut self.animals[h as usize];
                    hunter.doing = Doing::Eat;
                    hunter.goal = at;
                    hunter.prey = None;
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
                let at = self.land_near(m.at, 50.0);
                let genes = Genes::child(&m.genes, &father, &mut self.rng);
                let female = self.rng.chance(0.5);
                self.spawn(m.kind, at, 0.0, m.group, genes, female);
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
            }
        }
        if self.stage == Stage::Hell && self.tick.is_multiple_of(TICKS * 14) && !self.animals.is_empty() {
            let struck = self.animals[self.rng.below(self.animals.len())].at;
            self.ignite(struck);
        }
        // A good year opens new land of itself.
        if self.tick.is_multiple_of((YEAR as u64) * TICKS)
            && self.stage == Stage::Golden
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
}
