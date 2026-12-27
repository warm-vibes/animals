//! Seasons, the hour, the weather and the level of the lakes; and what all of it does to the living.

use crate::{SEASON, YEAR};
use island_core::Rng;
use serde::{Deserialize, Serialize};

const SPELL: f64 = 40.0;
pub const DAY: f64 = 120.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Spell {
    Clear,
    Rain,
    Fog,
    Snow,
    Heat,
}

/// Something brought on the world for a while.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Force {
    Rain,
    Bloom,
    Drought,
    Frost,
}

/// What the sky does to the ground and the living just now, each about 1.
#[derive(Debug, Clone, Copy)]
pub struct Rates {
    pub growth: f32,
    /// Sward lost a second, whatever grows.
    pub wilt: f32,
    pub metabolism: f32,
    pub thirst: f32,
    pub fire: f32,
    pub births: f32,
    /// Harmony the weather itself takes away.
    pub gloom: f32,
    /// How cold it is: 0 but in a winter and a frost.
    pub cold: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sky {
    pub spell: Spell,
    spell_until: f64,
    /// The lakes: -1 dry, 0 as usual, 1 full.
    pub level: f32,
    pub forces: Vec<(Force, f64)>,
    /// How far the lakes stray in a year of high water or of low, and how far such years have shifted them for good.
    #[serde(default)]
    pub tide: f32,
    #[serde(default)]
    pub bed: f32,
}

impl Default for Sky {
    fn default() -> Self {
        Self { spell: Spell::Clear, spell_until: 0.0, level: 0.1, forces: Vec::new(), tide: 0.0, bed: 0.0 }
    }
}

impl Sky {
    /// 0 spring, 1 summer, 2 autumn, 3 winter; and how far through it.
    #[must_use]
    pub fn season(time: f64) -> (u8, f32) {
        let seasons = time / f64::from(SEASON);
        ((seasons as u64 % 4) as u8, seasons.fract() as f32)
    }

    #[must_use]
    pub fn year(time: f64) -> u32 {
        (time / f64::from(YEAR)) as u32 + 1
    }

    /// How much day there is: 1 at noon, 0 deep at night.
    #[must_use]
    pub fn daylight(time: f64) -> f32 {
        let from_noon = (((time / DAY + 0.5).fract() - 0.5).abs() * 2.0) as f32;
        (1.0 - ((from_noon - 0.55) / 0.3).clamp(0.0, 1.0)).clamp(0.0, 1.0)
    }

    #[must_use]
    pub fn night(&self, time: f64) -> bool {
        Self::daylight(time) < 0.3
    }

    #[must_use]
    pub fn has(&self, force: Force) -> bool {
        self.forces.iter().any(|(f, _)| *f == force)
    }

    /// Brings a force on until then, or for as long as it was to last already: a weak one later does not cut a
    /// strong one short.
    pub fn bring(&mut self, force: Force, until: f64) {
        let until = self.forces.iter().filter(|(f, _)| *f == force).fold(until, |last, (_, u)| last.max(*u));
        self.forces.retain(|(f, _)| *f != force);
        self.forces.push((force, until));
    }

    pub fn step(&mut self, time: f64, rng: &mut Rng) {
        self.forces.retain(|(_, until)| *until > time);
        let (season, _) = Self::season(time);
        if time >= self.spell_until {
            self.spell_until = time + SPELL;
            let throw = rng.unit();
            self.spell = match season {
                0 if throw < 0.35 => Spell::Rain,
                0 if throw < 0.5 => Spell::Fog,
                1 if throw < 0.3 => Spell::Heat,
                1 if throw < 0.5 => Spell::Rain,
                2 if throw < 0.4 => Spell::Rain,
                2 if throw < 0.65 => Spell::Fog,
                3 if throw < 0.6 => Spell::Snow,
                _ => Spell::Clear,
            };
        }
        let mut towards = [0.2, -0.25, 0.0, 0.1][season as usize]
            + match self.weather() {
                Spell::Rain => 0.35,
                Spell::Heat => -0.3,
                _ => 0.0,
            };
        if self.tide != 0.0 || self.bed != 0.0 {
            towards = (towards + self.tide + self.bed).clamp(-0.8, 0.85);
        }
        if self.has(Force::Drought) {
            towards = -1.0;
        } else if self.has(Force::Rain) {
            towards = 0.9;
        }
        let pull = if self.has(Force::Drought) || self.has(Force::Rain) { 0.004 } else { 0.0012 };
        self.level += (towards - self.level) * pull;
    }

