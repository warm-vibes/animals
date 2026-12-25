//! Everything at one moment between two looks: the ground, the bodies, the shadows, then animals, trees and fire
//! in the order of their feet, the sky over them.

use crate::frame::{Frame, Picture};
use crate::ground::{Ground, Paint, LIFT};
use crate::sites;
use crate::timeline::{curve, Spot, Timeline};
use crate::{omens, weather};
use island_core::feed::{Dress, EATING, HURRYING, RESTING};
use island_core::land::Prop;
use island_core::rng::{mix, unit};
use island_core::{Kind, Land, Mark, Sector, Vec2, CELL, SECTOR, SECTOR_CELLS};
use std::collections::HashMap;

/// World units in a pixel of the game's art, and the side of an animal's frame in its sheet.
const ART: f32 = 3.0;
const SIDE: usize = 32;
/// Farther than this between two looks an animal did not walk.
const LEAP: f32 = 300.0;
/// Fewer pixels to a world unit than this and an animal is too small to draw: herds are shown as dots, as on a map.
pub const FAR: f32 = 0.11;
/// Fewer still and the trees go too.
const BARE: f32 = 0.03;
/// A kind's colour on a map, in the kinds' order.
const DOTS: [[u8; 4]; 5] = [[186, 118, 66, 255], [244, 132, 40, 255], [220, 222, 232, 255], [240, 220, 176, 255], [92, 120, 232, 255]];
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

/// A picture of the scenery with its foot where it stands, each of its colours multiplied by `tint` over 256.
fn stand(frame: &mut Frame, view: View, art: &Art, prop: Prop, tint: [u32; 3]) {
    let (w, h) = (PROP.0 as f32 * prop.scale * ART * view.k, PROP.1 as f32 * prop.scale * ART * view.k);
    let foot = view.place(prop.at);
    let picture = usize::from(prop.picture);
    let (left, top) = (picture % PROP.2 * PROP.0, picture / PROP.2 * PROP.1);
    // Of a tree in another colour only the crown is so: its trunk and the earth at its foot are as they are.
    let crown = if picture < TREES && tint != [256; 3] { CROWN } else { PROP.1 };
    let part = h * crown as f32 / PROP.1 as f32;
    frame.draw_tinted(&art.props, [left, top, PROP.0, crown], [foot.x - w / 2.0, foot.y - h, w, part], 255, tint);
    frame.draw(&art.props, [left, top + crown, PROP.0, PROP.1 - crown], [foot.x - w / 2.0, foot.y - h + part, w, h - part], 255);
}

/// A name to write over an animal, and where; `ward` is who cares for it.
#[derive(Debug, Clone)]
pub struct Label {
    pub id: u32,
    pub at: Vec2,
    pub name: String,
    pub ward: String,
}

/// What was drawn, for whoever writes names and answers a tap.
#[derive(Debug, Default)]
pub struct Drawn {
    pub labels: Vec<Label>,
    /// Each animal on the screen: its number, the middle of its picture and its half side.
    pub animals: Vec<(u32, Vec2, f32)>,
    /// From far off, each herd on the screen: where it is drawn, and where in the world it is.
    pub herds: Vec<(Vec2, Vec2)>,
}

#[derive(Debug, Clone, Copy)]
struct Gait {
    at: Vec2,
    face: usize,
    gone: f32,
    phase: f32,
    fresh: bool,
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
    clock: f32,
}

impl Scene {
    #[must_use]
    pub fn new(seed: u64) -> Self {
        Self { ground: Ground::new(seed), gaits: HashMap::new(), props: HashMap::new(), flash: 0.0, clock: 0.0 }
    }

    /// A blow from the sky: the picture goes white and comes back.
    pub const fn strike(&mut self) {
        self.flash = 1.0;
    }

