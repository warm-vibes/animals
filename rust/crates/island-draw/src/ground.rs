//! The ground, painted from the land's seed a tile at a time and kept: sea, sand, lakes at their level, the four
//! kinds of land with dithered borders, the grass as it stands, snow in winter, scorched earth, and mist over
//! the hexes not opened yet. A tile is painted again only when what it shows has changed: the grass or the
//! scorched earth of a sector under it, the mist over or beside it, the season's cover or the lakes' level. Where a tile
//! is not painted yet, the ones kept of it nearer and farther off stand in: there is never a hole or a flat block.

use crate::frame::Frame;
use crate::scene::View;
use crate::timeline::Field;
use island_core::noise::fbm;
use island_core::feed::Sky;
use island_core::land::Fields;
use island_core::rng::{at as hash, mix as stir, unit};
use island_core::{Ground as Kind, Hex, Land, Sector, Vec2, CELL, HEX, HEX_INNER, SECTOR_CELLS};
use std::cell::Cell;
use std::collections::HashMap;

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
/// The mist's own colour, how much of it lies over closed land, and how far in from open land it reaches that.
const MIST: Rgb = [203.0, 210.0, 218.0];
const THICK: f32 = 0.82;
const SOFT: f32 = 190.0;
/// How far from a side of its hex a place of closed land looks for open land beyond it.
const BESIDE: f32 = SOFT * 1.2;
/// The lighter line along the border of open land: how wide, in world units.
const LINE: f32 = 13.0;
/// How long the mist takes to lift off a hex, in seconds, and the side of the squares it lifts in, in pixels.
pub const LIFT: f64 = 2.0;
const PUFF: i32 = 4;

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

