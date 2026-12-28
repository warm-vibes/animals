//! One animal: what it needs, what it decides a few times a second, how it moves.

use crate::gift::{preys, Gift};
use crate::lives::{nothing, Past};
use crate::saga::Tale;
use crate::sky::Rates;
use crate::traits::Nature;
use crate::{Event, World, DT};
use island_core::kinds::Company;
use island_core::{names, Kind, Land, Mark, Rng, Vec2};
use serde::{Deserialize, Serialize};

/// Ticks between an animal's decisions; each decides on its own tick.
const THINK: u64 = 5;
const CHASE_AT_MOST: f64 = 30.0;
/// A hunter walks up on its prey to this near before it runs.
const STALK: f32 = 175.0;
/// The room an animal of scale 1 keeps between itself and the next, in world units: about its own length as
/// it is drawn, so that a herd is seen as so many animals and not as one heap.
const SPACE: f32 = 56.0;
/// Seconds of coming no nearer to where it is going after which that is given up as out of reach, and for how
/// long it then keeps from choosing the place again.
const GIVE_UP: f32 = 5.0;
const SHUN: f64 = 60.0;
/// One animal in so many is hardy.
const HARDY: u64 = 60;
/// How often two of one mark have a young one of that mark; the rest are throwbacks, which keep a breed from
/// ever being the whole of its kind.
const TRUE_BRED: f32 = 0.95;
/// How much of what sets its parents apart from their kind a child keeps.
const LIKE_PARENTS: f32 = 0.88;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Doing {
    Idle,
    Graze,
    Drink,
    Rest,
    Flee,
    Hunt,
    Eat,
    Roam,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Cause {
    Age,
    Hunger,
    Thirst,
    Killed,
    Fire,
    Sickness,
    Cold,
    Meteor,
    Heat,
}

/// What an animal has from its parents, each about 1: how fast, how far it senses, how little it needs, how
/// large, and its coat's tint. A child has the mean of its parents' with a little chance in it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Genes {
    pub speed: f32,
    pub sense: f32,
    pub thrift: f32,
    pub size: f32,
    pub coat: [f32; 3],
    /// A rare large change on top of these, handed on whole or not at all.
    #[serde(default)]
    pub mark: Mark,
    /// What it is beyond its build.
    #[serde(default)]
    pub nature: Nature,
    /// Its way of living, if it is a mutant.
    #[serde(default)]
    pub gift: Gift,
}

impl Genes {
    pub fn first(rng: &mut Rng) -> Self {
        let mut one = || rng.about(1.0, 0.08);
        Self { speed: one(), sense: one(), thrift: one(), size: one(), coat: [one(), one(), one()], mark: Mark::Plain, nature: Nature::first(rng), gift: Gift::Plain }
    }

