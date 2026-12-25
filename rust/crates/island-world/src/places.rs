//! Things the world did not begin with. The animals tread paths, dig dens and leave their bones; berries and reeds
//! come up where the grass or the water lets them and are carried on by whoever eats of them; a herd that keeps to
//! one place for years has a great tree grow over it; a meteor's crater fills with rain, a burnt wood comes back as
//! another. None of it is on a timetable: each arises where what makes it has happened often enough, does something
//! to whoever is there, and passes away.

use crate::animal::{Animal, Doing};
use crate::lives::nothing;
use crate::sky::Spell;
use crate::{Event, World, SEASON, TICKS, YEAR};
use island_core::land::Cell;
use island_core::site::CRATER;
use island_core::{Ground, Hex, Kind, Land, Sort, Vec2, CELL, HEX, HEX_INNER};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// The side of the squares sites are looked up by, and of those that deaths, burnt cells and herds are counted in.
const BLOCK: f32 = 240.0;
const TILE: f32 = 480.0;
const SHADE_TILE: f32 = 900.0;
/// How much an animal of each kind treads a cell in a second, in the kinds' order, on its way somewhere; what a cell
/// recovers in one; how trodden it is a path, and at most: a path no one walks any more is gone in two years.
const TREADS: [f32; 5] = [0.14, 0.05, 0.08, 0.02, 0.015];
const RECOVERS: f32 = 0.003;
pub const PATH: f32 = 1.0;
const WORN_AT_MOST: f32 = 3.0;
/// So many cells of path, and the herds have made one.
const FIRST_PATH: usize = 12;
/// What each kind's death adds to a tile, how fast it is forgotten, and how much of it makes a field of bones.
const FALLS: [f32; 5] = [1.0, 0.6, 1.0, 0.2, 0.2];
const FORGOTTEN: f32 = 0.006;
const FIELD: f32 = 5.6;
/// Seconds a herd of deer has to have kept to one place for a great tree, and how many of them make a herd.
const SHADED: f32 = 1000.0;
const HERD: u32 = 7;
/// So many cells of forest burnt in a tile, left alone for so long, come up as a grove.
const BURNT: u16 = 6;
const REGROWS: f64 = 0.7 * YEAR as f64;
/// How long one that ate of the mushrooms is under their spell: her young are the likelier to be new.
const CHARM: f64 = 260.0;

/// One of them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Site {
    pub what: Sort,
    pub at: Vec2,
    pub since: f64,
    /// How much of it there is, 0 to 1: how grown a tree is, how many berries are left, how lately a den was used.
    pub worth: f32,
    /// Whose den or nest it is.
    #[serde(default, skip_serializing_if = "nothing")]
    pub kind: Option<Kind>,
}

/// A wood that burnt: how many cells of it, one of them, and when the last went out.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Ashes {
    cells: u16,
    cell: Cell,
    last: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Places {
    pub sites: Vec<Site>,
    /// How trodden each cell is; those nobody walks on are not in it.
    pub wear: BTreeMap<Cell, f32>,
    fallen: BTreeMap<(i32, i32), f32>,
    shaded: BTreeMap<(i32, i32), f32>,
    ashes: BTreeMap<(i32, i32), Ashes>,
    /// The sorts this world has had.
    pub had: BTreeSet<Sort>,
}

/// Where the sites are, kept to be asked by place: made anew whenever one comes or goes.
#[derive(Debug, Clone, Default)]
pub(crate) struct Survey {
    about: crate::Map<(i32, i32), Vec<u32>>,
    pub craters: Vec<Vec2>,
    pub paths: crate::Map<Cell, ()>,
}

fn block(p: Vec2, side: f32) -> (i32, i32) {
    ((p.x / side).floor() as i32, (p.y / side).floor() as i32)
}

impl Places {
    /// The sites that reach a place, each with its number.
    fn at<'a>(&'a self, survey: &'a Survey, p: Vec2) -> impl Iterator<Item = (usize, &'a Site)> {
        let list = if self.sites.is_empty() { None } else { survey.about.get(&block(p, BLOCK)) };
        list.into_iter().flatten().filter_map(move |&index| {
            let site = self.sites.get(index as usize)?;
            (site.at.distance_squared(p) <= site.what.reach().powi(2)).then_some((index as usize, site))
        })
    }

    /// How easily one is made out and taken at a place, of 1: the small in their dens and in cover, and all in reeds.
    pub(crate) fn cover(&self, survey: &Survey, p: Vec2, small: bool) -> f32 {
        let hides = |site: &Site| match site.what {
            Sort::Den | Sort::Nest if small => 0.45,
            Sort::Reeds => if small { 0.5 } else { 0.8 },
            Sort::Grove | Sort::Emberwood => if small { 0.65 } else { 0.9 },
            _ => 1.0,
        };
        self.at(survey, p).map(|(_, site)| hides(site)).fold(1.0, f32::min)
    }
}

