//! What is hidden for a watcher to find: a glade that a long golden age opens, one that shines on winter nights, the
//! patterns in the votes on the weather that call stars or a comet down, two whose gifts meet as a rainbow, and the
//! hundredth young of a line. The news say that something is there and never where; whoever finds it first is named.

use crate::animal::{Animal, Genes};
use crate::fate::{Omen, Turn};
use crate::lives::Moment;
use crate::sky::Sky;
use crate::{Power, World, YEAR};
use island_core::{Ground, Kind, Mark, Sort, Vec2};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// Who comes on winter nights.
pub const SPIRIT: &str = "Лунный Олень";
/// What stands for its name until someone has found it.
const UNKNOWN: &str = "???";
/// How long stars fall, and how long those they fall on are under their spell.
pub const STARS: f64 = 40.0;
const SPELL: f64 = 300.0;
/// Three votes won one after another, that call something down. Each can be had, since a vote leaves out one of the
/// four in turn.
const CALLS_STARS: [Power; 3] = [Power::Rain, Power::Frost, Power::Bloom];
const CALLS_COMET: [Power; 3] = [Power::Drought, Power::Frost, Power::Drought];
/// The golden years that open the glade, how long it stays, and after how long an animal may find it if no viewer has.
const GOLDEN: f32 = 2.4;
const STAYS: f64 = 3.0 * YEAR as f64;
const HIDDEN: f64 = 0.6 * YEAR as f64;
/// How near its middle a viewer has to touch it; the same for the one that shines, and for how long after it is gone:
/// a page shows the world some seconds late.
const TOUCH: f32 = 260.0;
const LATE: f64 = 25.0;
const FINDS: usize = 60;
/// Seconds between one viewer's rain and another's grass for the two to meet.
const GIFTS_MEET: f64 = 60.0;
/// One viewer is named again for the same sort of find only after so long.
const NAMED_AGAIN: f64 = 6.0 * YEAR as f64;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Glade {
    at: Vec2,
    since: f64,
    found: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Guest {
    id: u32,
    until: f64,
    /// Whether it is still here, and whether anyone has found it.
    here: bool,
    found: bool,
}

/// A secret found first by a viewer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Find {
    pub what: Omen,
    pub key: String,
    pub shown: String,
    pub at: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Secrets {
    glade: Option<Glade>,
    guest: Option<Guest>,
    /// The last three votes won.
    won: VecDeque<Power>,
    /// The rain or the grass a viewer sent last: which, who and when.
    gift: Option<(Power, String, f64)>,
    pub finds: VecDeque<Find>,
}

impl Secrets {
    pub(crate) fn on_glade(&self, p: Vec2) -> bool {
        self.glade.as_ref().is_some_and(|glade| glade.at.distance_squared(p) < Sort::Glade.reach().powi(2))
    }

    /// The number of the one that shines, while it is here: no hunter makes it out and no one may keep it.
    pub(crate) fn guest(&self) -> u32 {
        self.guest.as_ref().filter(|guest| guest.here).map_or(0, |guest| guest.id)
    }
}

/// What a viewer who touched something is told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// They are the first.
    pub first: bool,
    pub text: String,
}

impl World {
    /// Once a second.
    pub(crate) fn secrets_step(&mut self) {
        self.keep_glade();
        self.attend_guest();
    }

    /// A golden age long unbroken opens a glade far from the herds. The news say only that it is.
    pub(crate) fn hide_glade(&mut self) -> bool {
        if self.fate.secrets.glade.is_some() || !self.calm_for(GOLDEN) || !self.may(Omen::Glade) {
            return false;
        }
        let mut best: Option<(Vec2, f32)> = None;
        for _ in 0..16 {
            let at = self.anywhere();
            if !matches!(self.ground(at), Ground::Forest | Ground::Meadow) || self.places.sites.iter().any(|site| site.at.distance(at) < 420.0) {
                continue;
            }
            let near = self.scratch.groups.values().map(|group| group.1.distance(at)).fold(f32::MAX, f32::min);
            if best.is_none_or(|(_, far)| near > far) {
                best = Some((at, near));
            }
        }
        let Some((at, _)) = best else { return false };
        self.begin(Omen::Glade, at, None);
        self.fate.secrets.glade = Some(Glade { at, since: self.time, found: false });
        self.stand(Sort::Glade, at);
        self.turn(Turn::GladeOpens);
        true
    }

