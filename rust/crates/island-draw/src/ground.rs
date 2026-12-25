//! The ground, painted from the land's seed a tile at a time and kept: sea, sand, lakes at their level, the four
//! kinds of land with dithered borders, the grass as it stands, snow in winter, scorched earth, and mist over
//! the hexes not opened yet. A tile is painted again when what grows or burns on it may have changed.

use crate::frame::Frame;
use crate::scene::View;
use crate::timeline::Field;
use island_core::feed::Sky;
use island_core::land::Fields;
use island_core::rng::{at as hash, unit};
use island_core::{Ground as Kind, Hex, Land, Sector, Vec2, CELL, HEX, HEX_INNER, SECTOR_CELLS};
use std::collections::HashMap;

/// A tile's side in its own pixels, and the world units in one of them at the finest level.
const TILE: usize = 96;
const UNIT: f32 = 3.0;
/// The noise is read every so many pixels and eased between.
const STEP: usize = 4;
const KEPT: usize = 420;
/// The mist's own colour, how much of it lies over closed land, and how far in from open land it reaches that.
const MIST: Rgb = [203.0, 210.0, 218.0];
const THICK: f32 = 0.82;
const SOFT: f32 = 190.0;
/// The lighter line along the border of open land: how wide, in world units.
const LINE: f32 = 13.0;
/// How long the mist takes to lift off a hex, in seconds, and the side of the squares it lifts in, in pixels.
pub const LIFT: f32 = 2.0;
const PUFF: i32 = 4;

type Rgb = [f32; 3];

struct Tile {
    px: Vec<[u8; 4]>,
    revision: u64,
    used: u64,
}

/// What changes on the ground: grass, fire and mist, the season and the lakes.
pub struct Paint<'a> {
    pub fields: &'a HashMap<Sector, Field>,
    /// The open hexes, each with when its mist begins to lift.
    pub open: &'a HashMap<Hex, f32>,
    pub sky: &'a Sky,
    pub revision: u64,
    /// The moment drawn, on the clock of those times.
    pub head: f32,
}

pub struct Ground {
    land: Land,
    tiles: HashMap<(u8, i32, i32), Tile>,
    clock: u64,
}

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How far a place in a hex is from the nearest of its sides with a `wanted` hex beyond it; all across a hex when
/// there is none such within `within`. Only the hexes beyond near sides are asked about.
fn from_side(place: Vec2, hex: Hex, within: f32, wanted: impl Fn(&Hex) -> bool) -> f32 {
    let sides = Land::from_sides(place, hex).into_iter().zip(Land::hexes_beside(hex));
    sides.filter(|(far, next)| *far < within && wanted(next)).map(|(far, _)| far).fold(2.0 * HEX_INNER, f32::min)
}

impl Ground {
    #[must_use]
    pub fn new(seed: u64) -> Self {
        Self { land: Land { seed }, tiles: HashMap::new(), clock: 0 }
    }

    #[must_use]
    pub const fn seed(&self) -> u64 {
        self.land.seed
    }

    /// The ground under a view. At most `budget` tiles are painted in one call; one never painted shows a flat
    /// colour until its turn, one out of date its old self.
    pub fn draw(&mut self, frame: &mut Frame, view: View, paint: &Paint, mut budget: usize) {
        self.clock += 1;
        // The level whose pixel is nearest a screen pixel from above.
        let level = ((1.0 / (view.k * UNIT)).log2() + 0.7).floor().clamp(0.0, 6.0) as u8;
        let unit_px = UNIT * f32::from(1_u16 << level);
        let span = TILE as f32 * unit_px;
        let (right, bottom) = (view.left + frame.w as f32 / view.k, view.top + frame.h as f32 / view.k);
        // While mist lifts, the tiles under it go first: what it uncovers must be painted by then.
        let lifting: Vec<Vec2> = paint.open.iter().filter(|(_, opened)| paint.head < **opened + LIFT).map(|(hex, _)| Land::hex_middle(*hex)).collect();
        let reach = Vec2::new(HEX_INNER, HEX) + Vec2::splat(span / 2.0);
        for ty in (view.top / span).floor() as i32..=(bottom / span).floor() as i32 {
            for tx in (view.left / span).floor() as i32..=(right / span).floor() as i32 {
                let key = (level, tx, ty);
                let known = self.tiles.get(&key).map(|t| t.revision);
                let middle = Vec2::new((tx as f32 + 0.5) * span, (ty as f32 + 0.5) * span);
                let first = lifting.is_empty() || known.is_none() || lifting.iter().any(|hex| (*hex - middle).abs().cmplt(reach).all());
                if known != Some(paint.revision) && budget > 0 && first {
                    budget -= 1;
                    let px = self.paint(level, tx, ty, paint);
                    self.tiles.insert(key, Tile { px, revision: paint.revision, used: self.clock });
                } else if known.is_none() {
                    // No time for it this frame: one colour, and painted properly at its turn.
                    let px = vec![self.shade(&self.land.fields(middle), middle, [0.5, 0.5], unit_px, paint); TILE * TILE];
                    self.tiles.insert(key, Tile { px, revision: u64::MAX, used: self.clock });
                }
                if let Some(tile) = self.tiles.get_mut(&key) {
                    tile.used = self.clock;
                    let at = [(tx as f32 * span - view.left) * view.k, (ty as f32 * span - view.top) * view.k, unit_px * view.k];
                    frame.lay(&tile.px, TILE, at);
                }
            }
        }
        if self.tiles.len() > KEPT {
            let old = self.clock.saturating_sub(240);
            self.tiles.retain(|_, tile| tile.used >= old);
        }
        for (hex, opened) in paint.open {
            let left = 1.0 - ((paint.head - opened) / LIFT).max(0.0);
            if left > 0.0 {
                Self::lift(frame, view, paint, *hex, left);
            }
        }
    }

