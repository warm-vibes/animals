//! What the pages draw, packed small. The lagoon is parted into areas; everybody who swims in one is sent the same
//! bytes, eight times a second: where each creature is, the bodies that are new to the area, the crumbs that came and
//! went, and what happened. A page that has just come to an area is sent all of it once, as a key.
//!
//! All numbers are little-endian; a place is three i16, a hundredth of a unit each.
//!     u8 1, u8 is it a key, u8 area, u32 step
//!     u16 count, each creature that is fast, or whose turn it is: the rest are told of every other time: u16 id, place, 3 × i8 its front, 3 × i8 its right, u8 rhythm of 256, u8 effort of 255,
//!         u8 life of 255, u8 marks, u8 size × 40
//!     u16 count, each creature gone from the area: u16 id
//!     u16 count, each body: u16 id, u32 line, u8 hue, u8 other, u8 skin, u16 generation, u8 whose: 0 the wild, 1 a player's, 2 to 5 one's of a rank, u8 rate × 20,
//!         u8 bytes of the name and it, u8 count, each cell: u8 kind, u8 parent, u8 step, 3 × i16 where × 100,
//!         u8 radius × 100, 3 × i8 axis, 3 × i8 sway × 70, u8 lateness × 40
//!     u16 count, each new crumb: u16 number, place, u8 worth
//!     u16 count, each crumb gone: u16 number, u16 who ate it
//!     u16 count, each happening: u8 what, place, u16 a, u16 b

use crate::sea::{Creature, Sea};
use crate::space::V;
use std::collections::HashMap;

/// The parts of the water, and the land after them.
const SEAS: usize = 16;
pub const LAND: usize = SEAS;
pub const AREAS: usize = SEAS + 1;
const SPAN: f32 = 80.0;
/// How far beyond its own edges an area sees.
const MARGIN: f32 = 58.0;

#[must_use]
pub fn middle(area: usize) -> (f32, f32) {
    ((area % 4) as f32 * SPAN - 1.5 * SPAN, (area / 4) as f32 * SPAN - 1.5 * SPAN)
}

/// The area a place is in: the one it was in, until it is well out of it.
#[must_use]
pub fn area(at: V, was: usize) -> usize {
    let off = |area: usize| {
        let (x, z) = middle(area);
        (at.x - x).abs().max((at.z - z).abs())
    };
    if was < SEAS && off(was) < SPAN * 0.5 + 8.0 {
        return was;
    }
    (0..SEAS).min_by(|a, b| off(*a).total_cmp(&off(*b))).unwrap_or(0)
}

fn within(at: V, area: usize) -> bool {
    let (x, z) = middle(area);
    (at.x - x).abs() < SPAN * 0.5 + MARGIN && (at.z - z).abs() < SPAN * 0.5 + MARGIN
}

/// Its colour as it is seen: what it lives on shows through what it was born with. Light is green, breath red, the
/// vents violet, a guest within yellow-green.
fn hue(c: &Creature) -> u8 {
    if (crate::land::LINE..crate::land::LINE + 5).contains(&c.line) {
        return c.genes.hue;
    }
    let ways = &c.genes.ways;
    let guest = if c.green { ways[4] } else { 0.0 };
    // Hunters are red, those who ferment what they find sand and rust.
    let diet = if c.able.bite > 0.0 { (0.75, 251) } else { (0.24, 24) };
    let (much, to) = [(ways[1], 82), (ways[2] * 0.9, 236), (ways[3], 196), (guest.max(ways[4] * 0.8), 130), diet].into_iter().max_by(|a, b| a.0.total_cmp(&b.0)).unwrap_or((0.0, 0u8));
    let off = to.wrapping_sub(c.genes.hue) as i8;
    c.genes.hue.wrapping_add((f32::from(off) * (0.35 + 0.6 * much)) as i8 as u8)
}

struct Pack(Vec<u8>);