    /// On the glade the ill get well, the hungry are fed, and the young of those that were there are often unlike any.
    fn keep_glade(&mut self) {
        let Some(glade) = self.fate.secrets.glade.clone() else { return };
        let (time, reach) = (self.time, Sort::Glade.reach());
        // A meteor may have taken it.
        let stands = self.places.sites.iter().any(|site| site.what == Sort::Glade);
        if !stands || self.fate.golden_since.is_none() || time - glade.since > STAYS {
            self.fate.secrets.glade = None;
            self.places.sites.retain(|site| site.what != Sort::Glade);
            self.survey();
            self.turn(Turn::GladeCloses);
            return;
        }
        let mut finder = None;
        for a in self.animals.iter_mut().filter(|a| a.at.distance_squared(glade.at) < reach * reach) {
            a.health = (a.health + 2.0).min(100.0);
            a.hunger = (a.hunger - 1.5).max(0.0);
            a.sick_until = a.sick_until.min(time);
            a.charmed_until = a.charmed_until.max(time + 60.0);
            finder.get_or_insert((a.kind, a.name().to_owned(), a.female));
        }
        if !glade.found && finder.is_some() && time - glade.since > HIDDEN {
            self.glade_found(None, finder);
        }
    }

    fn glade_found(&mut self, by: Option<String>, one: Option<(Kind, String, bool)>) {
        if let Some(glade) = &mut self.fate.secrets.glade {
            glade.found = true;
            let at = glade.at;
            self.turn(Turn::GladeFound { by, one, at });
        }
    }

    /// Now and then on a winter's night one comes that shines, and goes to the herd that is worst off.
    pub(crate) fn spirit(&mut self) -> bool {
        let night = Sky::season(self.time).0 == 3 && Sky::daylight(self.time) < 0.5;
        if !night || self.count(Kind::Deer) < 8 || self.fate.secrets.guest() != 0 || !self.may(Omen::Spirit) {
            return false;
        }
        // Asked every second of the night: it comes in about two winters of three.
        if !self.rng.chance(0.06) {
            return false;
        }
        let from = Vec2::from_angle(self.rng.unit() * std::f32::consts::TAU) * 420.0;
        let at = self.land_near(self.worst_off() + from, 160.0);
        self.begin(Omen::Spirit, at, None);
        let mut genes = Genes::first(&mut self.rng);
        (genes.mark, genes.size, genes.coat) = (Mark::Glowing, 1.2, [1.4; 3]);
        let id = self.spawn(Kind::Deer, at, 400.0, 0, genes, false);
        if let Some(guest) = self.animals.last_mut() {
            SPIRIT.clone_into(&mut guest.tale.title);
        }
        self.fate.secrets.guest = Some(Guest { id, until: self.time + 36.0, here: true, found: false });
        self.look();
        self.turn(Turn::Spirit { id });
        true
    }

    /// The middle of the herd of deer in the worst health.
    fn worst_off(&self) -> Vec2 {
        let herds = self.scratch.groups.iter().filter(|(_, (kind, _, size))| *kind == Kind::Deer && *size >= 4);
        let health = |group: u32, size: u32| self.animals.iter().filter(|a| a.group == group).map(|a| a.health - 0.5 * a.hunger).sum::<f32>() / size as f32;
        herds.map(|(group, (_, middle, size))| (*middle, health(*group, *size))).min_by(|a, b| a.1.total_cmp(&b.1)).map_or_else(|| self.middle(), |(middle, _)| middle)
    }

