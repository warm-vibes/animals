//! What has come to stand on the land since the world began, and the marking of a breed. Trees, bushes, reeds and
//! mushrooms are the scenery sheet's pictures in other numbers, sizes and colours; dens, bones, craters and paths
//! are drawn of blocks as large as the art's own pixels.

use crate::frame::Frame;
use crate::scene::View;
use crate::timeline::Field;
use island_core::feed::Dress;
use island_core::land::Prop;
use island_core::rng::{mix, unit};
use island_core::site::CRATER;
use island_core::{Kind, Mark, Sector, Sort, Vec2, CELL, SECTOR_CELLS};
use std::collections::{BTreeMap, HashMap};

/// World units in a pixel of the game's art.
const ART: f32 = 3.0;
/// How far from its middle anything of a site is drawn.
pub const WIDE: f32 = 420.0;
const PLAIN: [u32; 3] = [256; 3];
/// The colours a wood comes back in after a fire, over its own.
const GROVES: [[u32; 3]; 3] = [[440, 280, 110], [450, 150, 120], [470, 330, 480]];
/// The first row of each kind's picture with anything of the animal in it, in the kinds' order.
const TOPS: [usize; 5] = [4, 6, 6, 7, 5];
const FEET: usize = 28;

/// A site as the feed tells it.
#[derive(Debug, Clone, Copy)]
pub struct Told {
    pub what: Sort,
    pub at: Vec2,
    pub worth: f32,
    pub kind: Option<Kind>,
}

/// The sites told of a sector; one of a sort this build does not know is passed over.
pub fn told(field: &Field) -> impl Iterator<Item = Told> {
    field.sites.as_chunks::<5>().0.iter().filter_map(|&[x, y, sort, worth, kind]| {
        Some(Told { what: Sort::of(sort)?, at: Vec2::new(x as f32, y as f32), worth: (worth as f32 / 100.0).clamp(0.0, 1.0), kind: usize::try_from(kind).ok().and_then(Kind::of) })
    })
}

/// Its own throws: the same for a site each time it is drawn.
fn seed(at: Vec2, n: u64) -> u64 {
    mix(((at.x as i32 as u32 as u64) << 32 | at.y as i32 as u32 as u64) ^ n.wrapping_mul(0x9E37_79B9))
}

/// `n` places about a site, from `near` of the way to all the way out to `wide`.
fn about(at: Vec2, n: u64, near: f32, wide: f32) -> impl Iterator<Item = (Vec2, u64)> {
    (0..n).map(move |one| {
        let seed = seed(at, one + 1);
        let turn = (one as f32 + 0.6 * unit(seed)) / n as f32 * std::f32::consts::TAU;
        let out = wide * (near + (1.0 - near) * unit(seed.rotate_left(19)));
        (at + Vec2::new(turn.cos(), turn.sin() * 0.62) * out, seed)
    })
}

