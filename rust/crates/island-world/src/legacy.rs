//! A world as version 1 of the save kept it: bare postcard, where a field is known only by its place, so the shapes
//! below must stay to the letter what they were then. It is read into its shape and written again by names, and the
//! present structs then read it as they read any older save, each field added since filled in with its default. So
//! a world still kept that way loads whatever has been added to the living one.
//!
//! There were two such shapes under the one number: animals learnt to give up on what they cannot reach, and the
//! world to count how long a kind has had no pair, without the number being raised.

use crate::animal::{Cause, Doing};
use crate::sky::{Force, Spell};
use crate::{Power, Stage};
use island_core::land::Cell;
use island_core::{Kind, Land, Rng, Sector, Vec2};
use serde::de::DeserializeOwned;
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
struct Body {
    at: Vec2,
    kind: Kind,
    meat: f32,
    whole: f32,
    until: f64,
}

#[derive(Serialize, Deserialize)]
struct Sky {
    spell: Spell,
    spell_until: f64,
    level: f32,
    forces: Vec<(Force, f64)>,
}

#[derive(Serialize, Deserialize)]
struct Vote {
    choices: Vec<Power>,
    closes: f64,
    ballots: BTreeMap<String, usize>,
}

#[derive(Serialize, Deserialize)]
struct Crowd {
    vote: Option<Vote>,
    next_vote: f64,
    rounds: usize,
    cheers: BTreeMap<String, Kind>,
    next_gift: f64,
}

#[derive(Serialize, Deserialize)]
struct Tally {
    born: u64,
    died: u64,
    kills: u64,
    good: u32,
    bad: u32,
}

/// An animal and the world of one shape: `more` is what the later one has at the end of an animal, `kept` what it
/// has in the middle of the world.
macro_rules! shape {
    ($animal:ident, $world:ident, { $($more:tt)* }, { $($kept:tt)* }) => {
        #[derive(Serialize, Deserialize)]
        struct $animal {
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
            $($more)*
        }

        #[derive(Serialize, Deserialize)]
        struct $world {
            land: Land,
            number: u32,
            rng: Rng,
            tick: u64,
            time: f64,
            open: BTreeSet<Sector>,
            grass: BTreeMap<Sector, Vec<f32>>,
            fires: BTreeMap<Cell, f32>,
            scorched: BTreeMap<Cell, f32>,
            animals: Vec<$animal>,
            bodies: Vec<Body>,
            next_id: u32,
            next_group: u32,
            sky: Sky,
            mood: f32,
            stage: Stage,
            stage_for: f32,
            lost: BTreeSet<Kind>,
            $($kept)*
            season: u8,
            crowd: Crowd,
            ended: bool,
            tally: Tally,
            last_order: String,
            births: Vec<(u32, usize)>,
        }
    };
}

shape!(FirstAnimal, FirstWorld, {}, {});
// What the later shape added is nought when it is filled in from the first one, as in an animal just born.
shape!(
    LaterAnimal,
    LaterWorld,
    {
        #[serde(default)]
        push: Vec2,
        #[serde(default)]
        sought: Vec2,
        #[serde(default)]
        nearest: f32,
        #[serde(default)]
        held_up: f32,
        #[serde(default)]
        shun: Vec<(Vec2, f64)>,
        #[serde(default)]
        seek_water_at: f64,
    },
    {
        #[serde(default)]
        unpaired: [u8; 5],
        #[serde(default)]
        storm_until: f64,
    }
);

/// Reads bytes kept by place: only when they are of this shape to the last one, so that neither shape is taken for
/// the other.
fn by_place<T: DeserializeOwned>(body: &[u8]) -> Option<T> {
    postcard::take_from_bytes(body).ok().filter(|(_, left)| left.is_empty()).map(|(world, _)| world)
}

/// One shape as another that knows the same names and fills in the rest.
fn by_name<T: DeserializeOwned>(from: &impl Serialize) -> Option<T> {
    rmp_serde::from_slice(&rmp_serde::to_vec_named(from).ok()?).ok()
}

/// The body of a version 1 save as the present world; None when it cannot be read.
pub fn read(body: &[u8]) -> Option<crate::World> {
    let later = by_place::<LaterWorld>(body).or_else(|| by_name(&by_place::<FirstWorld>(body)?))?;
    by_name(&later)
}

/// A present world as version 1 kept it in its later shape, or in its first, without what has been added since:
/// for the tests.
#[cfg(test)]
pub fn written(world: &crate::World, first: bool) -> Vec<u8> {
    if first {
        postcard::to_stdvec(&by_name::<FirstWorld>(world).expect("the first shape")).expect("written by place")
    } else {
        postcard::to_stdvec(&by_name::<LaterWorld>(world).expect("the later shape")).expect("written by place")
    }
}
