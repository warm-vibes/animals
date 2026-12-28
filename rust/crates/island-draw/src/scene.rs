//! Everything at one moment between two looks: the ground, the bodies, the shadows, then animals, trees and fire
//! in the order of their feet, the sky over them.

use crate::frame::{Frame, Picture};
use crate::ground::{Ground, Paint, LIFT};
use crate::sites;
use crate::timeline::{curve, Herd, Spot, Timeline};
use crate::{omens, opening, weather};
use island_core::feed::{Sky, Card, Dress, DYING, EATING, HURRYING, HURT, LAST, NEWBORN, ORPHAN, RESTING};
use island_core::land::Prop;
use island_core::rng::{mix, unit};
use island_core::{Kind, Land, Mark, Sector, Vec2, CELL, SECTOR, SECTOR_CELLS};
use std::collections::HashMap;

/// World units in a pixel of the game's art, and the side of an animal's frame in its sheet.
const ART: f32 = 3.0;
/// The room a body of scale 1 takes in the picture, in world units; the cells those near each other are found by; and how
/// far aside of its place one is drawn at most.
const BODY: f32 = 46.0;
const ROOM: f32 = 96.0;
const ASIDE: f32 = 90.0;
/// So many nearer than half a body, and before it in the heap, and one is not to be seen for them: it is not drawn.
const HIDDEN: usize = 5;
const SIDE: usize = 32;
/// Farther than this between two looks an animal did not walk.
const LEAP: f32 = 300.0;
/// Fewer pixels to a world unit than this and an animal is too small to draw: herds are shown as dots, as on a map.
pub const FAR: f32 = 0.11;
/// Up to this much nearer than `FAR` the dots fade out as the animals themselves come in.
const MEET: f32 = 1.4;
/// Fewer still and the trees go too: they are all there half as near again.
const BARE: f32 = 0.03;
/// The side of an animal's picture on the screen, in pixels, up to which it is unreadable and a small figure
/// stands for it, and from which the picture is seen alone.
const FIGURE: (f32, f32) = (12.0, 18.0);
/// Where an animal's standing phase turns over: a whole number of its four pictures.
const PHASES: f32 = 4096.0;
/// A kind's colour on a map, in the kinds' order.
const DOTS: [[u8; 4]; 5] = [[186, 118, 66, 255], [244, 132, 40, 255], [220, 222, 232, 255], [240, 220, 176, 255], [92, 120, 232, 255]];
/// Each kind as a figure a few pixels wide that looks right, in the kinds' order: boxes by their left, top,
/// width and height, in eighths of its side.
const FIGURES: [&[[u8; 4]]; 5] = [
    // A deer: a body on tall legs, a neck, a head held high and its horns.
    &[[1, 3, 5, 2], [1, 5, 1, 3], [5, 5, 1, 3], [5, 1, 2, 3], [6, 0, 1, 1]],
    // A fox: long and low, its tail up behind and an ear.
    &[[2, 4, 4, 2], [0, 2, 2, 2], [6, 3, 2, 2], [6, 2, 1, 1], [2, 6, 1, 2], [5, 6, 1, 2]],
    // A wolf: deep in the chest.
    &[[1, 3, 5, 3], [0, 4, 1, 2], [6, 2, 2, 2], [1, 6, 1, 2], [5, 6, 1, 2]],
    // A hare: close to the ground, and two ears.
    &[[0, 5, 5, 2], [4, 4, 3, 2], [4, 1, 1, 3], [6, 1, 1, 3], [0, 7, 2, 1], [5, 7, 1, 1]],
    // A grouse: a round breast, a tail up behind, a small head and its beak.
    &[[1, 4, 5, 2], [2, 5, 3, 2], [0, 3, 1, 2], [5, 2, 2, 3], [7, 3, 1, 1], [3, 7, 1, 1]],
];
/// The dark edge of a dot and of a figure: seen on any ground.
const EDGE: [u8; 3] = [24, 18, 12];
/// A picture of the scenery sheet: its size, and how many stand in a row.
const PROP: (usize, usize, usize) = (52, 66, 8);
/// The first so many pictures are trees, and so many rows of one are its crown.
const TREES: usize = 8;
const CROWN: usize = 48;

/// The game's own pictures: each kind's sheet and its body's, the shadow, the scenery.
pub struct Art {
    pub animals: Vec<Picture>,
    pub bodies: Vec<Picture>,
    pub shadow: Picture,
    pub props: Picture,
}

#[derive(Debug, Clone, Copy)]
pub struct View {
    pub left: f32,
    pub top: f32,
    /// Pixels in a world unit.
    pub k: f32,
}

impl View {
    /// The view of a camera at `at`, `zoom` near, on a screen this large: about 780 world units across an
    /// upright one, 1600 across one lying down.
    #[must_use]
    pub fn of(at: Vec2, zoom: f32, w: usize, h: usize) -> Self {
        let across = if w > h { 1600.0 } else { 780.0 };
        let k = w as f32 / across * zoom;
        Self { left: at.x - w as f32 / 2.0 / k, top: at.y - h as f32 * 0.47 / k, k }
    }

    #[must_use]
    pub fn place(&self, world: Vec2) -> Vec2 {
        Vec2::new((world.x - self.left) * self.k, (world.y - self.top) * self.k)
    }

    #[must_use]
    pub fn world(&self, screen: Vec2) -> Vec2 {
        Vec2::new(screen.x / self.k + self.left, screen.y / self.k + self.top)
    }
}