    pub fn child(a: &Self, b: &Self, rng: &mut Rng) -> Self {
        // Two of one mark breed nearly true; else each parent's is handed on to about half of its young.
        let mark = if a.mark == b.mark {
            if a.mark == Mark::Plain || rng.chance(TRUE_BRED) { a.mark } else { Mark::Plain }
        } else {
            [a.mark, b.mark].into_iter().find(|mark| *mark != Mark::Plain && rng.chance(0.5)).unwrap_or(Mark::Plain)
        };
        // What is passed on leans a little back to what its kind is. Without that a gene that helps at all, as speed
        // helps deer, would climb to its end and stay there: a day of the live world is a hundred and eighty years.
        let mut mixed = |x: f32, y: f32, low: f32, high: f32| (rng.about(1.0 + ((x + y) / 2.0 - 1.0) * LIKE_PARENTS, 0.07)).clamp(low, high);
        Self {
            speed: mixed(a.speed, b.speed, 0.7, 1.4),
            sense: mixed(a.sense, b.sense, 0.7, 1.4),
            thrift: mixed(a.thrift, b.thrift, 0.7, 1.4),
            size: mixed(a.size, b.size, 0.7, 1.4),
            coat: [0, 1, 2].map(|c| mixed(a.coat[c], b.coat[c], 0.55, 1.45)),
            mark,
            nature: Nature::child(&a.nature, &b.nature, rng),
            // Whether a gift is handed on hangs on how many carry it: the world says (`handed`).
            gift: Gift::Plain,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Animal {
    pub id: u32,
    pub kind: Kind,
    pub female: bool,
    pub at: Vec2,
    pub velocity: Vec2,
    pub age: f32,
    /// 0 sated to 100 starving, and the same of thirst.
    pub hunger: f32,
    pub thirst: f32,
    pub health: f32,
    pub stamina: f32,
    /// Its herd or pack; 0 alone.
    pub group: u32,
    pub genes: Genes,
    pub breed_in: f32,
    pub doing: Doing,
    pub goal: Vec2,
    pub prey: Option<u32>,
    /// Since when it has chased, and until when it is too spent to chase again or still running from a fright.
    chase_from: f64,
    pub(crate) busy_until: f64,
    strike_at: f64,
    pub sick_until: f64,
    pub immune_until: f64,
    /// The viewer who cares for it: their key and the name they show.
    pub ward: Option<(String, String)>,
    pub cause: Cause,
    /// Away from those standing too close, as it found at its last thought: nothing, or up to 1 long.
    push: Vec2,
    /// Where it was going when it last got nearer, how near it has come, and for how many seconds it has come
    /// no nearer since: water or mist in the way turns it aside and may keep it from the place for good.
    sought: Vec2,
    nearest: f32,
    held_up: f32,
    /// Places it could not reach, and until when it keeps from choosing them again.
    shun: Vec<(Vec2, f64)>,
    /// Having found no water, when it looks for some again.
    seek_water_at: f64,
    /// Those who keep it along with `ward`, when few are free.
    #[serde(default, skip_serializing_if = "nothing")]
    pub co_keepers: Vec<(String, String)>,
    #[serde(default, skip_serializing_if = "nothing")]
    pub past: Past,
    /// What has happened to it that is worth telling.
    #[serde(default)]
    pub tale: Tale,
    /// How well it is fed and guarded until it is grown, of the usual: its mother's care, and a den's.
    #[serde(default = "usual")]
    pub nurture: f32,
    /// The breed it is of, by its number; 0 for none.
    #[serde(default)]
    pub strain: u32,
    /// Until when it is under the spell of mushrooms.
    #[serde(default)]
    pub(crate) charmed_until: f64,
}

const fn usual() -> f32 {
    1.0
}

/// What a dead animal leaves.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Body {
    pub at: Vec2,
    pub kind: Kind,
    pub meat: f32,
    pub whole: f32,
    pub until: f64,
}

impl Animal {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(id: u32, kind: Kind, female: bool, at: Vec2, age: f32, group: u32, genes: Genes, breed_in: f32) -> Self {
        Self {
            id,
            kind,
            female,
            at,
            velocity: Vec2::ZERO,
            age,
            hunger: 20.0,
            thirst: 20.0,
            health: 100.0,
            stamina: 100.0,
            group,
            genes,
            breed_in,
            doing: Doing::Idle,
            goal: at,
            prey: None,
            chase_from: 0.0,
            busy_until: 0.0,
            strike_at: 0.0,
            sick_until: 0.0,
            immune_until: 0.0,
            ward: None,
            cause: Cause::Age,
            push: Vec2::ZERO,
            sought: at,
            nearest: 0.0,
            held_up: 0.0,
            shun: Vec::new(),
            seek_water_at: 0.0,
            co_keepers: Vec::new(),
            past: Past::default(),
            tale: Tale::default(),
            nurture: 1.0,
            strain: 0,
            charmed_until: 0.0,
        }
    }

    /// A legend goes by its title, one of the first to bear a mark by a name of that mark, the rest by their kind's
    /// names, of which there are many more: two of one name in one line of the news tell nothing.
    #[must_use]
    pub fn name(&self) -> &str {
        if !self.tale.title.is_empty() {
            return &self.tale.title;
        }
        if !self.tale.nick.is_empty() {
            return &self.tale.nick;
        }
        let of_mark = if self.tale.first { self.genes.mark.name(self.female, self.id) } else { None };
        of_mark.unwrap_or_else(|| names::name(self.kind, self.female, self.id))
    }

    /// How long it lives against its kind: by what it has from its parents; and one in many is hardy, and may outlive
    /// the usual age twice over.
    #[must_use]
    pub fn span(&self) -> f32 {
        if island_core::rng::mix(u64::from(self.id) ^ 0x0A6E).is_multiple_of(HARDY) { 2.3 * self.genes.nature.years } else { self.genes.nature.years }
    }

    /// Past the age its kind grows old at: slower to dodge, and it may die of it any day.
    #[must_use]
    pub fn old(&self) -> bool {
        self.age > self.kind.life().old_at * self.span()
    }

    #[must_use]
    pub fn grown(&self) -> bool {
        self.age >= self.grown_at()
    }

    /// The age it is grown at: those that live long are long in growing up.
    #[must_use]
    pub fn grown_at(&self) -> f32 {
        self.kind.life().grown_at * self.genes.nature.years
    }

    /// How well it is looked after, of the usual: until it is grown.
    fn looked_after(&self) -> f32 {
        if self.grown() { 1.0 } else { self.nurture }
    }

    /// How easily a strike brings it down for what it is itself.
    pub(crate) fn brittle(&self) -> f32 {
        self.genes.brittle() / self.looked_after()
    }

    /// Its size against a grown one of its kind: the young small, the old a little heavier.
    #[must_use]
    pub fn size(&self) -> f32 {
        let grown_at = self.grown_at();
        let by_age = if self.age < grown_at {
            0.62 + 0.38 * self.age / grown_at
        } else if self.old() {
            1.06
        } else {
            1.0
        };
        by_age * self.genes.size * self.genes.mark.size()
    }

    /// The colour it is seen in: a mutant is known by its coat from afar.
    #[must_use]
    pub fn coat(&self) -> [f32; 3] {
        self.genes.gift.tint().unwrap_or(self.genes.coat)
    }

    /// So sick, hurt, hungry or parched that a healing comes in time for it.
    pub(crate) fn in_need(&self, time: f64) -> bool {
        self.sick_until > time || self.health < 50.0 || self.hunger > 80.0 || self.thirst > 80.0
    }

    fn hunts(&self) -> bool {
        !self.kind.life().prey.is_empty()
    }

    fn harm(&mut self, by: f32, cause: Cause) {
        if self.health > 0.0 {
            self.health -= by;
            if self.health <= 0.0 {
                self.cause = cause;
            }
        }
    }
}

impl World {
    pub(crate) fn act(&mut self, a: &mut Animal, rates: &Rates) {
        if a.health <= 0.0 {
            return;   // struck down between ticks: the dead do not mend
        }
        let life = a.kind.life();
        let sick = a.sick_until > self.time;
        a.age += DT;
        a.breed_in -= DT;
        let resting = if a.doing == Doing::Rest { 0.6 } else { 1.0 };
        let gift = a.genes.gift;
        let shelter = self.shelter(a.at);
        let (hungry, thirsty) = a.genes.weather(rates, shelter);
        let hungry = if gift == Gift::Rime { hungry.min(1.0) } else { hungry };
        a.hunger = (a.hunger + life.hunger * hungry * a.genes.upkeep() * a.genes.mark.eats() * gift.eats() / a.looked_after() * resting * DT).min(100.0);
        a.thirst = (a.thirst + life.thirst * thirsty * gift.drinks() * DT).min(100.0);
        if a.hunger >= 100.0 {
            a.harm(1.4 * DT, if rates.metabolism > 1.5 && gift != Gift::Rime { Cause::Cold } else { Cause::Hunger });
        }
        if a.thirst >= 100.0 {
            a.harm(4.0 * DT, Cause::Thirst);
        }
        let (cold, heat) = a.genes.exposed(rates, shelter);
        if cold > 0.0 && gift != Gift::Rime {
            a.harm(cold * DT, Cause::Cold);
        }
        if heat > 0.0 {
            a.harm(heat * DT, Cause::Heat);
        }
        if sick {
            a.harm(1.6 * DT, Cause::Sickness);
        }
        if self.fires.contains_key(&Land::cell_of(a.at)) {
            a.harm(if gift == Gift::Ember { 1.0 } else { 34.0 } * DT, Cause::Fire);
        }
        if a.hunger < 60.0 && a.thirst < 60.0 && !sick {
            a.health = (a.health + DT).min(100.0);
        }
        if a.age > life.dies_by * a.span() || (a.old() && self.rng.chance(0.004 * DT)) {
            a.harm(1000.0, Cause::Age);
        }
        if a.health <= 0.0 {
            return;
        }
        if (self.tick + u64::from(a.id)).is_multiple_of(THINK) {
            self.think(a);
        }
        self.go(a, sick);
    }

    /// What frightens it, if anything near does: a hunter of its kind, or fire; and a hunter, prey that dares.
    fn fright(&self, a: &Animal) -> Option<Vec2> {
        let cell = Land::cell_of(a.at);
        if !self.fires.is_empty() && a.genes.gift != Gift::Ember {
            for (dx, dy) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1), (2, 0), (-2, 0), (0, 2), (0, -2), (1, 1), (-1, -1), (1, -1), (-1, 1)] {
                let near = (cell.0 + dx, cell.1 + dy);
                if self.fires.contains_key(&near) {
                    return Some(Land::middle_of(near));
                }
            }
        }
        // In a truce it is afraid of no one.
        if self.at_peace(a.at) {
            return None;
        }
        let hunts = preys(a.kind, a.genes.gift);
        if !hunts.is_empty() {
            let mut bold = None;
            self.near(a.at, 150.0, |seen| {
                if !seen.weak && hunts.contains(&seen.kind) && self.dares(seen.kind, seen.gift) {
                    bold = Some(seen.at);
                }
            });
            if a.hunts() || bold.is_some() {
                return bold;
            }
        }
        if self.dares(a.kind, a.genes.gift) {
            return None;
        }
        // A hunter lying at rest is let lie from a short way off, and one parched goes to its water past any
        // hunter that is not running: else a pack asleep by a lake kills the herd that dares not drink there.
        let parched = a.thirst > 80.0;
        let mut nearest: Option<(Vec2, f32)> = None;
        // The bold let danger come nearer, and heed a hunter at a run only when it is well within their sight.
        let (sight, bold) = (a.kind.life().sight, a.genes.nature.bold * self.fate.echo.boldness(a.group, a.kind));
        self.near(a.at, sight * a.genes.eyes(self.scratch.shade.1), |seen| {
            let ghost = seen.gift == Gift::Ghost;
            let heed = if seen.running && !ghost { 1.3 } else if parched || seen.resting { 0.2 } else { 0.5 };
            let noticed = seen.at.distance_squared(a.at) < (sight * heed * if ghost { 0.5 } else { 1.0 } / bold).powi(2);
            let hunted = preys(seen.kind, seen.gift).contains(&a.kind) || (seen.kind == Kind::Fox && a.kind == Kind::Deer && !a.grown());
            if noticed && hunted {
                let far = seen.at.distance_squared(a.at);
                if nearest.is_none_or(|(_, n)| far < n) {
                    nearest = Some((seen.at, far));
                }
            }
        });
        nearest.map(|(at, _)| at)
    }