impl World {
    /// Notes where every site is and which cells are paths.
    pub(crate) fn survey(&mut self) {
        let mut survey = Survey::default();
        for (index, site) in self.places.sites.iter().enumerate() {
            let reach = Vec2::splat(site.what.reach());
            let (from, to) = (block(site.at - reach, BLOCK), block(site.at + reach, BLOCK));
            for y in from.1..=to.1 {
                for x in from.0..=to.0 {
                    survey.about.entry((x, y)).or_default().push(index as u32);
                }
            }
            if site.what == Sort::CraterLake {
                survey.craters.push(site.at);
            }
        }
        survey.paths = self.places.wear.iter().filter(|(_, worn)| **worn >= PATH).map(|(cell, _)| (*cell, ())).collect();
        self.scratch.survey = survey;
    }

    /// The sites that reach a place, each with its number.
    pub(crate) fn sites_at(&self, p: Vec2) -> impl Iterator<Item = (usize, &Site)> {
        self.places.at(&self.scratch.survey, p)
    }

    /// How sheltered a place is from frost and heat, 0 to 1: under a great tree or in
    /// an emberwood, as far as it is grown.
    pub(crate) fn shelter(&self, p: Vec2) -> f32 {
        self.sites_at(p).filter(|(_, site)| matches!(site.what, Sort::GreatTree | Sort::Emberwood)).map(|(_, site)| site.worth).fold(0.0, f32::max)
    }

    /// Whether a place lies in a crater lake.
    #[must_use]
    pub fn in_crater(&self, p: Vec2) -> bool {
        self.scratch.survey.craters.iter().any(|at| at.distance_squared(p) < CRATER * CRATER)
    }

    /// Whether there is water to drink at a place.
    #[must_use]
    pub fn fresh(&self, p: Vec2) -> bool {
        self.in_crater(p) || self.land.is_lake(p, self.sky.level)
    }

    /// Whether this one may stand at a place: open land, or water no deeper than it wades.
    #[must_use]
    pub fn goes(&self, a: &Animal, p: Vec2) -> bool {
        self.is_open(p) && !self.land.is_water(p, self.sky.level - a.genes.wades()) && !self.in_crater(p)
    }

    #[must_use]
    pub fn on_path(&self, p: Vec2) -> bool {
        !self.scratch.survey.paths.is_empty() && self.scratch.survey.paths.contains_key(&Land::cell_of(p))
    }

    fn none_within(&self, what: Sort, p: Vec2, reach: f32) -> bool {
        !self.places.sites.iter().any(|site| site.what == what && site.at.distance_squared(p) < reach * reach)
    }

    fn how_many(&self, what: Sort) -> usize {
        self.places.sites.iter().filter(|site| site.what == what).count()
    }

    /// Something new stands on the land. The first of its sort is told of, and each of the rare.
    pub(crate) fn raise(&mut self, what: Sort, at: Vec2, worth: f32, kind: Option<Kind>) {
        self.places.sites.push(Site { what, at, since: self.time, worth, kind });
        self.told_of(what, at, kind);
        self.survey();
    }

    /// The same with no word of it: it is for someone to find.
    pub(crate) fn stand(&mut self, what: Sort, at: Vec2) {
        self.places.sites.push(Site { what, at, since: self.time, worth: 1.0, kind: None });
        self.places.had.insert(what);
        self.survey();
    }

    fn told_of(&mut self, what: Sort, at: Vec2, kind: Option<Kind>) {
        let first = self.places.had.insert(what);
        if first || what.rare() {
            self.events.push(Event::Arose { what, at, kind, first });
        }
    }