    /// The mist still lying on a hex that has opened, `left` of it: over the ground as it is painted open. It goes
    /// first from beside the land open before, and last from the far side.
    fn lift(frame: &mut Frame, view: View, paint: &Paint, hex: Hex, left: f32) {
        let middle = view.place(Land::hex_middle(hex));
        let half = Vec2::new(HEX_INNER, HEX) * view.k;
        let (from, to) = (middle - half, middle + half);
        let clear = Land::hexes_beside(hex).map(|next| paint.open.get(&next).is_some_and(|opened| paint.head >= opened + LIFT));
        // How far in from beside the clear land it is gone by now.
        let gone = (1.0 - left) * 2.0 * (HEX_INNER + SOFT);
        for row in (from.y.max(0.0) as i32 / PUFF)..=(to.y.min(frame.h as f32) as i32 / PUFF) {
            for column in (from.x.max(0.0) as i32 / PUFF)..=(to.x.min(frame.w as f32) as i32 / PUFF) {
                let place = view.world(Vec2::new(column as f32 + 0.5, row as f32 + 0.5) * PUFF as f32);
                if Land::hex_of(place) != hex {
                    continue;
                }
                let sides = Land::from_sides(place, hex).into_iter().zip(clear);
                let far = sides.filter(|(_, clear)| *clear).map(|(far, _)| far).fold(2.0 * HEX_INNER, f32::min);
                let thick = THICK * ease((far - gone) / SOFT + 0.4) * ease(left * 3.0);
                let colour = [MIST[0] as u8, MIST[1] as u8, MIST[2] as u8, (thick * 255.0) as u8];
                frame.rect(column * PUFF, row * PUFF, PUFF, PUFF, colour);
            }
        }
    }

    fn paint(&self, level: u8, tx: i32, ty: i32, paint: &Paint) -> Vec<[u8; 4]> {
        let unit_px = UNIT * f32::from(1_u16 << level);
        let origin = Vec2::new(tx as f32, ty as f32) * TILE as f32 * unit_px;
        let across = TILE / STEP + 1;
        let coarse: Vec<Fields> = (0..across * across)
            .map(|i| self.land.fields(origin + Vec2::new((i % across * STEP) as f32, (i / across * STEP) as f32) * unit_px))
            .collect();
        let mut px = Vec::with_capacity(TILE * TILE);
        for y in 0..TILE {
            for x in 0..TILE {
                let (cx, cy) = (x / STEP, y / STEP);
                let (u, v) = ((x % STEP) as f32 / STEP as f32, (y % STEP) as f32 / STEP as f32);
                let corner = |dx: usize, dy: usize| &coarse[(cy + dy) * across + cx + dx];
                let eased = |f: fn(&Fields) -> f32| {
                    let top = f(corner(0, 0)) + (f(corner(1, 0)) - f(corner(0, 0))) * u;
                    let low = f(corner(0, 1)) + (f(corner(1, 1)) - f(corner(0, 1))) * u;
                    top + (low - top) * v
                };
                let fields = Fields { height: eased(|f| f.height), lake: eased(|f| f.lake), wet: eased(|f| f.wet), dry: eased(|f| f.dry) };
                let grain = hash(self.land.seed ^ u64::from(level), tx * TILE as i32 + x as i32, ty * TILE as i32 + y as i32);
                let place = origin + Vec2::new(x as f32 + 0.5, y as f32 + 0.5) * unit_px;
                px.push(self.shade(&fields, place, [unit(grain), unit(grain.rotate_left(21))], unit_px, paint));
            }
        }
        px
    }

