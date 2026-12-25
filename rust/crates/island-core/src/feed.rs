//! What a server sends and a viewer draws. Every two seconds of the world come as one small file a sector that
//! has life in it (`Patch`) and one for the whole world (`Beat`): the camera, the sky, the news. None of them
//! ever changes once written, so anything between a server and its viewers may keep them.

use crate::Sector;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What an animal is doing, as it is drawn.
pub const STANDING: i32 = 0;
pub const EATING: i32 = 1;
pub const HURRYING: i32 = 2;
pub const RESTING: i32 = 3;

/// How old an animal is, as it is heard; 0 for a grown one.
pub const YOUNG: u8 = 1;
pub const OLD: u8 = 2;
/// What is happening to it, as it is heard; 0 for nothing out of the way.
pub const NEWBORN: u8 = 1;
pub const HURT: u8 = 2;
pub const DYING: u8 = 3;
pub const COURTING: u8 = 4;
/// A hunter that runs for its own life; one that hurries otherwise is after its prey.
pub const FLEEING: u8 = 5;

/// An animal as a viewer draws it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Card {
    /// `Kind` by its index.
    pub kind: u8,
    /// Its size, in hundredths of its kind's.
    pub size: u16,
    pub name: String,
    /// Who cares for it, or nothing.
    pub ward: String,
    /// Its coat against its kind's, a tint: red, green and blue in hundredths.
    pub coat: [u8; 3],
    pub sick: bool,
    /// `YOUNG` or `OLD`, and one of `NEWBORN`, `HURT`, `DYING`, `COURTING`, `FLEEING`: for its voice. Told only of those it is
    /// true of, so that a stretch of the feed stays its size.
    #[serde(default, skip_serializing_if = "usual")]
    pub age: u8,
    #[serde(default, skip_serializing_if = "usual")]
    pub feel: u8,
}

const fn usual(told: &u8) -> bool {
    *told == 0
}

/// One sector for one stretch: where its animals were at each look, and its ground.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Patch {
    /// For each look, `[id, x, y, doing]` of every animal in the sector then, in whole world units.
    pub looks: Vec<Vec<i32>>,
    pub who: BTreeMap<u32, Card>,
    /// `[x, y, kind, how eaten 0..2]` of each body.
    pub bodies: Vec<i32>,
    /// The grass of each cell, row by row, 0 bare to 15 full, as hex digits.
    pub grass: String,
    /// `[column, row]` in the sector of each cell on fire, and of each scorched.
    pub fire: Vec<u8>,
    pub scorched: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Shot {
    /// Seconds into the stretch.
    pub at: f32,
    pub x: f32,
    pub y: f32,
    pub zoom: f32,
    /// The camera leapt here: nothing to glide over from the look before.
    pub cut: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Sky {
    /// 0 spring to 3 winter, and how far through it, of 1.
    pub season: u8,
    pub through: f32,
    pub year: u32,
    pub light: [f32; 3],
    pub rain: f32,
    pub snow: f32,
    pub fog: f32,
    pub heat: f32,
    /// The lakes' level, -1 dry to 1 full.
    pub level: f32,
}

/// Something told over the picture.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Said {
    /// What the camera shows, for some seconds.
    Caption { at: f32, text: String, seconds: f32 },
    /// News: `tone` is "good", "bad", "gold", "hell" or "plain"; and for a sound of their own "loss" for one that was
    /// loved, "evolve" for a kind that has changed, "wonder" for what nobody has seen before.
    News { at: f32, text: String, tone: String },
}

/// The whole world for one stretch.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Beat {
    pub n: u64,
    /// How long the stretch is, in seconds of the world, and how many looks it has.
    pub long: f32,
    pub seed: u64,
    /// Which world this is: the first, or the one after so many ends.
    pub number: u32,
    pub shots: Vec<Shot>,
    pub sky: Sky,
    pub said: Vec<Said>,
    /// The animal the camera follows, if any.
    pub follow: Option<u32>,
    /// Harmony, 0 hell to 100 a golden age.
    pub mood: f32,
    /// The sectors that are open; the rest lie under mist.
    pub open: Vec<Sector>,
    /// Which of them have a patch this stretch.
    pub alive: Vec<Sector>,
    /// How many of each kind live, in the kinds' order.
    pub counts: [u32; 5],
    /// 0 calm, 1 a golden age, 2 hell.
    pub stage: u8,
    /// Blows from the sky: seconds into the stretch, and where.
    pub flashes: Vec<(f32, f32, f32)>,
    /// Where the herds are, for a view from far off: `[x, y, kind, how many]`, a kind in a quarter of a sector.
    /// Told every third stretch; untold, the last telling holds.
    #[serde(default)]
    pub herds: Option<Vec<[i32; 4]>>,
}