    /// The hunter nearest to one of a kind in revolt, for it to run at.
    fn foe(&self, a: &Animal) -> Option<Vec2> {
        let mut nearest: Option<(Vec2, f32)> = None;
        self.near(a.at, a.kind.life().sight * a.genes.eyes(self.scratch.shade.1), |seen| {
            let far = seen.at.distance_squared(a.at);
            if preys(seen.kind, seen.gift).contains(&a.kind) && nearest.is_none_or(|(_, n)| far < n) {
                nearest = Some((seen.at, far));
            }
        });
        nearest.map(|(at, _)| at)
    }

    /// The push away from those of its own sort standing nearer than an animal's length: each neighbour pushes
    /// the harder the nearer it is. Its prey and its hunters do not count; those it deals with otherwise.
    fn elbow_room(&self, a: &Animal) -> Vec2 {
        let life = a.kind.life();
        let space = SPACE * life.scale;
        let mut push = Vec2::ZERO;
        self.near(a.at, space, |seen| {
            if seen.id == a.id || life.prey.contains(&seen.kind) || seen.kind.life().prey.contains(&a.kind) {
                return;
            }
            let from = a.at - seen.at;
            let far = from.length();
            // Two on one point part each its own way.
            let away = if far > 0.01 { from / far } else { Vec2::from_angle(a.id as f32 * 2.4) };
            push += away * (1.0 - far / space);
        });
        if push.length_squared() < 0.01 { Vec2::ZERO } else { push.clamp_length_max(1.0) }
    }