/// The pictures that stand at a site, each with its colour over its own.
#[must_use]
pub fn standing(site: Told) -> Vec<(Prop, [u32; 3])> {
    let Told { what, at, worth, .. } = site;
    let one = |at: Vec2, picture: u8, scale: f32, tint: [u32; 3]| (Prop { at, picture, scale }, tint);
    match what {
        Sort::GreatTree => vec![one(at, 0, 1.0 + 1.35 * worth, [270, 264, 220])],
        Sort::Berries => about(at, 7, 0.35, 84.0)
            .map(|(p, seed)| if seed % 3 == 0 || worth < 0.25 { one(p, 8, 0.6, [226, 256, 226]) } else { one(p, 17, 0.72, [420, 210, 200]) })
            .collect(),
        Sort::Mushrooms => (0..9)
            .map(|n| {
                let turn = n as f32 / 9.0 * std::f32::consts::TAU;
                let red = unit(seed(at, n)) < 0.6;
                one(at + Vec2::new(turn.cos() * 66.0, turn.sin() * 40.0), 23, 0.72, if red { [430, 150, 130] } else { PLAIN })
            })
            .collect(),
        Sort::Reeds => about(at, 15, 0.1, 100.0).map(|(p, seed)| one(p, if seed % 2 == 0 { 14 } else { 10 }, (0.5 + 0.45 * worth) * (0.8 + 0.4 * unit(seed.rotate_left(33))), [230, 270, 170])).collect(),
        Sort::Grove => {
            let colour = GROVES[(seed(at, 0) % 3) as usize];
            about(at, 8, 0.15, 200.0).map(|(p, seed)| one(p, 4 + (seed % 3) as u8, 0.35 + 0.8 * worth, colour)).collect()
        }
        // A ring of trees about flowers that shine.
        Sort::Glade => about(at, 11, 0.86, 215.0)
            .map(|(p, seed)| one(p, 4 + (seed % 3) as u8, 0.9, [200, 290, 230]))
            .chain(about(at, 22, 0.2, 140.0).map(|(p, seed)| one(p, 23, 0.5, [[210, 420, 460], [420, 240, 470], [470, 420, 230]][(seed % 3) as usize])))
            .collect(),
        // Dark trunks and leaves the colour of embers.
        Sort::Emberwood => about(at, 9, 0.12, 205.0).map(|(p, seed)| one(p, 4 + (seed % 3) as u8, 0.4 + 0.85 * worth, [[520, 170, 80], [330, 110, 90], [560, 260, 70]][(seed % 3) as usize])).collect(),
        Sort::Den | Sort::Nest | Sort::Bones | Sort::Crater | Sort::CraterLake | Sort::Path => Vec::new(),
    }
}

/// A place and a size on the screen, in blocks of the art's own pixels.
struct Pen<'a> {
    frame: &'a mut Frame,
    view: View,
    block: f32,
}

impl Pen<'_> {
    /// An oval lying on the ground, `wide` and `tall` from its middle in world units.
    fn oval(&mut self, at: Vec2, wide: f32, tall: f32, colour: [u8; 4]) {
        let middle = self.view.place(at);
        let (wide, tall) = (wide * self.view.k, tall * self.view.k);
        let rows = (tall / self.block).ceil() as i32;
        for row in -rows..rows {
            let from_middle = (row as f32 + 0.5) * self.block / tall.max(0.1);
            if from_middle.abs() < 1.0 {
                let half = (wide * (1.0 - from_middle * from_middle).sqrt() / self.block).round() * self.block;
                let (top, next) = (middle.y + row as f32 * self.block, middle.y + (row + 1) as f32 * self.block);
                self.frame.rect((middle.x - half) as i32, top as i32, (2.0 * half) as i32, next as i32 - top as i32, colour);
            }
        }
    }

    /// A box, its middle and its sides in world units.
    fn slab(&mut self, at: Vec2, wide: f32, tall: f32, colour: [u8; 4]) {
        let corner = self.view.place(at - Vec2::new(wide, tall) / 2.0);
        let size = |side: f32| ((side * self.view.k).round() as i32).max(1);
        self.frame.rect(corner.x as i32, corner.y as i32, size(wide), size(tall), colour);
    }
}

