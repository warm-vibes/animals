//! What a server sends and a viewer draws. Every two seconds of the world come as one small file a sector that
//! has life in it (`Patch`) and one for the whole world (`Beat`): the camera, the sky, the news. None of them
//! ever changes once written, so anything between a server and its viewers may keep them.

use crate::{Hex, Land, Sector};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What an animal is doing, as it is drawn.
pub const STANDING: i32 = 0;
pub const EATING: i32 = 1;
pub const HURRYING: i32 = 2;
pub const RESTING: i32 = 3;

/// The state of an animal that says most of it at a glance: its mother dead and itself small; past the age its kind
/// grows old at; with young that are not grown; the only one of its kind.
pub const ORPHAN: u8 = 1;
pub const ELDER: u8 = 2;
pub const MOTHER: u8 = 3;
pub const LAST: u8 = 4;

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

/// Left out of what is sent: every card of every animal is in every stretch, and few have anything here.
fn nothing<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

/// An animal as a viewer draws it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Card {
    /// `Kind` by its index.
    pub kind: u8,
    /// Its size, in hundredths of its kind's.
    pub size: u16,
    pub name: String,
    /// Who cares for it, or nothing: «Аня», «Аня и ещё 2».
    pub ward: String,
    /// Its coat against its kind's, a tint: red, green and blue in hundredths.
    pub coat: [u8; 3],
    pub sick: bool,
    /// Which generation of its keeper's line it is; 0 for one no one cares for.
    #[serde(default, skip_serializing_if = "nothing")]
    pub line: u16,
    /// `ORPHAN`, `ELDER`, `MOTHER`, `LAST`, or 0 for none of them.
    #[serde(default, skip_serializing_if = "nothing")]
    pub state: u8,
    /// The rare change it was born with, a `Mark` by its number; 0 for none. What follows is told only of the few
    /// it is true of, so that a stretch of the feed stays its size.
    #[serde(default, skip_serializing_if = "nothing")]
    pub mark: u8,
    /// The light under it, red, green and blue; black is no light.
    #[serde(default, skip_serializing_if = "dark")]
    pub aura: [u8; 3],
    /// Just born, and marked: it sparkles.
    #[serde(default, skip_serializing_if = "no")]
    pub fresh: bool,
    /// Its name is written over it: a legend, or one something is happening to.
    #[serde(default, skip_serializing_if = "no")]
    pub noted: bool,
    /// The marking of its breed; no pattern for one of none.
    #[serde(default, skip_serializing_if = "nothing")]
    pub dress: Dress,
    /// `YOUNG` or `OLD`, and one of `NEWBORN`, `HURT`, `DYING`, `COURTING`, `FLEEING`: for its voice.
    #[serde(default, skip_serializing_if = "nothing")]
    pub age: u8,
    #[serde(default, skip_serializing_if = "nothing")]
    pub feel: u8,
    /// It came out of a bout alive.
    #[serde(default, skip_serializing_if = "no")]
    pub scar: bool,
}

/// A marking over a coat: its colour, and where it is: 1 the back, 2 the legs, 3 the head; 0 for none. Sent as those
/// four numbers, since most of a kind may wear one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "[u8; 4]", into = "[u8; 4]")]
pub struct Dress {
    pub colour: [u8; 3],
    pub pattern: u8,
}

impl From<[u8; 4]> for Dress {
    fn from([red, green, blue, pattern]: [u8; 4]) -> Self {
        Self { colour: [red, green, blue], pattern }
    }
}

impl From<Dress> for [u8; 4] {
    fn from(dress: Dress) -> Self {
        let [red, green, blue] = dress.colour;
        [red, green, blue, dress.pattern]
    }
}

const fn dark(colour: &[u8; 3]) -> bool {
    matches!(colour, [0, 0, 0])
}

const fn no(said: &bool) -> bool {
    !*said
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
    /// `[column, row, how trodden 0..255]` of each cell of path, as cells on fire are told.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub paths: Vec<u8>,
    /// `[x, y, sort, how much of it in hundredths, whose]` of each thing that stands on it, by `Sort`; whose is a kind by its
    /// index, or -1.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sites: Vec<i32>,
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
    /// What is seen in the sky of the world's omens, each 0 to 1: a full moon, a rainbow, how far a comet has come,
    /// stars that fall.
    #[serde(default, skip_serializing_if = "nothing")]
    pub moon: f32,
    #[serde(default, skip_serializing_if = "nothing")]
    pub rainbow: f32,
    #[serde(default, skip_serializing_if = "nothing")]
    pub comet: f32,
    #[serde(default, skip_serializing_if = "nothing")]
    pub stars: f32,
}

/// Something told over the picture.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Said {
    /// What the camera shows, for some seconds.
    Caption { at: f32, text: String, seconds: f32 },
    /// News: `tone` is "good", "bad", "gold", "hell" or "plain"; and for a sound of their own "loss" for one that was
    /// loved, "evolve" for a kind that has changed, "wonder" for what nobody has seen before. `ring` is `SEEN`, `HEARD` or `FELT`.
    News {
        at: f32,
        text: String,
        tone: String,
        #[serde(default = "felt")]
        ring: u8,
        /// Kept in the chronicle and not shown over the picture.
        #[serde(default, skip_serializing_if = "no")]
        log: bool,
        /// Where it happened, for whoever wants to look: the animal it happened to, 0 for none; and its own number, by which
        /// it is found again.
        #[serde(default, skip_serializing_if = "nothing")]
        place: Option<[i32; 2]>,
        #[serde(default, skip_serializing_if = "nothing")]
        who: u32,
        #[serde(default, skip_serializing_if = "nothing")]
        n: u64,
    },
}