    fn think(&mut self, a: &mut Animal) {
        let life = a.kind.life();
        let time = self.time;
        a.push = self.elbow_room(a);
        a.shun.retain(|(_, until)| *until > time);
        // Has it come nearer to where it is going? A new place, or being there, begins the count anew.
        let far = a.goal.distance(a.at);
        if far <= 26.0 || far < a.nearest - 4.0 || a.sought.distance_squared(a.goal) > 40.0 * 40.0 {
            (a.sought, a.nearest, a.held_up) = (a.goal, far, 0.0);
        } else {
            a.held_up += DT * THINK as f32;
            if a.held_up > GIVE_UP {
                self.give_up(a);
            }
        }
        // Water has risen about it, as it does about a herd at the shore when the lakes fill: before anything
        // else it wades out to the nearest land, and drinks as it goes if the water is fresh.
        if !self.goes(a, a.at) {
            if self.fresh(a.at) {
                a.thirst = (a.thirst - 30.0 * DT * THINK as f32).max(0.0);
            }
            if let Some(shore) = self.nearest_land(a.at, 600.0) {
                // A little way up the bank, so that it comes to a stop on dry ground and not at the water's edge.
                let up = (shore - a.at).normalize_or_zero() * 30.0;
                (a.doing, a.goal, a.prey) = (Doing::Roam, shore + up, None);
                return;
            }
        }
        // One in a bout does what the bout has it do, before its fears and its thirst.
        if self.bouts.holds(a.id)
            && let Some(led) = a.tale.led.filter(|led| time < led.until)
        {
            (a.doing, a.goal, a.prey) = (if led.run { Doing::Flee } else { Doing::Roam }, led.to, None);
            return;
        }
        if let Some(from) = self.fright(a) {
            let away = (a.at - from).normalize_or(Vec2::X);
            (a.doing, a.goal, a.prey, a.busy_until) = (Doing::Flee, a.at + away * 520.0, None, time + 2.5 / f64::from(a.genes.nature.bold));
            return;
        }
        if a.grown()
            && self.deck.revolts(a.kind, time)
            && !self.at_peace(a.at)
            && let Some(foe) = self.foe(a)
        {
            // It runs as one that flees does, the other way: a flight never strikes, so a revolt kills no one.
            (a.doing, a.goal, a.prey, a.busy_until) = (Doing::Flee, foe, None, time + 1.5);
            return;
        }
        if a.doing == Doing::Flee && time < a.busy_until {
            return;
        }
        if a.thirst > 62.0 || (a.doing == Doing::Drink && a.thirst > 8.0) {
            // On its way to water that is still water: it keeps to the place it chose.
            if a.doing == Doing::Drink && self.fresh(a.goal) {
                return;
            }
            if time >= a.seek_water_at {
                if let Some(spot) = self.water_near(a.at, a.id, &a.shun) {
                    (a.doing, a.goal, a.prey) = (Doing::Drink, spot, None);
                    return;
                }
                // None within its reach, as in a drought: it asks again in a while, not at every thought.
                a.seek_water_at = time + 4.0;
            }
        }
        // What a drama has it do comes before its meals, unless it starves.
        if let Some(led) = a.tale.led {
            if time < led.until && a.hunger < 88.0 {
                (a.doing, a.goal, a.prey) = (if led.run { Doing::Flee } else { Doing::Roam }, led.to, None);
                return;
            }
            a.tale.led = None;
        }
        if a.genes.gift == Gift::Fanged && a.grown() && a.hunger > 45.0 && self.think_of_meat(a) {
            return;   // with no meat about it grazes as its kind does
        }
        if a.hunts() {
            if self.think_of_meat(a) {
                return;
            }
        } else if a.hunger > 30.0 || (a.doing == Doing::Graze && a.hunger > 6.0) {
            if a.kind == Kind::Grouse
                && a.hunger > 40.0 / a.genes.nature.diet
                && let Some(body) = self.body_near(a, 600.0)
            {
                (a.doing, a.goal) = (Doing::Eat, body);
                return;
            }
            if let Some(treat) = self.treat(a) {
                (a.doing, a.goal) = (Doing::Graze, treat);
                self.breed(a);
                return;
            }
            if self.grass_at(Land::cell_of(a.at)) <= a.genes.bite().0 + 0.04 || a.doing != Doing::Graze {
                a.goal = self.pasture(a);
            }
            a.doing = Doing::Graze;
            self.breed(a);
            return;
        }
        self.breed(a);
        let night = self.sky.night(time);
        if a.stamina < 35.0 || (night && !a.hunts() && a.hunger < 55.0) || (a.hunts() && a.hunger < 25.0 && !night) {
            a.doing = Doing::Rest;
            return;
        }
        // With nothing pressing: back to its own, or a stroll. Where it was going for water or meat is behind it.
        if a.doing != Doing::Idle {
            a.goal = a.at;
        }
        a.doing = Doing::Idle;
        if life.company != Company::Alone
            && let Some(&(_, middle, _)) = self.scratch.groups.get(&a.group)
            && middle.distance(a.at) > 240.0 / a.genes.nature.kin
        {
            // Each to its own place about the middle, or the whole herd would stand on one point.
            a.goal = middle + Vec2::from_angle(a.id as f32 * 2.4) * (40.0 + (a.id % 7) as f32 * 20.0);
            return;
        }
        if a.goal.distance(a.at) < 30.0 || self.rng.chance(0.15) {
            a.goal = a.at + Vec2::new(self.rng.between(-1.0, 1.0), self.rng.between(-1.0, 1.0)) * 170.0;
        }
    }