    /// It walks to the herd, and whoever it passes is mended, and grass comes up in its steps through the snow; with
    /// the light it is gone, and has not died.
    fn attend_guest(&mut self) {
        let Some(guest) = self.fate.secrets.guest.clone() else { return };
        let time = self.time;
        if !guest.here {
            if time > guest.until + LATE {
                self.fate.secrets.guest = None;
            }
            return;
        }
        let Some(index) = self.animals.iter().position(|a| a.id == guest.id && a.health > 0.0) else {
            // A viewer's meteor may still have had it: that is told as the end of any legend.
            self.fate.secrets.guest = None;
            return;
        };
        if time >= guest.until || Sky::daylight(time) > 0.55 {
            self.animals.swap_remove(index);
            if let Some(guest) = &mut self.fate.secrets.guest {
                (guest.here, guest.until) = (false, time);
            }
            self.look();
            self.turn(Turn::SpiritGone { found: guest.found });
            return;
        }
        let at = self.animals[index].at;
        for a in self.animals.iter_mut().filter(|a| a.at.distance(at) < 260.0) {
            if a.id == guest.id {
                (a.hunger, a.thirst, a.health, a.sick_until) = (10.0, 10.0, 100.0, 0.0);
                continue;
            }
            a.health = (a.health + 4.0).min(100.0);
            a.hunger = (a.hunger - 2.0).max(0.0);
            a.sick_until = a.sick_until.min(time);
            if a.past.times(&Moment::Moonlit) == 0 {
                a.past.mark(time, Moment::Moonlit);
            }
        }
        self.enrich(at, 90.0, 0.03);
        let to = self.worst_off();
        self.send(guest.id, to, false, 2.5);
    }

    /// A viewer touches a place of the land, or an animal by its number. If something hidden is there they are told
    /// what it is, and the first of them is told of to everyone.
    pub fn find(&mut self, viewer: &str, shown: &str, id: u32, at: Vec2) -> Option<Found> {
        self.greet(viewer);
        let time = self.time;
        let secrets = &self.fate.secrets;
        let guest = secrets.guest.as_ref().filter(|guest| id != 0 && guest.id == id && (guest.here || time - guest.until < LATE));
        let glade = secrets.glade.as_ref().filter(|glade| at.is_finite() && glade.at.distance(at) < TOUCH);
        let (what, found, text) = match (guest, glade) {
            (Some(guest), _) => (Omen::Spirit, guest.found, "Это Лунный Олень. Он приходит только зимними ночами"),
            (None, Some(glade)) => (Omen::Glade, glade.found, "Это тайная поляна. Здесь никто никого не трогает"),
            (None, None) => return None,
        };
        let known = secrets.finds.iter().any(|find| find.what == what && find.key == viewer && time - find.at < NAMED_AGAIN);
        if found || known {
            return Some(Found { first: false, text: text.to_owned() });
        }
        let secrets = &mut self.fate.secrets;
        secrets.finds.push_back(Find { what, key: viewer.to_owned(), shown: shown.to_owned(), at: time });
        if secrets.finds.len() > FINDS {
            secrets.finds.pop_front();
        }
        if what == Omen::Glade {
            self.glade_found(Some(shown.to_owned()), None);
        } else {
            if let Some(guest) = &mut self.fate.secrets.guest {
                guest.found = true;
            }
            self.turn(Turn::SpiritFound { id, by: shown.to_owned() });
        }
        self.note_omen(what, at, Some(shown.to_owned()));
        Some(Found { first: true, text: format!("Находка твоя! {text}") })
    }

    /// A vote on the weather is won. Three in a row may be a pattern.
    pub(crate) fn vote_won(&mut self, power: Power) {
        let won = &mut self.fate.secrets.won;
        won.push_back(power);
        if won.len() > 3 {
            won.pop_front();
        }
        let (stars, comet) = (won.iter().eq(&CALLS_STARS), won.iter().eq(&CALLS_COMET));
        if !stars && !comet {
            return;
        }
        won.clear();
        if !(comet && self.comet(true)) && self.may(Omen::Stars) {
            self.star_rain();
        }
    }

    /// Stars fall, and a mother of every kind on whom one falls will bear young unlike any.
    fn star_rain(&mut self) {
        let (time, at) = (self.time, self.largest_herd());
        self.begin(Omen::Stars, at, None);
        self.fate.stars_until = time + STARS;
        for kind in Kind::ALL {
            let mothers: Vec<usize> = self.animals.iter().enumerate().filter(|(_, a)| a.kind == kind && a.female && a.grown() && !a.old()).map(|(index, _)| index).collect();
            if mothers.is_empty() {
                continue;
            }
            let index = mothers[self.rng.below(mothers.len())];
            let mother = &mut self.animals[index];
            mother.charmed_until = time + SPELL;
            let id = mother.id;
            if (self.count(kind) as f32) < self.room(kind) {
                self.births.push((id, 1));
            }
        }
        self.turn(Turn::Stars { at });
    }

