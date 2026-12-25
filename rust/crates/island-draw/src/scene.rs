//! Everything at one moment between two looks: the ground, the bodies, the shadows, then animals, trees and fire
//! in the order of their feet, the sky over them.

use crate::frame::{Frame, Picture};
use crate::ground::{Ground, Paint};
use crate::timeline::{curve, Herd, Spot, Timeline};
use crate::weather;
use island_core::feed::{EATING, HURRYING, RESTING};
use island_core::land::Prop;
use island_core::rng::{mix, unit};
use island_core::{Kind, Land, Sector, Vec2, CELL, SECTOR, SECTOR_CELLS};
use std::collections::HashMap;

/// World units in a pixel of the game's art, and the side of an animal's frame in its sheet.
const ART: f32 = 3.0;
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
    /// How many of the ground's tiles were painted for it.
    pub painted: usize,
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
}

#[derive(Debug, Clone, Copy)]
enum Moving {
    Stand,
    Walk,
    Run,
    Eat,
}

enum Thing {
    Animal { id: u32, at: Vec2, row: usize, column: usize, kind: usize, size: f32, tint: [u32; 3] },
    Prop(Prop),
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
    pub fn draw(&mut self, frame: &mut Frame, line: &Timeline, head: f64, seconds: f32, view: View, art: &Art, tiles: usize) -> Drawn {
        if self.ground.seed() != line.seed {
            *self = Self::new(line.seed);
        }
        self.clock += f64::from(seconds);
        self.flash = (self.flash - seconds * 1.6).max(0.0);
        let far = view.k < FAR;
        let paint = Paint::new(&line.fields, &line.open, &line.sky);
        let mut drawn = Drawn { painted: self.ground.draw(frame, view, &paint, tiles), ..Drawn::default() };
        // How far the animals themselves have come in, of 1, and the trees: neither leaps into sight.
        let come = ((view.k / FAR - 1.0) / (MEET - 1.0)).clamp(0.0, 1.0);
        let wooded = alpha((view.k / BARE - 1.0) * 2.0);
        let (right, bottom) = (view.left + frame.w as f32 / view.k, view.top + frame.h as f32 / view.k);
        let inside = |p: Vec2, by: f32| p.x > view.left - by && p.x < right + by && p.y > view.top - by && p.y < bottom + by;
        let mut things: Vec<(f32, Thing)> = Vec::new();
        let land = Land { seed: line.seed };
        for sx in (view.left / SECTOR).floor() as i32..=(right / SECTOR).floor() as i32 {
            for sy in (view.top / SECTOR).floor() as i32..=((bottom + 400.0) / SECTOR).floor() as i32 {
                let sector = (sx, sy);
                if !line.open.contains(&sector) {
                    continue;
                }
                if view.k >= BARE {
                    for prop in self.props.entry(sector).or_insert_with(|| land.props(sector)).iter().filter(|p| inside(p.at, 260.0)) {
                        things.push((prop.at.y, Thing::Prop(*prop)));
                    }
                }
                let Some(field) = line.fields.get(&sector) else { continue };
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
            let tint = if card.sick { [150, 256, 150] } else { card.coat.map(|c| u32::from(c) * 256 / 100) };
            let size = f32::from(card.size) / 100.0;
            things.push((at.y, Thing::Animal { id, at, row: row + gait.face, column, kind: kind.index(), size, tint }));
            if !card.ward.is_empty() || line.follow == Some(id) {
                let above = SIDE as f32 * life.scale * ART * size * 0.5;
                drawn.labels.push(Label { id, at: view.place(at - Vec2::new(0.0, above)), name: card.name.clone(), ward: card.ward.clone() });
            }
        }
        things.sort_by(|a, b| a.0.total_cmp(&b.0));
        // How much of an animal's own picture is seen, and how much of the figure that stands for it from afar.
        let pictured = |side: f32| ((side - FIGURE.0) / (FIGURE.1 - FIGURE.0)).clamp(0.0, 1.0);
        for (_, thing) in &things {
            if let Thing::Animal { at, kind, size, .. } = thing {
                let scale = Kind::ALL[*kind].life().scale * ART * size * view.k;
                let seen = pictured(SIDE as f32 * scale);
                if seen <= 0.0 {
                    continue;
                }
                let foot = view.place(*at + Vec2::new(0.0, 9.0 * ART * Kind::ALL[*kind].life().scale));
                frame.draw(&art.shadow, [0, 0, art.shadow.w, art.shadow.h], [foot.x - 9.6 * scale, foot.y - 4.8 * scale, 19.2 * scale, 9.6 * scale], alpha(seen) / 2);
            }
        }
        for (_, thing) in things {
            match thing {
                Thing::Animal { id, at, row, column, kind, size, tint } => {
                    let side = SIDE as f32 * Kind::ALL[kind].life().scale * ART * size * view.k;
                    let middle = view.place(at);
                    let seen = pictured(side);
                    if seen < 1.0 {
                        // The sheet's rows go by fours, one a way: down, up, left, right. A step is a pixel up.
                        let step = if (4..12).contains(&row) { (column % 2) as f32 } else { 0.0 };
                        let small = (side * 0.66).clamp(5.0, 10.0);
                        figure(frame, middle - Vec2::new(0.0, step), small, kind, matches!(row % 4, 0 | 3), tint, come * (2.0 - 2.0 * seen));
                    }
                    if seen > 0.0 {
                        frame.draw_tinted(&art.animals[kind], [column * SIDE, row * SIDE, SIDE, SIDE], [middle.x - side / 2.0, middle.y - side / 2.0, side, side], alpha(seen), tint);
                    }
                    drawn.animals.push((id, middle, side / 2.0));
                }
                Thing::Prop(prop) => {
                    let (w, h) = (PROP.0 as f32 * prop.scale * ART * view.k, PROP.1 as f32 * prop.scale * ART * view.k);
                    let foot = view.place(prop.at);
                    let picture = usize::from(prop.picture);
                    frame.draw(&art.props, [picture % PROP.2 * PROP.0, picture / PROP.2 * PROP.1, PROP.0, PROP.1], [foot.x - w / 2.0, foot.y - h, w, h], wooded);
                }
                Thing::Fire(at, seed) => self.flame(frame, view.place(at), view.k, seed),
            }
        }
        if come < 1.0 {
            self.herds(frame, line.herds(head), view, art, 1.0 - come, &mut drawn);
        }
        weather::over(frame, &line.sky, line.stage, self.clock, self.flash);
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

    /// One tongue of flame: red at the foot, yellow at the tip, never still; and smoke going up from it.
    fn flame(&self, frame: &mut Frame, foot: Vec2, k: f32, seed: u64) {
        let beat = (self.clock * 7.0 + f64::from(unit(seed)) * 9.0).rem_euclid(2.0) as f32;
        // From far off a fire is still a spark on the map.
        let tall = ((16.0 + 22.0 * (beat - 1.0).abs() + 14.0 * unit(seed.rotate_left(9))) * k * ART * 0.5).max(5.0);
        let wide = ((10.0 + 6.0 * unit(seed.rotate_left(31))) * k * ART * 0.5).max(2.0);
        let (x, y) = (foot.x as i32, foot.y as i32);
        frame.rect(x - wide as i32, y - (tall * 0.45) as i32, (wide * 2.0) as i32, (tall * 0.45) as i32, [214, 62, 24, 235]);
        frame.rect(x - (wide * 0.65) as i32, y - (tall * 0.78) as i32, (wide * 1.3) as i32, (tall * 0.5) as i32, [246, 138, 28, 240]);
        frame.rect(x - (wide * 0.3) as i32, y - tall as i32, (wide * 0.6) as i32, (tall * 0.42) as i32, [255, 226, 96, 245]);
        let up = (self.clock * 0.6 + f64::from(unit(seed.rotate_left(45)))).rem_euclid(1.0) as f32;
        let puff = (wide * (0.8 + up)) as i32;
        frame.rect(x - puff / 2 + (up * 30.0 * k) as i32, y - (tall + up * 150.0 * k) as i32, puff, puff, [70, 66, 64, (110.0 * (1.0 - up)) as u8]);
    }

    /// Where each animal is at `head`, and how it moves: eased between looks, its legs by the ground it covers.
    fn animals(&mut self, line: &Timeline, head: f64, seconds: f32) -> Vec<(u32, Vec2, Moving)> {
        let Some(([p, a, b, n], t)) = line.about(head) else { return Vec::new() };
        let gap = ((b.at - a.at) as f32).max(0.01);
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
            // Each begins somewhere of its own in its step, by its number; the number is cut short first, for
            // an animal born late in a long world has one so large that a step added to it would be lost.
            let own = (id % 1000) as f32;
            let gait = self.gaits.entry(id).or_insert(Gait { at, face: 0, gone: own * 9.7, phase: own * 0.37, fresh: true });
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
        let card = Card { kind: 0, size: 100, name: "Шалун".into(), ward: String::new(), coat: [100; 3], sick: false };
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
}