    /// A hunter's thoughts when hungry: the body nearest, else its pack's prey, else prey in sight, else the
    /// way to where prey herds. True when it has settled on something.
    fn think_of_meat(&mut self, a: &mut Animal) -> bool {
        let life = a.kind.life();
        let time = self.time;
        if a.hunger < 38.0 && a.doing != Doing::Eat && a.doing != Doing::Hunt {
            return false;
        }
        if a.hunger > 12.0
            && let Some(body) = self.body_near(a, if a.hunger > 55.0 { 1700.0 } else { 700.0 } * a.genes.nature.diet)
        {
            (a.doing, a.goal, a.prey) = (Doing::Eat, body, None);
            return true;
        }
        if a.hunger < 38.0 {
            return false;
        }
        // Where there is a truce it leaves off its hunt and begins none.
        if self.at_peace(a.at) {
            if a.doing == Doing::Hunt {
                (a.doing, a.prey) = (Doing::Idle, None);
            }
            return false;
        }
        if a.doing == Doing::Hunt {
            let prey = a.prey.and_then(|id| self.scratch.by_id.get(&id)).map(|&i| self.scratch.seen[i as usize]);
            match prey {
                Some(p) if !p.guarded && time - a.chase_from < CHASE_AT_MOST && p.at.distance(a.at) < life.sight * 1.5 && !self.at_peace(p.at) => {
                    a.goal = p.at;
                    return true;
                }
                _ => {
                    self.scratch.escaped.extend(a.prey);
                    (a.doing, a.prey, a.busy_until) = (Doing::Rest, None, time + 10.0);
                    return true;
                }
            }
        }
        if time < a.busy_until || a.stamina < 45.0 {
            return false;
        }
        // Prey standing in water, or where it has just failed to come, is no prey: it cannot be reached.
        let within_reach = |at: Vec2| self.goes(a, at) && !self.at_peace(at) && !a.shun.iter().any(|(given_up, _)| given_up.distance_squared(at) < 250.0 * 250.0);
        let mut choice: Option<(u32, Vec2, f32)> = self
            .scratch
            .hunts
            .get(&a.group)
            .and_then(|id| self.scratch.by_id.get(id))
            .map(|&i| self.scratch.seen[i as usize])
            .filter(|p| p.at.distance(a.at) < life.sight * 1.4 && within_reach(p.at) && !p.guarded && !self.dares(p.kind, p.gift))
            .map(|p| (p.id, p.at, 0.0));
        if choice.is_none() {
            let sight = life.sight * a.genes.eyes(self.scratch.shade.1);
            self.near(a.at, sight, |seen| {
                let fawn = a.kind == Kind::Fox && seen.kind == Kind::Deer && seen.weak;
                // The fanged leave a kind that is few alone; those that are hunters by kind have no other food.
                let prey = preys(a.kind, a.genes.gift).contains(&seen.kind) && (a.hunts() || self.plenty(seen.kind));
                if (prey || fawn) && !seen.guarded && !self.dares(seen.kind, seen.gift) {
                    let straight = seen.at.distance(a.at);
                    // One that its coat hides is not made out at all until the hunter is near.
                    if straight / seen.shows > sight {
                        return;
                    }
                    let far = straight * if seen.weak { 0.6 } else { 1.0 } / seen.shows;
                    if choice.is_none_or(|(_, _, c)| far < c) && within_reach(seen.at) {
                        choice = Some((seen.id, seen.at, far));
                    }
                }
            });
        }
        if let Some((id, at, _)) = choice {
            (a.doing, a.prey, a.goal, a.chase_from) = (Doing::Hunt, Some(id), at, time);
            self.events.push(Event::Chase { hunter: a.id, prey: id, at });
            return true;
        }
        if !a.hunts() {
            return false;
        }
        // Nothing in sight: towards the nearest herd of what it eats, or a long walk.
        let mut nearest: Option<(Vec2, f32)> = None;
        for (kind, middle, _) in self.scratch.groups.values() {
            if life.prey.contains(kind) {
                let far = middle.distance_squared(a.at);
                if nearest.is_none_or(|(_, n)| far < n) {
                    nearest = Some((*middle, far));
                }
            }
        }
        if a.doing != Doing::Roam || a.goal.distance(a.at) < 80.0 {
            a.goal = match nearest {
                Some((middle, _)) if self.rng.chance(0.8) => middle,
                _ => a.at + Vec2::new(self.rng.between(-1.0, 1.0), self.rng.between(-1.0, 1.0)) * 900.0,
            };
        }
        a.doing = Doing::Roam;
        true
    }

