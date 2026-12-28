//! A creature made of spheres, as the page makes it: how its cells sway is the rule the server swims it by, told by
//! its rhythm alone; the springs that make it soft and the organs its cells carry are made here.

use crate::feed::Shape;
use crate::stage::{BELLY, BUBBLE, EYE, FLESH, GLAND, HARD, LIGHT, MOUTH, Stage};
use crate::{Dice, P, cross, dot, hue, len, mix, plus, sub, unit};
use std::f32::consts::{PI, TAU};

/// The colour a body has under each pattern, as the page's `skins.js` has it; none keeps its own.
const UNDER: [Option<P>; 9] = [None, Some([0.97, 0.74, 0.36]), Some([1.0, 0.56, 0.18]), Some([0.13, 0.09, 0.27]), Some([0.97, 0.96, 0.92]), Some([0.95, 0.84, 0.6]), None, None, None];

const BONE: P = [0.96, 0.9, 0.78];
const TOOTH: P = [1.0, 0.98, 0.92];
const BEAD: u8 = 255;
const ALONE: [i32; 4] = [-1; 4];

#[derive(Debug, Clone)]
struct Node {
    kind: u8,
    parent: usize,
    rest: P,
    out: P,
    flex: P,
    r: f32,
    late: f32,
    tip: bool,
    tone: P,
    near: Vec<usize>,
    at: Option<P>,
    aim: P,
    v: P,
    sway: P,
    grown: f32,
    /// As it is drawn: which way it points, and its size.
    o: P,
    big: f32,
}

#[derive(Debug, Clone)]
pub struct Body {
    pub is: Shape,
    nodes: Vec<Node>,
    head: P,
    right: P,
    up: P,
    phase: f32,
    drive: f32,
    pub chew: f32,
    pub hurt: f32,
    blink: f32,
    pub gaze: Option<P>,
    pub big: f32,
    pub reach: f32,
    pub tint: P,
    other: P,
    eye: P,
    brow: (f32, f32),
}

fn blend(a: u8, b: u8, k: f32) -> P {
    let d = (f32::from(b) - f32::from(a) + 128.0).rem_euclid(256.0) - 128.0;
    hue((f32::from(a) + d * k).rem_euclid(256.0), 0.84, 0.58 + k * 0.05)
}

fn nodes(is: &Shape) -> Vec<Node> {
    let node = |kind: u8, parent: usize, rest: P, out: P, flex: P, r: f32, late: f32| Node { kind, parent, rest, out, flex, r, late, tip: true, tone: [0.0; 3], near: Vec::new(), at: None, aim: [0.0; 3], v: [0.0; 3], sway: [0.0; 3], grown: 1.0, o: out, big: r };
    let (first, other) = (hue(f32::from(is.hue), 0.82, 0.58), hue(f32::from(is.other), 0.88, 0.62));
    let mut all: Vec<Node> = if is.cells.is_empty() {
        // A strand: beads on a thread.
        (0..8_usize)
            .map(|n| {
                let k = n as f32;
                let mut one = node(BEAD, n.saturating_sub(1), [0.0, 0.0, 1.1 - k * 0.42], [0.0, 0.0, -1.0], [if n > 0 { 0.1 } else { 0.0 }, 0.0, 0.0], 0.3 - (k - 1.5).abs() * 0.018, k * 0.7);
                one.tone = if n % 2 == 1 { other } else { first };
                one
            })
            .collect()
    } else {
        is.cells
            .iter()
            .enumerate()
            .map(|(n, c)| {
                let mut one = node(c.kind, c.parent, c.at, c.axis, c.flex, c.r, c.late);
                let k = if n > 0 { (0.1 + f32::from(c.step) * 0.15 + if c.kind > 0 { 0.35 } else { 0.0 }).min(1.0) } else { 0.0 };
                one.tone = blend(is.hue, is.other, k);
                one
            })
            .collect()
    };
    for (n, c) in is.cells.iter().enumerate() {
        if n > 0 && c.step > 0 {
            all[c.parent].tip = false;
        }
    }
    let places: Vec<(P, f32)> = all.iter().map(|n| (n.rest, n.r)).collect();
    for (n, one) in all.iter_mut().enumerate() {
        let mut near: Vec<(f32, usize)> = places.iter().enumerate().map(|(k, (at, r))| (len(sub(one.rest, *at)) - one.r - r, k)).filter(|(far, k)| *k != n && (*far < 0.1 || *k == one.parent)).collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        one.near = near.iter().take(4).map(|n| n.1).collect();
    }
    all
}