    /// Where a mother's young are born: in the den or nest of her kind near her, or in one she makes now and then.
    /// None for deer, whose fawns lie in the open, and for whoever has made none.
    pub(crate) fn cradle(&mut self, kind: Kind, at: Vec2) -> Option<Vec2> {
        let (what, most, seldom) = match kind {
            Kind::Deer => return None,
            Kind::Fox => (Sort::Den, 7, 0.4),
            Kind::Wolf => (Sort::Den, 5, 0.6),
            Kind::Hare => (Sort::Den, 9, 0.06),
            Kind::Grouse => (Sort::Nest, 10, 0.08),
        };
        let own = |site: &Site| site.what == what && site.kind == Some(kind);
        if let Some(den) = self.places.sites.iter_mut().find(|site| own(site) && site.at.distance(at) < 520.0) {
            den.worth = 1.0;
            return Some(den.at);
        }
        if self.places.sites.iter().filter(|site| own(site)).count() >= most || !self.walkable(at) || !self.rng.chance(seldom) {
            return None;
        }
        self.raise(what, at, 1.0, Some(kind));
        Some(at)
    }

    /// Someone fell here.
    pub(crate) fn fell(&mut self, kind: Kind, at: Vec2) {
        let tile = block(at, TILE);
        let fallen = self.places.fallen.entry(tile).or_default();
        *fallen += FALLS[kind.index()];
        if *fallen >= FIELD {
            self.places.fallen.remove(&tile);
            if self.how_many(Sort::Bones) < 8 && self.walkable(at) && self.none_within(Sort::Bones, at, 900.0) {
                self.raise(Sort::Bones, at, 1.0, None);
            }
        }
    }

    /// A cell has burnt out.
    pub(crate) fn burnt_out(&mut self, cell: Cell) {
        let at = Land::middle_of(cell);
        self.scar(at);
        if self.land.ground(at, 0.0) == Ground::Forest {
            let ashes = self.places.ashes.entry(block(at, TILE)).or_insert(Ashes { cells: 0, cell, last: 0.0 });
            ashes.cells = ashes.cells.saturating_add(1);
            ashes.last = self.time;
        }
    }

    /// A meteor has struck: whatever stood there is gone, and there is a crater.
    pub(crate) fn crater(&mut self, at: Vec2) {
        let Some(at) = self.nearest_land(at, 300.0) else { return };
        self.places.sites.retain(|site| site.at.distance(at) > 220.0);
        self.raise(Sort::Crater, at, 1.0, None);
    }

    /// What a hungry one finds within reach that is better than grass: it eats what it stands at, and is given the
    /// way to what it sees.
    pub(crate) fn treat(&mut self, a: &mut Animal) -> Option<Vec2> {
        if a.hunger < 12.0 {
            return None;
        }
        let ripe = |site: &Site| matches!(site.what, Sort::Berries | Sort::Mushrooms) && site.worth > 0.2;
        let (index, at, what) = self.sites_at(a.at).filter(|(_, site)| ripe(site)).map(|(index, site)| (index, site.at, site.what)).next()?;
        if at.distance(a.at) > 75.0 {
            return (a.hunger > 34.0 && self.goes(a, at)).then_some(at);
        }
        // One that eats of everything has the more of it.
        let good = a.genes.nature.diet;
        if what == Sort::Berries {
            self.places.sites[index].worth -= 0.03;
            a.hunger = (a.hunger - 4.0 * good).max(0.0);
            a.health = (a.health + 2.0).min(100.0);
            if self.rng.chance(0.012) {
                self.seed(at);
            }
        } else {
            self.places.sites[index].worth -= 0.12;
            a.hunger = (a.hunger - 3.0 * good).max(0.0);
            a.sick_until = a.sick_until.min(self.time);
            a.immune_until = a.immune_until.max(self.time + 120.0);
            a.charmed_until = self.time + CHARM;
        }
        None
    }

    /// Berries go where the one that ate them goes: a new thicket a walk away, if the ground will have it.
    fn seed(&mut self, from: Vec2) {
        let at = from + Vec2::from_angle(self.rng.unit() * std::f32::consts::TAU) * self.rng.between(560.0, 1500.0);
        self.plant(Sort::Berries, at, 0.1);
    }

    fn most(&self, what: Sort) -> usize {
        let land = self.hexes.len();
        match what {
            Sort::Berries => (2 + land / 2).min(26),
            Sort::Mushrooms => (1 + land / 6).min(8),
            Sort::Reeds => (2 + land / 3).min(18),
            _ => 0,
        }
    }