impl Pack {
    fn byte(&mut self, b: u8) {
        self.0.push(b);
    }
    fn two(&mut self, n: u16) {
        self.0.extend(n.to_le_bytes());
    }
    fn place(&mut self, at: V) {
        for x in [at.x, at.y, at.z] {
            self.0.extend(((x * 100.0) as i16).to_le_bytes());
        }
    }
    fn way(&mut self, way: V, times: f32) {
        for x in [way.x, way.y, way.z] {
            self.byte((x * times).round() as i8 as u8);
        }
    }
    /// A list with its length before it.
    fn list<T>(&mut self, all: impl Iterator<Item = T>, mut each: impl FnMut(&mut Self, T)) {
        let from = self.0.len();
        self.two(0);
        let mut n = 0u16;
        for one in all {
            each(self, one);
            n += 1;
        }
        self.0[from..from + 2].copy_from_slice(&n.to_le_bytes());
    }
    fn body(&mut self, c: &Creature, status: u8) {
        self.two(c.id);
        self.0.extend(c.line.to_le_bytes());
        self.0.extend([hue(c), c.genes.other, c.genes.skin]);
        self.two(c.age);
        // 0 for the wild; for a player's own 1 and the rank its player's stars gave them.
        self.byte(status);
        self.byte((c.genes.rate * 20.0) as u8);
        // «Вася · Буля» for a player's own, and what a wild one is called.
        let name = if c.name.is_empty() || c.nick.is_empty() { format!("{}{}", c.name, c.nick) } else { format!("{} · {}", c.name, c.nick) };
        let name = name.as_bytes();
        self.byte(name.len().min(255) as u8);
        self.0.extend(&name[..name.len().min(255)]);
        self.byte(c.cells.len() as u8);
        for cell in &c.cells {
            self.0.extend([cell.kind as u8, cell.parent, cell.step]);
            self.place(cell.at);
            self.byte((cell.r * 100.0).min(255.0) as u8);
            self.way(cell.axis, 127.0);
            self.way(cell.flex, 70.0);
            self.byte((cell.late.rem_euclid(std::f32::consts::TAU) * 40.0) as u8);
        }
    }
}

/// What each area has been told of already.
#[derive(Default)]
pub struct Wire {
    known: [HashMap<u16, u8>; AREAS],
}

impl Wire {
    /// The frame of an area, and all of it if a key is wanted.
    pub fn frame(&mut self, sea: &Sea, area: usize, key: bool) -> (Vec<u8>, Option<Vec<u8>>) {
        let land = area == LAND;
        let here: Vec<&Creature> = if land { sea.land.all().collect() } else { sea.all.iter().filter(|c| within(c.go.at, area)).collect() };
        let (crumbs, fresh, gone, flashes) = if land { (&sea.land.fruit, &sea.land.fresh, &sea.land.gone, &sea.land.flashes) } else { (&sea.crumbs, &sea.fresh, &sea.gone, &sea.flashes) };
        let known = &mut self.known[area];
        let new: Vec<&Creature> = here.iter().copied().filter(|c| known.get(&c.id) != Some(&c.rev)).collect();
        let left: Vec<u16> = known.keys().copied().filter(|id| !here.iter().any(|c| c.id == *id)).collect();
        known.clear();
        known.extend(here.iter().map(|c| (c.id, c.rev)));
        let pack = |key: bool| {
            let mut out = Pack(Vec::with_capacity(4096));
            out.0.extend([1, u8::from(key), area as u8]);
            out.0.extend(sea.tick.to_le_bytes());
            let told = |c: &&&Creature| key || c.want.len() > 0.95 || c.dash > 0 || new.iter().any(|n| n.id == c.id) || (sea.tick + u32::from(c.id)).is_multiple_of(2);
            out.list(here.iter().filter(told), |out, c| {
                out.two(c.id);
                out.place(c.go.at);
                out.way(c.go.turn.z, 127.0);
                out.way(c.go.turn.x, 127.0);
                out.byte((c.go.phase * 256.0) as u8);
                out.byte((c.go.drive * 255.0).clamp(0.0, 255.0) as u8);
                out.byte((c.hp / c.able.life.max(0.1) * 255.0).clamp(0.0, 255.0) as u8);
                let marks = [c.safe > 0, c.dash > 0, c.sore > 16, c.poison > 0, c.glue > 0, c.blind > 0, c.prey > 0, c.guest];
                out.byte(if land { sea.land.marks(c) } else { marks.iter().enumerate().fold(0, |all, (n, on)| all | u8::from(*on) << n) });
                out.byte((c.big * 40.0).min(255.0) as u8);
            });
            out.list(left.iter().filter(|_| !key), |out, id| out.two(*id));
            out.list(if key { here.iter() } else { new.iter() }, |out, c| out.body(c, if c.owner == 0 { 0 } else { 1 + sea.players.get(&c.owner).map_or(0, |p| p.status) }));
            let crumb = |out: &mut Pack, n: u16| {
                if let Some(c) = &crumbs[usize::from(n)] {
                    out.two(n);
                    out.place(c.at);
                    out.byte(c.worth as u8);
                }
            };
            let lies = |n: &u16| crumbs[usize::from(*n)].is_some_and(|c| land || within(c.at, area));
            if key {
                out.list((0..crumbs.len() as u16).filter(lies), crumb);
            } else {
                out.list(fresh.iter().copied().filter(lies), crumb);
            }
            // Where a crumb was is not kept: every area hears of all that are gone.
            out.list(gone.iter().filter(|_| !key), |out, (n, by)| {
                out.two(*n);
                out.two(*by);
            });
            out.list(flashes.iter().filter(|f| land || within(f.at, area)), |out, f| {
                out.byte(f.what as u8);
                out.place(f.at);
                out.two(f.a);
                out.two(f.b);
            });
            out.0
        };
        (pack(false), key.then(|| pack(true)))
    }
}