    /// Draws the moment `head` of the timeline; `seconds` have passed since the last frame. At most `tiles` of
    /// the ground are painted anew.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, frame: &mut Frame, line: &Timeline, head: f32, seconds: f32, view: View, art: &Art, tiles: usize) -> Drawn {
        if self.ground.seed() != line.seed {
            *self = Self::new(line.seed);
        }
        self.clock += seconds;
        self.flash = (self.flash - seconds * 1.6).max(0.0);
        let far = view.k < FAR;
        let paint = Paint { fields: &line.fields, open: &line.hexes, sky: &line.sky, revision: line.revision, head };
        self.ground.draw(frame, view, &paint, tiles);
        let (right, bottom) = (view.left + frame.w as f32 / view.k, view.top + frame.h as f32 / view.k);
        let inside = |p: Vec2, by: f32| p.x > view.left - by && p.x < right + by && p.y > view.top - by && p.y < bottom + by;
        // Trees stand out of the mist as it lifts.
        let clear = |p: Vec2| line.hexes.get(&Land::hex_of(p)).is_some_and(|opened| head >= opened + LIFT * 0.4);
        let mut things: Vec<(f32, Thing)> = Vec::new();
        if !far {
            sites::paths(frame, view, &line.fields);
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
                    for tongue in 0..if far { 1 } else { 5_u64 } {
                        let seed = mix((u64::from(column) << 20) ^ (u64::from(row) << 8) ^ tongue ^ ((sx as u64) << 40) ^ ((sy as u64) << 52));
                        let at = corner + Vec2::new(unit(seed), unit(seed.rotate_left(17))) * CELL;
                        things.push((at.y, Thing::Fire(at, seed)));
                    }
                }
            }
        }
        let mut drawn = Drawn::default();
        let near = if far { Vec::new() } else { self.animals(line, head, seconds) };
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
                drawn.labels.push(Label { id, at: view.place(at - Vec2::new(0.0, above)), name: card.name.clone(), ward: card.ward.clone() });
            }
        }
        things.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut shining = Vec::new();
        for (_, thing) in &things {
            if let Thing::Animal { id, at, kind, size, aura, .. } = thing {
                let scale = Kind::ALL[*kind].life().scale * ART * size * view.k;
                let foot = view.place(*at + Vec2::new(0.0, 9.0 * ART * Kind::ALL[*kind].life().scale * size));
                if *aura == Mark::Glowing.aura() {
                    shining.push((foot, scale, *id));
                }
                if *aura != [0; 3] {
                    self.halo(frame, foot, scale, *aura, *id);
                }
                frame.draw(&art.shadow, [0, 0, art.shadow.w, art.shadow.h], [foot.x - 9.6 * scale, foot.y - 4.8 * scale, 19.2 * scale, 9.6 * scale], 128);
            }
        }
        for (_, thing) in things {
            match thing {
                Thing::Animal { id, at, row, column, kind, size, tint, fresh, trail, dress, shape, .. } => {
                    let side = SIDE as f32 * Kind::ALL[kind].life().scale * ART * size * view.k;
                    let middle = view.place(at);
                    // Long legs lift it off its feet: they stay where they are.
                    let (wide, tall) = (side * shape[0], side * shape[1]);
                    let (left, top) = (middle.x - wide / 2.0, middle.y + side * 0.4 - tall * 0.9);
                    for back in (1..=trail).rev() {
                        // The sheet's rows go by fours, one a way: down, up, left, right.
                        let ahead = [Vec2::Y, Vec2::NEG_Y, Vec2::NEG_X, Vec2::X][row % 4];
                        let behind = ahead * (side * 0.16 * back as f32);
                        frame.draw_tinted(&art.animals[kind], [column * SIDE, row * SIDE, SIDE, SIDE], [left - behind.x, top - behind.y, wide, tall], 130 / back as u32, tint);
                    }
                    frame.draw_tinted(&art.animals[kind], [column * SIDE, row * SIDE, SIDE, SIDE], [left, top, wide, tall], 255, tint);
                    // The marking of its breed, over the same picture.
                    if let Some((from, rows, dye)) = sites::marking(dress, Kind::ALL[kind]) {
                        let row_tall = tall / SIDE as f32;
                        let at = [left, top + from as f32 * row_tall, wide, rows as f32 * row_tall];
                        frame.draw_tinted(&art.animals[kind], [column * SIDE, row * SIDE + from, SIDE, rows], at, 200, dye);
                    }
                    drawn.animals.push((id, middle, side / 2.0));
                    if fresh {
                        self.sparkle(frame, middle - Vec2::new(0.0, side * 0.45), side, id);
                    }
                }
                Thing::Prop(prop) => stand(frame, view, art, prop, [256; 3]),
                Thing::Grown(prop, tint) => stand(frame, view, art, prop, tint),
                Thing::Fire(at, seed) => self.flame(frame, view.place(at), view.k, seed),
            }
        }
        if far {
            self.herds(frame, line, view, art, &mut drawn);
        }
        weather::over(frame, &line.sky, line.stage, self.clock, self.flash);
        omens::over(frame, &line.sky, self.clock);
        // A coat that shines shines the more the darker it is: its light is laid over the night, not under it.
        if line.sky.light[1] < 0.7 {
            for (foot, scale, id) in shining {
                self.halo(frame, foot, scale, Mark::Glowing.aura(), id);
            }
        }
        drawn
    }

    /// The herds as a map shows them: a dot an animal, up to forty a herd, in its kind's colour, milling slowly
    /// about where the herd is, and the kind's picture over a large one.
    fn herds(&self, frame: &mut Frame, line: &Timeline, view: View, art: &Art, drawn: &mut Drawn) {
        let dot = (view.k / FAR * 5.0).clamp(2.0, 5.0);
        for &[x, y, kind, count] in &line.herds {
            let Some(kind) = usize::try_from(kind).ok().filter(|k| *k < DOTS.len()) else { continue };
            let middle = Vec2::new(x as f32, y as f32);
            let on = view.place(middle);
            if on.x < -90.0 || on.y < -90.0 || on.x > frame.w as f32 + 90.0 || on.y > frame.h as f32 + 90.0 {
                continue;
            }
            let spread = (count.max(1) as f32).sqrt() * 34.0 + 30.0;
            for one in 0..(count.max(1) as u64).min(40) {
                let seed = mix(((x as u64) << 32) ^ (y as u64 & 0xFFFF_FFFF) ^ ((kind as u64) << 58) ^ (one * 0x9E37));
                let turn = unit(seed) * std::f32::consts::TAU + self.clock * (0.04 + 0.1 * unit(seed.rotate_left(13)));
                let out = unit(seed.rotate_left(29)).sqrt() * spread;
                let p = view.place(middle + Vec2::new(turn.cos(), turn.sin() * 0.7) * out);
                let (left, top, side) = ((p.x - dot / 2.0) as i32, (p.y - dot / 2.0) as i32, dot.round() as i32);
                frame.rect(left - 1, top - 1, side + 2, side + 2, [24, 18, 12, 190]);
                frame.rect(left, top, side, side, DOTS[kind]);
            }
            if count >= 10 {
                let side = 26.0;
                frame.draw(&art.animals[kind], [0, 0, SIDE, SIDE], [on.x - side / 2.0, on.y - spread * view.k - side - 2.0, side, side], 255);
            }
            drawn.herds.push((on, middle));
        }
    }

    /// A soft light on the ground under an animal, in blocks as large as the art's own pixels, breathing slowly.
    fn halo(&self, frame: &mut Frame, foot: Vec2, scale: f32, colour: [u8; 3], id: u32) {
        let block = (scale.round() as i32).max(1);
        let breath = 0.5 + 0.5 * (self.clock * 2.2 + id as f32).sin();
        let (wide, tall) = (13.0 + 1.5 * breath, 6.5 + 0.8 * breath);
        for row in -8..=8_i32 {
            for column in -15..=15_i32 {
                let from_middle = (column as f32 / wide).powi(2) + (row as f32 / tall).powi(2);
                if from_middle < 1.0 {
                    let alpha = (1.0 - from_middle) * (120.0 + 70.0 * breath);
                    frame.rect(foot.x as i32 + column * block - block / 2, foot.y as i32 + row * block - block / 2, block, block, [colour[0], colour[1], colour[2], alpha as u8]);
                }
            }
        }
    }

    /// Stars over one just born with a rare mark: small crosses that come and go, each in its own time.
    fn sparkle(&self, frame: &mut Frame, over: Vec2, side: f32, id: u32) {
        let block = ((side / SIDE as f32).round() as i32).max(1);
        for star in 0..5_u64 {
            let turn = self.clock * 1.3 + star as f32 * 0.2;
            let seed = mix(u64::from(id) ^ (star << 40) ^ ((turn as u64) << 48));
            let bright = (turn.fract() * std::f32::consts::PI).sin();
            let x = (over.x + (unit(seed) - 0.5) * side * 0.9) as i32;
            let y = (over.y + (unit(seed.rotate_left(21)) - 0.5) * side * 0.5 - turn.fract() * side * 0.15) as i32;
            let arm = if bright > 0.6 { block } else { 0 };
            let ink = [255, 246, 196, (255.0 * bright) as u8];
            frame.rect(x - arm, y, block + 2 * arm, block, ink);
            frame.rect(x, y - arm, block, block + 2 * arm, ink);
        }
    }

    /// One tongue of flame: red at the foot, yellow at the tip, never still; and smoke going up from it.
    fn flame(&self, frame: &mut Frame, foot: Vec2, k: f32, seed: u64) {
        let beat = (self.clock * 7.0 + unit(seed) * 9.0).rem_euclid(2.0);
        // From far off a fire is still a spark on the map.
        let tall = ((16.0 + 22.0 * (beat - 1.0).abs() + 14.0 * unit(seed.rotate_left(9))) * k * ART * 0.5).max(5.0);
        let wide = ((10.0 + 6.0 * unit(seed.rotate_left(31))) * k * ART * 0.5).max(2.0);
        let (x, y) = (foot.x as i32, foot.y as i32);
        frame.rect(x - wide as i32, y - (tall * 0.45) as i32, (wide * 2.0) as i32, (tall * 0.45) as i32, [214, 62, 24, 235]);
        frame.rect(x - (wide * 0.65) as i32, y - (tall * 0.78) as i32, (wide * 1.3) as i32, (tall * 0.5) as i32, [246, 138, 28, 240]);
        frame.rect(x - (wide * 0.3) as i32, y - tall as i32, (wide * 0.6) as i32, (tall * 0.42) as i32, [255, 226, 96, 245]);
        let up = (self.clock * 0.6 + unit(seed.rotate_left(45))).rem_euclid(1.0);
        let puff = (wide * (0.8 + up)) as i32;
        frame.rect(x - puff / 2 + (up * 30.0 * k) as i32, y - (tall + up * 150.0 * k) as i32, puff, puff, [70, 66, 64, (110.0 * (1.0 - up)) as u8]);
    }

    /// Where each animal is at `head`, and how it moves: eased between looks, its legs by the ground it covers.
    fn animals(&mut self, line: &Timeline, head: f32, seconds: f32) -> Vec<(u32, Vec2, Moving)> {
        let Some(([p, a, b, n], t)) = line.about(head) else { return Vec::new() };
        let gap = (b.at - a.at).max(0.01);
        let mut out = Vec::with_capacity(b.animals.len());
        for (&id, &to) in &b.animals {
            let from = *a.animals.get(&id).unwrap_or(&to);
            let before = *p.animals.get(&id).unwrap_or(&from);
            let after = *n.animals.get(&id).unwrap_or(&to);
            let step = to.at - from.at;
            let leap = step.x.abs() + step.y.abs() > LEAP;
            let along = |f: fn(&Spot) -> f32| if leap { f(&to) } else { curve(f(&before), f(&from), f(&to), f(&after), t) };
            let at = Vec2::new(along(|s| s.at.x), along(|s| s.at.y));
            let speed = if leap { 0.0 } else { step.length() / gap };
            let gait = self.gaits.entry(id).or_insert(Gait { at, face: 0, gone: id as f32 * 9.7, phase: id as f32 * 0.37, fresh: true });
            gait.gone += gait.at.distance(at).min(60.0);
            gait.phase += seconds * if to.doing == RESTING { 1.5 } else { 4.0 };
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use island_core::feed::{Beat, Card, Patch, Shot};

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
