//! The land. It has no edge: any place has ground, the same from the seed on every machine. Sea and lakes are
//! where the noise runs low, so the land comes as shores, islands and inland water of its own accord. What is
//! kept and sent is kept by sectors, squares of `SECTOR_CELLS` cells of grass a side; no viewer sees those. What
//! the mist draws back from is a hex, a cell of a honeycomb laid over the same land.

use crate::noise::fbm;
use crate::rng::{at, unit};
use glam::Vec2;
use serde::{Deserialize, Serialize};

/// A cell of grass, in world units, and a sector of them.
pub const CELL: f32 = 96.0;
pub const SECTOR_CELLS: i32 = 32;
pub const SECTOR: f32 = CELL * SECTOR_CELLS as f32;

pub type Sector = (i32, i32);

/// From a hex's middle to its corners, in world units: a hex is two fifths of a sector.
pub const HEX: f32 = 1200.0;
/// From its middle to the middle of a side: half the root of three of that.
pub const HEX_INNER: f32 = HEX * HALF_ROOT_3;
const HALF_ROOT_3: f32 = 0.866_025_4;

/// A hex by its axial place: along its row, and its row. Its corners point up and down.
pub type Hex = (i32, i32);

/// The way out through each side of a hex, in the order of `Land::hexes_beside`.
pub const HEX_WAYS: [Vec2; 6] = [
    Vec2::new(1.0, 0.0),
    Vec2::new(0.5, HALF_ROOT_3),
    Vec2::new(-0.5, HALF_ROOT_3),
    Vec2::new(-1.0, 0.0),
    Vec2::new(-0.5, -HALF_ROOT_3),
    Vec2::new(0.5, -HALF_ROOT_3),
];
/// A cell by its column and row in the whole world.
pub type Cell = (i32, i32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Ground {
    Sea,
    Sand,
    Meadow,
    Forest,
    Dry,
    Swamp,
    Lake,
}

impl Ground {
    #[must_use]
    pub const fn water(self) -> bool {
        matches!(self, Self::Sea | Self::Lake)
    }

    /// How well grass grows on it, of a meadow's.
    #[must_use]
    pub const fn fertility(self) -> f32 {
        match self {
            Self::Meadow => 1.0,
            Self::Swamp => 0.7,
            Self::Forest => 0.6,
            Self::Dry => 0.25,
            Self::Sand => 0.05,
            Self::Sea | Self::Lake => 0.0,
        }
    }
}

/// What the noise says of a place, before it is called a ground.
#[derive(Debug, Clone, Copy)]
pub struct Fields {
    /// Above 0 is land.
    pub height: f32,
    pub lake: f32,
    pub wet: f32,
    pub dry: f32,
}

impl Fields {
    /// How far inside a lake the place is with the lakes at `level`: above 0 is water.
    #[must_use]
    pub fn lake_depth(&self, level: f32) -> f32 {
        if self.height > 0.03 { LAKE + LAKE_SWING * level - self.lake } else { -1.0 }
    }

    /// The ground with the lakes at `level`: 0 as usual, towards -1 in a drought, 1 after rains.
    #[must_use]
    pub fn ground(&self, level: f32) -> Ground {
        if self.height <= 0.0 {
            Ground::Sea
        } else if self.height > 0.03 && self.lake < LAKE + LAKE_SWING * level {
            Ground::Lake
        } else if self.height < 0.014 {
            Ground::Sand
        } else if self.wet > 0.6 {
            Ground::Forest
        } else if self.lake < LAKE + 0.07 && self.wet > 0.42 {
            Ground::Swamp
        } else if self.dry > 0.62 {
            Ground::Dry
        } else {
            Ground::Meadow
        }
    }
}

const LAKE: f32 = 0.27;
const LAKE_SWING: f32 = 0.05;

/// A tree, a bush, a stone: where its foot stands, which picture of the scenery sheet, how large.
#[derive(Debug, Clone, Copy)]
pub struct Prop {
    pub at: Vec2,
    pub picture: u8,
    pub scale: f32,
}

/// The pictures of the scenery sheet by group (`visuals.json` `props`), and each group's size.
const TREES_LARGE: (&[u8], f32) = (&[0, 1, 2], 1.4);
const TREES_SMALL: (&[u8], f32) = (&[3, 4], 1.05);
const BUSHES: (&[u8], f32) = (&[5, 6, 7, 8, 9], 0.42);
const FLOWERS: (&[u8], f32) = (&[10, 11, 12, 13, 14], 0.34);
const DRY: (&[u8], f32) = (&[15, 16, 17], 0.38);
const REEDS: (&[u8], f32) = (&[18, 19, 20, 21], 0.34);
const STONES: (&[u8], f32) = (&[22, 23], 0.3);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Land {
    pub seed: u64,
}

impl Land {
    fn height(&self, p: Vec2) -> f32 {
        let broad = fbm(self.seed, p.x / 5200.0, p.y / 5200.0, 3);
        let fine = fbm(self.seed ^ 0x51, p.x / 1300.0, p.y / 1300.0, 2);
        broad * 0.8 + fine * 0.2 - 0.445
    }

    fn lake(&self, p: Vec2) -> f32 {
        fbm(self.seed ^ 0xA7, p.x / 900.0, p.y / 900.0, 2)
    }

    #[must_use]
    pub fn fields(&self, p: Vec2) -> Fields {
        let s = self.seed;
        Fields {
            height: self.height(p),
            lake: self.lake(p),
            wet: fbm(s ^ 0x3D, p.x / 2100.0, p.y / 2100.0, 3),
            dry: fbm(s ^ 0xE9, p.x / 2600.0, p.y / 2600.0, 3),
        }
    }

    /// Whether the place is a lake with the lakes at `level`. The same answer as `ground` gives, for half the
    /// noise: every animal asks it of its next step every tick, and the kind of dry ground is nothing to a step.
    #[must_use]
    pub fn is_lake(&self, p: Vec2, level: f32) -> bool {
        self.height(p) > 0.03 && self.lake(p) < LAKE + LAKE_SWING * level
    }

    /// Whether the place is sea.
    #[must_use]
    pub fn is_sea(&self, p: Vec2) -> bool {
        self.height(p) <= 0.0
    }

    /// Whether the place is under water, sea or lake, with the lakes at `level`: `ground(..).water()` for less.
    #[must_use]
    pub fn is_water(&self, p: Vec2, level: f32) -> bool {
        let height = self.height(p);
        height <= 0.0 || (height > 0.03 && self.lake(p) < LAKE + LAKE_SWING * level)
    }

    /// The level of the lakes below which the place is dry ground; nothing where no lake can be, on the shore of
    /// the sea and under it.
    #[must_use]
    pub fn dries_at(&self, p: Vec2) -> Option<f32> {
        (self.height(p) > 0.03).then(|| (self.lake(p) - LAKE) / LAKE_SWING)
    }

    #[must_use]
    pub fn ground(&self, p: Vec2, level: f32) -> Ground {
        self.fields(p).ground(level)
    }

    #[must_use]
    pub fn sector_of(p: Vec2) -> Sector {
        ((p.x / SECTOR).floor() as i32, (p.y / SECTOR).floor() as i32)
    }

    #[must_use]
    pub fn cell_of(p: Vec2) -> Cell {
        ((p.x / CELL).floor() as i32, (p.y / CELL).floor() as i32)
    }

    #[must_use]
    pub fn middle_of(cell: Cell) -> Vec2 {
        Vec2::new((cell.0 as f32 + 0.5) * CELL, (cell.1 as f32 + 0.5) * CELL)
    }

    #[must_use]
    pub const fn sector_of_cell(cell: Cell) -> Sector {
        (cell.0.div_euclid(SECTOR_CELLS), cell.1.div_euclid(SECTOR_CELLS))
    }

    /// The hex a place lies in. A place on a side belongs to one of the two, always the same one.
    #[must_use]
    pub fn hex_of(p: Vec2) -> Hex {
        let row = p.y / (1.5 * HEX);
        let along = p.x / (2.0 * HEX_INNER) - row / 2.0;
        // The three places of a hex's cube add up to nought. Each is rounded, and the one rounded farthest gives
        // way to the other two.
        let round = |v: f32| (v + 0.5).floor();
        let third = -along - row;
        let (q, r, s) = (round(along), round(row), round(third));
        let (dq, dr, ds) = ((q - along).abs(), (r - row).abs(), (s - third).abs());
        if dq > dr && dq > ds {
            ((-r - s) as i32, r as i32)
        } else if dr > ds {
            (q as i32, (-q - s) as i32)
        } else {
            (q as i32, r as i32)
        }
    }

    #[must_use]
    pub fn hex_middle(hex: Hex) -> Vec2 {
        Vec2::new((hex.0 as f32 + hex.1 as f32 / 2.0) * 2.0 * HEX_INNER, hex.1 as f32 * 1.5 * HEX)
    }

    /// The six hexes about a hex, each through the side `HEX_WAYS` leads out of.
    #[must_use]
    pub const fn hexes_beside(hex: Hex) -> [Hex; 6] {
        let (q, r) = hex;
        [(q + 1, r), (q, r + 1), (q - 1, r + 1), (q - 1, r), (q, r - 1), (q + 1, r - 1)]
    }

    /// How far a place in a hex lies from each of its sides.
    #[must_use]
    pub fn from_sides(p: Vec2, hex: Hex) -> [f32; 6] {
        let out = p - Self::hex_middle(hex);
        HEX_WAYS.map(|way| HEX_INNER - out.dot(way))
    }

    /// The cells whose middles lie in a hex, row by row.
    #[must_use]
    pub fn hex_cells(hex: Hex) -> Vec<Cell> {
        let middle = Self::hex_middle(hex);
        let (from, to) = (Self::cell_of(middle - Vec2::new(HEX_INNER, HEX)), Self::cell_of(middle + Vec2::new(HEX_INNER, HEX)));
        (from.1..=to.1).flat_map(|row| (from.0..=to.0).map(move |column| (column, row))).filter(|cell| Self::hex_of(Self::middle_of(*cell)) == hex).collect()
    }

    /// The hexes whose middles lie in a sector: one to four of them, and each hex in one sector only.
    #[must_use]
    pub fn hexes_in(sector: Sector) -> Vec<Hex> {
        let corner = Vec2::new(sector.0 as f32, sector.1 as f32) * SECTOR;
        let (down, across) = (1.5 * HEX, 2.0 * HEX_INNER);
        let mut out = Vec::new();
        for r in (corner.y / down).floor() as i32..=((corner.y + SECTOR) / down).ceil() as i32 {
            let shift = r as f32 / 2.0;
            for q in (corner.x / across - shift).floor() as i32..=((corner.x + SECTOR) / across - shift).ceil() as i32 {
                if Self::sector_of(Self::hex_middle((q, r))) == sector {
                    out.push((q, r));
                }
            }
        }
        out
    }

    /// How much of a hex is land with the lakes as usual, of 1.
    #[must_use]
    pub fn hex_land_share(&self, hex: Hex) -> f32 {
        let cells = Self::hex_cells(hex);
        cells.iter().filter(|cell| !self.is_water(Self::middle_of(**cell), 0.0)).count() as f32 / cells.len() as f32
    }

    /// The hex where life begins, in or beside the home sector: the most land in it and in the six about it, and
    /// a lake of its own.
    #[must_use]
    pub fn home_hex(&self) -> Hex {
        let near = Self::hexes_in(self.home());
        let mut choice = near.clone();
        choice.extend(near.into_iter().flat_map(Self::hexes_beside));
        choice.sort_unstable();
        choice.dedup();
        let mut shares = std::collections::BTreeMap::new();
        let mut share = |hex: Hex| *shares.entry(hex).or_insert_with(|| self.hex_land_share(hex));
        let mut best = ((0, 0), f32::MIN);
        for hex in choice {
            let about = Self::hexes_beside(hex).into_iter().map(&mut share).sum::<f32>() / 6.0;
            let lakes = Self::hex_cells(hex).into_iter().filter(|cell| self.is_lake(Self::middle_of(*cell), 0.0)).count();
            let worth = share(hex) + about + if lakes >= 4 { 0.6 } else { 0.0 };
            if worth > best.1 {
                best = (hex, worth);
            }
        }
        best.0
    }

    /// The ground of each cell of a sector at its middle, row by row, with the lakes as usual.
    #[must_use]
    pub fn cells(&self, sector: Sector) -> Vec<Ground> {
        let mut out = Vec::with_capacity((SECTOR_CELLS * SECTOR_CELLS) as usize);
        for row in 0..SECTOR_CELLS {
            for column in 0..SECTOR_CELLS {
                let cell = (sector.0 * SECTOR_CELLS + column, sector.1 * SECTOR_CELLS + row);
                out.push(self.ground(Self::middle_of(cell), 0.0));
            }
        }
        out
    }

    /// How much of a sector is land, of 1.
    #[must_use]
    pub fn land_share(&self, sector: Sector) -> f32 {
        let cells = self.cells(sector);
        cells.iter().filter(|g| !g.water()).count() as f32 / cells.len() as f32
    }

    /// Where life begins: the nearest sector to the world's middle that is nearly all land with a lake in it.
    #[must_use]
    pub fn home(&self) -> Sector {
        let mut best = ((0, 0), f32::MIN);
        for ring in 0..12_i32 {
            for y in -ring..=ring {
                for x in -ring..=ring {
                    if x.abs().max(y.abs()) != ring {
                        continue;
                    }
                    let cells = self.cells((x, y));
                    let land = cells.iter().filter(|g| !g.water()).count() as f32 / cells.len() as f32;
                    let lakes = cells.iter().filter(|g| **g == Ground::Lake).count();
                    let worth = land + if lakes >= 4 { 0.5 } else { 0.0 } - ring as f32 * 0.02;
                    if worth > best.1 {
                        best = ((x, y), worth);
                    }
                }
            }
            if best.1 > 1.25 {
                break;
            }
        }
        best.0
    }

    /// The scenery of a sector, the same each time: trees in the forest, flowers in the meadow, reeds, stones.
    #[must_use]
    pub fn props(&self, sector: Sector) -> Vec<Prop> {
        let mut out = Vec::new();
        for row in 0..SECTOR_CELLS {
            for column in 0..SECTOR_CELLS {
                let cell = (sector.0 * SECTOR_CELLS + column, sector.1 * SECTOR_CELLS + row);
                let hash = at(self.seed ^ 0x77, cell.0, cell.1);
                let (roll, pick) = (unit(hash), (hash >> 8) as usize);
                let at_place = Vec2::new(
                    (cell.0 as f32 + 0.15 + 0.7 * unit(hash.rotate_left(13))) * CELL,
                    (cell.1 as f32 + 0.15 + 0.7 * unit(hash.rotate_left(29))) * CELL,
                );
                let group = match self.ground(at_place, 0.6) {
                    Ground::Forest if roll < 0.13 => TREES_LARGE,
                    Ground::Forest if roll < 0.3 => TREES_SMALL,
                    Ground::Forest if roll < 0.4 => BUSHES,
                    Ground::Meadow if roll < 0.07 => FLOWERS,
                    Ground::Meadow if roll > 0.985 => TREES_SMALL,
                    Ground::Dry if roll < 0.05 => DRY,
                    Ground::Dry if roll > 0.96 => STONES,
                    Ground::Swamp if roll < 0.12 => REEDS,
                    _ => continue,
                };
                out.push(Prop { at: at_place, picture: group.0[pick % group.0.len()], scale: group.1 });
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_land_goes_on_and_is_mostly_dry_with_water_in_it() {
        for seed in [1, 2, 3, 99] {
            let land = Land { seed };
            let mut counts = [0_usize; 3];
            for x in -40..40 {
                for y in -40..40 {
                    let ground = land.ground(Vec2::new(x as f32 * 700.0 + 13.0, y as f32 * 700.0 - 7.0), 0.0);
                    counts[match ground {
                        Ground::Sea => 0,
                        Ground::Lake => 1,
                        _ => 2,
                    }] += 1;
                }
            }
            let share = |n: usize| n as f32 / 6400.0;
            assert!((0.45..0.9).contains(&share(counts[2])), "seed {seed}: land {}", share(counts[2]));
            assert!(share(counts[0]) > 0.05, "seed {seed}: no sea");
            assert!((0.01..0.2).contains(&share(counts[1])), "seed {seed}: lakes {}", share(counts[1]));
        }
    }

    #[test]
    fn every_place_has_one_hex_and_each_hex_six_about_it() {
        for q in -9..9 {
            for r in -9..9 {
                let (hex, middle) = ((q, r), Land::hex_middle((q, r)));
                assert_eq!(Land::hex_of(middle), hex, "there and back");
                let beside = Land::hexes_beside(hex);
                assert_eq!(beside.iter().collect::<std::collections::BTreeSet<_>>().len(), 6);
                for (way, next) in HEX_WAYS.into_iter().zip(beside) {
                    assert!(Land::hexes_beside(next).contains(&hex), "{next:?} is beside {hex:?} and not the other way");
                    assert!((Land::hex_middle(next) - middle - way * 2.0 * HEX_INNER).length() < 0.1, "{hex:?} to {next:?}");
                    // One step inside the side is this hex, one step past it the next.
                    assert_eq!((Land::hex_of(middle + way * (HEX_INNER - 1.0)), Land::hex_of(middle + way * (HEX_INNER + 1.0))), (hex, next));
                }
            }
        }
        // The hex of a place is the one whose middle is nearest, and the place lies inside all its sides.
        for i in 0..9000 {
            let p = Vec2::new((i % 90) as f32 * 97.3 - 4300.0, (i / 90) as f32 * 83.9 - 4100.0);
            let hex = Land::hex_of(p);
            let far = Land::hex_middle(hex).distance(p);
            assert!(Land::hexes_beside(hex).iter().all(|next| Land::hex_middle(*next).distance(p) >= far - 0.01), "{p}");
            assert!(Land::from_sides(p, hex).iter().all(|side| *side >= -0.01), "{p}");
        }
    }

    #[test]
    fn each_cell_and_each_middle_is_counted_once() {
        let mut cells = std::collections::BTreeSet::new();
        let mut all = 0;
        for hex in [(0, 0)].into_iter().chain(Land::hexes_beside((0, 0))) {
            let own = Land::hex_cells(hex);
            let share = own.len() as f32 / (SECTOR_CELLS * SECTOR_CELLS) as f32;
            assert!((0.37..0.42).contains(&share), "a hex is {share} of a sector");
            all += own.len();
            cells.extend(own);
        }
        assert_eq!(cells.len(), all, "no cell is in two hexes");
        // No cell between seven hexes that touch is in none of them.
        assert!(cells.contains(&Land::cell_of(Vec2::new(HEX_INNER, 0.0))) && cells.contains(&Land::cell_of(Vec2::new(0.0, HEX))));
        let mut hexes = std::collections::BTreeSet::new();
        let mut told = 0;
        for x in -4..4 {
            for y in -4..4 {
                let within = Land::hexes_in((x, y));
                assert!((1..=4).contains(&within.len()), "{within:?}");
                told += within.len();
                hexes.extend(within);
            }
        }
        assert_eq!(hexes.len(), told, "no hex is in two sectors");
        for q in -3..3 {
            for r in -3..3 {
                assert!(hexes.contains(&(q, r)));
            }
        }
        let land = Land { seed: 5 };
        assert!(land.hex_land_share(land.home_hex()) > 0.7);
    }

    #[test]
    fn home_is_good_land_and_a_drought_shrinks_the_lakes() {
        let land = Land { seed: 5 };
        let home = land.home();
        assert_eq!(home, land.home());
        assert!(land.land_share(home) > 0.8);
        let lakes = |level: f32| {
            (0..4000).filter(|i| land.ground(Vec2::new((i % 80) as f32 * 150.0, (i / 80) as f32 * 150.0), level) == Ground::Lake).count()
        };
        assert!(lakes(-1.0) < lakes(0.0) && lakes(0.0) < lakes(1.0));
        // The short questions answer as the long one does, at every level of the lakes.
        for i in 0..6000 {
            let p = Vec2::new((i % 75) as f32 * 83.0 - 3000.0, (i / 75) as f32 * 71.0 - 2800.0);
            for level in [-1.0, 0.0, 0.4, 1.0] {
                let ground = land.ground(p, level);
                assert_eq!(land.is_water(p, level), ground.water(), "{p} at {level}");
                assert_eq!(land.is_lake(p, level), ground == Ground::Lake, "{p} at {level}");
                assert_eq!(land.is_sea(p), ground == Ground::Sea, "{p}");
                assert_eq!(land.dries_at(p).is_some_and(|dry| level > dry), ground == Ground::Lake, "{p} at {level}");
            }
        }
        assert_eq!(Land::sector_of(Vec2::new(-1.0, 3072.0)), (-1, 1));
        assert_eq!(Land::sector_of_cell((-1, 32)), (-1, 1));
        let props = land.props(home);
        assert!(!props.is_empty() && props.len() == land.props(home).len());
    }
}