    /// The nearest body with meat on it within `reach` of an animal, but for those it could not come to.
    fn body_near(&self, a: &Animal, reach: f32) -> Option<Vec2> {
        let p = a.at;
        self.bodies
            .iter()
            .filter(|b| b.meat > 4.0 && b.at.distance_squared(p) < reach * reach)
            .filter(|b| !a.shun.iter().any(|(given_up, _)| given_up.distance_squared(b.at) < 60.0 * 60.0))
            .min_by(|x, y| x.at.distance_squared(p).total_cmp(&y.at.distance_squared(p)))
            .map(|b| b.at)
    }

    /// The best grass of a few places about: the fullest sward for the walk it takes, with no water on the
    /// straight way there. A place across a bay is worth nothing to one that cannot swim.
    fn pasture(&mut self, a: &Animal) -> Vec2 {
        let least = a.genes.bite().0;
        let mut best = (a.at, self.grass_at(Land::cell_of(a.at)) - least);
        for _ in 0..7 {
            let p = a.at + Vec2::new(self.rng.between(-1.0, 1.0), self.rng.between(-1.0, 1.0)) * 520.0;
            let worth = (self.grass_at(Land::cell_of(p)) - least) / (1.0 + p.distance(a.at) / 400.0);
            if worth > best.1 && self.walkable(p) && self.goes(a, a.at.lerp(p, 1.0 / 3.0)) && self.goes(a, a.at.lerp(p, 2.0 / 3.0)) {
                best = (p, worth);
            }
        }
        best.0
    }

