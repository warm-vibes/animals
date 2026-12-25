//! One animal: what it needs, what it decides a few times a second, how it moves.

use crate::{Event, World, DT, STUBBLE};
use island_core::kinds::Company;
use island_core::{names, Ground, Kind, Land, Rng, Vec2};
use serde::{Deserialize, Serialize};

/// Ticks between an animal's decisions; each decides on its own tick.
const THINK: u64 = 5;
const CHASE_AT_MOST: f64 = 30.0;
/// A hunter walks up on its prey to this near before it runs.
const STALK: f32 = 175.0;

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
}

impl Genes {
    pub fn first(rng: &mut Rng) -> Self {
        let mut one = || rng.about(1.0, 0.08);
        Self { speed: one(), sense: one(), thrift: one(), size: one(), coat: [one(), one(), one()] }
    }

    pub fn child(a: &Self, b: &Self, rng: &mut Rng) -> Self {
        let mut mixed = |x: f32, y: f32, low: f32, high: f32| (rng.about((x + y) / 2.0, 0.07)).clamp(low, high);
        Self {
            speed: mixed(a.speed, b.speed, 0.7, 1.4),
            sense: mixed(a.sense, b.sense, 0.7, 1.4),
            thrift: mixed(a.thrift, b.thrift, 0.7, 1.4),
            size: mixed(a.size, b.size, 0.7, 1.4),
            coat: [0, 1, 2].map(|c| mixed(a.coat[c], b.coat[c], 0.55, 1.45)),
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
    busy_until: f64,
    strike_at: f64,
    pub sick_until: f64,
    pub immune_until: f64,
    /// The viewer who cares for it: their key and the name they show.
    pub ward: Option<(String, String)>,
    pub cause: Cause,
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
        }
    }