    /// One viewer's rain and another's grass within a minute of each other are a rainbow of the two.
    pub(crate) fn two_make_a_rainbow(&mut self, power: Power, by: &str) {
        let time = self.time;
        let last = self.fate.secrets.gift.replace((power, by.to_owned(), time));
        let Some((before, who, _)) = last.filter(|(before, who, at)| *before != power && who != by && time - at <= GIFTS_MEET) else { return };
        if self.fate.off.contains(&Omen::Rainbow) {
            return;
        }
        self.fate.secrets.gift = None;
        self.rainbow(Some(if before == Power::Rain { (who, by.to_owned()) } else { (by.to_owned(), who) }));
    }

    /// Young were born to these parents, numbered from `first`: whether one of them is the hundredth of a keeper's
    /// line. It is golden, unless it was born with a mark of its own.
    pub(crate) fn count_births(&mut self, parents: [u32; 2], first: u32) {
        let mut hundredth = None;
        for a in parents.into_iter().filter_map(|id| self.who(id)) {
            for (key, shown) in a.ward.iter().chain(&a.co_keepers) {
                let Some(line) = self.lines.get(key).filter(|line| !line.sleeps(self.time)) else { continue };
                // Told by the hundreds told already and not by this birth alone: an heir that has young of its own
                // may bring the line past a hundred with no birth.
                let hundreds = (line.young + u32::from(a.past.young)) / 100;
                if hundreds > line.hundreds {
                    hundredth = Some((hundreds, key.clone(), shown.clone()));
                }
            }
        }
        let Some((hundreds, key, shown)) = hundredth.filter(|_| self.may(Omen::Hundredth)) else { return };
        let Some(child) = self.animals.last_mut().filter(|a| a.id >= first) else { return };
        if let Some(line) = self.lines.get_mut(&key) {
            line.hundreds = hundreds;
        }
        if child.genes.mark == Mark::Plain {
            child.genes.mark = Mark::Golden;
        }
        child.tale.first = true;
        child.past.mark(self.time, Moment::Hundredth);
        let (id, name, at) = (child.id, child.name().to_owned(), child.at);
        self.begin(Omen::Hundredth, at, Some(shown.clone()));
        self.write_name(id, 40.0);
        self.turn(Turn::Hundredth { id, name, count: 100 * hundreds, key, shown });
    }

    /// Whether an animal is one of the world's own: the one that shines is no one's to keep.
    pub(crate) fn passing(&self, a: &Animal) -> bool {
        let guest = self.fate.secrets.guest();
        guest != 0 && guest == a.id
    }

    /// Whether it is the one that shines and no viewer has found out who that is.
    pub(crate) fn riddle(&self, a: &Animal) -> bool {
        self.passing(a) && self.fate.secrets.guest.as_ref().is_some_and(|guest| !guest.found)
    }