impl Body {
    #[must_use]
    pub fn new(is: Shape) -> Self {
        let mut body = Self { nodes: Vec::new(), head: [0.0, 0.0, 1.0], right: [1.0, 0.0, 0.0], up: [0.0, 1.0, 0.0], phase: f32::from(is.id % 97) / 97.0, drive: 0.0, chew: 0.0, hurt: 0.0, blink: 2.0 + f32::from(is.id % 40) / 10.0, gaze: None, big: 1.0, reach: 1.0, tint: [1.0; 3], other: [1.0; 3], eye: [1.0; 3], brow: (0.74, 0.52), is: Shape::default() };
        body.shape(is);
        body
    }

    /// Takes a new shape, and keeps what it has of the old one where it was.
    pub fn shape(&mut self, is: Shape) {
        let mut fresh = nodes(&is);
        for a in &mut fresh {
            if let Some(was) = self.nodes.iter().find(|b| b.kind == a.kind && len(sub(b.rest, a.rest)) < 0.5) {
                (a.at, a.aim, a.v) = (was.at, was.aim, was.v);
            } else if !self.nodes.is_empty() {
                a.grown = 0.0;
            }
        }
        self.nodes = fresh;
        self.reach = self.nodes.iter().map(|n| len(n.rest) + n.r).fold(0.9, f32::max);
        self.eye = hue((f32::from(is.other) + 40.0) % 256.0, 0.85, 0.5);
        self.tint = hue(f32::from(is.hue), 0.82, 0.58);
        self.other = hue(f32::from(is.other), 0.88, 0.62);
        // The eyes ride on whatever is foremost, so that growing in front never hides them.
        let (mut y, z) = if is.cells.is_empty() { (0.5, 0.52) } else { (0.74, 0.52) };
        let r = self.nodes[0].r;
        while y < 4.0 && self.nodes[1..].iter().any(|m| len(sub(m.rest, [0.5 * r, y * r, z * r])) < m.r * 0.95) {
            y += 0.12;
        }
        self.brow = (y, z);
        self.is = is;
    }

    /// It is not seen: when it is again, it is where it should be at once.
    pub fn forget(&mut self) {
        self.nodes[0].at = None;
    }

    #[allow(clippy::too_many_arguments)]
    /// On by `dt` seconds: to `at`, held by its front and its right, at `phase` of its rhythm, working at `drive`.
    pub fn go(&mut self, at: P, head: P, right: P, phase: f32, drive: f32, dt: f32, dice: &mut Dice) {
        self.drive += (drive - self.drive) * (dt * 6.0).min(1.0);
        let f = unit(head);
        let r = unit(plus(right, f, -dot(right, f)));
        let u = cross(f, r);
        (self.head, self.right, self.up) = (f, r, u);
        let rate = if self.is.rate > 0.0 { self.is.rate } else { 5.0 };
        // The rhythm runs by itself and leans to what the server says of it.
        self.phase += rate * (0.35 + 0.65 * self.drive) * dt / TAU;
        let off = phase - self.phase;
        self.phase += (off - off.round()) * (dt * 5.0).min(1.0);
        self.chew = (self.chew - dt * 2.6).max(0.0);
        self.hurt = (self.hurt - dt * 1.6).max(0.0);
        self.blink -= dt;
        if self.blink < -0.16 {
            self.blink = 1.5 + dice.roll() * 5.0;
        }
        let (time, hard, big) = (self.phase * TAU, 0.25 + 0.75 * self.drive, self.big);
        let anew = self.nodes[0].at.is_none();
        for i in 0..self.nodes.len() {
            let held = if i > 0 { self.nodes[self.nodes[i].parent].sway } else { [0.0; 3] };
            let n = &mut self.nodes[i];
            n.sway = plus(held, n.flex, (time - n.late).sin() * hard);
            let q = plus(n.rest, n.sway, 1.0);
            let to = [0, 1, 2].map(|a| at[a] + (r[a] * q[0] + u[a] * q[1] + f[a] * q[2]) * big);
            n.grown = (n.grown + dt * 1.6).min(1.0);
            let was = n.at.filter(|p| !anew && i > 0 && len(sub(*p, to)) < 6.0 * big);
            let Some(mut p) = was else {
                (n.at, n.aim, n.v) = (Some(to), to, [0.0; 3]);
                continue;
            };
            // What the whole body does is followed at once; only its turns and stops make the soft parts lag.
            for a in 0..3 {
                p[a] += (to[a] - n.aim[a]) * 0.88;
                n.v[a] += ((to[a] - p[a]) * 95.0 - n.v[a] * 11.0) * dt;
                p[a] += n.v[a] * dt;
            }
            (n.at, n.aim) = (Some(p), to);
        }
    }

    fn turn(&self, v: P) -> P {
        [0, 1, 2].map(|a| self.right[a] * v[0] + self.up[a] * v[1] + self.head[a] * v[2])
    }