/// A picture of the scenery with its foot where it stands, each of its colours multiplied by `tint` over 256, and
/// `alpha` of it to be seen, of 255.
fn stand(frame: &mut Frame, view: View, art: &Art, prop: Prop, tint: [u32; 3], alpha: u32, crisp: bool) {
    let mut dot = prop.scale * ART * view.k;
    let mut foot = view.place(prop.at);
    if crisp && dot > 0.6 {
        (dot, foot) = (dot.round().max(1.0), foot.round());
    }
    let (w, h) = (PROP.0 as f32 * dot, PROP.1 as f32 * dot);
    let picture = usize::from(prop.picture);
    let (left, top) = (picture % PROP.2 * PROP.0, picture / PROP.2 * PROP.1);
    // Of a tree in another colour only the crown is so: its trunk and the earth at its foot are as they are.
    let crown = if picture < TREES && tint != [256; 3] { CROWN } else { PROP.1 };
    let part = h * crown as f32 / PROP.1 as f32;
    frame.draw_tinted(&art.props, [left, top, PROP.0, crown], [foot.x - w / 2.0, foot.y - h, w, part], alpha, tint);
    frame.draw(&art.props, [left, top + crown, PROP.0, PROP.1 - crown], [foot.x - w / 2.0, foot.y - h + part, w, h - part], alpha);
}

/// A name to write over an animal, and where; `ward` is who cares for it.
#[derive(Debug, Clone)]
pub struct Label {
    pub id: u32,
    pub at: Vec2,
    pub name: String,
    pub ward: String,
    /// What is the matter with it, in a word; empty for nothing.
    pub sign: &'static str,
}

/// What was drawn, for whoever writes names and answers a tap.
#[derive(Debug, Default)]
pub struct Drawn {
    pub labels: Vec<Label>,
    /// Each animal on the screen: its number, the middle of its picture and its half side.
    pub animals: Vec<(u32, Vec2, f32)>,
    /// From far off, each herd on the screen: where it is drawn, and where in the world it is.
    pub herds: Vec<(Vec2, Vec2)>,
    /// How many of the ground's tiles were painted for it.
    pub painted: usize,
}

/// The small word over an animal that tells of it what the news no longer do.
fn sign(card: &Card) -> &'static str {
    match (card.feel, card.state) {
        (HURT | DYING, _) => "в беде",
        (NEWBORN, _) => "малыш",
        (_, ORPHAN) => "сирота",
        (_, LAST) => "из последних",
        _ if card.scar => "со шрамом",
        _ => "",
    }
}

/// How much of the land's snow lies, of 1: it comes over a winter's first fifth and goes over its last.
fn snow(sky: &Sky) -> f32 {
    if sky.season == 3 { (sky.through.min(1.0 - sky.through) * 5.0).clamp(0.0, 1.0) } else { 0.0 }
}

/// A share of 1 as an alpha.
fn alpha(share: f32) -> u32 {
    (share.clamp(0.0, 1.0) * 255.0).round() as u32
}

/// An animal too small for its picture: a figure `size` pixels wide about `middle`, in its kind's colour.
fn figure(frame: &mut Frame, middle: Vec2, size: f32, kind: usize, right: bool, tint: [u32; 3], share: f32) {
    let start = middle - Vec2::splat(size / 2.0);
    let eighth = |from: f32, n: u8| (from + f32::from(n) * size / 8.0).round() as i32;
    let boxes = FIGURES[kind].iter().map(|&[x, y, w, h]| {
        let x = if right { x } else { 8 - x - w };
        let (left, top) = (eighth(start.x, x), eighth(start.y, y));
        [left, top, (eighth(start.x, x + w) - left).max(1), (eighth(start.y, y + h) - top).max(1)]
    });
    let solid = alpha(share) as u8;
    for [x, y, w, h] in boxes.clone() {
        frame.rect(x - 1, y - 1, w + 2, h + 2, [EDGE[0], EDGE[1], EDGE[2], solid]);
    }
    let dyed = |c: usize| (u32::from(DOTS[kind][c]) * tint[c] / 256).min(255) as u8;
    for [x, y, w, h] in boxes {
        frame.rect(x, y, w, h, [dyed(0), dyed(1), dyed(2), solid]);
    }
}

#[derive(Debug, Clone, Copy)]
struct Gait {
    at: Vec2,
    face: usize,
    gone: f32,
    phase: f32,
    fresh: bool,
    /// How far aside of its place it is drawn, among many who stand on one.
    aside: Vec2,
}

#[derive(Debug, Clone, Copy)]
enum Moving {
    Stand,
    Walk,
    Run,
    Eat,
}

enum Thing {
    Animal { id: u32, at: Vec2, row: usize, column: usize, kind: usize, size: f32, tint: [u32; 3], aura: [u8; 3], fresh: bool, trail: usize, dress: Dress, shape: [f32; 2] },
    Prop(Prop),
    /// A picture of the scenery in another colour: what has come up since the world began.
    Grown(Prop, [u32; 3]),
    Fire(Vec2, u64),
}

pub struct Scene {
    pub ground: Ground,
    gaits: HashMap<u32, Gait>,
    props: HashMap<Sector, Vec<Prop>>,
    flash: f32,
    /// Seconds that never stop, for what flickers and falls: as `f64`, since an `f32` stops taking a frame's
    /// worth after some days.
    clock: f64,
    /// Pictures are drawn at a whole number of pixels a dot, and stand on whole pixels: for video, whose every pixel is seen.
    pub crisp: bool,
    paths: sites::Paths,
}

/// The size nearest `side` at which each of its `dots` is a whole number of pixels.
fn whole(side: f32, dots: usize) -> f32 {
    (side / dots as f32).round().max(1.0) * dots as f32
}

impl Scene {
    #[must_use]
    pub fn new(seed: u64) -> Self {
        Self { ground: Ground::new(seed), gaits: HashMap::new(), props: HashMap::new(), flash: 0.0, clock: 0.0, crisp: false, paths: sites::Paths::default() }
    }

    /// A blow from the sky: the picture goes white and comes back.
    pub const fn strike(&mut self) {
        self.flash = 1.0;
    }

