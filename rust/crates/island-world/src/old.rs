//! A save of version 1, as the last server to write one had it. Its fields are known only by their places, so these
//! structs are never changed, whatever is added to the world. What they hold of the rest of the world (the sky, the
//! crowd, the bodies) has not changed since; were it to, it would have to be kept here as it was too.

use crate::animal::{Body, Cause, Doing};
use crate::{crowd, sky, Stage, Tally};
use island_core::land::Cell;
use island_core::{Kind, Land, Rng, Sector, Vec2};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Serialize, Deserialize)]
struct Genes {
    speed: f32,
    sense: f32,
    thrift: f32,
    size: f32,
    coat: [f32; 3],
}

#[derive(Serialize, Deserialize)]
struct Animal {
    id: u32,
    kind: Kind,
    female: bool,
    at: Vec2,
    velocity: Vec2,
    age: f32,
    hunger: f32,
    thirst: f32,
    health: f32,
    stamina: f32,
    group: u32,
    genes: Genes,
    breed_in: f32,
    doing: Doing,
    goal: Vec2,
    prey: Option<u32>,
    chase_from: f64,
    busy_until: f64,
    strike_at: f64,
    sick_until: f64,
    immune_until: f64,
    ward: Option<(String, String)>,
    cause: Cause,
    push: Vec2,
    sought: Vec2,
    nearest: f32,
    held_up: f32,
    shun: Vec<(Vec2, f64)>,
    seek_water_at: f64,
}

#[derive(Serialize, Deserialize)]
struct World {
    land: Land,
    number: u32,
    rng: Rng,
    tick: u64,
    time: f64,
    open: BTreeSet<Sector>,
    grass: BTreeMap<Sector, Vec<f32>>,
    fires: BTreeMap<Cell, f32>,
    scorched: BTreeMap<Cell, f32>,
    animals: Vec<Animal>,
    bodies: Vec<Body>,
    next_id: u32,
    next_group: u32,
    sky: sky::Sky,
    mood: f32,
    stage: Stage,
    stage_for: f32,
    lost: BTreeSet<Kind>,
    unpaired: [u8; 5],
    storm_until: f64,
    season: u8,
    crowd: crowd::Crowd,
    ended: bool,
    tally: Tally,
    last_order: String,
    births: Vec<(u32, usize)>,
}

/// The world of a save of version 1. It is written anew by its fields' names and read as any save is, so whatever
/// has been added since is filled in as for a save from before it.
pub fn read(body: &[u8]) -> Option<crate::World> {
    let old: World = postcard::from_bytes(body).ok()?;
    rmp_serde::from_slice(&rmp_serde::to_vec_named(&old).ok()?).ok()
}

/// A world of today as version 1 would have saved it: what came after is left out.
#[cfg(test)]
pub fn written(world: &crate::World) -> Vec<u8> {
    let old: World = rmp_serde::from_slice(&rmp_serde::to_vec_named(world).expect("by names")).expect("a world as it was");
    let mut out = crate::SAVE_MARK.to_vec();
    out.extend(crate::SAVE_BY_PLACE.to_le_bytes());
    postcard::to_extend(&old, out).expect("a save by place")
}