    /// Tells the stage of its spheres. `fine` 2 is all of it, 1 without the small things, 0 a few balls.
    pub fn draw(&mut self, stage: &mut Stage, fine: u8, time: f32) {
        let first = stage.balls.len() as i32;
        if self.nodes[0].at.is_none() || stage.balls.len() + self.nodes.len() * 8 > 3900 {
            return;
        }
        let wear = self.is.skin.checked_sub(10).filter(|n| (1..9).contains(n)).unwrap_or(0);
        let under = UNDER[usize::from(wear)];
        let breath = 1.0 + (self.phase * TAU).sin() * 0.015 + (time * 2.0).sin() * 0.012;
        for i in 0..self.nodes.len() {
            let o = self.turn(self.nodes[i].out);
            let (big, other) = (self.big, self.other);
            let n = &mut self.nodes[i];
            let pop = if n.grown < 1.0 { n.grown * (1.0 + (n.grown * PI).sin() * 0.5) } else { 1.0 };
            (n.o, n.big) = (o, n.r * big * breath * pop.max(0.05));
            let mut near = ALONE;
            for (to, k) in near.iter_mut().zip(&n.near) {
                *to = first + *k as i32;
            }
            let (kind, tone) = match n.kind {
                6 => (FLESH, mix(n.tone, [1.0, 0.9, 0.5], 0.5)),
                7 => (GLAND, mix(n.tone, [0.65, 0.95, 0.25], 0.55)),
                8 => (BELLY, n.tone),
                9 => (FLESH, mix(n.tone, [1.0, 0.6, 0.75], 0.5)),
                10 => (FLESH, mix(n.tone, other, 0.6)),
                11 => (BUBBLE, mix(n.tone, [0.85, 1.0, 1.0], 0.6)),
                _ if wear > 0 => (10 + wear, under.map_or(n.tone, |under| mix(under, n.tone, 0.1))),
                _ => (FLESH, n.tone),
            };
            stage.add(n.at.unwrap_or(n.aim), n.big, tone, kind, near, n.o, if self.hurt > 0.15 { self.hurt } else { 0.0 });
        }
        if fine > 0 {
            for i in 0..self.nodes.len() {
                if self.nodes[i].grown > 0.3 {
                    self.organ(stage, i, first + i as i32, fine > 1, time);
                }
            }
        }
        // The two it is born with, on the brow; they look where it goes or at what it minds.
        let n = &self.nodes[0];
        let at = n.at.unwrap_or(n.aim);
        let gaze = self.gaze.map_or(self.head, |to| unit(mix(self.head, unit(sub(to, at)), 0.6)));
        let r = n.big * if self.is.cells.is_empty() { 0.58 } else { 0.42 };
        for side in [-1.0, 1.0] {
            let o = self.turn([side * 0.5 * n.r, self.brow.0 * n.r, self.brow.1 * n.r]);
            stage.add(plus(at, o, self.big), r, self.eye, EYE, ALONE, unit(plus(gaze, o, 0.12)), f32::from(u8::from(self.blink < 0.0)));
        }
    }