    fn plant(&mut self, what: Sort, at: Vec2, worth: f32) -> bool {
        let ground = if self.walkable(at) { self.ground(at) } else { return false };
        let suits = match what {
            Sort::Berries => matches!(ground, Ground::Meadow | Ground::Forest),
            Sort::Mushrooms => ground == Ground::Forest,
            _ => true,
        };
        let cell = Land::cell_of(at);
        if !suits || self.places.wear.contains_key(&cell) || self.fires.contains_key(&cell) || self.scorched.contains_key(&cell) || self.how_many(what) >= self.most(what) || !self.none_within(what, at, 520.0) {
            return false;
        }
        self.raise(what, at, worth, None);
        true
    }

    /// Once a second.
    pub(crate) fn places_step(&mut self) {
        self.tread();
        self.pass();
        if (self.tick / TICKS).is_multiple_of(5) {
            self.sprout();
            self.keep_count();
        }
    }

    /// The ground under those that walk, and the ground that recovers.
    fn tread(&mut self) {
        let wear = &mut self.places.wear;
        for a in &self.animals {
            // Grazing goes every way at once and makes no path; going to water or after a herd does.
            if a.velocity.length_squared() > 900.0 && matches!(a.doing, Doing::Drink | Doing::Roam) {
                *wear.entry(Land::cell_of(a.at)).or_default() += TREADS[a.kind.index()];
            }
        }
        wear.retain(|_, worn| {
            *worn = (*worn - RECOVERS).min(WORN_AT_MOST);
            *worn > 0.0
        });
        let paths = &mut self.scratch.survey.paths;
        paths.clear();
        let mut most = (0.0, (0, 0));
        for (cell, worn) in wear.iter().filter(|(_, worn)| **worn >= PATH) {
            paths.insert(*cell, ());
            if *worn > most.0 {
                most = (*worn, *cell);
            }
            // Grass does not stand where hooves go.
            if let Some(grass) = self.grass.get_mut(&Land::sector_of_cell(*cell)) {
                let sward = &mut grass[Self::cell_index(*cell)];
                *sward = if *sward > 0.2 { *sward - 0.006 } else { *sward };
            }
        }
        if paths.len() >= FIRST_PATH && !self.places.had.contains(&Sort::Path) {
            self.told_of(Sort::Path, Land::middle_of(most.1), None);
        }
    }

    /// A second passes over every site: some grow, some are used up, some burn, one turns into another.
    fn pass(&mut self) {
        let (time, rates, rain, level) = (self.time, self.sky.rates(self.time), self.sky.weather() == Spell::Rain, self.sky.level);
        let (season, seconds_in) = (self.season, |years: f32| 1.0 / (years * YEAR));
        let mut sites = std::mem::take(&mut self.places.sites);
        let before = sites.len();
        let mut turned = Vec::new();
        let mut richer = Vec::new();
        sites.retain_mut(|site| {
            let age = time - site.since;
            let burning = !self.fires.is_empty() && self.fires.contains_key(&Land::cell_of(site.at));
            match site.what {
                Sort::Den | Sort::Nest => {
                    site.worth -= seconds_in(2.0);
                    site.worth > 0.0
                }
                Sort::Bones => {
                    site.worth -= seconds_in(5.0);
                    richer.push((site.at, site.what.reach(), 0.0035 * site.worth));
                    site.worth > 0.0
                }
                Sort::GreatTree => {
                    site.worth = (site.worth + seconds_in(1.5)).min(1.0);
                    // It is old and thick: a fire passes under it oftener than not.
                    let lost = burning && self.rng.chance(0.03);
                    if lost {
                        self.events.push(Event::Burnt { what: site.what, at: site.at });
                    }
                    !lost
                }
                Sort::Berries => {
                    site.worth = (site.worth + if season == 3 { -0.012 } else { 0.0045 * rates.growth }).clamp(0.02, 1.0);
                    !burning && age < f64::from(7.0 * YEAR)
                }
                Sort::Mushrooms => !burning && site.worth > 0.1 && season != 3 && age < f64::from(1.4 * SEASON),
                Sort::Reeds => {
                    site.worth = (site.worth + 0.01).min(1.0);
                    !burning && level > -0.7
                }
                Sort::Crater => {
                    if age > 60.0 && (rain || age > f64::from(2.0 * SEASON)) {
                        (site.what, site.since) = (Sort::CraterLake, time);
                        turned.push(site.at);
                    }
                    true
                }
                Sort::CraterLake => age < f64::from(12.0 * YEAR),
                Sort::Grove => {
                    site.worth = (site.worth + seconds_in(1.0)).min(1.0);
                    richer.push((site.at, site.what.reach(), 0.002 * site.worth));
                    !burning && age < f64::from(10.0 * YEAR)
                }
                Sort::Emberwood => {
                    // Fire is what it lives on.
                    site.worth = (site.worth + if burning { 0.05 } else { seconds_in(3.0) }).min(1.0);
                    richer.push((site.at, site.what.reach(), 0.002 * site.worth));
                    age < f64::from(16.0 * YEAR)
                }
                // It comes and goes with the golden age (`secrets`).
                Sort::Glade => true,
                // Kept by cells: never one of these.
                Sort::Path => false,
            }
        });
        let changed = sites.len() != before || !turned.is_empty();
        self.places.sites = sites;
        for (at, reach, by) in richer {
            self.enrich(at, reach, by * rates.growth);
        }
        for at in &turned {
            self.told_of(Sort::CraterLake, *at, None);
        }
        if changed {
            self.survey();
        }
    }