/// How wide the line along the border is at pixels this wide: from far off as wide on the screen as a pixel is.
fn line_of(unit_px: f32) -> f32 {
    LINE.max(unit_px * 1.2)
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
    /// The open hexes, each with when its mist begins to lift.
    pub open: &'a HashMap<Hex, f64>,
    /// The moment drawn, on the clock of those times.
    head: f64,
    cover: Cover,
    /// The last sector and the last hex asked about, and what was found: the pixels of a tile ask one by one, and
    /// nearly always about those of the pixel before.
    field: Cell<Option<(Sector, Option<&'a Field>)>>,
    opened: Cell<Option<(Hex, bool)>>,
}

impl<'a> Paint<'a> {
    #[must_use]
    pub fn new(fields: &'a HashMap<Sector, Field>, open: &'a HashMap<Hex, f64>, sky: &Sky, head: f64) -> Self {
        Self { fields, open, head, cover: Cover::of(sky), field: Cell::new(None), opened: Cell::new(None) }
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

    fn opened(&self, hex: Hex) -> bool {
        match self.opened.get() {
            Some((last, open)) if last == hex => open,
            _ => {
                let open = self.open.contains_key(&hex);
                self.opened.set(Some((hex, open)));
                open
            }
        }
    }

    /// What a tile is painted from.
    fn shows(&self, (level, tx, ty): Key) -> (Cover, u64) {
        let span = span_of(level);
        (self.cover, self.under(Vec2::new(tx as f32, ty as f32) * span, span))
    }

    /// Whether a square of ground from `corner`, `span` a side, comes nearer than `by` to a hex, or may: the hex is
    /// taken as the box about it.
    fn touches(corner: Vec2, span: f32, hex: Hex, by: f32) -> bool {
        let reach = Vec2::new(HEX_INNER, HEX) + Vec2::splat(span / 2.0 + by);
        (Land::hex_middle(hex) - corner - Vec2::splat(span / 2.0)).abs().cmplt(reach).all()
    }

    /// Whether a tile has under it mist that is lifting, or is about to.
    fn lifting(&self, (level, tx, ty): Key) -> bool {
        let span = span_of(level);
        let corner = Vec2::new(tx as f32, ty as f32) * span;
        self.open.iter().any(|(hex, opened)| self.head < opened + LIFT && Self::touches(corner, span, *hex, 0.0))
    }

    /// What a square of ground from `corner`, `span` a side, is painted from: when the ground of each sector under
    /// it last changed, and which hexes are open under it and so near that their border or the edge of the mist is
    /// seen in it. A pixel reads its cell up to a third of a cell aside, so the sectors are those of a square a cell
    /// wider all round.
    fn under(&self, corner: Vec2, span: f32) -> u64 {
        let (from, to) = (Land::sector_of(corner - Vec2::splat(CELL)), Land::sector_of(corner + Vec2::splat(span + CELL)));
        let mut all = 0;
        for sy in from.1..=to.1 {
            for sx in from.0..=to.0 {
                let changed = self.fields.get(&(sx, sy)).map_or(0, |field| field.revision);
                all = stir(all ^ changed);
            }
        }
        // The open hexes come in no order of their own, so they are added up. There are never more than some dozens.
        let by = BESIDE.max(line_of(span / TILE as f32));
        let near = self.open.keys().filter(|hex| Self::touches(corner, span, **hex, by));
        let open = near.fold(0_u64, |sum, (q, r)| sum.wrapping_add(stir((u64::from(*q as u32) << 32) | u64::from(*r as u32))));
        stir(all ^ open)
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

    /// The ground under a view. About `budget` tiles are painted in one call, first those lacking, from the middle
    /// of the view outwards, then those out of date, the longest so first: these show their old selves till then
    /// and nobody sees them wait, so they have a quarter of the budget. While mist lifts, the tiles under it go
    /// first among both and have all of the budget: what it uncovers must be painted by then. Gives back how many
    /// it painted.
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
        for (hex, opened) in paint.open {
            let left = 1.0 - ((paint.head - opened) / LIFT).clamp(0.0, 1.0) as f32;
            if left > 0.0 {
                Self::lift(frame, view, paint, *hex, left);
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
        let (mut lacking, mut uncovered, mut old) = (Vec::new(), Vec::new(), Vec::new());
        for key in seen {
            match self.tiles.get(&key) {
                None => lacking.push((!paint.lifting(key), middle.distance_squared(Vec2::new(key.1 as f32, key.2 as f32)), key)),
                Some(tile) if tile.shows == paint.shows(key) => {}
                Some(tile) if paint.lifting(key) => uncovered.push((tile.made, key)),
                Some(tile) => old.push((tile.made, key)),
            }
        }
        lacking.sort_unstable_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        uncovered.sort_unstable();
        old.sort_unstable();
        let mut painted = 0;
        if lacking.len() > budget.saturating_mul(HURRY) {
            for &(_, _, (_, tx, ty)) in &lacking {
                let above = (level + 1, tx >> 1, ty >> 1);
                if painted < budget && !self.stands(above, paint) {
                    self.renew(above, paint);
                    painted += 1;
                }
            }
        }
        let first = lacking.iter().map(|(.., key)| *key).chain(uncovered.iter().map(|(_, key)| *key));
        for key in first.chain(old.iter().map(|(_, key)| *key).take(budget.div_ceil(4))).take(budget - painted) {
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
                px.push(self.shade(&fields, place, [unit(grain), unit(grain.rotate_left(21))], unit_px, paint));
            }
        }
        px
    }

    /// The colour of one place, `unit_px` world units wide. `grain` and `second` are its own two throws, for
    /// dithered edges.
    fn shade(&self, f: &Fields, place: Vec2, [grain, second]: [f32; 2], unit_px: f32, paint: &Paint) -> [u8; 4] {
        let hex = Land::hex_of(place);
        let open = paint.opened(hex);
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
                    Self::living(base, place, grain, second, open, paint)
                }
            }
        };
        colour = mix(colour, [colour[0] + 9.0, colour[1] + 9.0, colour[2] + 9.0], grain * 0.6);
        if open {
            // The rim of the open land.
            let line = line_of(unit_px);
            if from_side(place, hex, line, |next| !paint.open.contains_key(next)) < line {
                colour = mix(colour, [255.0, 252.0, 236.0], 0.42);
            }
        } else {
            // Not opened yet: the land shows faintly through the mist, and more of it beside the open land.
            let far = from_side(place, hex, BESIDE, |next| paint.open.contains_key(next)) + (grain - 0.5) * 0.3 * SOFT;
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
        if let Some(field) = paint.field(Land::sector_of_cell(cell)).filter(|_| open) {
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
            3 => {
                // Snow lies in drifts, blue in their hollows, and the ground shows between them: one white sheet over
                // everything tired the eye and hid the land.
                let drift = fbm(0x5_70E, place.x / 520.0, place.y / 360.0, 3) + (grain - 0.5) * 0.16;
                let deep = ease((drift - 0.62 + 0.34 * cover.come) / 0.3) * cover.come.min(1.0);
                colour = mix(colour, mix([168.0, 188.0, 214.0], [222.0, 231.0, 241.0], (drift - 0.42) * 2.6), 0.78 * deep);
            }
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
        let home = Land { seed: 5 }.home_hex();
        let open = HashMap::from([(home, f64::NEG_INFINITY)]);
        let (mut fields, mut sky) = (HashMap::new(), Sky::default());
        let middle = Land::hex_middle(home);
        // The sectors the view may lie over.
        let about = Land::sector_of(middle);
        let under: Vec<Sector> = (-1..=1).flat_map(|x| (-1..=1).map(move |y| (about.0 + x, about.1 + y))).collect();
        let view = View { left: middle.x - 400.0, top: middle.y - 300.0, k: 0.5 };
        let mut frame = Frame::new(400, 300);
        let painted = ground.draw(&mut frame, view, &Paint::new(&fields, &open, &sky, 0.0), 99);
        let first = frame.px.clone();
        assert!(painted >= 4 && painted == ground.tiles.len() && frame.px.iter().any(|p| p[1] > p[2]), "some green");
        assert_eq!(ground.draw(&mut frame, view, &Paint::new(&fields, &open, &sky, 0.0), 99), 0, "kept, not painted again");
        assert_eq!(frame.px, first);

        // What a tile does not show paints nothing: spring a little further on, rain, the light of the hour, a
        // hair's change in the lakes, and the grass of a sector far from the view.
        (sky.through, sky.rain, sky.light, sky.level) = (0.4, 1.0, [0.4; 3], 0.004);
        fields.insert((about.0 + 3, about.1), Field { grass: vec![0; 1024], revision: 7, ..Field::default() });
        assert_eq!(ground.draw(&mut frame, view, &Paint::new(&fields, &open, &sky, 0.0), 99), 0);
        assert_eq!(frame.px, first);

        // Grass eaten bare in the sectors under the view: every tile that shows it, and the bare earth is seen.
        fields.extend(under.iter().map(|sector| (*sector, Field { grass: vec![0; 1024], revision: 8, ..Field::default() })));
        assert_eq!(ground.draw(&mut frame, view, &Paint::new(&fields, &open, &sky, 0.0), 99), painted);
        assert_ne!(frame.px, first);
        assert_eq!(ground.draw(&mut frame, view, &Paint::new(&fields, &open, &sky, 0.0), 99), 0);

        // The lakes a good deal higher, then winter: all of it again each time, and snow.
        sky.level = 0.5;
        assert_eq!(ground.draw(&mut frame, view, &Paint::new(&fields, &open, &sky, 0.0), 99), painted);
        (sky.season, sky.through) = (3, 0.5);
        let before = frame.px.clone();
        assert_eq!(ground.draw(&mut frame, view, &Paint::new(&fields, &open, &sky, 0.0), 99), painted);
        let white = |px: &[[u8; 4]]| px.iter().filter(|p| p[0] > 150 && p[2] > 170).count();
        assert!(white(&frame.px) > white(&before) + 1000, "snow");
        // Deep in a season its cover stands still.
        sky.through = 0.6;
        assert_eq!(ground.draw(&mut frame, view, &Paint::new(&fields, &open, &sky, 0.0), 99), 0);

        let closed = HashMap::new();
        assert_eq!(ground.draw(&mut frame, view, &Paint::new(&fields, &closed, &sky, 0.0), 99), painted);
        let grey = frame.px.iter().filter(|p| p[0] > 150 && p[2] > 175 && p[0].abs_diff(p[2]) < 40).count();
        assert!(grey > frame.px.len() * 9 / 10, "mist over what is not open: {grey} of {}, such as {:?} {:?}", frame.px.len(), frame.px[0], frame.px[60_200]);
    }

    /// A view of the home hex's middle, and what it is painted from.
    fn at_home(k: f32) -> (HashMap<Hex, f64>, View) {
        let home = Land { seed: 5 }.home_hex();
        let middle = Land::hex_middle(home);
        (HashMap::from([(home, f64::NEG_INFINITY)]), View { left: middle.x - 200.0 / k, top: middle.y - 150.0 / k, k })
    }

    #[test]
    fn a_tile_not_painted_for_want_of_time_is_painted_at_its_turn_the_middle_first() {
        let mut ground = Ground::new(5);
        let ((open, view), fields, sky) = (at_home(0.5), HashMap::new(), Sky::default());
        let mut frame = Frame::new(400, 300);
        let own = |ground: &Ground| ground.tiles.keys().filter(|key| key.0 == 0).copied().collect::<Vec<_>>();
        ground.draw(&mut frame, view, &Paint::new(&fields, &open, &sky, 0.0), 1);
        let first = own(&ground);
        assert_eq!(first.len(), 1);
        let under = view.world(Vec2::new(200.0, 150.0)) / span_of(0);
        assert!((Vec2::new(first[0].1 as f32 + 0.5, first[0].2 as f32 + 0.5) - under).abs().max_element() <= 0.51, "the tile under the middle: {first:?}, {under}");
        for turn in 2..40 {
            ground.draw(&mut frame, view, &Paint::new(&fields, &open, &sky, 0.0), 1);
            assert!(own(&ground).len() <= turn);
        }
        assert_eq!(ground.draw(&mut frame, view, &Paint::new(&fields, &open, &sky, 0.0), 1), 0, "all are done, and then no more");
        let mut whole = Frame::new(400, 300);
        Ground::new(5).draw(&mut whole, view, &Paint::new(&fields, &open, &sky, 0.0), 99);
        assert_eq!(frame.px, whole.px);
    }

    #[test]
    fn ground_painted_ahead_of_the_drawing_is_the_same_and_leaves_nothing_to_paint() {
        let ((open, view), fields, sky) = (at_home(0.5), HashMap::new(), Sky::default());
        let paint = Paint::new(&fields, &open, &sky, 0.0);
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
            let paint = Paint::new(&fields, &open, &sky, 0.0);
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
        let paint = Paint::new(&fields, &open, &sky, 0.0);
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
        let paint = Paint::new(&fields, &open, &sky, 0.0);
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

    #[test]
    fn the_mist_is_soft_beside_open_land_and_the_rim_is_lit() {
        let ground = Ground::new(5);
        let home = ground.land.home_hex();
        let (fields, sky) = (HashMap::new(), Sky::default());
        let next = Land::hexes_beside(home)[0];
        let both = HashMap::from([(home, 0.0), (next, 0.0)]);
        let one = HashMap::from([(home, 0.0)]);
        let side = Land::hex_middle(home) + Vec2::new(HEX_INNER, 0.0);
        let shade = |x: f32, open: &HashMap<Hex, f64>| {
            let place = side + Vec2::new(x, 0.0);
            let paint = Paint::new(&fields, open, &sky, 9.0);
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
        let drawn = |head: f64, open: &HashMap<Hex, f64>| {
            let mut frame = Frame::new(400, 300);
            Ground::new(5).draw(&mut frame, view, &Paint::new(&fields, open, &sky, head), 999);
            frame.px
        };
        let clear = drawn(0.0, &HashMap::from([(home, f64::NEG_INFINITY), (next, f64::NEG_INFINITY)]));
        let opening = HashMap::from([(home, f64::NEG_INFINITY), (next, 10.0)]);
        let misted = |head: f64| drawn(head, &opening).iter().zip(&clear).filter(|(now, clear)| now != clear).count();
        let (before, half, after) = (misted(5.0), misted(10.0 + LIFT * 0.4), misted(10.0 + LIFT));
        assert!(before > 400 * 300 / 2 && half < before * 9 / 10 && half > 0, "{before} then {half}");
        assert_eq!(after, 0);
    }

    #[test]
    fn a_hex_that_opens_has_the_ground_it_shows_in_painted_again_and_no_other() {
        let home = Land { seed: 5 }.home_hex();
        let next = Land::hexes_beside(home)[0];
        let (fields, sky) = (HashMap::new(), Sky::default());
        // Over the side between the two, wide enough for the far halves of both to be seen.
        let side = (Land::hex_middle(home) + Land::hex_middle(next)) / 2.0;
        let view = View { left: side.x - 1600.0, top: side.y - 600.0, k: 0.25 };
        let (one, both) = (HashMap::from([(home, f64::NEG_INFINITY)]), HashMap::from([(home, f64::NEG_INFINITY), (next, 10.0)]));
        let mut ground = Ground::new(5);
        let mut frame = Frame::new(800, 300);
        let all = ground.draw(&mut frame, view, &Paint::new(&fields, &one, &sky, 5.0), 999);
        // It is told of before its mist begins to lift, and what lies under it has the whole of a small budget.
        let now = Paint::new(&fields, &both, &sky, 5.0);
        assert!(ground.tiles.iter().any(|(key, tile)| now.lifting(*key) && tile.shows != now.shows(*key)));
        assert_eq!(ground.draw(&mut frame, view, &now, 4), 4);
        assert!(ground.tiles.iter().filter(|(_, tile)| tile.made == 2).all(|(key, _)| now.lifting(*key)), "those under the lifting mist first");
        let mut again = 4;
        for _ in 0..200 {
            again += ground.draw(&mut frame, view, &now, 4);
        }
        assert!(again > all / 3 && again < all, "{again} of {all}");
        // What was kept is as it would be painted now.
        let mut whole = Frame::new(800, 300);
        Ground::new(5).draw(&mut whole, view, &now, 999);
        assert_eq!(frame.px, whole.px);
    }
}
