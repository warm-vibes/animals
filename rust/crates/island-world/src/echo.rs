//! What viewers do comes back: a herd mended again and again grows tame and bold and hands that on to its young, a
//! kind that is cheered for has more young, one that ills are sent upon grows wary, and land burnt again and again has
//! a wood come up on it that fire only feeds.

use crate::animal::Animal;
use crate::fate::{Omen, Turn};
use crate::{Power, World, NATURE, VOTE, YEAR};
use island_core::{Kind, Sort, Vec2};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// The side of the squares fires are counted in, how many of them bring up an emberwood, how long it is waited after
/// the last, and after how many years a fire is forgotten.
const TILE: f32 = 480.0;
const FIRES: u8 = 3;
const COOLS: f64 = 90.0;
const FORGOTTEN: f64 = 15.0 * YEAR as f64;
/// So many healings that came in time, and a herd is tame; how much bolder it is, and what its young have of that by
/// birth.
const TAME: f32 = 1.9;
const BOLD: f32 = 1.35;
const BORN_BOLD: f32 = 0.06;
/// What a round of cheers won and an ill sent upon a kind add to how it is held, of 1 at most either way; past the
/// first of the next two it is told of, and under the second it may be told of anew.
const CHEERED: f32 = 0.4;
const STRUCK: f32 = 0.34;
const KNOWN: f32 = 0.6;
const FORGIVEN: f32 = 0.3;
/// How many more young the best loved kind has, and how much sooner the most wronged takes fright.
const FRUITFUL: f32 = 0.18;
const WARY: f32 = 0.35;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Echo {
    /// How often of late viewers have mended each herd or pack in need, and those that have grown tame of it.
    care: BTreeMap<u32, f32>,
    tame: BTreeSet<u32>,
    /// How viewers hold each kind: 1 loved, -1 wronged; and which of the two is known of it.
    regard: BTreeMap<Kind, f32>,
    known: BTreeMap<Kind, i8>,
    /// How many fires have been over each square of the land, and when the last was.
    scars: BTreeMap<(i32, i32), (u8, f64)>,
}

impl Echo {
    /// How near one lets danger come for what viewers have done to its herd and its kind, of the usual.
    pub(crate) fn boldness(&self, group: u32, kind: Kind) -> f32 {
        let tame = if self.tame.contains(&group) { BOLD } else { 1.0 };
        let wronged = self.regard.get(&kind).map_or(0.0, |held| (-held).max(0.0));
        tame / (1.0 + WARY * wronged)
    }

    /// How readily a kind bears young, of the usual.
    pub(crate) fn fruitful(&self, kind: Kind) -> f32 {
        1.0 + FRUITFUL * self.regard.get(&kind).map_or(0.0, |held| held.max(0.0))
    }

    /// What a mother of a tame herd adds to the boldness of her young.
    pub(crate) fn born_bold(&self, group: u32) -> f32 {
        if group != 0 && self.tame.contains(&group) { BORN_BOLD } else { 0.0 }
    }

    /// A herd has a new leader: a stranger has not learnt to trust as the old one had.
    pub(crate) fn passes(&mut self, group: u32, own: bool) {
        if !own && let Some(care) = self.care.get_mut(&group) {
            *care *= 0.5;
        }
    }

    fn hold(&mut self, kind: Kind, by: f32) {
        let held = self.regard.entry(kind).or_default();
        *held = (*held + by).clamp(-1.0, 1.0);
    }
}

impl World {
    /// The most viewers have cheered for a kind.
    pub(crate) fn cheered(&mut self, kind: Kind) {
        self.fate.echo.hold(kind, CHEERED);
    }

    /// Before a healing is carried out: the herds that need it, by those of them it is for, will remember it.
    pub(crate) fn mended(&mut self, by: &str, whom: impl Fn(&Animal) -> bool) {
        if by == NATURE || by == VOTE {
            return;
        }
        let mut needy: BTreeMap<u32, (u32, u32)> = BTreeMap::new();
        for a in self.animals.iter().filter(|a| a.group != 0) {
            let (need, all) = needy.entry(a.group).or_default();
            *need += u32::from(whom(a) && a.in_need(self.time));
            *all += 1;
        }
        for (group, _) in needy.into_iter().filter(|(_, (need, all))| *all >= 3 && *need >= 2) {
            *self.fate.echo.care.entry(group).or_default() += 1.0;
        }
    }

