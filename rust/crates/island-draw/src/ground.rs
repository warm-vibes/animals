//! The ground, painted from the land's seed a tile at a time and kept: sea, sand, lakes at their level, the four
//! kinds of land with dithered borders, the grass as it stands, snow in winter, scorched earth, and mist over
//! the sectors not opened yet. A tile is painted again only when what it shows has changed: the grass or the
//! scorched earth of a sector under it, the mist over one, the season's cover or the lakes' level. Where a tile
//! is not painted yet, the ones kept of it nearer and farther off stand in: there is never a hole or a flat block.

use crate::frame::Frame;
use crate::scene::View;
use crate::timeline::Field;
use island_core::feed::Sky;
use island_core::land::Fields;
use island_core::rng::{at as hash, mix as stir, unit};
use island_core::{Ground as Kind, Land, Sector, Vec2, CELL, SECTOR_CELLS};
use std::cell::Cell;
use std::collections::{HashMap, HashSet};

/// A tile's side in its own pixels, and the world units in one of them at the finest level.
const TILE: usize = 96;
const UNIT: f32 = 3.0;
/// The most tiles kept, 36 KB each: two or three levels of a phone's widest view.
const KEPT: usize = 640;
/// The coarsest level a view is drawn at, and the coarsest there is, for standing in.
const WIDEST: u8 = 6;
const TOP: u8 = 8;
/// How many levels above the view's own is the ground painted when nothing kept can stand in: one such tile
/// covers sixty-four, so a whole screen of it is a few.
const BACK: u8 = 3;
/// With more tiles lacking than this many frames can paint, the level above is painted first, four times fewer:
/// a slow device shows the whole view clearly soon, and finely later.
const HURRY: usize = 24;

type Rgb = [f32; 3];
/// A tile's level, and its column and row among the tiles of that level.
type Key = (u8, i32, i32);

struct Tile {
    px: Vec<[u8; 4]>,
    /// What it was painted from.
    shows: (Cover, u64),
    /// The frames it was painted in and last drawn in.
    made: u64,
    used: u64,
}

/// World units across a tile of a level.
fn span_of(level: u8) -> f32 {
    TILE as f32 * UNIT * f32::from(1_u16 << level)
}

/// The noise is read every so many pixels of a tile, as a power of two, and eased between: every pixel of the
/// coarsest levels, where four pixels are wider than a lake.
const fn step_of(level: u8) -> usize {
    match level {
        0..=WIDEST => 2,
        7 => 1,
        _ => 0,
    }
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

    /// Near enough to another that ground painted under it may stand in for a moment: a view that has just come
    /// back to a place does not flash the season it was left in.
    fn like(self, other: Self) -> bool {
        let coat = |cover: Self| if cover.come > 0.1 { cover.season } else { 0 };
        coat(self) == coat(other) && (self.come - other.come).abs() <= 0.25 && (self.level - other.level).abs() <= 0.3
    }
}

/// What changes on the ground: grass, scorched earth and mist, the season and the lakes.
pub struct Paint<'a> {
    pub fields: &'a HashMap<Sector, Field>,
    pub open: &'a HashSet<Sector>,
    cover: Cover,
    /// The last sector asked about, and what was found: the pixels of a tile ask one by one, and nearly always
    /// about the sector of the pixel before.
    field: Cell<Option<(Sector, Option<&'a Field>)>>,
    opened: Cell<Option<(Sector, bool)>>,
}

impl<'a> Paint<'a> {
    #[must_use]
    pub fn new(fields: &'a HashMap<Sector, Field>, open: &'a HashSet<Sector>, sky: &Sky) -> Self {
        Self { fields, open, cover: Cover::of(sky), field: Cell::new(None), opened: Cell::new(None) }
    }