    /// The grass about a place grows the better, up to what its ground bears.
    pub(crate) fn enrich(&mut self, at: Vec2, reach: f32, by: f32) {
        let (from, to) = (Land::cell_of(at - Vec2::splat(reach)), Land::cell_of(at + Vec2::splat(reach)));
        for y in from.1..=to.1 {
            for x in from.0..=to.0 {
                let cell = (x, y);
                if Land::middle_of(cell).distance(at) > reach + CELL / 2.0 || self.scorched.contains_key(&cell) {
                    continue;
                }
                let (sector, index) = (Land::sector_of_cell(cell), Self::cell_index(cell));
                let Some(fertility) = self.scratch.ground.get(&sector).and_then(|ground| ground[index]).map(Ground::fertility).filter(|f| *f > 0.0) else { continue };
                if let Some(grass) = self.grass.get_mut(&sector)
                    && grass[index] < 0.35 + 0.65 * fertility
                {
                    grass[index] += by;
                }
            }
        }
    }

    /// What comes up of itself, looked for in one place every few seconds: berries where the grass is left to
    /// stand, mushrooms in a wood after rain, reeds at a shore nobody treads.
    fn sprout(&mut self) {
        let hexes: Vec<Hex> = self.hexes.iter().copied().collect();
        let at = Land::hex_middle(hexes[self.rng.below(hexes.len())]) + Vec2::new(self.rng.between(-HEX_INNER, HEX_INNER), self.rng.between(-HEX, HEX));
        if matches!(self.season, 0 | 1) && self.grass_at(Land::cell_of(at)) > 0.5 {
            self.plant(Sort::Berries, at, 0.25);
        } else if matches!(self.season, 1 | 2) && self.sky.weather() == Spell::Rain {
            self.plant(Sort::Mushrooms, at, 1.0);
        }
        if self.sky.level > 0.0 {
            let sectors: Vec<_> = self.open.iter().copied().collect();
            let shore = self.scratch.water.get(&sectors[self.rng.below(sectors.len())]).filter(|water| !water.is_empty()).map(|water| water[self.rng.below(water.len())].at);
            if let Some(shore) = shore.and_then(|water| self.nearest_land(water, 240.0)) {
                self.plant(Sort::Reeds, shore, 0.2);
            }
        }
    }