/// What lies on the ground at a site: under the shadows and everything that stands.
pub fn lying(frame: &mut Frame, view: View, site: Told) {
    let mut pen = Pen { frame, view, block: (ART * view.k).round().max(1.0) };
    let Told { what, at, worth, kind } = site;
    match what {
        Sort::Den => {
            let size = match kind {
                Some(Kind::Wolf) => 1.35,
                Some(Kind::Hare) => 0.6,
                _ => 1.0,
            };
            pen.oval(at, 66.0 * size, 34.0 * size, [104, 74, 50, 235]);
            pen.oval(at - Vec2::new(0.0, 9.0 * size), 56.0 * size, 28.0 * size, [142, 106, 70, 255]);
            pen.oval(at + Vec2::new(0.0, 5.0 * size), 30.0 * size, 17.0 * size, [38, 26, 22, 255]);
            pen.oval(at + Vec2::new(0.0, 11.0 * size), 22.0 * size, 9.0 * size, [20, 14, 14, 255]);
        }
        Sort::Nest => {
            pen.oval(at, 30.0, 17.0, [116, 88, 48, 255]);
            pen.oval(at, 24.0, 12.0, [186, 152, 86, 255]);
            for (dx, dy) in [(-8.0, 0.0), (7.0, -2.0), (0.0, 5.0)] {
                pen.oval(at + Vec2::new(dx, dy), 6.0, 7.0, [238, 226, 200, 255]);
            }
        }
        Sort::Bones => {
            let ink = |bright: u8| [bright, bright.saturating_sub(8), bright.saturating_sub(30), 160 + (90.0 * worth) as u8];
            for (p, seed) in about(at, 13, 0.45, 190.0) {
                let long = 20.0 + 18.0 * unit(seed.rotate_left(7));
                let across = seed.is_multiple_of(2);
                let end = if across { Vec2::new(long / 2.0, 0.0) } else { Vec2::new(0.0, long / 2.0) };
                if across { pen.slab(p, long, 6.0, ink(232)) } else { pen.slab(p, 6.0, long, ink(232)) }
                for knob in [p - end, p + end] {
                    pen.slab(knob, 12.0, 12.0, ink(244));
                }
            }
            // A skull and a cage of ribs in the middle.
            pen.oval(at, 24.0, 20.0, ink(240));
            pen.slab(at + Vec2::new(0.0, 18.0), 24.0, 15.0, ink(226));
            for eye in [-9.0, 9.0] {
                pen.slab(at + Vec2::new(eye, 2.0), 9.0, 9.0, [40, 32, 30, 255]);
            }
            for rib in 0..4 {
                pen.slab(at + Vec2::new(58.0 + rib as f32 * 15.0, 2.0), 6.0, 40.0 - rib as f32 * 6.0, ink(234));
            }
        }
        Sort::Crater | Sort::CraterLake => {
            pen.oval(at, CRATER * 1.34, CRATER * 1.2, [92, 72, 58, 200]);
            pen.oval(at, CRATER * 1.16, CRATER * 1.05, [128, 100, 74, 255]);
            if what == Sort::CraterLake {
                pen.oval(at, CRATER, CRATER * 0.92, [196, 220, 226, 255]);
                pen.oval(at, CRATER * 0.93, CRATER * 0.84, [70, 140, 176, 255]);
                pen.oval(at + Vec2::new(0.0, 6.0), CRATER * 0.66, CRATER * 0.54, [36, 86, 136, 255]);
                pen.slab(at + Vec2::new(-20.0, -26.0), 33.0, 4.0, [186, 220, 232, 200]);
            } else {
                pen.oval(at, CRATER, CRATER * 0.88, [66, 50, 44, 255]);
                pen.oval(at + Vec2::new(0.0, 7.0), CRATER * 0.68, CRATER * 0.55, [42, 32, 32, 255]);
                pen.oval(at + Vec2::new(0.0, 10.0), CRATER * 0.24, CRATER * 0.18, [214, 92, 38, 255]);
            }
        }
        Sort::GreatTree => pen.oval(at, 60.0 + 190.0 * worth, 30.0 + 84.0 * worth, [28, 52, 26, 70]),
        Sort::Glade => {
            for (wide, alpha) in [(190.0, 40), (140.0, 46), (84.0, 54)] {
                pen.oval(at, wide, wide * 0.6, [196, 255, 226, alpha]);
            }
        }
        Sort::Emberwood => {
            pen.oval(at, 215.0, 132.0, [54, 34, 30, 90]);
            for (p, seed) in about(at, 16, 0.1, 190.0) {
                pen.slab(p, 6.0, 6.0, if seed % 2 == 0 { [255, 150, 50, 230] } else { [226, 80, 34, 220] });
            }
        }
        Sort::Berries | Sort::Mushrooms | Sort::Reeds | Sort::Grove | Sort::Path => {}
    }
}

/// Where in a trodden cell the path goes: aside from its middle, so that a path winds.
fn step(cell: (i32, i32)) -> Vec2 {
    let hash = island_core::rng::at(0x9A7E, cell.0, cell.1);
    Vec2::new(cell.0 as f32 + 0.25 + 0.5 * unit(hash), cell.1 as f32 + 0.25 + 0.5 * unit(hash.rotate_left(23))) * CELL
}