    fn organ(&self, stage: &mut Stage, i: usize, me: i32, fine: bool, time: f32) {
        let n = &self.nodes[i];
        let (at, o, r) = (n.at.unwrap_or(n.aim), n.o, n.big);
        let on = |a: i32, b: i32| [a, b, -1, -1];
        match n.kind {
            1 => {
                let look = self.gaze.map_or(o, |to| unit(mix(o, unit(sub(to, at)), 0.45)));
                stage.add(plus(at, o, r * 0.62), r * 0.8, self.eye, EYE, ALONE, unit(mix(look, self.head, 0.25)), f32::from(u8::from(self.blink < 0.0)));
            }
            2 if n.tip => {
                // Each chain ends in a whip: beads that thin out, each a little later in the wave.
                let (long, step) = if fine { (5, 0.42 * r) } else { (2, 0.9 * r) };
                let f = unit(self.turn(n.flex));
                let (mut last, mut p) = (me, plus(at, o, r * 0.6));
                for k in 0..long {
                    let k1 = k as f32;
                    let beat = (self.phase * TAU - n.late - k1 * 0.7).cos() * (0.35 + k1 * 0.16) * (0.35 + self.drive * 0.8);
                    p = plus(p, plus(o, f, beat), step);
                    let new = stage.add(p, r * (0.62 - k1 * 0.5 / long as f32), mix(n.tone, self.other, (k1 + 1.0) / long as f32), FLESH, on(last, -1), [0.0, 0.0, 1.0], 0.0);
                    if new < 0 {
                        return;
                    }
                    if k > 0 {
                        stage.balls[last as usize].near[1] = new;
                    }
                    last = new;
                }
            }
            3 => {
                let wide = r;
                let open = 0.16 + 0.5 * self.chew + 0.05 * (self.phase * 6.3).sin();
                let up = self.turn([0.0, 1.0, 0.0]);
                let red = mix(n.tone, [1.0, 0.25, 0.3], 0.45);
                stage.add(plus(at, o, wide * 0.52), wide * 0.62, [0.0; 3], MOUTH, ALONE, o, 0.0);
                let side = unit(cross(up, o));
                for s in [1.0, -1.0] {
                    let lip = plus(plus(at, o, wide * 0.72), up, wide * s * (0.42 + open * 0.5));
                    stage.add(lip, wide * 0.5, red, FLESH, on(me, -1), o, 0.0);
                    if fine {
                        for t in [-0.42_f32, 0.0, 0.42] {
                            let tooth = plus(plus(plus(lip, side, wide * t), o, wide * (0.44 - t.abs() * 0.35)), up, -wide * s * 0.3);
                            stage.add(tooth, wide * 0.13, TOOTH, HARD, ALONE, up, 0.0);
                        }
                    }
                }
            }
            4 => {
                let long = if fine { 5 } else { 3 };
                for k in 0..long {
                    let (k, l) = (k as f32, long as f32);
                    let mut p = plus(at, o, r * (0.75 + k * 1.5 / l));
                    p[1] += k * k * 0.008;
                    stage.add(p, r * (0.42 - k * 0.34 / l), mix(n.tone, BONE, 0.45 + k * 0.5 / l), HARD, ALONE, o, 0.3);
                }
            }
            5 => {
                let mut p = plus(at, o, r * 0.26);
                p[1] += r * 0.1;
                stage.add(p, r * 1.02, mix(BONE, n.tone, 0.35), HARD, ALONE, unit(mix(o, self.up, 0.5)), 1.0);
            }
            6 => {
                let up = self.turn([0.0, 1.0, 0.0]);
                let tone = mix(self.other, [1.0, 0.92, 0.55], 0.65);
                let (mut last, mut p) = (me, at);
                for k in 1..5 {
                    let k1 = k as f32;
                    p = plus(p, plus(scaled(o, 1.0 - k1 * 0.12), up, 0.75 - k1 * 0.12), r * 0.42);
                    if k < 4 {
                        last = stage.add(p, r * 0.16, n.tone, FLESH, on(last, -1), o, 0.0);
                    }
                }
                stage.add(p, r * 0.46, tone, LIGHT, ALONE, o, 0.0);
                stage.spark(p, r * 5.0, tone, 0.4 * (0.85 + 0.15 * (time * 3.0 + i as f32).sin()), 0.0);
            }
            9 => {
                for s in [-0.8_f32, 0.4, 1.5] {
                    let d = self.turn(unit([n.out[0] + (s * 2.0).cos() * 0.7, n.out[1] + 0.7 * (s * 2.0).sin(), n.out[2]]));
                    let q = plus(at, d, r * 0.92);
                    stage.add(q, r * 0.38, mix(self.tint, [1.0, 0.75, 0.85], 0.45), FLESH, on(me, -1), o, 0.0);
                    if fine {
                        stage.add(plus(q, d, r * 0.26), r * 0.17, self.eye, EYE, ALONE, d, 0.0);
                    }
                }
            }
            10 => {
                // A blade: a fan of thin rays with skin between them.
                let (e, f) = (self.turn([0.0, 0.0, -1.0]), self.turn(n.flex));
                let beat = (self.phase * TAU - n.late - 0.6).sin();
                let rows = if n.tip { 4 } else { 2 };
                let mut last = -1;
                for k in 0..rows {
                    let a = -0.35 + k as f32 * 1.3 / rows as f32;
                    let d = plus(plus(scaled(o, a.cos()), e, a.sin()), f, beat * 0.5);
                    let mut was = me;
                    for q in 1..if fine { 4 } else { 2 } {
                        let q = q as f32;
                        was = stage.add(plus(at, d, r * (0.5 + q * 0.52)), r * (0.4 - q * 0.07), mix(n.tone, self.tint, q * 0.25), FLESH, on(was, last), [0.0, 0.0, 1.0], 0.0);
                    }
                    last = was;
                }
            }
            12 if n.tip => {
                stage.add(plus(at, o, r * 0.55), r * 0.85, mix(n.tone, [1.0, 0.55, 0.5], 0.5), FLESH, on(me, -1), o, 0.0);
                if fine {
                    stage.add(plus(at, o, r * 0.95), r * 0.58, [0.0; 3], MOUTH, ALONE, o, 0.0);
                }
            }
            _ => {}
        }
    }
}

fn scaled(a: P, k: f32) -> P {
    a.map(|x| x * k)
}