/// A bout: one animal, what comes for it, and the rounds in which viewers choose how it runs. Side 0 is for it, side 1
/// against it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bout {
    pub n: u32,
    /// `OMEN`, `ROUND`, `REVEAL`, `LAST` or `OUTCOME`, and the seconds it has left as the stretch ends.
    pub phase: u8,
    pub round: u8,
    pub left: f32,
    pub hero: u32,
    pub name: String,
    pub kind: u8,
    pub foe: String,
    pub line: String,
    /// The three moves of each side in a word, and the names of their pictures: move `n` of side 0 beats move `n` of side
    /// 1, which beats move `n + 1` of side 0.
    pub moves: [[String; 3]; 2],
    pub pics: [[String; 3]; 2],
    /// The move the place favours, of side 0; and what each side likes best when nobody chooses for it.
    pub best: u8,
    pub habits: [u8; 2],
    /// How far they are apart, in paws from 0 to 5.
    pub gap: u8,
    /// How many have chosen for each side, and who did last.
    pub people: [u32; 2],
    #[serde(skip_serializing_if = "nothing")]
    pub push: Option<(String, u8)>,
    /// Once the round is over: what was chosen, how many chose what, what it did to the gap, and that in words.
    #[serde(skip_serializing_if = "nothing")]
    pub chosen: Option<[u8; 2]>,
    pub marks: [[u32; 3]; 2],
    pub delta: i8,
    pub told: String,
    /// The last card laid into the round: whose, its name, and what it does.
    #[serde(skip_serializing_if = "nothing")]
    pub card: Option<(String, String, String)>,
    /// In the last chance, how near it is to getting away, of 100.
    pub steps: u8,
    /// How it came out: whether it lives, in words, by what turn, whose hand it was, and whom to care for after it.
    pub lives: bool,
    pub title: String,
    pub after: String,
    pub decided: String,
    #[serde(skip_serializing_if = "nothing")]
    pub next: Option<(u32, String)>,
    /// Who reads the other side best just now, and how many rounds in a row.
    #[serde(skip_serializing_if = "nothing")]
    pub seer: Option<(String, u16)>,
}

/// A card a viewer has played: when, who, and what it was. `icon` is a power's name, and `kind` whom it is for.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Play {
    pub at: f32,
    pub by: String,
    pub name: String,
    pub icon: String,
    pub good: bool,
    pub rank: u8,
    pub price: u32,
    pub kind: Option<u8>,
}

/// New land being shown: which, what is written over it, how many seconds of it have gone as the stretch ends, and how
/// many it has.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Opening {
    pub hex: Hex,
    pub title: String,
    pub gone: f32,
    pub long: f32,
}

pub const OMEN: u8 = 1;
pub const ROUND: u8 = 2;
pub const REVEAL: u8 = 3;
pub const LAST_CHANCE: u8 = 4;
pub const OUTCOME: u8 = 5;

/// How a line of the news is told: only shown; with a sound; and with a phone shaken for it as well, as every line
/// was before this was told.
pub const SEEN: u8 = 0;
pub const HEARD: u8 = 1;
pub const FELT: u8 = 2;

const fn felt() -> u8 {
    FELT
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
    /// The sectors with open land in them. A page from before the hexes shows each of them whole.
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
    /// The breeds that live now with their numbers, the largest first: «белые олени 14».
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub breeds: Vec<String>,
    /// The hexes that are open; the rest lie under mist. None from a server from before them.
    #[serde(default)]
    pub hexes: Vec<Hex>,
    /// Of a world that has died: that it did, and by whose hand. Empty while it lives.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
    /// The bout that is on, and else the seconds till the next.
    #[serde(default, skip_serializing_if = "nothing")]
    pub bout: Option<Bout>,
    #[serde(default, skip_serializing_if = "nothing")]
    pub next_bout: f32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub plays: Vec<Play>,
    #[serde(default, skip_serializing_if = "nothing")]
    pub land: Option<Opening>,
}

impl Beat {
    /// The open hexes, or those that stand for the open sectors of a server that tells of no hexes.
    #[must_use]
    pub fn open_hexes(&self) -> Vec<Hex> {
        if self.hexes.is_empty() { self.open.iter().flat_map(|sector| Land::hexes_in(*sector)).collect() } else { self.hexes.clone() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sectors_of_a_beat_from_before_the_hexes_stand_for_them() {
        let beat = Beat { open: vec![(0, 0), (-1, 2)], hexes: vec![(3, -1)], ..Beat::default() };
        assert_eq!(beat.open_hexes(), vec![(3, -1)]);
        let old = Beat { hexes: Vec::new(), ..beat };
        assert_eq!(old.open_hexes(), [Land::hexes_in((0, 0)), Land::hexes_in((-1, 2))].concat());
    }
}