    /// Draws the moment `head` of the timeline; `seconds` have passed since the last frame. At most `tiles` of
    /// the ground are painted anew.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, frame: &mut Frame, line: &Timeline, head: f64, seconds: f32, view: View, art: &Art, tiles: usize) -> Drawn {
        if self.ground.seed() != line.seed {
            *self = Self { crisp: self.crisp, ..Self::new(line.seed) };
        }
        self.clock += f64::from(seconds);
        self.flash = (self.flash - seconds * 1.6).max(0.0);
        let far = view.k < FAR;
        let paint = Paint::new(&line.fields, &line.hexes, &line.sky, head);
        let mut drawn = Drawn { painted: self.ground.draw(frame, view, &paint, tiles), ..Drawn::default() };
        opening::sweep(frame, line, view);
        // How far the animals themselves have come in, of 1, and the trees: neither leaps into sight.
        let come = ((view.k / FAR - 1.0) / (MEET - 1.0)).clamp(0.0, 1.0);
        let wooded = alpha((view.k / BARE - 1.0) * 2.0);
        let (right, bottom) = (view.left + frame.w as f32 / view.k, view.top + frame.h as f32 / view.k);
        let inside = |p: Vec2, by: f32| p.x > view.left - by && p.x < right + by && p.y > view.top - by && p.y < bottom + by;
        // Trees stand out of the mist as it lifts.
        let clear = |p: Vec2| line.hexes.get(&Land::hex_of(p)).is_some_and(|opened| head >= opened + LIFT * 0.4);
        let mut things: Vec<(f32, Thing)> = Vec::new();
        if !far {
            sites::paths(frame, view, (&line.fields, snow(&line.sky)), &mut self.paths);
        }
        let land = Land { seed: line.seed };
        for sx in (view.left / SECTOR).floor() as i32..=(right / SECTOR).floor() as i32 {
            for sy in (view.top / SECTOR).floor() as i32..=((bottom + 400.0) / SECTOR).floor() as i32 {
                let sector = (sx, sy);
                if !line.open.contains(&sector) {
                    continue;
                }
                if view.k >= BARE {
                    for prop in self.props.entry(sector).or_insert_with(|| land.props(sector)).iter().filter(|p| inside(p.at, 260.0) && clear(p.at)) {
                        things.push((prop.at.y, Thing::Prop(*prop)));
                    }
                }
                let Some(field) = line.fields.get(&sector) else { continue };
                for site in sites::told(field).filter(|site| view.k >= BARE && inside(site.at, sites::WIDE) && clear(site.at)) {
                    sites::lying(frame, view, site);
                    things.extend(sites::standing(site).into_iter().map(|(prop, tint)| (prop.at.y, Thing::Grown(prop, tint))));
                }
                for body in field.bodies.as_chunks::<4>().0 {
                    let (Some(kind), Ok(stage)) = (Kind::of(body[2] as usize), usize::try_from(body[3])) else { continue };
                    let side = SIDE as f32 * kind.life().scale * ART * view.k;
                    let at = view.place(Vec2::new(body[0] as f32, body[1] as f32));
                    frame.draw(&art.bodies[kind.index()], [stage.min(2) * SIDE, 0, SIDE, SIDE], [at.x - side / 2.0, at.y - side / 2.0, side, side], 255);
                }
                for &(column, row) in &field.fire {
                    let corner = Vec2::new((sx * SECTOR_CELLS + i32::from(column)) as f32, (sy * SECTOR_CELLS + i32::from(row)) as f32) * CELL;
                    for tongue in 0..if far { 1 } else { 4_u64 } {
                        let seed = mix((u64::from(column) << 20) ^ (u64::from(row) << 8) ^ tongue ^ ((sx as u64) << 40) ^ ((sy as u64) << 52));
                        let at = corner + Vec2::new(unit(seed), unit(seed.rotate_left(17))) * CELL;
                        things.push((at.y, Thing::Fire(at, seed)));
                    }
                }
            }
        }
        let mut near = if far { Vec::new() } else { self.animals(line, head, seconds, |at| inside(at, 420.0)) };
        near.retain(|(_, at, _)| inside(*at, 160.0));
        self.part(&mut near, line, seconds);
        for (id, at, moving) in near {
            let Some(card) = line.who.get(&id) else { continue };
            let Some(kind) = Kind::of(usize::from(card.kind)) else { continue };
            if !inside(at, 120.0) {
                continue;
            }
            let life = kind.life();
            let gait = self.gaits[&id];
            let stepping = |frames: usize| (gait.gone / life.stride * frames as f32) as usize % frames;
            let (row, column) = match moving {
                Moving::Run => (8, stepping(6)),
                Moving::Walk => (4, stepping(life.walk_frames)),
                Moving::Eat => (12, gait.phase as usize % 4),
                Moving::Stand => (0, gait.phase as usize % 4),
            };
            let tint = if card.sick { [150, 256, 150] } else { Mark::of(card.mark).tint(kind).unwrap_or_else(|| card.coat.map(|c| u32::from(c) * 256 / 100)) };
            // The swift leave their own likeness behind them as they go, two of it at a run.
            let trail = match moving {
                _ if card.mark != Mark::Swift as u8 => 0,
                Moving::Run => 2,
                Moving::Walk => 1,
                Moving::Eat | Moving::Stand => 0,
            };
            let size = f32::from(card.size) / 100.0;
            things.push((at.y, Thing::Animal { id, at, row: row + gait.face, column, kind: kind.index(), size, tint, aura: card.aura, fresh: card.fresh, trail, dress: card.dress, shape: Mark::of(card.mark).shape() }));
            if !card.ward.is_empty() || card.noted || line.follow == Some(id) {
                let above = SIDE as f32 * life.scale * ART * size * 0.5;
                drawn.labels.push(Label { id, at: view.place(at - Vec2::new(0.0, above)), name: card.name.clone(), ward: card.ward.clone(), sign: sign(card) });
            }
        }
        things.sort_by(|a, b| a.0.total_cmp(&b.0));
        // How much of an animal's own picture is seen, and how much of the figure that stands for it from afar.
        let pictured = |side: f32| ((side - FIGURE.0) / (FIGURE.1 - FIGURE.0)).clamp(0.0, 1.0);
        let mut shining = Vec::new();
        for (_, thing) in &things {
            if let Thing::Animal { id, at, kind, size, aura, .. } = thing {
                let scale = Kind::ALL[*kind].life().scale * ART * size * view.k;
                let foot = view.place(*at + Vec2::new(0.0, 9.0 * ART * Kind::ALL[*kind].life().scale * size));
                // The light of a rare one is seen under its figure too: from afar nothing else tells it from the rest.
                if *aura == Mark::Glowing.aura() {
                    shining.push((foot, scale, *id));
                }
                if *aura != [0; 3] {
                    self.halo(frame, foot, scale, *aura, *id, come);
                }
                let seen = pictured(SIDE as f32 * scale);
                if seen > 0.0 {
                    frame.draw(&art.shadow, [0, 0, art.shadow.w, art.shadow.h], [foot.x - 9.6 * scale, foot.y - 4.8 * scale, 19.2 * scale, 9.6 * scale], alpha(seen) / 2);
                }
            }
        }
        // What stands before the hero of a bout is seen through: the camera is there for them.
        let hero = line.bout.as_ref().and_then(|bout| things.iter().find_map(|(_, thing)| if let Thing::Animal { id, at, .. } = thing { (*id == bout.hero).then_some(*at) } else { None }));
        let through = |prop: &Prop| {
            let (half, tall) = (PROP.0 as f32 * prop.scale * ART / 2.0, PROP.1 as f32 * prop.scale * ART);
            let hides = hero.is_some_and(|hero| prop.at.y > hero.y && prop.at.y - tall < hero.y + 45.0 && (prop.at.x - hero.x).abs() < half + 30.0);
            if hides { wooded * 3 / 10 } else { wooded }
        };
        for (_, thing) in things {
            match thing {
                Thing::Animal { id, at, row, column, kind, size, tint, fresh, trail, dress, shape, .. } => {
                    let mut side = SIDE as f32 * Kind::ALL[kind].life().scale * ART * size * view.k;
                    let mut middle = view.place(at);
                    if self.crisp && side >= FIGURE.1 {
                        (side, middle) = (whole(side, SIDE), middle.round());
                    }
                    let seen = pictured(side);
                    if seen < 1.0 {
                        // The sheet's rows go by fours, one a way: down, up, left, right. A step is a pixel up.
                        let step = if (4..12).contains(&row) { (column % 2) as f32 } else { 0.0 };
                        let small = (side * 0.66).clamp(5.0, 10.0);
                        figure(frame, middle - Vec2::new(0.0, step), small, kind, matches!(row % 4, 0 | 3), tint, come * (2.0 - 2.0 * seen));
                    }
                    if seen > 0.0 {
                        let share = |most: u32| most * alpha(seen) / 255;
                        // Long legs lift it off its feet: they stay where they are.
                        let (wide, tall) = (side * shape[0], side * shape[1]);
                        let (left, top) = (middle.x - wide / 2.0, middle.y + side * 0.4 - tall * 0.9);
                        for back in (1..=trail).rev() {
                            // The sheet's rows go by fours, one a way: down, up, left, right.
                            let ahead = [Vec2::Y, Vec2::NEG_Y, Vec2::NEG_X, Vec2::X][row % 4];
                            let behind = ahead * (side * 0.16 * back as f32);
                            frame.draw_tinted(&art.animals[kind], [column * SIDE, row * SIDE, SIDE, SIDE], [left - behind.x, top - behind.y, wide, tall], share(130) / back as u32, tint);
                        }
                        frame.draw_tinted(&art.animals[kind], [column * SIDE, row * SIDE, SIDE, SIDE], [left, top, wide, tall], share(255), tint);
                        // The marking of its breed, over the same picture.
                        if let Some((from, rows, dye)) = sites::marking(dress, Kind::ALL[kind]) {
                            let row_tall = tall / SIDE as f32;
                            let at = [left, top + from as f32 * row_tall, wide, rows as f32 * row_tall];
                            frame.draw_tinted(&art.animals[kind], [column * SIDE, row * SIDE + from, SIDE, rows], at, share(200), dye);
                        }
                    }
                    drawn.animals.push((id, middle, side / 2.0));
                    if fresh {
                        self.sparkle(frame, middle - Vec2::new(0.0, side * 0.45), side, id);
                    }
                }
                Thing::Prop(prop) => stand(frame, view, art, prop, [256; 3], through(&prop), self.crisp),
                Thing::Grown(prop, tint) => stand(frame, view, art, prop, tint, through(&prop), self.crisp),
                Thing::Fire(at, seed) => self.flame(frame, view.place(at), view.k, seed),
            }
        }
        if come < 1.0 {
            self.herds(frame, line.herds(head), view, art, 1.0 - come, &mut drawn);
        }
        weather::over(frame, &line.sky, line.stage, self.clock, self.flash);
        omens::over(frame, &line.sky, self.clock);
        // A coat that shines shines the more the darker it is: its light is laid over the night, not under it.
        if line.sky.light[1] < 0.7 {
            for (foot, scale, id) in shining {
                self.halo(frame, foot, scale, Mark::Glowing.aura(), id, come);
            }
        }
        drawn
    }

    /// The herds as a map shows them, `share` of them to be seen: a dot an animal, up to forty a herd, in its
    /// kind's colour, milling slowly about where the herd is and going with it from telling to telling, some ahead
    /// and some behind; and the kind's picture over a large one.
    fn herds(&self, frame: &mut Frame, (herds, along): (&[Herd], f32), view: View, art: &Art, share: f32, drawn: &mut Drawn) {
        let dot = (view.k / FAR * 5.0).clamp(2.0, 5.0);
        let side = dot.round() as i32;
        for herd in herds.iter().filter(|herd| herd.kind < DOTS.len()) {
            let many = herd.many.0 + (herd.many.1 - herd.many.0) * along;
            let way = herd.to - herd.from;
            let middle = herd.from + way * along;
            let on = view.place(middle);
            if many <= 0.0 || on.x < -90.0 || on.y < -90.0 || on.x > frame.w as f32 + 90.0 || on.y > frame.h as f32 + 90.0 {
                continue;
            }
            let spread = many.max(1.0).sqrt() * 34.0 + 30.0;
            for one in 0..(many.ceil() as u64).min(40) {
                let seed = mix(herd.own ^ (one * 0x9E37));
                let turned = (self.clock * f64::from(0.04 + 0.1 * unit(seed.rotate_left(13)))).rem_euclid(std::f64::consts::TAU) as f32;
                let turn = unit(seed) * std::f32::consts::TAU + turned;
                let out = unit(seed.rotate_left(29)).sqrt() * spread;
                // One sets out early and another late, and by the next telling all are together again.
                let gone = along + (unit(seed.rotate_left(41)) - 0.5) * 1.2 * along * (1.0 - along);
                let p = view.place(herd.from + way * gone + Vec2::new(turn.cos(), turn.sin() * 0.7) * out);
                let (left, top) = ((p.x - dot / 2.0) as i32, (p.y - dot / 2.0) as i32);
                // The last of a herd that grows or dwindles comes or goes little by little.
                let seen = alpha(share * (many - one as f32)) as u8;
                let [r, g, b, _] = DOTS[herd.kind];
                frame.rect(left - 1, top - 1, side + 2, side + 2, [EDGE[0], EDGE[1], EDGE[2], (u32::from(seen) * 3 / 4) as u8]);
                frame.rect(left, top, side, side, [r, g, b, seen]);
            }
            let large = alpha(share * (many - 8.0) / 2.0);
            if large > 0 {
                let side = 26.0;
                frame.draw(&art.animals[herd.kind], [0, 0, SIDE, SIDE], [on.x - side / 2.0, on.y - spread * view.k - side - 2.0, side, side], large);
            }
            drawn.herds.push((on, middle));
        }
    }

    /// A soft light on the ground under an animal, in blocks as large as the art's own pixels, breathing slowly;
    /// `share` of it to be seen.
    fn halo(&self, frame: &mut Frame, foot: Vec2, scale: f32, colour: [u8; 3], id: u32, share: f32) {
        let block = (scale.round() as i32).max(1);
        let breath = 0.5 + 0.5 * (self.clock * 2.2 + f64::from(id)).sin() as f32;
        let (wide, tall) = (13.0 + 1.5 * breath, 6.5 + 0.8 * breath);
        for row in -8..=8_i32 {
            for column in -15..=15_i32 {
                let from_middle = (column as f32 / wide).powi(2) + (row as f32 / tall).powi(2);
                if from_middle < 1.0 {
                    let alpha = (1.0 - from_middle) * (120.0 + 70.0 * breath) * share;
                    frame.rect(foot.x as i32 + column * block - block / 2, foot.y as i32 + row * block - block / 2, block, block, [colour[0], colour[1], colour[2], alpha as u8]);
                }
            }
        }
    }

    /// Stars over one just born with a rare mark: small crosses that come and go, each in its own time.
    fn sparkle(&self, frame: &mut Frame, over: Vec2, side: f32, id: u32) {
        let block = ((side / SIDE as f32).round() as i32).max(1);
        for star in 0..5_u64 {
            let turn = self.clock * 1.3 + star as f64 * 0.2;
            let along = turn.fract() as f32;
            let seed = mix(u64::from(id) ^ (star << 40) ^ ((turn as u64) << 48));
            let bright = (along * std::f32::consts::PI).sin();
            let x = (over.x + (unit(seed) - 0.5) * side * 0.9) as i32;
            let y = (over.y + (unit(seed.rotate_left(21)) - 0.5) * side * 0.5 - along * side * 0.15) as i32;
            let arm = if bright > 0.6 { block } else { 0 };
            let ink = [255, 246, 196, (255.0 * bright) as u8];
            frame.rect(x - arm, y, block + 2 * arm, block, ink);
            frame.rect(x, y - arm, block, block + 2 * arm, ink);
        }
    }

    /// One tongue of flame, in blocks as large as the art's own pixels: broad at the foot and drawn out to a point that
    /// sways, red without and yellow within; a glow on the ground under it, and smoke going up from it.
    fn flame(&self, frame: &mut Frame, foot: Vec2, k: f32, seed: u64) {
        let block = ((k * ART * 0.75).round() as i32).max(1);
        let own = f64::from(unit(seed)) * std::f64::consts::TAU;
        let beat = |speed: f64, turn: f64| (self.clock * speed + own + turn).sin() as f32;
        // From far off a fire is still a spark on the map.
        let rows = ((9.0 + 7.0 * unit(seed.rotate_left(9)) + 1.6 * beat(9.0, 0.0) + 1.2 * beat(15.0, 1.0)) * k * ART * 0.75 / block as f32).round().clamp(3.0, 20.0) as i32;
        let wide = (rows as f32 * (0.34 + 0.08 * unit(seed.rotate_left(31)))).max(1.0);
        let (x, y) = (foot.x as i32, foot.y as i32);
        let glow = 0.8 + 0.2 * beat(6.0, 2.0);
        for row in -2..=2_i32 {
            let half = ((1.0 - (row as f32 / 3.0).powi(2)).sqrt() * wide * 2.4) as i32;
            frame.rect(x - half * block, y + row * block - block / 2, (2 * half + 1) * block, block, [255, 130, 40, (38.0 * glow) as u8]);
        }
        // From without to within: each colour a smaller tongue in the one before it.
        for (share, ink) in [(1.0, [206, 48, 22, 225]), (0.72, [246, 124, 26, 240]), (0.42, [255, 218, 92, 250])] {
            let tall = (rows as f32 * share).max(1.0);
            for row in 0..tall as i32 {
                let up = row as f32 / tall;
                // Narrow at the very foot, widest just over it, and to a point.
                let body = (1.0 - up).powf(0.8) * (0.72 + 0.9 * up).min(1.0);
                let half = (wide * share * body).round() as i32;
                let sway = (beat(7.0, f64::from(row) * -0.55) * up * up * wide * 0.9).round() as i32;
                frame.rect(x + (sway - half) * block, y - (row + 1) * block, (2 * half + 1) * block, block, ink);
            }
        }
        let up = (self.clock * 0.6 + f64::from(unit(seed.rotate_left(45)))).rem_euclid(1.0) as f32;
        let puff = (((wide * (0.6 + up)) as i32).max(1)) * block;
        frame.rect(x - puff / 2 + (up * 30.0 * k) as i32, y - rows * block - (up * 150.0 * k) as i32, puff, puff, [70, 66, 64, (80.0 * (1.0 - up)) as u8]);
    }

    /// Where each animal is at `head`, and how it moves: eased between looks, its legs by the ground it covers.
    fn animals(&mut self, line: &Timeline, head: f64, seconds: f32, close: impl Fn(Vec2) -> bool) -> Vec<(u32, Vec2, Moving)> {
        let Some(([p, a, b, n], t)) = line.about(head) else { return Vec::new() };
        let gap = ((b.at - a.at) as f32).max(0.01);
        let mut out = Vec::with_capacity(b.animals.len());
        // Whoever is far out of the picture is not reckoned: in a full world that is nearly everyone.
        for (&id, &to) in b.animals.iter().filter(|(_, to)| close(to.at)) {
            let from = *a.animals.get(&id).unwrap_or(&to);
            let before = *p.animals.get(&id).unwrap_or(&from);
            let after = *n.animals.get(&id).unwrap_or(&to);
            let step = to.at - from.at;
            let leap = step.x.abs() + step.y.abs() > LEAP;
            let along = |f: fn(&Spot) -> f32| if leap { f(&to) } else { curve(f(&before), f(&from), f(&to), f(&after), t) };
            let at = Vec2::new(along(|s| s.at.x), along(|s| s.at.y));
            let speed = if leap { 0.0 } else { step.length() / gap };
            // Each begins somewhere of its own in its step, by its number; the number is cut short first, for
            // an animal born late in a long world has one so large that a step added to it would be lost.
            let own = (id % 1000) as f32;
            let gait = self.gaits.entry(id).or_insert(Gait { at, face: 0, gone: own * 9.7, phase: own * 0.37, fresh: true, aside: Vec2::ZERO });
            gait.gone += gait.at.distance(at).min(60.0);
            // Only which of four pictures it is on is ever asked of the phase, so it may turn over.
            gait.phase = (gait.phase + seconds * if to.doing == RESTING { 1.5 } else { 4.0 }).rem_euclid(PHASES);
            (gait.at, gait.fresh) = (at, true);
            if speed > 3.0 {
                // The wider way wins by a margin, so an animal on a diagonal does not flicker.
                if step.x.abs() > step.y.abs() * 1.25 {
                    gait.face = if step.x > 0.0 { 3 } else { 2 };
                } else if step.y.abs() > step.x.abs() * 1.25 {
                    gait.face = usize::from(step.y < 0.0);
                }
            }
            let moving = match (speed >= 8.0, to.doing) {
                (true, HURRYING) => Moving::Run,
                (true, _) if speed >= 100.0 => Moving::Run,
                (true, _) => Moving::Walk,
                (false, EATING) => Moving::Eat,
                (false, _) => Moving::Stand,
            };
            out.push((id, at, moving));
        }
        self.gaits.retain(|_, gait| std::mem::take(&mut gait.fresh));
        out
    }

    /// Makes room among those the picture would lay on each other: each is drawn a little aside of its place, away from
    /// whoever is nearer than a body's length, and comes back to it when they part. The world knows nothing of it.
    fn part(&mut self, near: &mut Vec<(u32, Vec2, Moving)>, line: &Timeline, seconds: f32) {
        let body = |id: u32| line.who.get(&id).and_then(|card| Kind::of(usize::from(card.kind)).map(|kind| BODY * kind.life().scale * f32::from(card.size) / 100.0)).unwrap_or(BODY);
        let mut cells: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
        let cell = |p: Vec2| ((p.x / ROOM).floor() as i32, (p.y / ROOM).floor() as i32);
        let drawn: Vec<(Vec2, f32)> = near.iter().map(|(id, at, _)| (*at + self.gaits[id].aside, body(*id))).collect();
        for (n, (at, _)) in drawn.iter().enumerate() {
            cells.entry(cell(*at)).or_default().push(n);
        }
        let ease = (seconds * 4.0).min(0.5);
        let mut hidden: Vec<u32> = Vec::new();
        for (n, (id, at, _)) in near.iter_mut().enumerate() {
            let (here, own) = drawn[n];
            let (x, y) = cell(here);
            let (mut push, mut before) = (Vec2::ZERO, 0);
            for other in (-1..=1).flat_map(|dx| (-1..=1).map(move |dy| (x + dx, y + dy))).filter_map(|cell| cells.get(&cell)).flatten().filter(|other| **other != n) {
                let (there, theirs) = drawn[*other];
                let (from, room) = (here - there, (own + theirs) / 2.0);
                let far = from.length();
                before += usize::from(far < room * 0.5 && there.y >= here.y);
                if far < room {
                    // Two on one spot part each its own way.
                    let way = if far > 0.5 { from / far } else { Vec2::from_angle(*id as f32 * 2.4) };
                    push += way * (room - far) * 0.5;
                }
            }
            if before >= HIDDEN && !line.who.get(id).is_some_and(|card| card.noted || !card.ward.is_empty()) && line.follow != Some(*id) {
                hidden.push(*id);
            }
            let Some(gait) = self.gaits.get_mut(id) else { continue };
            gait.aside += if push == Vec2::ZERO { -gait.aside * ease * 0.3 } else { push.clamp_length_max(24.0) * ease };
            gait.aside = gait.aside.clamp_length_max(ASIDE);
            *at += gait.aside;
        }
        near.retain(|(id, ..)| !hidden.contains(id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use island_core::feed::{Beat, Card, Patch, Shot};

    /// Pictures of one plain colour: enough to see what is drawn, and where.
    fn art() -> Art {
        let plain = |w: usize, h: usize, colour: [u8; 4]| Picture::new(w, h, &colour.repeat(w * h)).expect("a picture");
        let sheets = || Kind::ALL.iter().map(|_| plain(SIDE * 7, SIDE * 20, [250, 0, 250, 255])).collect::<Vec<_>>();
        Art { animals: sheets(), bodies: sheets(), shadow: plain(4, 2, [0, 0, 0, 255]), props: plain(PROP.0 * PROP.2, PROP.1 * 3, [0, 0, 0, 0]) }
    }

    /// The home sector with `deer` in its middle, told of to the map as a herd too; and where that is.
    fn line(deer: i32) -> (Timeline, Vec2) {
        let home = Land { seed: 5 }.home();
        let at = Vec2::new(home.0 as f32 + 0.5, home.1 as f32 + 0.5) * SECTOR;
        let (x, y) = (at.x as i32, at.y as i32);
        let looks = vec![(0..deer).flat_map(|id| [id, x, y, 0]).collect(); 2];
        let card = Card { kind: 0, size: 100, name: "Шалун".into(), coat: [100; 3], ..Card::default() };
        let patch = Patch { looks, who: [(0, card)].into(), ..Patch::default() };
        let shot = |when: f32| Shot { at: when, x: at.x, y: at.y, zoom: 1.0, cut: false };
        let herds = (deer > 0).then_some([x, y, 0, deer]).into_iter().collect();
        let beat = Beat { long: 2.0, seed: 5, number: 1, shots: vec![shot(0.0), shot(1.0)], open: vec![home], alive: vec![home], herds: Some(herds), ..Beat::default() };
        let mut line = Timeline::default();
        line.lay(&beat, &[(home, &patch)]);
        (line, at)
    }

    #[test]
    fn an_animal_is_a_dot_then_a_figure_then_its_picture_and_never_nothing() {
        let ((with, at), (without, _), art) = (line(1), line(0), art());
        let mut scene = Scene::new(5);
        // At each distance: how many pixels the deer changes, and how many of them are its picture's.
        let looks: Vec<(f32, usize, usize)> = (0..40)
            .map(|step| {
                let k = 0.07 * 1.06_f32.powi(step);
                let view = View { left: at.x - 100.0 / k, top: at.y - 100.0 / k, k };
                let mut drawn = |line: &Timeline| {
                    let mut frame = Frame::new(200, 200);
                    scene.draw(&mut frame, line, 0.5, 0.0, view, &art, usize::MAX);
                    frame.px
                };
                let (now, bare) = (drawn(&with), drawn(&without));
                let changed = now.iter().zip(&bare).filter(|(now, bare)| (0..3).any(|c| now[c].abs_diff(bare[c]) > 30)).count();
                (k, changed, now.iter().filter(|p| p[0] > 170 && p[1] < 100 && p[2] > 170).count())
            })
            .collect();
        let look = |k: f32| looks.iter().find(|look| look.0 > k).expect("a look");
        assert_eq!(look(0.07).2, 0, "from afar no picture: {looks:?}");
        assert!(look(0.12).2 == 0 && look(0.12).1 > 20, "then a figure alone: {looks:?}");
        assert!(look(0.4).2 > 900, "near by its picture: {looks:?}");
        assert!(looks.iter().all(|look| look.1 > 8), "and at no distance nothing: {looks:?}");
    }

    #[test]
    fn many_on_one_spot_are_drawn_beside_each_other_and_one_alone_where_it_is() {
        let (mut line, at) = line(12);
        let card = line.who[&0].clone();
        (1..12).for_each(|id| drop(line.who.insert(id, card.clone())));
        let (art, view) = (art(), View::of(at, 1.0, 600, 600));
        let mut scene = Scene::new(5);
        let mut frame = Frame::new(600, 600);
        let mut drawn = Drawn::default();
        for _ in 0..60 {
            drawn = scene.draw(&mut frame, &line, 1.0, 0.04, view, &art, 1);
        }
        let places: Vec<Vec2> = drawn.animals.iter().map(|(_, place, _)| *place / view.k).collect();
        let nearest = |n: usize| places.iter().enumerate().filter(|(m, _)| *m != n).map(|(_, other)| other.distance(places[n])).fold(f32::MAX, f32::min);
        let heaped = (0..places.len()).filter(|n| nearest(*n) < 18.0).count();
        assert!(places.len() == 12 && heaped <= 1, "{heaped}: {places:?}");
        let (one, at) = super::tests::line(1);
        let mut scene = Scene::new(5);
        for _ in 0..10 {
            drawn = scene.draw(&mut frame, &one, 1.0, 0.04, view, &art, 1);
        }
        assert!(drawn.animals[0].1.distance(view.place(at)) < 1.5);
    }

    #[test]
    fn a_figure_is_small_edged_and_looks_the_way_it_goes() {
        let drawn = |right: bool| {
            let mut frame = Frame::new(20, 20);
            frame.fill([100, 200, 100, 255]);
            figure(&mut frame, Vec2::splat(10.0), 8.0, 1, right, [256; 3], 1.0);
            frame.px
        };
        let (right, left) = (drawn(true), drawn(false));
        let fox = |px: &[[u8; 4]]| px.iter().filter(|p| **p == DOTS[1]).count();
        assert!((16..=40).contains(&fox(&right)), "{}", fox(&right));
        assert_eq!(fox(&right), fox(&left));
        let turned: Vec<[u8; 4]> = right.chunks(20).flat_map(|row| row.iter().rev().copied()).collect();
        assert_eq!(turned, left);
        assert!(right.contains(&[EDGE[0], EDGE[1], EDGE[2], 255]));
    }

    /// One deer in the middle of the picture, as its card says, drawn over plain art of one colour; `gone` is how
    /// far it runs to the right between the two looks.
    fn a_picture(card: Card, gone: i32) -> Frame {
        let flat = |w: usize, h: usize, p: [u8; 4]| Picture::new(w, h, &p.repeat(w * h)).expect("a picture");
        let art = Art {
            animals: (0..5).map(|_| flat(224, 640, [100, 63, 52, 255])).collect(),
            bodies: (0..5).map(|_| flat(96, 32, [90, 20, 20, 255])).collect(),
            shadow: flat(4, 2, [0, 0, 0, 0]),
            props: flat(416, 132, [0, 0, 0, 0]),
        };
        let seed = 7;
        let at = Vec2::new(500.0, 500.0);
        let shot = |s: f32| Shot { at: s, x: at.x, y: at.y, zoom: 1.0, cut: false };
        let look = |x: i32| vec![9, at.x as i32 + x, at.y as i32, 0];
        let mut patch = Patch { looks: vec![look(-gone / 2), look(gone / 2)], grass: "8".repeat((SECTOR_CELLS * SECTOR_CELLS) as usize), ..Patch::default() };
        patch.who.insert(9, card);
        let beat = Beat { long: 2.0, seed, number: 1, shots: vec![shot(0.0), shot(1.0)], open: vec![(0, 0)], alive: vec![(0, 0)], ..Beat::default() };
        let mut line = Timeline::default();
        line.lay(&beat, &[((0, 0), &patch)]);
        let mut frame = Frame::new(200, 200);
        let view = View::of(at, 1.0, 200, 200);
        Scene::new(seed).draw(&mut frame, &line, 0.5, 0.1, view, &art, 1000);
        frame
    }

    #[test]
    fn a_mark_is_seen_at_a_glance() {
        let card = |mark: Mark, aura: [u8; 3], fresh: bool| Card { kind: 0, size: (100.0 * mark.size()) as u16, coat: [100; 3], mark: mark as u8, aura, fresh, ..Card::default() };
        let plain = a_picture(card(Mark::Plain, [0; 3], false), 0);
        let middle = 94 * 200 + 100;
        let light = |frame: &Frame| frame.px[middle][..3].iter().map(|c| u32::from(*c)).sum::<u32>();
        assert!(light(&a_picture(card(Mark::White, [0; 3], false), 0)) > 2 * light(&plain));
        assert!(light(&a_picture(card(Mark::Black, [0; 3], false), 0)) < light(&plain) * 3 / 4);
        let changed = |frame: &Frame, from: &Frame| frame.px.iter().zip(&from.px).filter(|(a, b)| (0..3).any(|c| a[c].abs_diff(b[c]) > 12)).count();
        // With no light under it, as when a breed is large, every mark still differs from the plain and from the rest.
        let marks = Mark::RARE.map(|mark| a_picture(card(mark, [0; 3], false), 0));
        for (n, one) in marks.iter().enumerate() {
            assert!(changed(one, &plain) > 100, "{:?} looks plain", Mark::RARE[n]);
            for (other, two) in marks.iter().enumerate().skip(n + 1) {
                assert!(changed(one, two) > 100, "{:?} looks like {:?}", Mark::RARE[n], Mark::RARE[other]);
            }
        }
        // Blue leads in the swift, and running it leaves its likeness behind it.
        let [red, _, blue, _] = marks[5].px[middle];
        assert!(blue > red + 30, "{:?}", marks[5].px[middle]);
        let wide = |mark: Mark| {
            let deer = a_picture(card(mark, [0; 3], false), 120);
            let still = a_picture(card(mark, [0; 3], false), 4000);
            deer.px[94 * 200..95 * 200].iter().zip(&still.px[94 * 200..95 * 200]).filter(|(a, b)| a != b).count()
        };
        assert!(wide(Mark::Swift) > wide(Mark::White) + 4, "{} and {}", wide(Mark::Swift), wide(Mark::White));
        assert!(changed(&a_picture(card(Mark::Plain, [255, 206, 74], false), 0), &plain) > 20, "a light under it");
        assert!(a_picture(card(Mark::Plain, [0; 3], true), 0).px != plain.px, "stars over it");
    }

    #[test]
    fn a_breed_is_known_by_its_marking_and_long_legs_lift_a_deer() {
        let card = |mark: Mark, dress: Dress| Card { kind: 0, size: 100, coat: [100; 3], mark: mark as u8, dress, ..Card::default() };
        let plain = a_picture(card(Mark::Plain, Dress::default()), 0);
        let changed = |frame: &Frame| frame.px.iter().zip(&plain.px).filter(|(a, b)| (0..3).any(|c| a[c].abs_diff(b[c]) > 12)).count();
        for pattern in 1..=3 {
            let marked = a_picture(card(Mark::Plain, Dress { colour: [50, 160, 170], pattern }), 0);
            assert!(changed(&marked) > 40, "pattern {pattern} changes {} places", changed(&marked));
        }
        let top = |frame: &Frame| frame.px.iter().position(|p| p[0] == 100 && p[1] == 63 && p[2] == 52).map(|index| index / frame.w).expect("the deer");
        assert!(top(&a_picture(card(Mark::Leggy, Dress::default()), 0)) + 3 < top(&plain));
    }
}
