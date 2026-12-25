//! The ground, painted from the land's seed a tile at a time and kept: sea, sand, lakes at their level, the four
//! kinds of land with dithered borders, the grass as it stands, snow in winter, scorched earth, and mist over
//! the sectors not opened yet. A tile is painted again only when what it shows has changed: the grass or the
//! scorched earth of a sector under it, the mist over one, the season's cover or the lakes' level.

use crate::frame::Frame;
use crate::scene::View;
use crate::timeline::Field;
use island_core::feed::Sky;
use island_core::land::Fields;
use island_core::rng::{at as hash, mix as stir, unit};
use island_core::{Ground as Kind, Land, Sector, Vec2, CELL, SECTOR_CELLS};
use std::collections::{HashMap, HashSet};

/// A tile's side in its own pixels, and the world units in one of them at the finest level.
const TILE: usize = 96;
const UNIT: f32 = 3.0;
/// The noise is read every so many pixels and eased between.
const STEP: usize = 4;
const KEPT: usize = 420;

type Rgb = [f32; 3];

struct Tile {
    px: Vec<[u8; 4]>,
    /// What it was painted from; None for one filled with a single colour until its turn comes.
    shows: Option<(Cover, u64)>,
    used: u64,
}

/// What of the sky lies on the ground: the season and how far its gold or snow has come, and the lakes' level.
/// Both go in steps of a thirty-second, too small to see, so that a sky drifting a hair every stretch does not
/// have every tile painted anew; and the ground is painted from the stepped values, so that tiles painted at
/// different moments still meet without a seam.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Cover {
    season: u8,
    come: f32,
    level: f32,
}

impl Cover {
    fn of(sky: &Sky) -> Self {
        let stepped = |v: f32| (v * 32.0).round() / 32.0;
        // A season's cover comes over its first fifth and goes over its last; only autumn and winter have one.
        let come = if sky.season >= 2 { ease(sky.through / 0.18).min(ease((1.0 - sky.through) / 0.18)) } else { 0.0 };
        Self { season: sky.season, come: stepped(come), level: stepped(sky.level) }
    }
}

/// What changes on the ground: grass, scorched earth and mist, the season and the lakes.
pub struct Paint<'a> {
    pub fields: &'a HashMap<Sector, Field>,
    pub open: &'a HashSet<Sector>,
    cover: Cover,
}

impl<'a> Paint<'a> {
    #[must_use]
    pub fn new(fields: &'a HashMap<Sector, Field>, open: &'a HashSet<Sector>, sky: &Sky) -> Self {
        Self { fields, open, cover: Cover::of(sky) }
    }

