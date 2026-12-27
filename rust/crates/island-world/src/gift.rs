//! Mutants: a gift is a way of living that an animal is born with or is given, and hands on to its young. A coat
//! or a size (see `Mark`) is a body; a gift changes what it eats, whom it hunts, whom it fears, what harms it. One
//! animal may have both, a mark by birth and a gift by a card: the mark is then its colour, and the gift its light.

use crate::sky::{Force, Sky};
use crate::World;
use island_core::{Kind, Vec2};
use serde::{Deserialize, Serialize};

/// The part of a kind that may carry a gift before its young are born without it: a breed never becomes the kind.
pub const CARRIERS: f32 = 0.4;
/// How often the young of one carrier has its gift; the young of two always does.
const HANDED_ON: f32 = 0.75;
/// One newborn in so many is a mutant of itself, and no sooner than so many seconds after the last; within the
/// spores a star left, one in fewer, one after another.
const BORN: u64 = 260;
const BORN_APART: f64 = 90.0;
const BORN_IN_SPORES: u64 = 10;
/// How far the spores reach from where the star fell.
pub const SPORES: f32 = 900.0;

/// Saved as a number, and a number this server does not know is no gift: a save from a later server is read.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(from = "u8", into = "u8")]
#[repr(u8)]
pub enum Gift {
    #[default]
    Plain,
    /// Fire does not harm it; it drinks more.
    Ember,
    /// Frost does not make it hungrier.
    Rime,
    /// The sick of its kind get well beside it.
    Healer,
    /// Flees no hunter, and hunters flee it.
    Bold,
    /// Whoever eats it falls sick.
    Venom,
    /// Eats grass, and hunts.
    Fanged,
    /// Its prey notices it late.
    Ghost,
}

impl From<u8> for Gift {
    fn from(n: u8) -> Self {
        Self::ALL.get(usize::from(n)).copied().unwrap_or_default()
    }
}

impl From<Gift> for u8 {
    fn from(gift: Gift) -> Self {
        gift as Self
    }
}

impl Gift {
    pub const ALL: [Self; 8] = [Self::Plain, Self::Ember, Self::Rime, Self::Healer, Self::Bold, Self::Venom, Self::Fanged, Self::Ghost];

    /// Whether a kind can carry it.
    #[must_use]
    pub const fn is_for(self, kind: Kind) -> bool {
        match self {
            Self::Plain => false,
            Self::Ember | Self::Rime | Self::Healer => true,
            Self::Bold | Self::Venom => matches!(kind, Kind::Deer | Kind::Hare | Kind::Grouse),
            Self::Fanged => matches!(kind, Kind::Deer | Kind::Hare),
            Self::Ghost => matches!(kind, Kind::Fox | Kind::Wolf),
        }
    }

    /// Its hunger and its thirst against a plain one's: what the gift costs.
    #[must_use]
    pub const fn eats(self) -> f32 {
        match self {
            Self::Plain | Self::Ember | Self::Venom => 1.0,
            Self::Rime => 1.15,
            Self::Healer | Self::Bold => 1.25,
            Self::Fanged => 1.3,
            Self::Ghost => 1.2,
        }
    }

    #[must_use]
    pub const fn drinks(self) -> f32 {
        if matches!(self, Self::Ember) { 1.4 } else { 1.0 }
    }

    /// The colour a carrier's coat is seen in, in place of its own.
    #[must_use]
    pub const fn tint(self) -> Option<[f32; 3]> {
        match self {
            Self::Plain => None,
            Self::Ember => Some([0.55, 0.45, 0.45]),
            Self::Rime => Some([0.9, 1.15, 1.5]),
            Self::Healer => Some([1.4, 1.35, 0.7]),
            Self::Bold => Some([1.5, 0.95, 0.6]),
            Self::Venom => Some([1.15, 0.7, 1.45]),
            Self::Fanged => Some([1.5, 0.55, 0.5]),
            Self::Ghost => Some([1.25, 1.3, 1.4]),
        }
    }
}