/// The ground of the paths as it was last reckoned: for what cells, and each worn square of it with how it shows.
#[derive(Default)]
pub struct Paths {
    of: u64,
    worn: Vec<((i32, i32), [u8; 4])>,
}

/// A worn square is one dot of the art.
const WORN: f32 = ART * 3.0;
/// A path in the snow, and how much of its earth's share it is seen by.
const HOLLOW: [f32; 4] = [176.0, 192.0, 214.0, 0.5];

/// The paths on the screen: ground worn by feet from each trodden cell to those beside it, bare in the middle and
/// giving way to the grass dot by dot. Reckoned anew only when what is trodden has changed.
pub fn paths(frame: &mut Frame, view: View, (fields, snow): (&HashMap<Sector, Field>, f32), kept: &mut Paths) {
    let cells: BTreeMap<(i32, i32), f32> = fields
        .iter()
        .flat_map(|(sector, field)| field.paths.iter().map(move |&(column, row, worn)| ((sector.0 * SECTOR_CELLS + i32::from(column), sector.1 * SECTOR_CELLS + i32::from(row)), f32::from(worn >> 3) / 31.0)))
        .collect();
    let of = cells.iter().fold(cells.len() as u64, |all, (cell, worn)| mix(all ^ mix((cell.0 as u64) << 32 ^ u64::from(cell.1 as u32)) ^ (worn * 31.0) as u64));
    if of != kept.of {
        *kept = Paths { of, worn: worn(&cells) };
    }
    let side = (WORN * view.k).max(1.0);
    for (square, ink) in &kept.worn {
        let from = view.place(Vec2::new(square.0 as f32, square.1 as f32) * WORN);
        if from.x > -side && from.y > -side && from.x < frame.w as f32 && from.y < frame.h as f32 {
            // To where the next one begins, so that there is neither a gap nor a seam between two.
            let to = from + side;
            let (x, y) = (from.x.round() as i32, from.y.round() as i32);
            // Under snow a path is a hollow trodden in it: a little bluer than what lies about, and no bare earth.
            let ink = [0, 1, 2, 3].map(|c| (f32::from(ink[c]) + (HOLLOW[c] * if c == 3 { f32::from(ink[3]) } else { 1.0 } - f32::from(ink[c])) * snow) as u8);
            frame.rect(x, y, to.x.round() as i32 - x, to.y.round() as i32 - y, ink);
        }
    }
}

fn worn(cells: &BTreeMap<(i32, i32), f32>) -> Vec<((i32, i32), [u8; 4])> {
    // How bare each square is: where two ways meet, as bare as the barer.
    let mut bare: BTreeMap<(i32, i32), f32> = BTreeMap::new();
    for (&cell, &worn) in cells {
        for (dx, dy) in [(1, 0), (0, 1), (1, 1), (-1, 1)] {
            let Some(&far) = cells.get(&(cell.0 + dx, cell.1 + dy)) else { continue };
            // Not across a corner when the way round it is trodden too.
            if dx != 0 && dy != 0 && (cells.contains_key(&(cell.0 + dx, cell.1)) || cells.contains_key(&(cell.0, cell.1 + dy))) {
                continue;
            }
            let (from, to) = (step(cell), step((cell.0 + dx, cell.1 + dy)));
            let steps = (from.distance(to) / (WORN * 0.7)).ceil().max(1.0) as i32;
            for n in 0..=steps {
                let part = n as f32 / steps as f32;
                let trodden = worn + (far - worn) * part;
                let half = 20.0 + 26.0 * trodden;
                let middle = from.lerp(to, part);
                let reach = (half / WORN).ceil() as i32;
                let about = ((middle.x / WORN).floor() as i32, (middle.y / WORN).floor() as i32);
                for row in -reach..=reach {
                    for column in -reach..=reach {
                        let square = (about.0 + column, about.1 + row);
                        let out = (Vec2::new(square.0 as f32 + 0.5, square.1 as f32 + 0.5) * WORN).distance(middle) / half;
                        let here = (1.0 - out) * (0.5 + 0.5 * trodden);
                        if here > 0.0 {
                            let most = bare.entry(square).or_default();
                            *most = most.max(here);
                        }
                    }
                }
            }
        }
    }
    let shown = |(square, bare): ((i32, i32), f32)| {
        let grain = unit(island_core::rng::at(0x51, square.0, square.1));
        // The edge is a scatter of dots, the middle whole.
        (bare * 2.6 > grain).then(|| {
            let shade = (18.0 * grain) as u8;
            (square, [126 + shade, 104 + shade, 62 + shade, (60.0 + 90.0 * bare.min(0.7) / 0.7) as u8])
        })
    };
    bare.into_iter().filter_map(shown).collect()
}