    /// An animal's name as viewers are told it: a riddle has none until it is answered.
    #[must_use]
    pub fn shown_name<'a>(&self, a: &'a Animal) -> &'a str {
        if self.riddle(a) { UNKNOWN } else { a.name() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Event, Stage, DT, SEASON};

    fn turns(world: &mut World, seconds: f64) -> Vec<Turn> {
        let mut turns = Vec::new();
        for _ in 0..(seconds / f64::from(DT)).round() as u32 {
            world.step();
            turns.extend(world.events.drain(..).filter_map(|event| if let Event::Turn(turn) = event { Some(turn) } else { None }));
        }
        turns
    }

    #[test]
    fn a_long_golden_age_opens_a_glade_that_the_first_to_touch_it_is_named_for() {
        let mut world = World::new(7, 1);
        (world.stage, world.mood, world.time) = (Stage::Golden, 95.0, 5.0 * f64::from(YEAR));
        world.fate.golden_since = Some(world.time - f64::from(YEAR / 2.0));
        assert!(!world.hide_glade(), "half a year of gold is not enough");
        world.fate.golden_since = Some(1.0);
        assert!(world.hide_glade() && !world.hide_glade());
        let at = world.fate.secrets.glade.as_ref().expect("a glade").at;
        assert!(world.at_peace(at) && world.places.sites.iter().any(|site| site.what == Sort::Glade));
        assert!(!world.events.iter().any(|event| matches!(event, Event::Arose { .. })), "nobody is told where");
        world.events.clear();
        assert_eq!(world.find("tg:1", "Аня", 0, at + Vec2::new(900.0, 0.0)), None);
        assert_eq!(world.find("tg:1", "Аня", 0, Vec2::splat(f32::NAN)), None);
        assert!(world.find("tg:1", "Аня", 0, at).is_some_and(|found| found.first));
        assert!(world.find("tg:2", "Боря", 0, at).is_some_and(|found| !found.first));
        assert!(matches!(&world.events[..], [Event::Turn(Turn::GladeFound { by: Some(by), .. })] if by == "Аня"), "{:?}", world.events);
        // The ill who come there get well.
        let time = world.time;
        let ill = &mut world.animals[0];
        (ill.at, ill.goal, ill.sick_until, ill.health) = (at, at, time + 50.0, 40.0);
        let id = ill.id;
        world.look();
        world.keep_glade();
        assert!(world.who(id).is_some_and(|a| a.sick_until <= time && a.health > 41.0 && a.charmed_until > time));
        // It goes with the golden age.
        world.fate.golden_since = None;
        world.events.clear();
        world.keep_glade();
        assert!(world.fate.secrets.glade.is_none() && !world.places.sites.iter().any(|site| site.what == Sort::Glade) && !world.at_peace(at));
        // The same viewer is not named for the next one, and another may be.
        world.fate.secrets.glade = Some(Glade { at, since: time, found: false });
        assert!(world.find("tg:1", "Аня", 0, at).is_some_and(|found| !found.first));
        assert!(world.find("tg:2", "Боря", 0, at).is_some_and(|found| found.first));
    }

    #[test]
    fn one_that_shines_comes_on_a_winters_night_mends_the_herd_and_is_gone_by_day() {
        let mut world = World::new(7, 1);
        world.time = 3.5 * f64::from(SEASON) - 14.0;
        world.season = 3;
        world.fate.off.insert(Omen::Moon);
        let before = world.animals.len();
        assert!((0..300).any(|_| world.spirit()));
        let id = world.fate.secrets.guest();
        let guest = world.who(id).expect("it is here").clone();
        assert_eq!((guest.name(), world.aura(&guest), world.may_take(&guest)), (SPIRIT, Mark::Glowing.aura(), false));
        assert!(!world.adopt("tg:1", "Аня", id));
        let told = |world: &World| (world.shown_name(&guest).to_owned(), world.noted(&guest), world.life(id).expect("a life").name);
        assert_eq!(told(&world), (UNKNOWN.to_owned(), false, UNKNOWN.to_owned()), "a riddle");
        assert!(world.find("tg:1", "Аня", id, Vec2::splat(f32::NAN)).is_some_and(|found| found.first));
        assert_eq!(told(&world), (SPIRIT.to_owned(), true, SPIRIT.to_owned()), "answered");
        let told = turns(&mut world, 40.0);
        assert!(told.iter().any(|turn| matches!(turn, Turn::SpiritGone { found: true })), "{told:?}");
        assert!(world.who(id).is_none() && world.fate.secrets.guest() == 0 && world.animals.len() + 12 > before);
        // Touched on a picture some seconds old it is still known, and later it is not.
        world.fate.secrets.guest = Some(Guest { id, until: world.time - 5.0, here: false, found: true });
        assert!(world.find("tg:2", "Боря", id, Vec2::ZERO).is_some());
        turns(&mut world, 30.0);
        assert!(world.find("tg:2", "Боря", id, Vec2::ZERO).is_none());
        world.time += f64::from(SEASON);
        world.fate = crate::fate::Fate::default();
        assert!(!(0..300).any(|_| world.spirit()), "only in winter");
    }

    #[test]
    fn three_votes_in_a_pattern_call_stars_or_a_comet() {
        let mut world = World::new(7, 1);
        for power in [Power::Rain, Power::Rain, Power::Frost] {
            world.vote_won(power);
        }
        assert!(world.events.is_empty());
        world.vote_won(Power::Bloom);
        assert!(matches!(world.events[..], [Event::Turn(Turn::Stars { .. })]), "{:?}", world.events);
        assert!(world.births.len() >= 4 && world.animals.iter().filter(|a| a.charmed_until > world.time).count() == 5);
        world.events.clear();
        CALLS_COMET.into_iter().for_each(|power| world.vote_won(power));
        assert!(matches!(world.events[..], [Event::Turn(Turn::Comet { called: true, .. })]), "{:?}", world.events);
        // Each pattern can be voted for: a vote offers three of the four, leaving out the one before its first.
        let offered = |round: usize| (0..3).map(move |n| [Power::Rain, Power::Bloom, Power::Drought, Power::Frost][(round + n) % 4]);
        for pattern in [CALLS_STARS, CALLS_COMET] {
            assert!((0..4).any(|round| pattern.iter().enumerate().all(|(n, power)| offered(round + n).any(|on| on == *power))), "{pattern:?}");
        }
    }

    #[test]
    fn one_viewers_rain_and_anothers_grass_are_a_rainbow() {
        let mut world = World::new(7, 1);
        let bows = |world: &World| world.events.iter().filter_map(|event| if let Event::Turn(Turn::Rainbow { by, .. }) = event { by.clone() } else { None }).collect::<Vec<_>>();
        world.cast(Power::Bloom, None, "Олег", Vec2::ZERO).expect("grass");
        world.cast(Power::Rain, None, "Олег", Vec2::ZERO).expect("rain");
        assert!(bows(&world).is_empty(), "it takes two");
        world.cast(Power::Bloom, None, "Аня", Vec2::ZERO).expect("grass");
        assert_eq!(bows(&world), [("Олег".to_owned(), "Аня".to_owned())]);
        world.cast(Power::Rain, None, "Олег", Vec2::ZERO).expect("rain");
        world.time += GIFTS_MEET + 1.0;
        world.cast(Power::Bloom, None, "Аня", Vec2::ZERO).expect("grass");
        assert_eq!(bows(&world).len(), 1, "too long after");
    }

    #[test]
    fn the_hundredth_young_of_a_line_is_golden_and_told_of_to_its_keeper() {
        let mut world = World::new(7, 1);
        let mother = world.animals.iter().find(|a| a.kind == Kind::Hare && a.female).expect("a hare").id;
        assert!(world.adopt("tg:1", "Аня", mother));
        world.lines.get_mut("tg:1").expect("a line").young = 97;
        world.events.clear();
        world.births = vec![(mother, 2)];
        world.settle_births();
        world.look();
        assert!(!world.events.iter().any(|event| matches!(event, Event::Turn(_))), "ninety-nine");
        world.births = vec![(mother, 2)];
        world.settle_births();
        let told = world.events.iter().find_map(|event| if let Event::Turn(Turn::Hundredth { id, count: 100, key, .. }) = event { Some((*id, key.clone())) } else { None });
        let (id, key) = told.expect("the hundredth");
        let child = world.animals.iter().find(|a| a.id == id).expect("it lives");
        assert!(key == "tg:1" && child.genes.mark != Mark::Plain && child.past.times(&Moment::Hundredth) == 1);
    }

    #[test]
    fn a_hundred_passed_by_an_heir_with_young_is_told_at_the_next_birth_and_once() {
        let mut world = World::new(7, 1);
        let mother = world.animals.iter().find(|a| a.kind == Kind::Hare && a.female).expect("a hare").id;
        assert!(world.adopt("tg:1", "Аня", mother));
        // The one before her had ninety-eight, and she comes to the line with four of her own.
        world.lines.get_mut("tg:1").expect("a line").young = 98;
        world.who_mut(mother).expect("the heir").past.young = 4;
        for told in [1, 0] {
            world.events.clear();
            world.births = vec![(mother, 1)];
            world.settle_births();
            world.look();
            assert_eq!(world.events.iter().filter(|event| matches!(event, Event::Turn(Turn::Hundredth { count: 100, .. }))).count(), told);
        }
    }
}
