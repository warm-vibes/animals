//! What a long golden age brings on itself. The land fills, the herds stand close, and the longer all is well the riper
//! it is for a fall: sickness goes about, omens come more often, and in the end there is a reckoning: a plague in the
//! crowded herds, pastures eaten to the ground, or a dry spell with fires. Harmony falls to the brink and, now and then,
//! over it; then the world mends of itself, or sooner by viewers' good deeds. It never begins while a kind is few, and
//! lets go as soon as one is.

use crate::fate::Turn;
use crate::sky::Force;
use crate::{Stage, World, NATURE};
use island_core::Kind;
use serde::{Deserialize, Serialize};

/// Seconds of a golden age, on a land as full as it bears, until it is ripe for a reckoning.
const RIPE: f32 = 460.0;
/// The same outside a golden age, while harmony is fair: a world that never gets quite there is not at rest either.
const RIPE_IN_CALM: f32 = 1100.0;
/// How much harmony a reckoning takes at its deepest, how fast it takes it, and how fast that is given back.
const DEEPEST: f32 = 66.0;
const FALLS: f32 = 1.3;
const MENDS: f32 = 2.0;
/// A reckoning that finds no brink lets go after so long.
const LASTS: f64 = 200.0;
/// Good deeds of viewers that turn it back.
const RESCUES: u8 = 2;
/// Fewer of a kind than this, and nothing is begun or gone on with.
const FEW: u32 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Face {
    /// Sickness in the herds that stand too close.
    Plague,
    /// Pastures eaten down to the ground.
    Bare,
    /// A dry spell, and fires.
    Dry,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Glut {
    /// How ripe the world is for it, 1 for ripe.
    pub ripe: f32,
    /// What is going on, and since when.
    pub face: Option<Face>,
    since: f64,
    /// The harmony it takes just now, and the harmony at which it lets go.
    pub depth: f32,
    brink: f32,
    helped: u8,
    rounds: u32,
}

impl World {
    /// The kind that fills its room most, and how full that is.
    fn fullest(&self) -> (Kind, f32) {
        Kind::ALL.map(|kind| (kind, self.count(kind) as f32 / self.room(kind).max(1.0))).into_iter().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((Kind::Deer, 0.0))
    }

    fn many(&self, least: u32) -> bool {
        Kind::ALL.iter().all(|kind| self.count(*kind) >= least)
    }

    /// Once a second, before the animals act.
    pub(crate) fn glut_step(&mut self) {
        if self.glut.face.is_some() {
            self.reckon();
            return;
        }
        self.glut.depth = (self.glut.depth - MENDS).max(0.0);
        let (kind, full) = self.fullest();
        self.glut.ripe += match self.stage {
            Stage::Golden => full.clamp(0.7, 1.3) / RIPE,
            Stage::Calm if self.mood >= 60.0 => 1.0 / RIPE_IN_CALM,
            _ => 0.0,
        };
        // Where many stand close there is always one that coughs.
        if self.glut.ripe > 0.4 && full > 0.75 && self.many(FEW) && self.rng.chance(0.02 * self.glut.ripe.min(1.5)) {
            self.sicken(kind, 1);
        }
        if self.glut.ripe >= 1.0 && self.stage != Stage::Hell && self.many(FEW) {
            let deep = self.many(2 * FEW) && self.rng.chance(0.2);
            // Never the same twice in a row.
            let face = [Face::Plague, Face::Dry, Face::Bare][self.glut.rounds as usize % 3];
            self.glut = Glut { ripe: 0.0, face: Some(face), since: self.time, depth: self.glut.depth, brink: if deep { 22.0 } else { 30.0 + self.rng.unit() * 9.0 }, helped: 0, rounds: self.glut.rounds + 1 };
            let at = self.largest_herd();
            match face {
                Face::Plague => {}
                Face::Bare => {
                    for grass in self.grass.values_mut() {
                        for sward in grass.iter_mut().filter(|sward| **sward > 0.2) {
                            *sward *= 0.6;
                        }
                    }
                }
                Face::Dry => self.force(Force::Drought, 70.0),
            }
            self.turn(Turn::Reckoning { face, at });
        }
    }

    /// A second of a reckoning.
    fn reckon(&mut self) {
        let gone = self.time - self.glut.since;
        self.glut.depth = (self.glut.depth + FALLS).min(DEEPEST);
        let second = gone.round() as u64;
        match self.glut.face {
            Some(Face::Plague) if second.is_multiple_of(12) && second < 90 => {
                let (kind, _) = self.fullest();
                self.sicken(kind, 1 + self.count(kind) as usize / 30);
            }
            Some(Face::Dry) if matches!(second, 20 | 45 | 70) && !self.animals.is_empty() => {
                let at = self.animals[self.rng.below(self.animals.len())].at;
                self.ignite(at);
            }
            _ => {}
        }
        let saved = self.glut.helped >= RESCUES;
        if saved || self.mood <= self.glut.brink || gone > LASTS || !self.many(FEW - 1) {
            self.glut.face = None;
            // The next is not to be told to the minute.
            self.glut.ripe = -0.35 * self.rng.unit();
            if !saved && self.stage != Stage::Hell {
                self.turn(Turn::Weathered { by: None });
            }
        }
    }

    /// So many of a kind, strong ones, fall ill.
    fn sicken(&mut self, kind: Kind, many: usize) {
        let time = self.time;
        let from = self.rng.below(self.animals.len().max(1)).min(self.animals.len());
        let (before, after) = self.animals.split_at_mut(from);
        for a in after.iter_mut().chain(before).filter(|a| a.kind == kind && a.grown() && a.health > 85.0 && a.immune_until < time).take(many) {
            (a.sick_until, a.immune_until) = (time + 45.0, time + 400.0);
        }
    }

    /// A viewer did good: it weighs against what is going on, and the second time turns it back.
    pub(crate) fn relieved(&mut self, by: &str) {
        if self.glut.face.is_none() || by == NATURE || by == crate::VOTE {
            return;
        }
        self.glut.depth *= 0.5;
        self.glut.helped += 1;
        if self.glut.helped == RESCUES {
            self.turn(Turn::Weathered { by: Some(by.to_owned()) });
        }
    }

    /// Whether the world stands on the brink: a reckoning goes on, or harmony is as low as one brings it.
    #[must_use]
    pub fn on_the_brink(&self) -> bool {
        !self.ended && (self.glut.face.is_some() || self.mood <= 40.0)
    }
}

impl Face {
    pub(crate) const fn words(self) -> &'static str {
        match self {
            Self::Plague => "Зверям тесно, по стадам пошёл мор. Остров на краю",
            Self::Bare => "Пастбища выбиты до земли: ртов слишком много. Остров на краю",
            Self::Dry => "Долгий золотой век иссушил остров: зной и пожары",
        }
    }

    pub(crate) const fn seen(self) -> &'static str {
        match self {
            Self::Plague => "Мор идёт по стадам",
            Self::Bare => "Пастбища выбиты до земли",
            Self::Dry => "Остров сохнет",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Event, Power, DT, YEAR};
    use island_core::Vec2;

    #[test]
    fn a_golden_age_ends_in_a_reckoning_and_the_world_mends() {
        let (mut brinks, mut mended, mut low) = (0, 0, false);
        let mut world = World::new(3, 1);
        for _ in 0..(8.0 * YEAR / DT) as u32 {
            world.step();
            if world.mood <= 42.0 && !low {
                (low, brinks) = (true, brinks + 1);
            } else if world.mood >= 70.0 && low {
                (low, mended) = (false, mended + 1);
            }
            world.events.clear();
        }
        assert!(brinks >= 3 && mended >= 2, "{brinks} brinks and {mended} ways back in an hour");
        assert!(Kind::ALL.iter().all(|kind| world.count(*kind) > 0), "{:?}", world.counts());
    }

    #[test]
    fn viewers_turn_it_back() {
        let mut world = World::new(5, 1);
        (0..600).for_each(|_| world.step());
        for kind in Kind::ALL {
            world.settle(kind, 8, None);
        }
        (world.glut.ripe, world.stage, world.mood) = (1.0, Stage::Golden, 95.0);
        world.events.clear();
        (0..200).for_each(|_| world.step());
        assert!(world.glut.face.is_some() && world.events.iter().any(|event| matches!(event, Event::Turn(Turn::Reckoning { .. }))));
        for by in ["Аня", "Вася"] {
            world.cast(Power::Rain, None, by, Vec2::ZERO).expect("rain");
        }
        (0..20).for_each(|_| world.step());
        assert!(world.glut.face.is_none() && world.events.contains(&Event::Turn(Turn::Weathered { by: Some("Вася".to_owned()) })));
        assert_eq!(World::load(&world.save()).expect("a save").glut, world.glut);
    }
}