    /// A grown, fed female with a male of her kind about may bear young; the fuller the land, the seldomer.
    fn breed(&mut self, a: &mut Animal) {
        let life = a.kind.life();
        if !a.female || a.breed_in > 0.0 || !a.grown() || a.hunger > life.breeds_under || a.thirst > 65.0 || a.health < 60.0 {
            return;
        }
        let rates = self.sky.rates(self.time);
        let room = 1.0 - self.count(a.kind) as f32 / self.room(a.kind);
        if !self.rng.chance(0.25 * room.max(0.0) * rates.births * self.fate.echo.fruitful(a.kind)) {
            return;
        }
        let mut mate = false;
        // Those who live alone find each other from far off; a herd has its males in it.
        let reach = if life.company == Company::Alone { 2600.0 } else { 900.0 };
        self.near(a.at, reach, |seen| mate |= seen.kind == a.kind && seen.grown_male);
        if !mate {
            return;
        }
        // Those that care for each young one bear few, and those that bear many leave them to themselves.
        let young = (self.rng.about(life.litter.0 / a.genes.nature.care, 1.2).round().max(1.0) as usize).min(life.litter.1 + usize::from(a.genes.nature.care < 0.8));
        a.breed_in = life.breeds_every * a.genes.nature.years * self.rng.between(0.8, 1.25);
        a.hunger += 14.0;
        self.births.push((a.id, young));
    }

    fn go(&mut self, a: &mut Animal, sick: bool) {
        let life = a.kind.life();
        let to = a.goal - a.at;
        let far = to.length();
        let mut pace = match a.doing {
            Doing::Hunt if far > STALK => life.walk * 1.1,
            Doing::Flee | Doing::Hunt => life.run,
            Doing::Rest => 0.0,
            Doing::Idle => life.walk * 0.4,
            Doing::Graze | Doing::Drink | Doing::Eat | Doing::Roam => life.walk,
        };
        let running = pace > life.walk;
        a.stamina = (a.stamina + if running { -5.5 } else if pace == 0.0 { 12.0 } else { 6.0 } * DT).clamp(0.0, 100.0);
        if a.stamina < 15.0 && running {
            pace = life.walk;
        }
        pace *= a.genes.pace() * a.genes.mark.pace() * if sick { 0.7 } else { 1.0 } * if a.grown() { 1.0 } else { 0.88 };
        // A trodden path is easier going than grass, for whoever walks.
        if !running && self.on_path(a.at) {
            pace *= 1.14;
        }
        // A hunter runs its prey down, and one going to drink walks on until water stops it: the place it goes
        // to is in the lake, and it drinks at the shore before it, wherever that is today. The rest stop a
        // little short of their place.
        let reach = if matches!(a.doing, Doing::Hunt | Doing::Drink) { 0.0 } else { 14.0 };
        let mut wish = if far > reach { to / far * pace } else { Vec2::ZERO };
        // At its goal: eat what is there.
        if far <= 26.0 {
            match a.doing {
                Doing::Graze => {
                    let (least, good) = a.genes.bite();
                    if self.graze(Land::cell_of(a.at), life.grazes.0 * a.size() * DT, least) {
                        a.hunger = (a.hunger - life.grazes.1 * good * DT).max(0.0);
                    } else {
                        a.goal = self.pasture(a);
                    }
                }
                Doing::Eat => self.eat(a),
                _ => {}
            }
        }
        // Standing too close to its own, it makes room; not in a chase or a flight, nor at its meat. One that
        // has come to its place takes the place along, or it would be drawn back into the heap.
        let shove = if matches!(a.doing, Doing::Hunt | Doing::Flee | Doing::Eat) { Vec2::ZERO } else { a.push * (life.walk * 0.5) };
        let settled = shove != Vec2::ZERO && far <= 26.0 && matches!(a.doing, Doing::Graze | Doing::Idle | Doing::Rest);
        wish += shove;
        if a.doing == Doing::Hunt && far < 62.0 && self.time >= a.strike_at {
            a.strike_at = self.time + 1.0;
            self.strike(a);
        }
        a.velocity += (wish - a.velocity) * 0.3;
        // Standing, and wishing to: it stays where it is, and its ground need not be asked about.
        if wish == Vec2::ZERO && a.velocity.length_squared() < 1.0 {
            a.velocity = Vec2::ZERO;
            return;
        }
        let next = a.at + a.velocity * DT;
        // On land it goes where land is; in water that rose about it, wherever is open, towards the shore.
        // One that wades would walk on into its water: it drinks at the first of it like the rest.
        let drinks = a.doing == Doing::Drink && a.genes.wades() > 0.0 && self.fresh(next);
        if !drinks && (self.goes(a, next) || (!self.goes(a, a.at) && self.is_open(next))) {
            a.at = next;
            if settled {
                a.goal = next;
            }
            return;
        }
        if a.doing == Doing::Drink && self.fresh(next) {
            a.thirst = (a.thirst - 30.0 * DT).max(0.0);
            // Standing at its water it comes no nearer to the place in the lake, and is not held up.
            (a.velocity, a.held_up) = (Vec2::ZERO, 0.0);
            // Those drinking shoulder to shoulder move along the bank as they drink.
            let along = a.at + shove * DT;
            if shove != Vec2::ZERO && self.goes(a, along) {
                a.at = along;
            }
            return;
        }
        // Water or mist in the way: the nearest turn that is open.
        for turn in [0.7_f32, -0.7, 1.4, -1.4, 2.4, -2.4] {
            wish = Vec2::from_angle(turn).rotate(a.velocity);
            let aside = a.at + wish * DT;
            if self.goes(a, aside) {
                a.at = aside;
                a.velocity = wish;
                return;
            }
        }
        a.velocity = Vec2::ZERO;
        self.give_up(a);
    }

