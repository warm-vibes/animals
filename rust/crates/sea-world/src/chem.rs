//! What feeds a body, and what bodies do to the water. There are five ways to live on the world, each a level from 0
//! to 1 in the genes that costs its keep: fermenting, weak but good anywhere; light, for the green near the surface,
//! which leaves oxygen behind; breath, which gets far more out of food where there is oxygen; the heat of the vents in
//! the deep; and a green guest carried within, taken from one who was eaten. Oxygen lies in the water by places, is
//! made and breathed there, and spreads: life itself changes it, and by that opens the way to more life.

use crate::space::{Bay, V, v};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Way {
    Ferment,
    Light,
    Breath,
    Vent,
    Guest,
    /// Not in the genes: living on others.
    Hunt,
}

impl Way {
    pub const ALL: [Self; 6] = [Self::Ferment, Self::Light, Self::Breath, Self::Vent, Self::Guest, Self::Hunt];
    #[must_use]
    pub const fn id(self) -> &'static str {
        ["ferment", "light", "breath", "vent", "guest", "hunt"][self as usize]
    }
    #[must_use]
    pub const fn words(self) -> &'static str {
        ["брожение", "свет", "дыхание", "жар глубин", "зелёный гость", "охота"][self as usize]
    }
}

const ACROSS: usize = 12;
const LAYERS: usize = 3;
/// The part of the oxygen that rock and rot take each second: how much stands in the water follows how many make it,
/// within an hour.
const ROCK: f32 = 4e-4;

/// Oxygen by places, from 0 to 1.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Air {
    cells: Vec<f32>,
}

impl Default for Air {
    fn default() -> Self {
        Self { cells: vec![0.005; ACROSS * ACROSS * LAYERS] }
    }
}

impl Air {
    fn cell(at: V, bay: &Bay) -> usize {
        let across = |x: f32| ((x / bay.wide * 0.5 + 0.5) * ACROSS as f32).clamp(0.0, ACROSS as f32 - 1.0) as usize;
        let layer = (at.y / bay.deep * LAYERS as f32).clamp(0.0, LAYERS as f32 - 1.0) as usize;
        (layer * ACROSS + across(at.z)) * ACROSS + across(at.x)
    }

    #[must_use]
    pub fn at(&self, at: V, bay: &Bay) -> f32 {
        self.cells[Self::cell(at, bay)]
    }

    /// Puts oxygen in, or with less than nothing takes it out.
    pub fn give(&mut self, at: V, bay: &Bay, much: f32) {
        let cell = &mut self.cells[Self::cell(at, bay)];
        *cell = (*cell + much).clamp(0.0, 1.0);
    }

    /// All of it at once, by an act of the world.
    pub fn shift(&mut self, much: f32) {
        self.cells.iter_mut().for_each(|c| *c = (*c + much).clamp(0.0, 1.0));
    }

    #[must_use]
    pub fn mean(&self) -> f32 {
        self.cells.iter().sum::<f32>() / self.cells.len() as f32
    }

    /// A second of spreading, and of rock taking what it takes.
    pub fn settle(&mut self) {
        let old = self.cells.clone();
        for (n, cell) in self.cells.iter_mut().enumerate() {
            let (x, z, y) = (n % ACROSS, n / ACROSS % ACROSS, n / (ACROSS * ACROSS));
            let mut sum = 0.0;
            let mut many = 0.0;
            let mut add = |at: usize| {
                sum += old[at];
                many += 1.0;
            };
            if x > 0 { add(n - 1); }
            if x + 1 < ACROSS { add(n + 1); }
            if z > 0 { add(n - ACROSS); }
            if z + 1 < ACROSS { add(n + ACROSS); }
            if y > 0 { add(n - ACROSS * ACROSS); }
            if y + 1 < LAYERS { add(n + ACROSS * ACROSS); }
            *cell = (0.12f32.mul_add(sum / many - *cell, *cell) * (1.0 - ROCK)).clamp(0.0, 1.0);
        }
    }
}

/// How bright it is at a depth: at the surface 1 by day.
#[must_use]
pub fn light(at: V, bay: &Bay, night: bool) -> f32 {
    let down = (bay.deep - at.y).max(0.0);
    (-down / 19.0).exp() * if night { 0.08 } else { 1.0 }
}