    /// A viewer's power has been carried out and told of, and everyone is still counted as before it.
    pub(crate) fn answered(&mut self, power: Power, kind: Option<Kind>, by: &str, at: Vec2) {
        if by == NATURE || by == VOTE {
            return;
        }
        match (power, kind) {
            (Power::Plague, Some(kind)) => self.fate.echo.hold(kind, -STRUCK),
            (Power::Wolves, _) => self.fate.echo.hold(Kind::Deer, -STRUCK),
            (Power::Ark | Power::Litter, Some(kind)) if self.count(kind) <= 1 && self.may(Omen::Saviour) => {
                self.begin(Omen::Saviour, at, Some(by.to_owned()));
                self.turn(Turn::Saviour { kind, by: by.to_owned(), at });
            }
            (Power::Rain | Power::Bloom, _) => self.two_make_a_rainbow(power, by),
            _ => {}
        }
    }

    /// Every five seconds: what is done is slowly forgotten, and what has been done enough comes to something.
    pub(crate) fn echo_step(&mut self) {
        let time = self.time;
        let fades = |years: f32| 0.5_f32.powf(5.0 / (years * YEAR));
        let (care_fades, regard_fades) = (fades(2.0), fades(1.5));
        let groups = &self.scratch.groups;
        let echo = &mut self.fate.echo;
        echo.care.retain(|group, care| {
            *care *= care_fades;
            *care > 0.1 && groups.contains_key(group)
        });
        echo.regard.retain(|_, held| {
            *held *= regard_fades;
            held.abs() > 0.02
        });
        let care = &echo.care;
        echo.tame.retain(|group| care.contains_key(group));
        let regard = &echo.regard;
        echo.known.retain(|kind, _| regard.get(kind).is_some_and(|held| held.abs() > FORGIVEN));
        echo.scars.retain(|_, (_, last)| time - *last < FORGOTTEN);

        let tame = echo.care.iter().find(|(group, care)| **care >= TAME && !echo.tame.contains(group)).map(|(group, _)| *group);
        let held = echo.regard.iter().find(|(kind, held)| held.abs() >= KNOWN && echo.known.get(kind) != Some(&(held.signum() as i8))).map(|(kind, held)| (*kind, held.signum() as i8));
        if let Some(group) = tame.filter(|_| self.may(Omen::Tame)) {
            self.grows_tame(group);
        }
        if let Some((kind, way)) = held {
            let omen = if way > 0 { Omen::Loved } else { Omen::Cursed };
            let one = self.animals.iter().find(|a| a.kind == kind && a.grown()).map(|a| (a.id, a.at));
            if let Some((id, at)) = one.filter(|_| self.may(omen)) {
                self.fate.echo.known.insert(kind, way);
                self.begin(omen, at, None);
                self.turn(if way > 0 { Turn::Loved { id, kind } } else { Turn::Cursed { id, kind } });
            }
        }
        self.emberwoods();
    }

    fn grows_tame(&mut self, group: u32) {
        let first = self.animals.iter().filter(|a| a.group == group && a.grown()).max_by(|a, b| a.age.total_cmp(&b.age)).map(|a| (a.id, a.kind, a.name().to_owned(), a.at));
        let Some((id, kind, name, at)) = first else { return };
        self.fate.echo.tame.insert(group);
        self.begin(Omen::Tame, at, None);
        self.write_name(id, 30.0);
        self.turn(Turn::Tame { id, name, pack: kind == Kind::Wolf });
    }

    /// A cell has burnt out: one more fire over its square, unless it is the same one.
    pub(crate) fn scar(&mut self, at: Vec2) {
        let time = self.time;
        let tile = ((at.x / TILE).floor() as i32, (at.y / TILE).floor() as i32);
        let (times, last) = self.fate.echo.scars.entry(tile).or_insert((0, f64::MIN));
        if time - *last > COOLS {
            *times = times.saturating_add(1);
        }
        *last = time;
    }