    #[must_use]
    pub fn name(&self) -> &'static str {
        names::name(self.kind, self.female, self.id)
    }

    #[must_use]
    pub fn grown(&self) -> bool {
        self.age >= self.kind.life().grown_at
    }

    /// Its size against a grown one of its kind: the young small, the old a little heavier.
    #[must_use]
    pub fn size(&self) -> f32 {
        let life = self.kind.life();
        let by_age = if self.age < life.grown_at {
            0.62 + 0.38 * self.age / life.grown_at
        } else if self.age > life.old_at {
            1.06
        } else {
            1.0
        };
        by_age * self.genes.size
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
    pub(crate) fn act(&mut self, a: &mut Animal) {
        if a.health <= 0.0 {
            return;   // struck down between ticks: the dead do not mend
        }
        let life = a.kind.life();
        let rates = self.sky.rates(self.time);
        let sick = a.sick_until > self.time;
        a.age += DT;
        a.breed_in -= DT;
        let resting = if a.doing == Doing::Rest { 0.6 } else { 1.0 };
        a.hunger = (a.hunger + life.hunger * rates.metabolism * a.genes.thrift * resting * DT).min(100.0);
        a.thirst = (a.thirst + life.thirst * rates.thirst * DT).min(100.0);
        if a.hunger >= 100.0 {
            a.harm(1.4 * DT, if rates.metabolism > 1.5 { Cause::Cold } else { Cause::Hunger });
        }
        if a.thirst >= 100.0 {
            a.harm(4.0 * DT, Cause::Thirst);
        }
        if sick {
            a.harm(1.6 * DT, Cause::Sickness);
        }
        if self.fires.contains_key(&Land::cell_of(a.at)) {
            a.harm(34.0 * DT, Cause::Fire);
        }
        if a.hunger < 60.0 && a.thirst < 60.0 && !sick {
            a.health = (a.health + DT).min(100.0);
        }
        if a.age > life.dies_by || (a.age > life.old_at && self.rng.chance(0.004 * DT)) {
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

    /// What frightens it, if anything near does: a hunter of its kind, or fire.
    fn fright(&self, a: &Animal) -> Option<Vec2> {
        let cell = Land::cell_of(a.at);
        for (dx, dy) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1), (2, 0), (-2, 0), (0, 2), (0, -2), (1, 1), (-1, -1), (1, -1), (-1, 1)] {
            let near = (cell.0 + dx, cell.1 + dy);
            if self.fires.contains_key(&near) {
                return Some(Land::middle_of(near));
            }
        }
        if a.hunts() {
            return None;
        }
        let mut nearest: Option<(Vec2, f32)> = None;
        self.near(a.at, a.kind.life().sight * a.genes.sense, |seen| {
            let noticed = seen.running || seen.at.distance_squared(a.at) < (a.kind.life().sight * 0.5).powi(2);
            let hunted = seen.kind.life().prey.contains(&a.kind) || (seen.kind == Kind::Fox && a.kind == Kind::Deer && !a.grown());
            if noticed && hunted {
                let far = seen.at.distance_squared(a.at);
                if nearest.is_none_or(|(_, n)| far < n) {
                    nearest = Some((seen.at, far));
                }
            }
        });
        nearest.map(|(at, _)| at)
    }

    fn think(&mut self, a: &mut Animal) {
        let life = a.kind.life();
        let time = self.time;
        if let Some(from) = self.fright(a) {
            let away = (a.at - from).normalize_or(Vec2::X);
            (a.doing, a.goal, a.prey, a.busy_until) = (Doing::Flee, a.at + away * 520.0, None, time + 2.5);
            return;
        }
        if a.doing == Doing::Flee && time < a.busy_until {
            return;
        }
        if (a.thirst > 62.0 || (a.doing == Doing::Drink && a.thirst > 8.0))
            && let Some(spot) = self.water_near(a.at)
        {
            (a.doing, a.goal, a.prey) = (Doing::Drink, spot, None);
            return;
        }
        if a.hunts() {
            if self.think_of_meat(a) {
                return;
            }
        } else if a.hunger > 30.0 || (a.doing == Doing::Graze && a.hunger > 6.0) {
            if a.kind == Kind::Grouse
                && a.hunger > 40.0
                && let Some(body) = self.body_near(a.at, 600.0)
            {
                (a.doing, a.goal) = (Doing::Eat, body);
                return;
            }
            if self.grass_at(Land::cell_of(a.at)) <= STUBBLE + 0.04 || a.doing != Doing::Graze {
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
        // With nothing pressing: back to its own, or a stroll.
        a.doing = Doing::Idle;
        if life.company != Company::Alone
            && let Some(&(_, middle, _)) = self.scratch.groups.get(&a.group)
            && middle.distance(a.at) > 240.0
        {
            a.goal = middle;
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
            && let Some(body) = self.body_near(a.at, if a.hunger > 55.0 { 1700.0 } else { 700.0 })
        {
            (a.doing, a.goal, a.prey) = (Doing::Eat, body, None);
            return true;
        }
        if a.hunger < 38.0 {
            return false;
        }
        if a.doing == Doing::Hunt {
            let prey = a.prey.and_then(|id| self.scratch.by_id.get(&id)).map(|&i| self.scratch.seen[i as usize]);
            match prey {
                Some(p) if time - a.chase_from < CHASE_AT_MOST && p.at.distance(a.at) < life.sight * 1.5 => {
                    a.goal = p.at;
                    return true;
                }
                _ => {
                    (a.doing, a.prey, a.busy_until) = (Doing::Rest, None, time + 10.0);
                    return true;
                }
            }
        }
        if time < a.busy_until || a.stamina < 45.0 {
            return false;
        }
        let mut choice: Option<(u32, Vec2, f32)> = self
            .scratch
            .hunts
            .get(&a.group)
            .and_then(|id| self.scratch.by_id.get(id))
            .map(|&i| self.scratch.seen[i as usize])
            .filter(|p| p.at.distance(a.at) < life.sight * 1.4)
            .map(|p| (p.id, p.at, 0.0));
        if choice.is_none() {
            self.near(a.at, life.sight * a.genes.sense, |seen| {
                let fawn = a.kind == Kind::Fox && seen.kind == Kind::Deer && seen.weak;
                if life.prey.contains(&seen.kind) || fawn {
                    let far = seen.at.distance(a.at) * if seen.weak { 0.6 } else { 1.0 };
                    if choice.is_none_or(|(_, _, c)| far < c) {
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

    fn body_near(&self, p: Vec2, reach: f32) -> Option<Vec2> {
        self.bodies
            .iter()
            .filter(|b| b.meat > 4.0 && b.at.distance_squared(p) < reach * reach)
            .min_by(|x, y| x.at.distance_squared(p).total_cmp(&y.at.distance_squared(p)))
            .map(|b| b.at)
    }

    /// The best grass of a few places about: the fullest sward for the walk it takes.
    fn pasture(&mut self, a: &Animal) -> Vec2 {
        let mut best = (a.at, self.grass_at(Land::cell_of(a.at)) - STUBBLE);
        for _ in 0..7 {
            let p = a.at + Vec2::new(self.rng.between(-1.0, 1.0), self.rng.between(-1.0, 1.0)) * 520.0;
            if self.walkable(p) {
                let worth = (self.grass_at(Land::cell_of(p)) - STUBBLE) / (1.0 + p.distance(a.at) / 400.0);
                if worth > best.1 {
                    best = (p, worth);
                }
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
        if !self.rng.chance(0.25 * room.max(0.0) * rates.births) {
            return;
        }
        let mut mate = false;
        // Those who live alone find each other from far off; a herd has its males in it.
        let reach = if life.company == Company::Alone { 2600.0 } else { 900.0 };
        self.near(a.at, reach, |seen| mate |= seen.kind == a.kind && seen.grown_male);
        if !mate {
            return;
        }
        let young = (self.rng.about(life.litter.0, 1.2).round().max(1.0) as usize).min(life.litter.1);
        a.breed_in = life.breeds_every * self.rng.between(0.8, 1.25);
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
        pace *= a.genes.speed * if sick { 0.7 } else { 1.0 } * if a.grown() { 1.0 } else { 0.88 };
        let reach = if a.doing == Doing::Hunt { 0.0 } else { 14.0 };
        let mut wish = if far > reach { to / far * pace } else { Vec2::ZERO };
        // At its goal: eat what is there.
        if far <= 26.0 {
            match a.doing {
                Doing::Graze => {
                    if self.graze(Land::cell_of(a.at), life.grazes.0 * a.size() * DT) {
                        a.hunger = (a.hunger - life.grazes.1 * DT).max(0.0);
                    } else {
                        a.goal = self.pasture(a);
                    }
                }
                Doing::Eat => self.eat(a),
                // Come all the way and no water: it dried on the way. Another is looked for at the next thought.
                Doing::Drink => a.doing = Doing::Idle,
                _ => {}
            }
        }
        if a.doing == Doing::Hunt && far < 62.0 && self.time >= a.strike_at {
            a.strike_at = self.time + 1.0;
            self.strike(a);
        }
        a.velocity += (wish - a.velocity) * 0.3;
        let next = a.at + a.velocity * DT;
        // In water that rose about it, or on land: it may go wherever is open.
        if self.walkable(next) || (!self.walkable(a.at) && self.open.contains(&Land::sector_of(next))) {
            a.at = next;
            return;
        }
        if a.doing == Doing::Drink && self.ground(next) == Ground::Lake {
            a.thirst = (a.thirst - 30.0 * DT).max(0.0);
            a.velocity = Vec2::ZERO;
            return;
        }
        // Water or mist in the way: the nearest turn that is open.
        for turn in [0.7_f32, -0.7, 1.4, -1.4, 2.4, -2.4] {
            wish = Vec2::from_angle(turn).rotate(a.velocity);
            let aside = a.at + wish * DT;
            if self.walkable(aside) {
                a.at = aside;
                a.velocity = wish;
                return;
            }
        }
        a.velocity = Vec2::ZERO;
        if matches!(a.doing, Doing::Idle | Doing::Roam | Doing::Flee) {
            a.goal = a.at;
        }
    }

    fn eat(&mut self, a: &mut Animal) {
        let bite = if a.hunts() { 16.0 } else { 5.0 } * DT;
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
    fn strike(&mut self, a: &Animal) {
        let Some(prey) = a.prey.and_then(|id| self.scratch.by_id.get(&id)).map(|&i| self.scratch.seen[i as usize]) else { return };
        if prey.at.distance(a.at) > 66.0 {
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
        let odds = prey.kind.life().caught.max(0.3) * if prey.weak { 1.45 } else { 1.0 } + f32::min(with, 0.3);
        if self.rng.chance(odds) {
            self.scratch.strikes.push((a.id, prey.id));
        }
    }
}