impl Gift {
    /// The light under a carrier while its breed is small, as a rare mark has one.
    #[must_use]
    pub const fn aura(self) -> [u8; 3] {
        match self {
            Self::Plain => [0; 3],
            Self::Ember => [255, 104, 40],
            Self::Rime => [120, 200, 255],
            Self::Healer => [250, 240, 130],
            Self::Bold => [255, 150, 60],
            Self::Venom => [186, 92, 255],
            Self::Fanged => [255, 48, 56],
            Self::Ghost => [214, 226, 255],
        }
    }
}

/// Whom an animal of this kind and gift hunts.
#[must_use]
pub const fn preys(kind: Kind, gift: Gift) -> &'static [Kind] {
    match (kind, gift) {
        (Kind::Deer, Gift::Fanged) => &[Kind::Hare, Kind::Grouse],
        (Kind::Hare, Gift::Fanged) => &[Kind::Grouse],
        _ => kind.life().prey,
    }
}

impl World {
    /// Whether a kind is numerous enough for the fanged to hunt it: they are many, and would finish it off.
    pub(crate) fn plenty(&self, kind: Kind) -> bool {
        self.count(kind) as f32 > 0.5 * self.room(kind)
    }

    /// Whether such an animal stands its ground before a hunter, and the hunter gives way.
    pub(crate) fn dares(&self, kind: Kind, gift: Gift) -> bool {
        gift == Gift::Bold || self.deck.revolts(kind, self.time)
    }

    /// How many of a kind carry a gift.
    #[must_use]
    pub fn carriers(&self, kind: Kind, gift: Gift) -> u32 {
        self.scratch.gifts[kind.index()][gift as usize]
    }

    /// Whether as many of the kind carry the gift as may.
    pub(crate) fn full_of(&self, kind: Kind, gift: Gift) -> bool {
        self.carriers(kind, gift) as f32 >= CARRIERS * self.count(kind) as f32
    }

    /// The gift a child has from its parents' two.
    pub(crate) fn handed(&mut self, kind: Kind, mother: Gift, father: Gift) -> Gift {
        let gift = match (mother, father) {
            (Gift::Plain, other) | (other, Gift::Plain) => other,
            _ if mother == father || self.rng.chance(0.5) => mother,
            _ => father,
        };
        if gift == Gift::Plain || self.full_of(kind, gift) {
            return Gift::Plain;
        }
        if mother == father || self.rng.chance(HANDED_ON) { gift } else { Gift::Plain }
    }

    /// The gift a child of plain parents is born with, which is nearly always none.
    pub(crate) fn mutate(&mut self, kind: Kind, at: Vec2) -> Gift {
        let spores = self.deck.spores.is_some_and(|(fell, until)| until > self.time && fell.distance(at) < SPORES);
        if !spores && self.time < self.deck.mutant_at {
            return Gift::Plain;
        }
        if !self.throw().is_multiple_of(if spores { BORN_IN_SPORES } else { BORN }) {
            return Gift::Plain;
        }
        let gift = self.answer(kind);
        if self.full_of(kind, gift) {
            return Gift::Plain;
        }
        self.deck.mutant_at = self.time + BORN_APART;
        gift
    }