    fn field(&self, sector: Sector) -> Option<&'a Field> {
        match self.field.get() {
            Some((last, field)) if last == sector => field,
            _ => {
                let field = self.fields.get(&sector);
                self.field.set(Some((sector, field)));
                field
            }
        }
    }

    fn opened(&self, sector: Sector) -> bool {
        match self.opened.get() {
            Some((last, open)) if last == sector => open,
            _ => {
                let open = self.open.contains(&sector);
                self.opened.set(Some((sector, open)));
                open
            }
        }
    }

    /// What a tile is painted from.
    fn shows(&self, (level, tx, ty): Key) -> (Cover, u64) {
        let span = span_of(level);
        (self.cover, self.under(Vec2::new(tx as f32, ty as f32) * span, span))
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
    tiles: HashMap<Key, Tile>,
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

    /// The ground under a view. About `budget` tiles are painted in one call, first those lacking, from the middle
    /// of the view outwards, then those out of date, the longest so first: these show their old selves till then
    /// and nobody sees them wait, so they have a quarter of the budget. Gives back how many it painted.
    pub fn draw(&mut self, frame: &mut Frame, view: View, paint: &Paint, budget: usize) -> usize {
        self.clock += 1;
        let size = (frame.w, frame.h);
        let mut painted = self.prepare(size, view, paint, budget);
        for key in Self::seen(size, view) {
            if self.tiles.contains_key(&key) {
                self.lay(frame, view, key, key);
            } else {
                painted += self.stand_in(frame, view, key, paint);
            }
        }
        self.forget();
        painted
    }

    /// The tiles under a view on a frame of this width and height, all of one level: the one whose pixel is
    /// nearest a screen pixel from above.
    fn seen((w, h): (usize, usize), view: View) -> Vec<Key> {
        let level = ((1.0 / (view.k * UNIT)).log2() + 0.7).floor().clamp(0.0, f32::from(WIDEST)) as u8;
        let span = span_of(level);
        let (right, bottom) = (view.left + w as f32 / view.k, view.top + h as f32 / view.k);
        let across = (view.left / span).floor() as i32..=(right / span).floor() as i32;
        ((view.top / span).floor() as i32..=(bottom / span).floor() as i32).flat_map(|ty| across.clone().map(move |tx| (level, tx, ty))).collect()
    }

    /// The painting of `draw` by itself, without laying anything on a frame: for a page, which times it apart
    /// from the rest of a frame, and then draws with a budget of nothing.
    pub fn prepare(&mut self, size: (usize, usize), view: View, paint: &Paint, budget: usize) -> usize {
        let seen = Self::seen(size, view);
        let Some(&(level, ..)) = seen.first() else { return 0 };
        let middle = view.world(Vec2::new(size.0 as f32, size.1 as f32) / 2.0) / span_of(level) - Vec2::splat(0.5);
        let (mut lacking, mut old) = (Vec::new(), Vec::new());
        for key in seen {
            match self.tiles.get(&key) {
                None => lacking.push((middle.distance_squared(Vec2::new(key.1 as f32, key.2 as f32)), key)),
                Some(tile) if tile.shows != paint.shows(key) => old.push((tile.made, key)),
                Some(_) => {}
            }
        }
        lacking.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        old.sort_unstable();
        let mut painted = 0;
        if lacking.len() > budget.saturating_mul(HURRY) {
            for &(_, (_, tx, ty)) in &lacking {
                let above = (level + 1, tx >> 1, ty >> 1);
                if painted < budget && !self.stands(above, paint) {
                    self.renew(above, paint);
                    painted += 1;
                }
            }
        }
        let next = lacking.iter().map(|(_, key)| *key).chain(old.iter().map(|(_, key)| *key).take(budget.div_ceil(4)));
        for key in next.take(budget - painted) {
            self.renew(key, paint);
            painted += 1;
        }
        painted
    }

    /// Whether a tile is kept that may be shown for another.
    fn stands(&self, key: Key, paint: &Paint) -> bool {
        self.tiles.get(&key).is_some_and(|tile| tile.shows.0.like(paint.cover))
    }

    fn renew(&mut self, key: Key, paint: &Paint) {
        let (px, shows) = (self.paint(key.0, key.1, key.2, paint), paint.shows(key));
        self.tiles.insert(key, Tile { px, shows, made: self.clock, used: self.clock });
    }

    /// Shows a tile not painted yet by others: by the four finer ones where the view has just drawn back from
    /// them, and for the rest by the nearest coarser one. Gives back how many tiles had to be painted for it.
    fn stand_in(&mut self, frame: &mut Frame, view: View, key: Key, paint: &Paint) -> usize {
        let (level, tx, ty) = key;
        let back = (level + BACK).min(TOP);
        if level > 0 {
            let finer = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(right, down)| (level - 1, tx * 2 + right, ty * 2 + down));
            let stand = finer.map(|part| self.stands(part, paint));
            if stand.contains(&true) {
                let mut painted = 0;
                for (part, stands) in finer.into_iter().zip(stand) {
                    if stands {
                        self.lay(frame, view, part, part);
                    } else {
                        painted += self.lay_coarser(frame, view, part, back, paint);
                    }
                }
                return painted;
            }
        }
        self.lay_coarser(frame, view, key, back, paint)
    }

    /// Shows a square by the nearest coarser tile kept, or by one of level `back` painted now: 1 then.
    fn lay_coarser(&mut self, frame: &mut Frame, view: View, square: Key, back: u8, paint: &Paint) -> usize {
        let above = |level: u8| (level, square.1 >> (level - square.0), square.2 >> (level - square.0));
        if let Some(kept) = (square.0 + 1..=TOP).map(above).find(|key| self.stands(*key, paint)) {
            self.lay(frame, view, square, kept);
            return 0;
        }
        self.renew(above(back), paint);
        self.lay(frame, view, square, above(back));
        1
    }

    /// Lays on the frame the ground of `square`, taken from `from`: that tile itself, or a coarser one over it.
    fn lay(&mut self, frame: &mut Frame, view: View, square: Key, from: Key) {
        let Some(tile) = self.tiles.get_mut(&from) else { return };
        tile.used = self.clock;
        let across = 1 << (from.0 - square.0);
        let side = TILE as f32 / across as f32;
        let part = [(square.1 - from.1 * across) as f32 * side, (square.2 - from.2 * across) as f32 * side, side];
        // Both edges are reckoned as the next square reckons them, so that no line is left between two.
        let span = span_of(square.0);
        let edge = |tile: i32, start: f32| (tile as f32 * span - start) * view.k;
        let at = [edge(square.1, view.left), edge(square.2, view.top), edge(square.1 + 1, view.left), edge(square.2 + 1, view.top)];
        frame.lay_part(&tile.px, TILE, part, at);
    }

    /// Past the most that is kept, the quarter not drawn for the longest is let go; never one of this frame.
    fn forget(&mut self) {
        if self.tiles.len() <= KEPT {
            return;
        }
        let mut used: Vec<u64> = self.tiles.values().map(|tile| tile.used).collect();
        let (_, &mut oldest, _) = used.select_nth_unstable(KEPT / 4);
        let now = self.clock;
        self.tiles.retain(|_, tile| tile.used > oldest || tile.used == now);
    }

    fn paint(&self, level: u8, tx: i32, ty: i32, paint: &Paint) -> Vec<[u8; 4]> {
        let unit_px = UNIT * f32::from(1_u16 << level);
        let origin = Vec2::new(tx as f32, ty as f32) * TILE as f32 * unit_px;
        let (fine, step) = (step_of(level), 1 << step_of(level));
        let across = TILE / step + 1;
        let coarse: Vec<Fields> = (0..across * across)
            .map(|i| self.land.fields(origin + Vec2::new((i % across * step) as f32, (i / across * step) as f32) * unit_px))
            .collect();
        let mut px = Vec::with_capacity(TILE * TILE);
        for y in 0..TILE {
            for x in 0..TILE {
                let (cx, cy) = (x >> fine, y >> fine);
                let (u, v) = ((x % step) as f32 / step as f32, (y % step) as f32 / step as f32);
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
        if !paint.opened(Land::sector_of(place)) {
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
        if let Some(field) = paint.field(Land::sector_of_cell(cell)) {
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

    /// A view of the home sector's middle, and what it is painted from.
    fn at_home(k: f32) -> (HashSet<Sector>, View) {
        let home = Land { seed: 5 }.home();
        let middle = Vec2::new(home.0 as f32 + 0.5, home.1 as f32 + 0.5) * island_core::SECTOR;
        ([home].into(), View { left: middle.x - 200.0 / k, top: middle.y - 150.0 / k, k })
    }

    #[test]
    fn a_tile_not_painted_for_want_of_time_is_painted_at_its_turn_the_middle_first() {
        let mut ground = Ground::new(5);
        let ((open, view), fields, sky) = (at_home(0.5), HashMap::new(), Sky::default());
        let mut frame = Frame::new(400, 300);
        let own = |ground: &Ground| ground.tiles.keys().filter(|key| key.0 == 0).copied().collect::<Vec<_>>();
        ground.draw(&mut frame, view, &Paint::new(&fields, &open, &sky), 1);
        let first = own(&ground);
        assert_eq!(first.len(), 1);
        let under = view.world(Vec2::new(200.0, 150.0)) / span_of(0);
        assert!((Vec2::new(first[0].1 as f32 + 0.5, first[0].2 as f32 + 0.5) - under).abs().max_element() <= 0.51, "the tile under the middle: {first:?}, {under}");
        for turn in 2..40 {
            ground.draw(&mut frame, view, &Paint::new(&fields, &open, &sky), 1);
            assert!(own(&ground).len() <= turn);
        }
        assert_eq!(ground.draw(&mut frame, view, &Paint::new(&fields, &open, &sky), 1), 0, "all are done, and then no more");
        let mut whole = Frame::new(400, 300);
        Ground::new(5).draw(&mut whole, view, &Paint::new(&fields, &open, &sky), 99);
        assert_eq!(frame.px, whole.px);
    }

    #[test]
    fn ground_painted_ahead_of_the_drawing_is_the_same_and_leaves_nothing_to_paint() {
        let ((open, view), fields, sky) = (at_home(0.5), HashMap::new(), Sky::default());
        let paint = Paint::new(&fields, &open, &sky);
        let (mut ground, mut frame, mut whole) = (Ground::new(5), Frame::new(400, 300), Frame::new(400, 300));
        assert_eq!(ground.prepare((400, 300), view, &paint, 2), 2);
        assert!(ground.prepare((400, 300), view, &paint, 99) > 0);
        assert_eq!(ground.draw(&mut frame, view, &paint, 0), 0);
        Ground::new(5).draw(&mut whole, view, &paint, 99);
        assert_eq!(frame.px, whole.px);
    }

    #[test]
    fn with_no_time_to_paint_the_ground_is_still_all_there() {
        let (fields, sky) = (HashMap::new(), Sky::default());
        // How far two pictures are from each other, of 255, a colour of a pixel.
        let apart = |a: &Frame, b: &Frame| a.bytes().iter().zip(b.bytes()).map(|(a, b)| f32::from(a.abs_diff(*b))).sum::<f32>() / a.bytes().len() as f32;
        for k in [0.5, 0.1, 0.02] {
            let (open, view) = at_home(k);
            let paint = Paint::new(&fields, &open, &sky);
            let (mut coarse, mut fine) = (Frame::new(400, 300), Frame::new(400, 300));
            coarse.fill([255, 0, 255, 255]);
            let mut ground = Ground::new(5);
            let painted = ground.draw(&mut coarse, view, &paint, 0);
            assert!((1..=6).contains(&painted), "a few coarse tiles: {painted} at {k}");
            assert!(!coarse.px.contains(&[255, 0, 255, 255]), "no hole at {k}");
            assert_eq!(ground.draw(&mut coarse, view, &paint, 0), 0, "and they are kept");
            Ground::new(5).draw(&mut fine, view, &paint, 999);
            assert!(apart(&coarse, &fine) < 26.0, "much the same land: {} at {k}", apart(&coarse, &fine));
        }
    }

    #[test]
    fn a_view_drawing_back_keeps_what_was_seen_in_its_middle() {
        let (fields, sky) = (HashMap::new(), Sky::default());
        let ((open, near), (_, wide)) = (at_home(0.2), at_home(0.1));
        let paint = Paint::new(&fields, &open, &sky);
        let mut ground = Ground::new(5);
        let mut frame = Frame::new(400, 300);
        ground.draw(&mut frame, near, &paint, 999);
        let finest = ground.tiles.keys().map(|key| key.0).max();
        ground.draw(&mut frame, wide, &paint, 0);
        assert!(ground.tiles.keys().map(|key| key.0).max() > finest, "the edges come from above");
        // The middle comes from the finer tiles: as sharp as they are, and no coarser block of one colour in it.
        let row = &frame.px[150 * 400 + 120..150 * 400 + 280];
        let changes = row.windows(2).filter(|two| two[0] != two[1]).count();
        assert!(changes > 80, "{changes}");
    }

    #[test]
    fn a_slow_device_has_the_whole_view_from_the_level_above_first() {
        let (fields, sky) = (HashMap::new(), Sky::default());
        let (open, view) = at_home(0.02);
        let paint = Paint::new(&fields, &open, &sky);
        let mut frame = Frame::new(1200, 900);
        let mut ground = Ground::new(5);
        ground.draw(&mut frame, view, &paint, 1);
        let mut levels: Vec<u8> = ground.tiles.keys().map(|key| key.0).collect();
        levels.sort_unstable();
        // The view's own level is 4: one tile of the level above, and the few that stand in.
        assert!(levels[0] == 5 && levels[1..].iter().all(|level| *level == 7), "{levels:?}");
        for _ in 0..500 {
            ground.draw(&mut frame, view, &paint, 1);
        }
        let mut whole = Frame::new(1200, 900);
        Ground::new(5).draw(&mut whole, view, &paint, 9999);
        assert_eq!(frame.px, whole.px, "and all of it in the end");
        assert!(ground.tiles.len() <= KEPT);
    }
}
