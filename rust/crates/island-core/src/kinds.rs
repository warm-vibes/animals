//! The kinds of animals and how each lives: the game's own numbers (`data/config/species.json`) where the two
//! worlds agree on what a number means, seconds and world units throughout.

use serde::{Deserialize, Serialize};

/// In the order of the game's art and of the feed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum Kind {
    Deer,
    Fox,
    Wolf,
    Hare,
    Grouse,
}

impl Kind {
    pub const ALL: [Self; 5] = [Self::Deer, Self::Fox, Self::Wolf, Self::Hare, Self::Grouse];

    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }

    #[must_use]
    pub fn of(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }

    #[must_use]
    pub const fn life(self) -> &'static Life {
        &LIVES[self as usize]
    }
}

/// How a kind keeps company.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Company {
    Herd,
    Pack,
    Alone,
}

pub struct Life {
    /// The name of its sheet among the game's sprites, and how it is drawn (`visuals.json`).
    pub art: &'static str,
    pub scale: f32,
    pub stride: f32,
    pub walk_frames: usize,
    /// One of it; many of them; «у …» of them.
    pub one: &'static str,
    pub many: &'static str,
    pub of_many: &'static str,
    pub walk: f32,
    pub run: f32,
    /// How far it sees prey, or danger.
    pub sight: f32,
    /// Hunger and thirst gained a second, of 100.
    pub hunger: f32,
    pub thirst: f32,
    pub grown_at: f32,
    pub old_at: f32,
    pub dies_by: f32,
    pub litter: (f32, usize),
    pub breeds_every: f32,
    /// The hungriest a mother may be.
    pub breeds_under: f32,
    /// How many a sector of good land carries.
    pub per_sector: f32,
    /// How many the first land begins with, a sector.
    pub founders: f32,
    pub company: Company,
    pub prey: &'static [Kind],
    /// Meat on its body.
    pub meat: f32,
    /// Grass eaten a second while grazing, of a cell's full sward, and the hunger a second it stills.
    pub grazes: (f32, f32),
    /// How often a strike at it lands.
    pub caught: f32,
}

const LIVES: [Life; 5] = [
    Life {
        art: "herbivore", scale: 0.85, stride: 26.0, walk_frames: 6, one: "олень", many: "олени", of_many: "оленей",
        walk: 70.0, run: 112.0, sight: 230.0, hunger: 0.42, thirst: 0.3, grown_at: 90.0, old_at: 1400.0, dies_by: 1680.0,
        litter: (1.5, 2), breeds_every: 200.0, breeds_under: 45.0, per_sector: 34.0, founders: 20.0, company: Company::Herd,
        prey: &[], meat: 240.0, grazes: (0.016, 7.0), caught: 0.3,
    },
    Life {
        art: "predator", scale: 0.72, stride: 30.0, walk_frames: 6, one: "лиса", many: "лисы", of_many: "лис",
        walk: 95.0, run: 128.0, sight: 480.0, hunger: 0.24, thirst: 0.18, grown_at: 60.0, old_at: 1200.0, dies_by: 1440.0,
        litter: (2.0, 3), breeds_every: 170.0, breeds_under: 50.0, per_sector: 4.5, founders: 2.2, company: Company::Alone,
        prey: &[Kind::Hare, Kind::Grouse], meat: 60.0, grazes: (0.0, 0.0), caught: 0.0,
    },
    Life {
        art: "wolf", scale: 0.92, stride: 36.0, walk_frames: 6, one: "волк", many: "волки", of_many: "волков",
        walk: 102.0, run: 138.0, sight: 560.0, hunger: 0.24, thirst: 0.18, grown_at: 200.0, old_at: 1600.0, dies_by: 1920.0,
        litter: (2.8, 4), breeds_every: 330.0, breeds_under: 60.0, per_sector: 2.6, founders: 1.1, company: Company::Pack,
        prey: &[Kind::Deer, Kind::Hare], meat: 90.0, grazes: (0.0, 0.0), caught: 0.0,
    },
    Life {
        art: "hare", scale: 0.6, stride: 22.0, walk_frames: 5, one: "заяц", many: "зайцы", of_many: "зайцев",
        walk: 62.0, run: 115.0, sight: 170.0, hunger: 0.3, thirst: 0.25, grown_at: 40.0, old_at: 560.0, dies_by: 720.0,
        litter: (3.0, 5), breeds_every: 70.0, breeds_under: 40.0, per_sector: 14.0, founders: 5.0, company: Company::Alone,
        prey: &[], meat: 60.0, grazes: (0.004, 6.0), caught: 0.28,
    },
    Life {
        art: "scavenger", scale: 0.7, stride: 18.0, walk_frames: 6, one: "тетерев", many: "тетерева", of_many: "тетеревов",
        walk: 84.0, run: 121.0, sight: 260.0, hunger: 0.12, thirst: 0.2, grown_at: 30.0, old_at: 1000.0, dies_by: 1200.0,
        litter: (3.0, 5), breeds_every: 110.0, breeds_under: 45.0, per_sector: 15.0, founders: 7.0, company: Company::Herd,
        prey: &[], meat: 40.0, grazes: (0.002, 2.5), caught: 0.2,
    },
];