    /// The colour of one place, `unit_px` world units wide. `grain` and `second` are its own two throws, for
    /// dithered edges.
    fn shade(&self, f: &Fields, place: Vec2, [grain, second]: [f32; 2], unit_px: f32, paint: &Paint) -> [u8; 4] {
        let sky = paint.sky;
        let hex = Land::hex_of(place);
        let open = paint.open.contains_key(&hex);
        let edgy = Fields { wet: f.wet + (grain - 0.5) * 0.022, dry: f.dry + (grain - 0.5) * 0.022, ..*f };
        let depth = f.lake_depth(sky.level);
        let mut colour: Rgb = match edgy.ground(sky.level) {
            Kind::Sea if f.height > -0.0035 && grain < 0.55 => [226.0, 238.0, 240.0],
            Kind::Sea => mix([70.0, 142.0, 172.0], [22.0, 54.0, 100.0], -f.height / 0.085),
            Kind::Lake if depth < 0.005 && grain < 0.5 => [196.0, 220.0, 226.0],
            Kind::Lake => mix([94.0, 162.0, 192.0], [30.0, 72.0, 120.0], depth / 0.065),
            Kind::Sand => [214.0, 197.0, 143.0],
            land => {
                let base: Rgb = match land {
                    Kind::Forest => [78.0, 140.0, 60.0],
                    Kind::Dry => [178.0, 138.0, 90.0],
                    Kind::Swamp => [80.0, 150.0, 120.0],
                    _ => [136.0, 186.0, 64.0],
                };
                // A lake's bed where the water has gone down.
                if f.lake_depth(1.0) > 0.0 && grain < 0.8 {
                    [130.0, 110.0, 82.0]
                } else {
                    Self::living(base, place, grain, second, open, paint)
                }
            }
        };
        colour = mix(colour, [colour[0] + 9.0, colour[1] + 9.0, colour[2] + 9.0], grain * 0.6);
        if open {
            // The rim of the open land: a line as wide on the screen from far off as a pixel is.
            let line = LINE.max(unit_px * 1.2);
            if from_side(place, hex, line, |next| !paint.open.contains_key(next)) < line {
                colour = mix(colour, [255.0, 252.0, 236.0], 0.42);
            }
        } else {
            // Not opened yet: the land shows faintly through the mist, and more of it beside the open land.
            let far = from_side(place, hex, SOFT * 1.2, |next| paint.open.contains_key(next)) + (grain - 0.5) * 0.3 * SOFT;
            colour = mix(colour, MIST, (THICK + 0.04 - 0.08 * second) * (0.35 + 0.65 * ease(far / SOFT)));
        }
        [colour[0].clamp(0.0, 255.0) as u8, colour[1].clamp(0.0, 255.0) as u8, colour[2].clamp(0.0, 255.0) as u8, 255]
    }