    /// It has come no nearer for long enough, or has no way on at all: what it was going to cannot be reached
    /// from here. It lets it go, and water, meat or prey it keeps from choosing again for a while; one that
    /// grazes eats where it stands.
    fn give_up(&mut self, a: &mut Animal) {
        if matches!(a.doing, Doing::Drink | Doing::Eat | Doing::Hunt) {
            a.shun.push((a.goal, self.time + SHUN));
            if a.shun.len() > 4 {
                a.shun.remove(0);
            }
            if a.doing == Doing::Hunt {
                self.scratch.escaped.extend(a.prey);
                (a.doing, a.prey, a.busy_until) = (Doing::Rest, None, self.time + 10.0);
            } else {
                a.doing = Doing::Idle;
            }
        }
        (a.goal, a.held_up) = (a.at, 0.0);
    }

    fn eat(&mut self, a: &mut Animal) {
        let bite = if a.hunts() || a.genes.gift == Gift::Fanged { 16.0 } else { 5.0 } * DT;
        let Some(body) = self.bodies.iter_mut().find(|b| b.meat > 0.0 && b.at.distance_squared(a.at) < 40.0 * 40.0) else {
            a.doing = Doing::Idle;
            return;
        };
        body.meat -= bite * 1.6;
        a.hunger = (a.hunger - bite).max(0.0);
        if a.hunger <= 0.5 {
            a.doing = Doing::Rest;
        }
    }

    /// A strike at its prey: the weak, the spent and the outnumbered fall soonest.
    fn strike(&mut self, a: &mut Animal) {
        let Some(prey) = a.prey.and_then(|id| self.scratch.by_id.get(&id)).map(|&i| self.scratch.seen[i as usize]) else { return };
        if prey.guarded || prey.at.distance(a.at) > 66.0 {
            return;
        }
        let mut with = 0.0;
        if a.group != 0 {
            self.near(a.at, 320.0, |seen| {
                if seen.group == a.group && seen.id != a.id {
                    with += 0.1;
                }
            });
        }
        // A coat that hides the hunted hides the hunter too, if less.
        let (snow, night) = self.scratch.shade;
        let unseen = 1.0 + 0.3 * (1.0 - a.genes.mark.seen(snow, night));
        // Those that keep together are pulled out of the middle of their own the harder.
        let mut about = 0.0;
        if prey.group != 0 {
            self.near(prey.at, 170.0, |seen| about += f32::from(u8::from(seen.group == prey.group && seen.id != prey.id)));
        }
        let together = 1.0 - (0.02 * about * prey.kin).min(0.3);
        let (nature, size) = (&a.genes.nature, a.genes.size);
        let strength = (0.8 + 0.2 * nature.bold) * (0.8 + 0.2 * size) * (1.04 - 0.04 * nature.diet);
        let odds = (prey.kind.life().caught.max(0.3) * if prey.weak { 1.45 } else { 1.0 } + f32::min(with * nature.kin, 0.36)) * prey.shows * unseen * prey.brittle * strength * together;
        if self.rng.chance(odds) {
            self.scratch.strikes.push((a.id, prey.id));
        } else if prey.kind == Kind::Deer && !prey.weak {
            // Hooves: the bolder the hunter, the nearer it was to them. They hurt, and never kill.
            let hurt = 7.0 * a.genes.nature.bold;
            a.health = (a.health - hurt).max(a.health.min(20.0));
        }
    }
}