/// The marking of a breed on one of a kind: which rows of its picture are drawn over again, how many, and in what
/// colour over their own.
#[must_use]
pub fn marking(dress: Dress, kind: Kind) -> Option<(usize, usize, [u32; 3])> {
    let top = TOPS[kind.index()];
    let tall = FEET - top;
    let (from, rows) = match dress.pattern {
        1 => (top + tall * 3 / 10, tall * 3 / 10),
        2 => (FEET - tall * 4 / 10, tall * 4 / 10),
        3 => (top, tall * 3 / 10),
        _ => return None,
    };
    // What makes this kind's picture white, coloured.
    let white = Mark::White.tint(kind).unwrap_or([600; 3]);
    Some((from, rows, [0, 1, 2].map(|c| white[c] * u32::from(dress.colour[c]) / 255)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told_of(what: Sort) -> Told {
        Told { what, at: Vec2::new(500.0, 500.0), worth: 0.8, kind: Some(Kind::Fox) }
    }

    fn a_frame(draw: impl Fn(&mut Frame, View)) -> usize {
        let mut frame = Frame::new(240, 240);
        frame.fill([90, 140, 60, 255]);
        let before = frame.px.clone();
        draw(&mut frame, View::of(Vec2::new(500.0, 500.0), 1.0, 240, 240));
        frame.px.iter().zip(&before).filter(|(a, b)| a != b).count()
    }

    #[test]
    fn every_site_is_seen_and_the_same_each_time() {
        for sort in Sort::ALL {
            let site = told_of(sort);
            let lies = a_frame(|frame, view| lying(frame, view, site));
            let stands = standing(site);
            assert!(sort == Sort::Path || lies > 40 || !stands.is_empty(), "{sort:?} is not drawn");
            assert!(stands.iter().all(|(prop, _)| prop.picture < 24 && prop.at.distance(site.at) < WIDE));
            let again: Vec<Vec2> = standing(site).iter().map(|(prop, _)| prop.at).collect();
            assert_eq!(stands.iter().map(|(prop, _)| prop.at).collect::<Vec<_>>(), again);
        }
        let field = Field { sites: vec![1, 2, 3, 50, -1, 5, 6, 99, 10, 0], ..Field::default() };
        let known: Vec<Sort> = told(&field).map(|site| site.what).collect();
        assert_eq!(known, [Sort::GreatTree], "one of a sort not known is passed over");
    }

    #[test]
    fn a_path_joins_its_cells() {
        let path = |cells: Vec<(u8, u8, u8)>| {
            let fields = HashMap::from([((0, 0), Field { paths: cells, ..Field::default() })]);
            a_frame(|frame, view| paths(frame, view, (&fields, 0.0), &mut Paths::default()))
        };
        let (one, long) = (path(vec![(5, 5, 255)]), path(vec![(4, 5, 255), (5, 5, 255), (6, 5, 255)]));
        assert!(one == 0 && long > 300, "{one} and {long}");
        assert!(path(vec![(4, 5, 60), (5, 5, 60), (6, 5, 60)]) < long);
    }

    #[test]
    fn a_marking_lies_within_the_picture() {
        for kind in Kind::ALL {
            for pattern in 1..=3 {
                let (from, rows, _) = marking(Dress { colour: [255, 0, 0], pattern }, kind).expect("a marking");
                assert!(rows >= 5 && from + rows <= 32);
            }
            assert!(marking(Dress::default(), kind).is_none());
        }
    }
}