    /// Where fire has been often enough, and is over, an emberwood comes up.
    fn emberwoods(&mut self) {
        let time = self.time;
        let ready: Vec<(i32, i32)> = self.fate.echo.scars.iter().filter(|(_, (times, last))| *times >= FIRES && time - last > COOLS).map(|(tile, _)| *tile).collect();
        for tile in ready {
            self.fate.echo.scars.remove(&tile);
            let middle = (Vec2::new(tile.0 as f32, tile.1 as f32) + 0.5) * TILE;
            let few = self.places.sites.iter().filter(|site| site.what == Sort::Emberwood).count() < 4;
            let apart = !self.places.sites.iter().any(|site| site.what == Sort::Emberwood && site.at.distance(middle) < 900.0);
            if let Some(at) = self.nearest_land(middle, 300.0).filter(|_| few && apart) {
                self.raise(Sort::Emberwood, at, 0.15, None);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Event, DT};

    fn turns(world: &mut World, seconds: f32) -> Vec<Turn> {
        let mut turns = Vec::new();
        for _ in 0..(seconds / DT) as u32 {
            world.step();
            turns.extend(world.events.drain(..).filter_map(|event| if let Event::Turn(turn) = event { Some(turn) } else { None }));
        }
        turns
    }

    #[test]
    fn a_herd_mended_again_and_again_grows_tame_and_its_young_are_bolder() {
        let mut world = World::new(21, 1);
        let herd = world.scratch.groups.iter().find(|(_, (kind, ..))| *kind == Kind::Deer).map(|(group, _)| *group).expect("a herd");
        for round in 0..2 {
            for a in world.animals.iter_mut().filter(|a| a.group == herd) {
                a.health = 30.0;
            }
            assert_eq!(world.fate.echo.boldness(herd, Kind::Deer), 1.0, "round {round}");
            world.cast(Power::Heal, None, "Аня", Vec2::ZERO).expect("a healing");
        }
        // One that nobody needed is not remembered, nor is one the elements sent.
        world.cast(Power::Heal, None, "Аня", Vec2::ZERO).expect("a healing");
        assert_eq!(world.fate.echo.care.get(&herd), Some(&2.0));
        let told = turns(&mut world, 6.0);
        assert!(told.iter().any(|turn| matches!(turn, Turn::Tame { pack: false, .. })), "{told:?}");
        assert_eq!(world.fate.echo.boldness(herd, Kind::Deer), BOLD);
        assert!(world.fate.echo.born_bold(herd) > 0.0 && world.fate.echo.born_bold(0) == 0.0);
        // A stranger at its head, and years without a viewer: it is as the others.
        world.fate.echo.passes(herd, false);
        world.fate.echo.care.insert(herd, 0.09);
        turns(&mut world, 6.0);
        assert_eq!(world.fate.echo.boldness(herd, Kind::Deer), 1.0);
    }

    #[test]
    fn a_kind_cheered_for_bears_more_and_one_struck_grows_wary_and_both_pass() {
        let mut world = World::new(21, 1);
        (0..2).for_each(|_| world.cheered(Kind::Hare));
        for _ in 0..2 {
            world.cast(Power::Wolves, None, "Вася", Vec2::ZERO).expect("a pack");
        }
        let told = turns(&mut world, 12.0);
        assert!(told.iter().any(|turn| matches!(turn, Turn::Loved { kind: Kind::Hare, .. })), "{told:?}");
        assert!(told.iter().any(|turn| matches!(turn, Turn::Cursed { kind: Kind::Deer, .. })), "{told:?}");
        assert!(world.fate.echo.fruitful(Kind::Hare) > 1.1 && world.fate.echo.fruitful(Kind::Deer) == 1.0);
        assert!(world.fate.echo.boldness(0, Kind::Deer) < 0.85 && world.fate.echo.boldness(0, Kind::Hare) == 1.0);
        (0..4000).for_each(|_| world.echo_step());
        assert_eq!((world.fate.echo.fruitful(Kind::Hare), world.fate.echo.boldness(0, Kind::Deer)), (1.0, 1.0));
    }

    #[test]
    fn whoever_brings_a_kind_back_from_its_last_one_is_told_of() {
        let mut world = World::new(21, 1);
        world.animals.retain(|a| a.kind != Kind::Wolf);
        world.look();
        world.cast(Power::Ark, Some(Kind::Wolf), "Вася", world.middle()).expect("an ark");
        let saved = |world: &World| world.events.iter().filter(|event| matches!(event, Event::Turn(Turn::Saviour { kind: Kind::Wolf, by, .. }) if by == "Вася")).count();
        assert_eq!(saved(&world), 1);
        world.cast(Power::Ark, Some(Kind::Wolf), "Вася", world.middle()).expect("an ark");
        assert_eq!(saved(&world), 1, "six are not the last");
    }

    #[test]
    fn land_burnt_three_times_has_an_emberwood_that_fire_feeds() {
        let mut world = World::new(21, 1);
        let at = world.nearest_land(world.middle(), 900.0).expect("land");
        for _ in 0..3 {
            world.scar(at);
            world.scar(at);
            world.time += 200.0;
        }
        world.echo_step();
        let wood = world.places.sites.iter().find(|site| site.what == Sort::Emberwood).expect("an emberwood").clone();
        assert!(world.events.iter().any(|event| matches!(event, Event::Arose { what: Sort::Emberwood, first: true, .. })));
        world.ignite(wood.at);
        turns(&mut world, 5.0);
        let now = world.places.sites.iter().find(|site| site.what == Sort::Emberwood).expect("it does not burn");
        assert!(now.worth > wood.worth + 0.05 && world.shelter(wood.at) > 0.0);
        assert!(world.fate.echo.scars.values().all(|(times, _)| *times < FIRES));
    }
}