    /// What a square of ground from `corner`, `span` a side, is painted from in the sectors under it: which are
    /// open, and when each one's ground last changed. A pixel reads its cell up to a third of a cell aside, so
    /// the square is taken a cell wider all round.
    fn under(&self, corner: Vec2, span: f32) -> u64 {
        let (from, to) = (Land::sector_of(corner - Vec2::splat(CELL)), Land::sector_of(corner + Vec2::splat(span + CELL)));
        let mut all = 0;
        for sy in from.1..=to.1 {
            for sx in from.0..=to.0 {
                let changed = self.fields.get(&(sx, sy)).map_or(0, |field| field.revision);
                all = stir(all ^ (changed << 1) ^ u64::from(self.open.contains(&(sx, sy))));
            }
        }
        all
    }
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
    /// colour until its turn, one out of date its old self. Gives back how many it painted.
    pub fn draw(&mut self, frame: &mut Frame, view: View, paint: &Paint, budget: usize) -> usize {
        let mut painted = 0;
        self.clock += 1;
        // The level whose pixel is nearest a screen pixel from above.
        let level = ((1.0 / (view.k * UNIT)).log2() + 0.7).floor().clamp(0.0, 6.0) as u8;
        let unit_px = UNIT * f32::from(1_u16 << level);
        let span = TILE as f32 * unit_px;
        let (right, bottom) = (view.left + frame.w as f32 / view.k, view.top + frame.h as f32 / view.k);
        for ty in (view.top / span).floor() as i32..=(bottom / span).floor() as i32 {
            for tx in (view.left / span).floor() as i32..=(right / span).floor() as i32 {
                let key = (level, tx, ty);
                let shows = Some((paint.cover, paint.under(Vec2::new(tx as f32, ty as f32) * span, span)));
                let known = self.tiles.get(&key).map(|t| t.shows);
                if known != Some(shows) && painted < budget {
                    painted += 1;
                    let px = self.paint(level, tx, ty, paint);
                    self.tiles.insert(key, Tile { px, shows, used: self.clock });
                } else if known.is_none() {
                    // No time for it this frame: one colour, and painted properly at its turn.
                    let middle = Vec2::new((tx as f32 + 0.5) * span, (ty as f32 + 0.5) * span);
                    let px = vec![self.shade(&self.land.fields(middle), middle, 0.5, 0.5, paint); TILE * TILE];
                    self.tiles.insert(key, Tile { px, shows: None, used: self.clock });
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
        painted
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
                px.push(self.shade(&fields, place, unit(grain), unit(grain.rotate_left(21)), paint));
            }
        }
        px
    }

    /// The colour of one place. `grain` and `second` are its own two throws, for dithered edges.
    fn shade(&self, f: &Fields, place: Vec2, grain: f32, second: f32, paint: &Paint) -> [u8; 4] {
        let level = paint.cover.level;
        let edgy = Fields { wet: f.wet + (grain - 0.5) * 0.022, dry: f.dry + (grain - 0.5) * 0.022, ..*f };
        let depth = f.lake_depth(level);
        let mut colour: Rgb = match edgy.ground(level) {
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
                    Self::living(base, place, grain, second, paint)
                }
            }
        };
        colour = mix(colour, [colour[0] + 9.0, colour[1] + 9.0, colour[2] + 9.0], grain * 0.6);
        if !paint.open.contains(&Land::sector_of(place)) {
            // Not opened yet: the land shows faintly through the mist.
            colour = mix([203.0, 210.0, 218.0], colour, 0.14 + 0.08 * second);
        }
        [colour[0].clamp(0.0, 255.0) as u8, colour[1].clamp(0.0, 255.0) as u8, colour[2].clamp(0.0, 255.0) as u8, 255]
    }

    /// Land with what lives and dies on it: the sward, scorched earth, autumn and snow.
    fn living(base: Rgb, place: Vec2, grain: f32, second: f32, paint: &Paint) -> Rgb {
        // The cell is taken a little aside by chance, so that two cells meet in a dither and not in a line.
        let near = place + Vec2::new(grain - 0.5, second - 0.5) * CELL * 0.7;
        let cell = Land::cell_of(near);
        let within = (cell.0.rem_euclid(SECTOR_CELLS) as u8, cell.1.rem_euclid(SECTOR_CELLS) as u8);
        let mut colour = base;
        if let Some(field) = paint.fields.get(&Land::sector_of_cell(cell)) {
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
        let cover = paint.cover;
        match cover.season {
            2 => colour = mix(colour, [200.0, 152.0, 62.0], 0.24 * cover.come),
            3 if grain < cover.come * 1.25 => colour = mix(colour, [236.0, 241.0, 247.0], 0.8),
            _ => {}
        }
        colour
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ground_is_painted_once_and_again_only_where_what_it_shows_has_changed() {
        let mut ground = Ground::new(5);
        let home = Land { seed: 5 }.home();
        let open: HashSet<Sector> = [home].into();
        let (mut fields, mut sky) = (HashMap::new(), Sky::default());
        let middle = Vec2::new(home.0 as f32 + 0.5, home.1 as f32 + 0.5) * island_core::SECTOR;
        let view = View { left: middle.x - 400.0, top: middle.y - 300.0, k: 0.5 };
        let mut frame = Frame::new(400, 300);
        let painted = ground.draw(&mut frame, view, &Paint::new(&fields, &open, &sky), 99);
        let first = frame.px.clone();
        assert!(painted >= 4 && painted == ground.tiles.len() && frame.px.iter().any(|p| p[1] > p[2]), "some green");
        assert_eq!(ground.draw(&mut frame, view, &Paint::new(&fields, &open, &sky), 99), 0, "kept, not painted again");
        assert_eq!(frame.px, first);

        // What a tile does not show paints nothing: spring a little further on, rain, the light of the hour, a
        // hair's change in the lakes, and the grass of a sector far from the view.
        (sky.through, sky.rain, sky.light, sky.level) = (0.4, 1.0, [0.4; 3], 0.004);
        fields.insert((home.0 + 3, home.1), Field { grass: vec![0; 1024], revision: 7, ..Field::default() });
        assert_eq!(ground.draw(&mut frame, view, &Paint::new(&fields, &open, &sky), 99), 0);
        assert_eq!(frame.px, first);

        // Grass eaten bare in the sector under the view: every tile that shows it, and the bare earth is seen.
        fields.insert(home, Field { grass: vec![0; 1024], revision: 8, ..Field::default() });
        assert_eq!(ground.draw(&mut frame, view, &Paint::new(&fields, &open, &sky), 99), painted);
        assert_ne!(frame.px, first);
        assert_eq!(ground.draw(&mut frame, view, &Paint::new(&fields, &open, &sky), 99), 0);

        // The lakes a good deal higher, then winter: all of it again each time, and snow.
        sky.level = 0.5;
        assert_eq!(ground.draw(&mut frame, view, &Paint::new(&fields, &open, &sky), 99), painted);
        (sky.season, sky.through) = (3, 0.5);
        let before = frame.px.clone();
        assert_eq!(ground.draw(&mut frame, view, &Paint::new(&fields, &open, &sky), 99), painted);
        let white = |px: &[[u8; 4]]| px.iter().filter(|p| p[0] > 200 && p[2] > 200).count();
        assert!(white(&frame.px) > white(&before) + 1000, "snow");
        // Deep in a season its cover stands still.
        sky.through = 0.6;
        assert_eq!(ground.draw(&mut frame, view, &Paint::new(&fields, &open, &sky), 99), 0);

        let closed = HashSet::new();
        assert_eq!(ground.draw(&mut frame, view, &Paint::new(&fields, &closed, &sky), 99), painted);
        let grey = frame.px.iter().filter(|p| p[0] > 165 && p[2] > 190 && p[0].abs_diff(p[2]) < 40).count();
        assert!(grey > frame.px.len() * 9 / 10, "mist over what is not open: {grey} of {}, such as {:?} {:?}", frame.px.len(), frame.px[0], frame.px[60_200]);
    }

    #[test]
    fn a_tile_not_painted_for_want_of_time_is_painted_at_its_turn() {
        let mut ground = Ground::new(5);
        let home = Land { seed: 5 }.home();
        let open: HashSet<Sector> = [home].into();
        let (fields, sky) = (HashMap::new(), Sky::default());
        let middle = Vec2::new(home.0 as f32 + 0.5, home.1 as f32 + 0.5) * island_core::SECTOR;
        let view = View { left: middle.x - 400.0, top: middle.y - 300.0, k: 0.5 };
        let mut frame = Frame::new(400, 300);
        assert_eq!(ground.draw(&mut frame, view, &Paint::new(&fields, &open, &sky), 1), 1);
        let all = ground.tiles.len();
        let mut painted = 1;
        for _ in 0..all {
            painted += ground.draw(&mut frame, view, &Paint::new(&fields, &open, &sky), 1);
        }
        assert_eq!(painted, all, "one a frame until all are done, and then no more");
    }
}