    /// The gift that answers what hurts the kind now: fire, frost, sickness, hunters; with nothing amiss, any.
    fn answer(&mut self, kind: Kind) -> Gift {
        let sick = self.scratch.seen.iter().filter(|seen| seen.kind == kind && seen.sick).count() as f32;
        let hunted = Kind::ALL.into_iter().any(|hunter| hunter.life().prey.contains(&kind) && self.count(hunter) as f32 > 0.8 * self.room(hunter));
        let fitting: Vec<Gift> = if self.fires.len() >= 4 {
            vec![Gift::Ember]
        } else if self.sky.has(Force::Frost) || Sky::season(self.time).0 == 3 {
            vec![Gift::Rime]
        } else if sick > 0.0 && sick >= 0.05 * self.count(kind) as f32 {
            vec![Gift::Healer]
        } else if hunted {
            vec![Gift::Bold, Gift::Venom]
        } else {
            Gift::ALL.into_iter().filter(|gift| gift.is_for(kind)).collect()
        };
        let n = self.throw();
        fitting[(n % fitting.len() as u64) as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animal::{Doing, Genes};
    use crate::deck::{Mood, Sort};
    use crate::deed::Target;
    use crate::{DT, YEAR};

    fn run(world: &mut World, seconds: f32) {
        for _ in 0..(seconds / DT) as u32 {
            world.step();
            world.events.clear();
        }
    }

    /// A world with only these in it, at one place on dry land with land about it.
    fn with(seed: u64, who: &[(Kind, Gift, Vec2)]) -> (World, Vec<u32>) {
        let mut world = World::new(seed, 1);
        world.animals.clear();
        world.fires.clear();
        // The deck's own mutants are kept out of it.
        world.deck.mutant_at = f64::MAX;
        let home = open_ground(&world);
        let mut ids = Vec::new();
        for (n, (kind, gift, off)) in who.iter().enumerate() {
            let mut genes = Genes::first(&mut world.rng);
            genes.gift = *gift;
            ids.push(world.spawn(*kind, home + *off, kind.life().grown_at + 20.0, 0, genes, n % 2 == 0));
        }
        world.look();
        (world, ids)
    }

    /// A place with nothing but dry land for some way about it.
    fn open_ground(world: &World) -> Vec2 {
        for (x, y) in &world.open {
            for n in 0..64 {
                let p = Vec2::new(*x as f32 + (n % 8) as f32 / 8.0 + 0.05, *y as f32 + (n / 8) as f32 / 8.0 + 0.05) * island_core::SECTOR;
                if (0..12).all(|turn| (0..=8).all(|far| world.walkable(p + Vec2::from_angle(turn as f32 * 0.524) * far as f32 * 60.0))) {
                    return p;
                }
            }
        }
        panic!("no open ground in this world");
    }

    #[test]
    fn a_gift_is_a_number_in_a_save_and_an_unknown_one_is_none() {
        for gift in Gift::ALL {
            let kept = rmp_serde::to_vec_named(&gift).expect("written");
            assert_eq!(kept, [gift as u8]);
            assert_eq!(rmp_serde::from_slice::<Gift>(&kept).expect("read"), gift);
        }
        assert_eq!(rmp_serde::from_slice::<Gift>(&[99]).expect("read"), Gift::Plain);
        assert!(Kind::ALL.iter().all(|kind| Gift::ALL.iter().filter(|gift| gift.is_for(*kind)).count() >= 4));
    }

    #[test]
    fn a_gift_goes_to_most_of_the_young_of_one_and_all_of_two_until_the_breed_is_full() {
        let mut world = World::new(5, 1);
        let share = |world: &mut World, a, b| (0..2000).filter(|_| world.handed(Kind::Deer, a, b) == Gift::Ember).count() as f32 / 2000.0;
        assert!((share(&mut world, Gift::Ember, Gift::Plain) - 0.75).abs() < 0.04);
        assert!((share(&mut world, Gift::Plain, Gift::Ember) - 0.75).abs() < 0.04);
        assert_eq!(share(&mut world, Gift::Ember, Gift::Ember), 1.0);
        assert_eq!(share(&mut world, Gift::Plain, Gift::Plain), 0.0);
        let deer = world.count(Kind::Deer) as usize;
        for a in world.animals.iter_mut().filter(|a| a.kind == Kind::Deer).take(deer * 2 / 5 + 1) {
            a.genes.gift = Gift::Ember;
        }
        world.look();
        assert_eq!(share(&mut world, Gift::Ember, Gift::Ember), 0.0, "four in ten carry it: the rest are born plain");
    }

    #[test]
    fn a_mutant_is_born_now_and_then_and_its_gift_answers_what_hurts() {
        let mut world = World::new(5, 1);
        world.time = f64::from(crate::SEASON) * 0.5;
        let mut born = Vec::new();
        for _ in 0..20_000 {
            world.time += 0.5;
            if world.time > f64::from(crate::SEASON) * 2.9 {
                world.time = f64::from(crate::SEASON) * 0.5;
                world.deck.mutant_at = 0.0;
            }
            let gift = world.mutate(Kind::Deer, Vec2::ZERO);
            if gift != Gift::Plain {
                born.push(gift);
            }
        }
        assert!((20..80).contains(&born.len()), "{} of 20000", born.len());
        // In the spores of a star one in ten, one right after another; in a fire they are of the fire.
        world.deck.spores = Some((Vec2::ZERO, world.time + 60.0));
        for n in 0..6 {
            world.fires.insert((n, 0), 9.0);
        }
        let ember = (0..1000).filter(|_| world.mutate(Kind::Deer, Vec2::new(300.0, 0.0)) == Gift::Ember).count();
        assert!((60..150).contains(&ember), "{ember} of 1000");
        world.fires.clear();
        world.time = f64::from(crate::SEASON) * 3.5;
        world.deck.spores = Some((Vec2::ZERO, world.time + 60.0));
        let winter: Vec<Gift> = (0..200).map(|_| world.mutate(Kind::Wolf, Vec2::ZERO)).filter(|g| *g != Gift::Plain).collect();
        assert!(!winter.is_empty() && winter.iter().all(|g| *g == Gift::Rime), "{winter:?}");
    }

    #[test]
    fn fanged_deer_hunt_hares_but_not_the_last_of_them() {
        // The fuse asks how many hares there are against their room, so a whole world is taken, not a pair.
        let hunts = |many: bool| {
            let mut world = World::new(3, 1);
            world.deck.mutant_at = f64::MAX;
            world.animals.retain(|a| matches!(a.kind, Kind::Deer | Kind::Hare));
            let wanted = (world.room(Kind::Hare) * if many { 1.2 } else { 0.35 }) as usize;
            world.animals.retain(|a| a.kind == Kind::Deer);
            world.settle(Kind::Hare, wanted, None);
            for a in world.animals.iter_mut().filter(|a| a.kind == Kind::Deer) {
                (a.genes.gift, a.hunger) = (Gift::Fanged, 70.0);
            }
            world.look();
            let mut hunting = 0;
            for _ in 0..600 {
                world.step();
                world.events.clear();
                let breeds = world.plenty(Kind::Hare);
                hunting += world.animals.iter().filter(|a| a.kind == Kind::Deer && a.doing == Doing::Hunt && (many || !breeds)).count();
            }
            (hunting, world.tally.kills)
        };
        let (hunting, kills) = hunts(true);
        assert!(hunting > 0 && kills > 0, "{hunting} {kills}");
        assert_eq!(hunts(false).1, 0, "under half their room they are left alone");
    }

    #[test]
    fn a_wolf_gives_way_to_a_bold_deer_and_hunts_a_plain_one() {
        let doing = |gift| {
            let (mut world, ids) = with(3, &[(Kind::Wolf, Gift::Plain, Vec2::ZERO), (Kind::Deer, gift, Vec2::new(110.0, 0.0))]);
            world.animals[0].hunger = 80.0;
            let mut doing = Vec::new();
            for _ in 0..12 {
                world.step();
                doing.extend(world.animals.iter().find(|a| a.id == ids[0]).map(|a| a.doing));
            }
            doing
        };
        assert!(doing(Gift::Bold).contains(&Doing::Flee) && !doing(Gift::Bold).contains(&Doing::Hunt));
        assert!(doing(Gift::Plain).contains(&Doing::Hunt) && !doing(Gift::Plain).contains(&Doing::Flee));
    }

    #[test]
    fn in_a_revolt_deer_run_at_the_wolves_and_none_is_killed() {
        let herd: Vec<(Kind, Gift, Vec2)> = (0..8).map(|n| (Kind::Deer, Gift::Plain, Vec2::new(200.0, n as f32 * 30.0 - 100.0))).chain([(Kind::Wolf, Gift::Plain, Vec2::ZERO), (Kind::Wolf, Gift::Plain, Vec2::new(0.0, 40.0))]).collect();
        let (mut world, ids) = with(3, &herd);
        for wolf in world.animals.iter_mut().filter(|a| a.kind == Kind::Wolf) {
            wolf.hunger = 80.0;
        }
        let until = world.time + 60.0;
        world.deck.moods.push(Mood { sort: Sort::Revolt, target: Target::Kind(Kind::Deer), until });
        world.look();
        let (mut nearer, mut fled) = (false, false);
        for _ in 0..(50.0 / DT) as u32 {
            world.step();
            let wolf = world.animals.iter().find(|a| a.id == ids[8]).expect("the wolf lives");
            fled |= wolf.doing == Doing::Flee;
            nearer |= world.animals.iter().any(|a| a.kind == Kind::Deer && a.doing == Doing::Flee && a.goal.distance(wolf.at) < 60.0);
        }
        assert!(nearer && fled, "deer ran at a wolf: {nearer}, a wolf gave way: {fled}");
        assert_eq!((world.count(Kind::Wolf), world.count(Kind::Deer), world.tally.kills), (2, 8, 0));
    }

    #[test]
    fn an_ember_deer_lives_through_a_fire_that_kills_a_plain_one() {
        let lives = |gift| {
            let (mut world, _) = with(3, &[(Kind::Deer, gift, Vec2::ZERO)]);
            for _ in 0..(8.0 / DT) as u32 {
                let cell = island_core::Land::cell_of(world.animals.first().map_or(Vec2::ZERO, |a| a.at));
                world.fires.insert(cell, 5.0);
                world.step();
            }
            world.count(Kind::Deer) == 1
        };
        assert!(lives(Gift::Ember) && !lives(Gift::Plain));
    }

    #[test]
    fn who_kills_a_venomous_hare_falls_sick_and_lives() {
        let (mut world, ids) = with(3, &[(Kind::Fox, Gift::Plain, Vec2::ZERO), (Kind::Hare, Gift::Venom, Vec2::new(40.0, 0.0))]);
        world.scratch.strikes.push((ids[0], ids[1]));
        world.step();
        let fox = &world.animals[0];
        assert!(fox.kind == Kind::Fox && fox.sick_until > world.time && world.count(Kind::Hare) == 0);
        run(&mut world, 45.0);
        assert!(world.count(Kind::Fox) == 1 && world.animals[0].sick_until < world.time);
    }

    #[test]
    fn a_sheltered_kind_is_not_struck_and_a_healer_mends_its_own() {
        let killed = |sheltered: bool| {
            let (mut world, _) = with(3, &[(Kind::Wolf, Gift::Plain, Vec2::ZERO), (Kind::Deer, Gift::Plain, Vec2::new(60.0, 0.0)), (Kind::Wolf, Gift::Plain, Vec2::new(0.0, 60.0))]);
            for wolf in world.animals.iter_mut().filter(|a| a.kind == Kind::Wolf) {
                wolf.hunger = 85.0;
            }
            if sheltered {
                let until = world.time + 300.0;
                world.deck.moods.push(Mood { sort: Sort::Guard, target: Target::All, until });
            }
            world.look();
            run(&mut world, 40.0);
            world.tally.kills
        };
        assert_eq!((killed(true), killed(false)), (0, 1));
        let (mut world, _) = with(3, &[(Kind::Deer, Gift::Healer, Vec2::ZERO), (Kind::Deer, Gift::Plain, Vec2::new(50.0, 0.0))]);
        world.animals[1].sick_until = world.time + 55.0;
        world.animals[0].immune_until = world.time + 400.0;
        // They are held side by side: how far a sick one strays is not what is asked.
        for _ in 0..30 {
            world.animals[1].at = world.animals[0].at + Vec2::new(50.0, 0.0);
            run(&mut world, 1.0);
        }
        assert!(world.animals.iter().all(|a| a.sick_until <= world.time));
    }

    #[test]
    fn a_world_of_mutants_keeps_its_kinds() {
        let mut world = World::new(2, 1);
        for (n, a) in world.animals.iter_mut().enumerate() {
            let fitting: Vec<Gift> = Gift::ALL.into_iter().filter(|gift| gift.is_for(a.kind)).collect();
            if n % 3 == 0 {
                a.genes.gift = fitting[(n / 3) % fitting.len()];
            }
        }
        world.look();
        run(&mut world, 1.5 * YEAR);
        assert!(!world.ended && Kind::ALL.iter().all(|kind| world.count(*kind) >= 2), "{:?}", world.counts());
    }
}