    /// Land with what lives and dies on it: the sward, scorched earth, autumn and snow.
    fn living(base: Rgb, place: Vec2, grain: f32, second: f32, open: bool, paint: &Paint) -> Rgb {
        // The cell is taken a little aside by chance, so that two cells meet in a dither and not in a line.
        let near = place + Vec2::new(grain - 0.5, second - 0.5) * CELL * 0.7;
        let cell = Land::cell_of(near);
        let within = (cell.0.rem_euclid(SECTOR_CELLS) as u8, cell.1.rem_euclid(SECTOR_CELLS) as u8);
        let mut colour = base;
        // Under the mist nothing is told of the grass, so none is shown.
        if let Some(field) = paint.fields.get(&Land::sector_of_cell(cell)).filter(|_| open) {
            let index = usize::from(within.1) * SECTOR_CELLS as usize + usize::from(within.0);
            let sward = f32::from(field.grass.get(index).copied().unwrap_or(9)) / 15.0;
            if sward < 0.4 {
                colour = mix(colour, [190.0, 164.0, 100.0], (0.4 - sward) / 0.4 * 0.8);
            } else if sward > 0.62 {
                colour = mix(colour, [60.0, 132.0, 50.0], (sward - 0.62) / 0.38 * 0.45);
            }
            if field.scorched.contains(&within) {
                colour = mix(colour, [56.0, 46.0, 40.0], 0.82);
            }
        }
        let sky = paint.sky;
        let edge = |through: f32| ease(through / 0.18).min(ease((1.0 - through) / 0.18));
        match sky.season {
            2 => colour = mix(colour, [200.0, 152.0, 62.0], 0.24 * edge(sky.through)),
            3 if grain < edge(sky.through) * 1.25 => colour = mix(colour, [236.0, 241.0, 247.0], 0.8),
            _ => {}
        }
        colour
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ground_is_painted_once_and_again_only_when_it_may_have_changed() {
        let mut ground = Ground::new(5);
        let home = Land { seed: 5 }.home_hex();
        let open = HashMap::from([(home, f32::NEG_INFINITY)]);
        let (fields, mut sky) = (HashMap::new(), Sky::default());
        let middle = Land::hex_middle(home);
        let view = View { left: middle.x - 400.0, top: middle.y - 300.0, k: 0.5 };
        let mut frame = Frame::new(400, 300);
        ground.draw(&mut frame, view, &Paint { fields: &fields, open: &open, sky: &sky, revision: 1, head: 0.0 }, 99);
        let (painted, first) = (ground.tiles.len(), frame.px.clone());
        assert!(painted >= 4 && frame.px.iter().any(|p| p[1] > p[2]), "some green");
        ground.draw(&mut frame, view, &Paint { fields: &fields, open: &open, sky: &sky, revision: 1, head: 0.0 }, 0);
        assert_eq!(frame.px, first, "kept, not painted again");
        sky.season = 3;
        sky.through = 0.5;
        ground.draw(&mut frame, view, &Paint { fields: &fields, open: &open, sky: &sky, revision: 2, head: 0.0 }, 99);
        let white = |px: &[[u8; 4]]| px.iter().filter(|p| p[0] > 200 && p[2] > 200).count();
        assert!(white(&frame.px) > white(&first) + 1000, "snow");
        let closed = HashMap::new();
        ground.draw(&mut frame, view, &Paint { fields: &fields, open: &closed, sky: &sky, revision: 3, head: 0.0 }, 99);
        let grey = frame.px.iter().filter(|p| p[0] > 165 && p[2] > 190 && p[0].abs_diff(p[2]) < 40).count();
        assert!(grey > frame.px.len() * 9 / 10, "mist over what is not open: {grey} of {}, such as {:?} {:?}", frame.px.len(), frame.px[0], frame.px[60_200]);
    }

    #[test]
    fn the_mist_is_soft_beside_open_land_and_the_rim_is_lit() {
        let ground = Ground::new(5);
        let home = ground.land.home_hex();
        let (fields, sky) = (HashMap::new(), Sky::default());
        let next = Land::hexes_beside(home)[0];
        let both = HashMap::from([(home, 0.0), (next, 0.0)]);
        let one = HashMap::from([(home, 0.0)]);
        let side = Land::hex_middle(home) + Vec2::new(HEX_INNER, 0.0);
        let shade = |x: f32, open: &HashMap<Hex, f32>| {
            let place = side + Vec2::new(x, 0.0);
            let paint = Paint { fields: &fields, open, sky: &sky, revision: 1, head: 9.0 };
            ground.shade(&ground.land.fields(place), place, [0.5; 2], 3.0, &paint)
        };
        // How much of the mist's colour is in a place, by its red.
        let mist = |x: f32| {
            let (bare, now) = (f32::from(shade(x, &both)[0]), f32::from(shade(x, &one)[0]));
            (now - bare) / (MIST[0] - bare)
        };
        assert!(mist(4.0) < 0.4 && mist(90.0) > mist(4.0) + 0.1 && mist(400.0) > 0.75, "{} {} {}", mist(4.0), mist(90.0), mist(400.0));
        assert_eq!(shade(-60.0, &one), shade(-60.0, &both), "inside the open land nothing is different");
        assert!(shade(-5.0, &one)[0] > shade(-5.0, &both)[0], "a line along the rim");
    }

    #[test]
    fn the_mist_lifts_off_a_hex_and_is_gone() {
        let home = Land { seed: 5 }.home_hex();
        let next = Land::hexes_beside(home)[0];
        let (fields, sky) = (HashMap::new(), Sky::default());
        let middle = Land::hex_middle(next);
        let view = View { left: middle.x - 1200.0, top: middle.y - 900.0, k: 1.0 / 6.0 };
        let drawn = |head: f32, open: &HashMap<Hex, f32>| {
            let mut frame = Frame::new(400, 300);
            Ground::new(5).draw(&mut frame, view, &Paint { fields: &fields, open, sky: &sky, revision: 1, head }, 999);
            frame.px
        };
        let clear = drawn(0.0, &HashMap::from([(home, f32::NEG_INFINITY), (next, f32::NEG_INFINITY)]));
        let opening = HashMap::from([(home, f32::NEG_INFINITY), (next, 10.0)]);
        let misted = |head: f32| drawn(head, &opening).iter().zip(&clear).filter(|(now, clear)| now != clear).count();
        let (before, half, after) = (misted(5.0), misted(10.0 + LIFT * 0.4), misted(10.0 + LIFT));
        assert!(before > 400 * 300 / 2 && half < before * 9 / 10 && half > 0, "{before} then {half}");
        assert_eq!(after, 0);
    }
}