    /// Every five seconds: where herds keep, where many fell, and which burnt woods have been left alone.
    fn keep_count(&mut self) {
        let time = self.time;
        self.places.fallen.retain(|_, fallen| {
            *fallen -= 5.0 * FORGOTTEN;
            *fallen > 0.0
        });
        self.places.shaded.retain(|_, shaded| {
            *shaded -= 1.5;
            *shaded > 0.0
        });
        let herds: Vec<Vec2> = self.scratch.groups.values().filter(|(kind, _, size)| *kind == Kind::Deer && *size >= HERD).map(|(_, middle, _)| *middle).collect();
        for middle in herds {
            let tile = block(middle, SHADE_TILE);
            let shaded = self.places.shaded.entry(tile).or_default();
            *shaded += 6.5;
            if *shaded < SHADED {
                continue;
            }
            self.places.shaded.remove(&tile);
            let at = self.nearest_land(middle, 300.0).filter(|at| matches!(self.ground(*at), Ground::Meadow | Ground::Forest | Ground::Swamp));
            if let Some(at) = at.filter(|at| self.how_many(Sort::GreatTree) < 5 && self.none_within(Sort::GreatTree, *at, 1900.0)) {
                self.raise(Sort::GreatTree, at, 0.12, None);
            }
        }
        let ready: Vec<((i32, i32), Ashes)> = self.places.ashes.iter().filter(|(_, ashes)| time - ashes.last > REGROWS).map(|(tile, ashes)| (*tile, ashes.clone())).collect();
        for (tile, ashes) in ready {
            self.places.ashes.remove(&tile);
            let at = Land::middle_of(ashes.cell);
            if ashes.cells >= BURNT && self.how_many(Sort::Grove) < 6 && self.walkable(at) && self.none_within(Sort::Grove, at, 600.0) {
                self.raise(Sort::Grove, at, 0.1, None);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sky::Force;
    use crate::{Power, DT};

    fn run(world: &mut World, seconds: f32) -> Vec<Event> {
        let mut events = Vec::new();
        for _ in 0..(seconds / DT) as u32 {
            world.step();
            events.append(&mut world.events);
        }
        events
    }

    fn arose(events: &[Event], sort: Sort) -> usize {
        events.iter().filter(|event| matches!(event, Event::Arose { what, .. } if *what == sort)).count()
    }

    fn a_deer(world: &World) -> usize {
        world.animals.iter().position(|a| a.kind == Kind::Deer && a.grown()).expect("a deer")
    }

    #[test]
    fn a_meteor_leaves_a_crater_that_fills_and_is_drunk_from_in_a_drought() {
        let mut world = World::new(22, 1);
        let at = world.animals[a_deer(&world)].at;
        world.cast(Power::Meteor, None, "Петя", at).expect("a meteor");
        let mut events = std::mem::take(&mut world.events);
        world.cast(Power::Rain, None, "Маша", at).expect("rain");
        events.extend(run(&mut world, 70.0));
        world.cast(Power::Rain, None, "Маша", at).expect("rain");
        events.extend(run(&mut world, 5.0));
        assert_eq!((arose(&events, Sort::Crater), arose(&events, Sort::CraterLake)), (1, 1));
        let lake = world.places.sites.iter().find(|site| site.what == Sort::CraterLake).expect("the lake").at;
        assert!(world.in_crater(lake) && world.fresh(lake) && !world.walkable(lake) && !world.goes(&world.animals[0], lake));
        // Every other water is gone: whoever is near drinks here.
        world.sky.level = -1.0;
        world.sky.bring(Force::Drought, world.time + 1000.0);
        let deer = a_deer(&world);
        let beside = world.nearest_land(lake + Vec2::new(200.0, 0.0), 300.0).expect("a bank");
        world.animals.truncate(deer + 1);
        world.animals.drain(..deer);
        let id = {
            let a = &mut world.animals[0];
            (a.at, a.goal, a.thirst, a.hunger, a.sick_until) = (beside, beside, 90.0, 10.0, 0.0);
            a.id
        };
        world.look();
        run(&mut world, 12.0);
        let a = world.animals.iter().find(|a| a.id == id).expect("the deer");
        assert!(a.thirst < 60.0, "thirst {} at {} from the lake", a.thirst, a.at.distance(lake));
    }

    #[test]
    fn many_deaths_leave_bones_and_the_first_is_told_of_once() {
        let mut world = World::new(9, 1);
        let at = world.animals[a_deer(&world)].at;
        for _ in 0..FIELD.ceil() as u32 {
            world.fell(Kind::Deer, at);
        }
        assert_eq!((world.how_many(Sort::Bones), arose(&world.events, Sort::Bones)), (1, 1));
        let cell = Land::cell_of(at);
        let sector = Land::sector_of_cell(cell);
        let index = World::cell_index(cell);
        world.animals.retain(|a| a.at.distance(at) > 1500.0);
        world.look();
        world.grass.get_mut(&sector).expect("the grass")[index] = 0.3;
        let mut bare = world.clone();
        bare.places.sites.clear();
        bare.survey();
        run(&mut world, 30.0);
        run(&mut bare, 30.0);
        assert!(world.grass_at(cell) > bare.grass_at(cell) + 0.03, "{} and {}", world.grass_at(cell), bare.grass_at(cell));
        // Another field elsewhere is no news.
        let far = world.animals.iter().map(|a| a.at).find(|p| p.distance(at) > 1500.0 && world.walkable(*p)).expect("another place");
        for _ in 0..FIELD.ceil() as u32 {
            world.fell(Kind::Deer, far);
        }
        assert_eq!((world.how_many(Sort::Bones), arose(&world.events, Sort::Bones)), (2, 0));
    }

    #[test]
    fn feet_make_a_path_and_it_grows_over() {
        let mut world = World::new(9, 1);
        let deer = a_deer(&world);
        let at = world.animals[deer].at;
        world.animals.truncate(deer + 1);
        world.animals.drain(..deer);
        for _ in 0..40 {
            // Always on this cell and on the move.
            (world.animals[0].at, world.animals[0].velocity, world.animals[0].doing) = (at, Vec2::new(60.0, 0.0), Doing::Roam);
            world.tread();
        }
        assert!(world.on_path(at) && !world.on_path(at + Vec2::new(500.0, 0.0)));
        world.animals[0].velocity = Vec2::ZERO;
        for _ in 0..(WORN_AT_MOST / RECOVERS) as u32 + 1 {
            world.tread();
        }
        assert!(!world.on_path(at) && world.places.wear.is_empty());
    }

    #[test]
    fn berries_feed_whoever_finds_them_and_mushrooms_cure_and_charm() {
        let mut world = World::new(9, 1);
        let deer = a_deer(&world);
        let mut a = world.animals[deer].clone();
        world.raise(Sort::Berries, a.at + Vec2::new(150.0, 0.0), 1.0, None);
        a.hunger = 50.0;
        let way = world.treat(&mut a);
        assert!(way.is_none_or(|at| at == a.at + Vec2::new(150.0, 0.0)));
        world.places.sites.clear();
        world.raise(Sort::Berries, a.at, 1.0, None);
        assert_eq!(world.treat(&mut a), None);
        assert!(a.hunger < 48.0 && world.places.sites[0].worth < 1.0);
        world.places.sites.clear();
        world.raise(Sort::Mushrooms, a.at, 1.0, None);
        a.sick_until = world.time + 50.0;
        world.treat(&mut a);
        assert!(a.sick_until <= world.time && a.charmed_until > world.time);
    }

    #[test]
    fn a_herd_that_stays_has_a_tree_and_a_burnt_wood_comes_back() {
        let mut world = World::new(9, 1);
        let meadow = world.animals.iter().map(|a| a.at).find(|p| world.walkable(*p) && matches!(world.ground(*p), Ground::Meadow | Ground::Forest)).expect("a meadow");
        world.scratch.groups = BTreeMap::from([(1, (Kind::Deer, meadow, 12))]);
        for _ in 0..(SHADED / 5.0) as u32 + 1 {
            world.keep_count();
        }
        assert_eq!(arose(&world.events, Sort::GreatTree), 1);
        let tree = world.places.sites.last_mut().expect("the tree");
        tree.worth = 1.0;
        let under = tree.at;
        assert!(world.shelter(under) > 0.9 && world.shelter(under + Vec2::new(900.0, 0.0)) == 0.0);
        let wood = world.hexes.iter().flat_map(|hex| Land::hex_cells(*hex)).find(|cell| world.land.ground(Land::middle_of(*cell), 0.0) == Ground::Forest && world.walkable(Land::middle_of(*cell)));
        if let Some(cell) = wood {
            for _ in 0..BURNT {
                world.burnt_out(cell);
            }
            world.keep_count();
            assert_eq!(arose(&world.events, Sort::Grove), 0, "not while it is warm");
            world.time += REGROWS + 1.0;
            world.keep_count();
            assert_eq!(arose(&world.events, Sort::Grove), 1);
        }
    }

    #[test]
    fn young_are_born_in_a_den_and_are_hidden_there() {
        let mut world = World::new(9, 1);
        let fox = world.animals.iter().find(|a| a.kind == Kind::Fox && world.walkable(a.at)).map(|a| a.at).expect("a fox");
        let den = (0..60).find_map(|_| world.cradle(Kind::Fox, fox)).expect("a den in the end");
        assert_eq!(world.cradle(Kind::Fox, fox + Vec2::new(100.0, 0.0)), Some(den), "the same one again");
        let cover = |small: bool| world.places.cover(&world.scratch.survey, den, small);
        assert!(cover(true) < 0.5 && cover(false) > 0.9);
        assert_eq!(world.cradle(Kind::Deer, fox), None);
    }
}
