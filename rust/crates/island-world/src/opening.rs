//! New land is a scene: the world goes slowly while the mist rolls off it, the name of whoever opened it is written over
//! it and the first animals walk in. The land is the world's from the moment it is opened; only viewers see it under
//! its mist till its scene, which waits for the end of a bout. It goes by the clock on the wall, as a bout does.

use crate::saga::Led;
use crate::World;
use island_core::land::HEX_WAYS;
use island_core::{feed, Hex, Land, Vec2, HEX, HEX_INNER};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// Seconds of a scene for a viewer's land, and of one for land that opened of itself.
const LONG: f64 = 12.0;
const SHORT: f64 = 4.0;
/// How fast the world goes meanwhile: while the mist lifts, and as the animals walk in.
const SLOW: f32 = 0.35;
const WALKS: f32 = 0.7;
/// The most animals that are seen to walk in.
const FIRST: usize = 14;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Opening {
    hex: Hex,
    title: String,
    long: f64,
    gone: f64,
}

impl Opening {
    /// When the mist is let go: the camera is up by then.
    fn lifts(&self) -> f64 {
        if self.long > SHORT { 2.4 } else { 0.4 }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Openings {
    waiting: VecDeque<Opening>,
    on: Option<Opening>,
}

impl Openings {
    /// Whether one is on or is to come: no bout begins then.
    #[must_use]
    pub fn idle(&self) -> bool {
        self.on.is_none() && self.waiting.is_empty()
    }

    pub(crate) fn pace(&self) -> f32 {
        self.on.as_ref().map_or(1.0, |on| if on.gone < on.lifts() + 2.0 { SLOW } else { WALKS })
    }
}

impl World {
    pub(crate) fn land_opens(&mut self, hex: Hex, by: Option<&str>) {
        let (title, long) = by.map_or_else(|| ("Новая земля".to_owned(), SHORT), |by| (format!("Земля {by}"), LONG));
        self.openings.waiting.push_back(Opening { hex, title, long, gone: 0.0 });
    }

    /// Whether viewers still see a hex under its mist.
    #[must_use]
    pub fn veiled(&self, hex: Hex) -> bool {
        self.openings.waiting.iter().any(|one| one.hex == hex) || self.openings.on.as_ref().is_some_and(|on| on.hex == hex && on.gone < on.lifts())
    }

    /// The scene that is on, as it is sent to viewers.
    #[must_use]
    pub fn opening_told(&self) -> Option<feed::Opening> {
        self.openings.on.as_ref().map(|on| feed::Opening { hex: on.hex, title: on.title.clone(), long: on.long as f32, gone: on.gone as f32 })
    }

    /// `seconds` of the wall's clock have passed. Whoever keeps the world running calls this beside `step`.
    pub fn openings_step(&mut self, seconds: f32) {
        if self.ended {
            self.openings = Openings::default();
            return;
        }
        let Some(mut on) = self.openings.on.take() else {
            if self.bouts.on.is_none() {
                self.openings.on = self.openings.waiting.pop_front();
            }
            return;
        };
        let was = on.gone;
        on.gone += f64::from(seconds);
        if was < on.lifts() && on.gone >= on.lifts() {
            self.walk_in(on.hex);
        }
        if on.gone < on.long {
            self.openings.on = Some(on);
        }
    }

    /// Those who are on the new land come into it from beside the old, while no one sees it yet.
    fn walk_in(&mut self, hex: Hex) {
        let middle = Land::hex_middle(hex);
        let beside = |next: &Hex| self.hexes.contains(next) && !self.openings.waiting.iter().any(|one| one.hex == *next);
        let Some(out) = HEX_WAYS.into_iter().zip(Land::hexes_beside(hex)).find(|(_, next)| beside(next)).map(|(out, _)| out) else { return };
        let here: Vec<u32> = self.animals.iter().filter(|a| a.health > 0.0 && a.tale.led.is_none() && Land::hex_of(a.at) == hex).take(FIRST).map(|a| a.id).collect();
        for (n, id) in here.into_iter().enumerate() {
            let aside = out.perp() * ((n % 5) as f32 - 2.0) * 0.13 * HEX;
            let from = self.nearest_land(middle + out * (HEX_INNER - 130.0 - 70.0 * (n / 5) as f32) + aside, 240.0);
            let to = self.nearest_land(middle - out * 200.0 + aside, 400.0);
            let (Some(from), Some(to)) = (from, to) else { continue };
            if self.isle_at(from) != self.isle_at(to) {
                continue;
            }
            let until = self.time + 14.0;
            if let Some(a) = self.animals.iter_mut().find(|a| a.id == id) {
                (a.at, a.velocity, a.goal, a.prey) = (from, Vec2::ZERO, to, None);
                a.tale.led = Some(Led { to, run: true, until });
            }
        }
        self.look();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Power, DT, TICKS};

    fn live(world: &mut World, seconds: f64) {
        let mut due = 0.0;
        for _ in 0..(seconds * TICKS as f64) as u64 {
            world.openings_step(DT);
            world.bouts_step(DT);
            due += world.pace();
            if due >= 1.0 {
                due -= 1.0;
                world.step();
            }
            world.events.clear();
        }
    }

    #[test]
    fn bought_land_lies_under_its_mist_till_its_scene_and_then_is_walked_into() {
        let mut world = World::new(7, 1);
        live(&mut world, 3.0);
        let before = world.hexes.clone();
        world.cast(Power::NewLand, None, "Аня", Vec2::ZERO).expect("land");
        let new = *world.hexes.difference(&before).next().expect("a hex");
        assert!(world.veiled(new) && !before.iter().any(|hex| world.veiled(*hex)));
        live(&mut world, 1.0);
        let told = world.opening_told().expect("a scene");
        assert_eq!((told.hex, told.title.as_str(), told.long), (new, "Земля Аня", 12.0));
        assert!(world.pace() < 0.5, "time goes slowly");
        live(&mut world, 3.0);
        assert!(!world.veiled(new));
        let within = |world: &World| world.animals.iter().filter(|a| Land::hex_of(a.at) == new).count();
        assert!(within(&world) > 0, "someone walks in");
        live(&mut world, 9.0);
        assert!(world.opening_told().is_none() && world.pace() == 1.0 && world.openings.idle());
    }

    #[test]
    fn the_scene_waits_for_the_end_of_a_bout_and_a_restart_does_not_lose_it() {
        let mut world = World::new(7, 1);
        for _ in 0..150 {
            if world.bouts.on.is_some() {
                break;
            }
            live(&mut world, 1.0);
        }
        let before = world.hexes.clone();
        world.cast(Power::NewLand, None, "Аня", Vec2::ZERO).expect("land");
        let new = *world.hexes.difference(&before).next().expect("a hex");
        live(&mut world, 30.0);
        assert!(world.bouts.on.is_some() && world.opening_told().is_none() && world.veiled(new));
        let mut world = World::load(&world.save()).expect("a save");
        for _ in 0..120 {
            if world.bouts.on.is_none() {
                break;
            }
            live(&mut world, 1.0);
        }
        live(&mut world, 1.0);
        assert!(world.bouts.on.is_none() && world.opening_told().is_some(), "at once after it");
        live(&mut world, 12.0);
        assert!(world.openings.idle() && !world.veiled(new));
    }
}