    /// The weather on the picture: what is forced on the world wins over its own.
    #[must_use]
    pub fn weather(&self) -> Spell {
        if self.has(Force::Frost) {
            Spell::Snow
        } else if self.has(Force::Rain) {
            Spell::Rain
        } else if self.has(Force::Drought) {
            Spell::Heat
        } else {
            self.spell
        }
    }

    #[must_use]
    pub fn rates(&self, time: f64) -> Rates {
        let (season, _) = Self::season(time);
        let mut r = Rates {
            growth: [1.0, 1.15, 0.75, 0.4][season as usize],
            wilt: 0.0,
            metabolism: [1.0, 1.05, 1.0, 1.15][season as usize],
            thirst: 1.0,
            fire: [0.9, 1.25, 1.0, 0.35][season as usize],
            births: [1.3, 1.0, 0.5, 0.0][season as usize],
            gloom: 0.0,
            cold: if season == 3 { 0.15 } else { 0.0 },
        };
        match self.spell {
            Spell::Rain => (r.growth, r.fire) = (r.growth * 1.3, r.fire * 0.25),
            Spell::Heat => (r.thirst, r.fire) = (1.3, r.fire * 1.4),
            Spell::Snow => r.fire *= 0.5,
            Spell::Clear | Spell::Fog => {}
        }
        if self.tide != 0.0 {
            // High water keeps the grass green and fire down; low water the other way.
            (r.growth, r.fire) = (r.growth * (1.0 + 0.3 * self.tide), r.fire * (1.0 - 0.6 * self.tide));
        }
        for (force, _) in &self.forces {
            match force {
                Force::Rain => (r.growth, r.fire) = (r.growth * 1.5, 0.02),
                Force::Bloom => r.growth *= 4.5,
                Force::Drought => (r.growth, r.wilt, r.thirst, r.fire, r.gloom) = (r.growth * 0.15, 0.0022, 1.8, r.fire * 2.2, r.gloom + 12.0),
                Force::Frost => (r.metabolism, r.growth, r.births, r.gloom, r.cold) = (r.metabolism * 2.6, r.growth * 0.2, 0.0, r.gloom + 12.0, 1.0),
            }
        }
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_year_turns_and_a_drought_dries_the_lakes() {
        assert_eq!(Sky::season(0.0).0, 0);
        assert_eq!(Sky::season(f64::from(SEASON) * 3.5), (3, 0.5));
        assert_eq!(Sky::year(f64::from(YEAR) * 2.2), 3);
        assert!(Sky::daylight(0.0) > 0.9 && Sky::daylight(DAY * 0.5) < 0.1);
        let (mut sky, mut rng) = (Sky::default(), Rng::new(1));
        sky.bring(Force::Drought, 200.0);
        for tick in 0..1500 {
            sky.step(f64::from(tick) * 0.1, &mut rng);
        }
        assert!(sky.level < -0.6, "{}", sky.level);
        assert!(sky.rates(10.0).thirst > 1.5 && sky.weather() == Spell::Heat);
        sky.bring(Force::Drought, 160.0);
        assert_eq!(sky.forces, [(Force::Drought, 200.0)], "a shorter one later takes nothing away");
        sky.step(201.0, &mut rng);
        assert!(!sky.has(Force::Drought));
    }
}