/// Where the vents are, once the water is open that deep: on the sand, five of them.
#[must_use]
pub fn vents(level: u8) -> Vec<V> {
    let many = [1, 1, 2, 3, 5][usize::from(level).min(4)];
    (0..many).map(|n| {
        let turn = 2.4f32.mul_add(n as f32, 0.7);
        let out = 18.0f32.mul_add(n as f32, 26.0);
        v(turn.cos() * out, 0.0, turn.sin() * out)
    }).collect()
}

/// How much of a vent's heat reaches a place, from 0 to 1.
#[must_use]
pub fn heat(at: V, vents: &[V]) -> f32 {
    vents.iter().map(|v| (1.0 - v.far(at) / 24.0).max(0.0)).fold(0.0, f32::max)
}

/// What a body earns in a second where it is, by each of the ways that need no catching.
#[must_use]
pub fn income(ways: &[f32; 5], skin: f32, light: f32, heat: f32, guest: bool) -> [f32; 5] {
    [
        0.004 * ways[0] * skin,
        0.1 * ways[1] * light * skin,
        0.0,
        0.2 * ways[3] * heat * skin,
        if guest { 0.07 * ways[4] * light * skin } else { 0.0 },
    ]
}

/// What a crumb is worth to it: breath, where there is oxygen, gets three times out of it what fermenting does.
#[must_use]
pub fn worth(ways: &[f32; 5], oxygen: f32) -> f32 {
    0.35f32.mul_add(ways[0], 0.65) + 1.5 * ways[2] * (oxygen * 3.0).min(1.0)
}

/// What it costs to be, a second: by its size, by the ways it keeps up, and by how hard it works.
#[must_use]
pub fn keep(ways: &[f32; 5], cells: usize, work: f32) -> f32 {
    let size = (cells as f32).powf(0.75);
    size * (0.004 * (ways[0] + ways[1] + ways[3] + ways[4]) + 0.006 * ways[2] + 0.008) + 0.0035 * work
}

/// What must be true of the water before it opens to the next bay.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Step {
    pub oxygen: f32,
    pub mass: usize,
    pub ways: usize,
}

pub const STEPS: [Step; 4] = [
    Step { oxygen: 0.03, mass: 700, ways: 2 },
    Step { oxygen: 0.09, mass: 1100, ways: 3 },
    Step { oxygen: 0.18, mass: 1600, ways: 4 },
    Step { oxygen: 0.3, mass: 2300, ways: 5 },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::space::BAYS;

    #[test]
    fn oxygen_spreads_and_stays_within_bounds() {
        let (mut air, bay, at) = (Air::default(), &BAYS[0], v(40.0, 30.0, 0.0));
        air.give(at, bay, 5.0);
        assert!((air.at(at, bay) - 1.0).abs() < 1e-6);
        let was = air.mean();
        (0..600).for_each(|_| air.settle());
        assert!(air.at(v(-40.0, 3.0, 0.0), bay) > 0.003 && air.at(at, bay) < 0.05);
        assert!((air.mean() - was).abs() < was * 0.4);
        air.shift(-1.0);
        assert!(air.mean().abs() < 1e-9);
    }

    #[test]
    fn each_way_pays_where_it_should() {
        let only = |n: usize| std::array::from_fn(|k| if k == n { 1.0 } else { 0.0 });
        let bay = &BAYS[4];
        let (top, bottom) = (light(v(0.0, bay.deep - 2.0, 0.0), bay, false), light(v(0.0, 2.0, 0.0), bay, false));
        let gain = |n, light, heat| income(&only(n), 3.0, light, heat, true)[n] - keep(&only(n), 10, 1.0);
        assert!(gain(1, top, 0.0) > 0.0 && gain(1, bottom, 0.0) < 0.0);
        assert!(gain(3, bottom, 1.0) > 0.0 && gain(3, bottom, 0.0) < 0.0 && gain(4, top, 0.0) > 0.0);
        assert!(worth(&only(2), 0.4) > worth(&only(0), 0.4) * 1.8 && worth(&only(2), 0.0) < worth(&only(0), 0.0));
    }
}
