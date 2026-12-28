//! Spheres into a picture. Each looks for the skin that joins it with up to four neighbours, so that cells flow into
//! one body, as the page's own shader does. Drawn small and stretched (`enlarge`), by two threads.

use crate::{P, cross, dot, len, mix, plus, smooth, sub, unit};

pub const FLESH: u8 = 0;
pub const EYE: u8 = 1;
pub const HARD: u8 = 2;
pub const LIGHT: u8 = 3;
pub const MOUTH: u8 = 4;
pub const GLAND: u8 = 5;
pub const ROCK: u8 = 6;
pub const BELLY: u8 = 7;
pub const BUBBLE: u8 = 8;

#[derive(Debug, Clone, Copy)]
pub struct Ball {
    pub at: P,
    pub r: f32,
    pub tone: P,
    pub kind: u8,
    pub near: [i32; 4],
    pub way: P,
    pub more: f32,
}

/// A point of light; `dark` 1 hides what is behind it, and a size below nought is a soft cloud.
#[derive(Debug, Clone, Copy)]
struct Spark {
    at: P,
    size: f32,
    tone: P,
    dark: f32,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Air {
    pub night: f32,
    pub blood: f32,
    pub murk: f32,
}

/// The background is worked out for one pixel in so many each way.
const COARSE: usize = 5;
const MOST: usize = 4000;

pub struct Stage {
    pub w: usize,
    pub h: usize,
    pub air: Air,
    pub deep: f32,
    pub balls: Vec<Ball>,
    sparks: Vec<Spark>,
    pub eye: P,
    pub right: P,
    pub up: P,
    pub ahead: P,
    half: f32,
    wide: f32,
    px: Vec<[f32; 3]>,
    far: Vec<f32>,
    back: Vec<P>,
}

/// The whole number at or below: a call into the library costs more than all the rest of a noise.
fn floor(x: f32) -> f32 {
    let whole = x as i32 as f32;
    if whole > x { whole - 1.0 } else { whole }
}

fn part(x: f32) -> f32 {
    x - floor(x)
}

/// e to the minus x, near enough for light, for x of nought and more.
fn fade(x: f32) -> f32 {
    1.0 / (1.0 + x + 0.48 * x * x + 0.235 * x * x * x)
}

fn hash(x: f32, y: f32) -> f32 {
    let (x, y) = (part(x * 123.34), part(y * 345.45));
    let k = x * (x + 34.345) + y * (y + 34.345);
    part((x + k) * (y + k))
}

fn noise(x: f32, y: f32) -> f32 {
    let (i, j) = (floor(x), floor(y));
    let (f, g) = (x - i, y - j);
    let (f, g) = (f * f * (3.0 - 2.0 * f), g * g * (3.0 - 2.0 * g));
    let (a, b) = (hash(i, j), hash(i + 1.0, j));
    let (c, d) = (hash(i, j + 1.0), hash(i + 1.0, j + 1.0));
    let (a, c) = (a + (b - a) * f, c + (d - c) * f);
    a + (c - a) * g
}

/// Near enough to a sine for light on sand.
fn wave(x: f32) -> f32 {
    let t = x * std::f32::consts::FRAC_1_PI * 0.5;
    let t = part(t) - 0.5;
    let y = 16.0 * t * (t.abs() - 0.5);
    y * (0.775 + 0.225 * y.abs())
}

fn caustic(x: f32, y: f32, time: f32) -> f32 {
    let (px, py, t) = (x * 0.33, y * 0.33, time * 0.55);
    let (mut qx, mut qy, mut c) = (px, py, 0.0);
    for n in 0..3 {
        let n = n as f32;
        (qx, qy) = (px + wave(t + qy * 1.7 + n) * 0.55, py + wave(t * 0.8 + qx * 1.9 + 1.57) * 0.55);
        c += 0.14 / (0.06 + wave(qx * 1.3 + qy * 0.9 + n * 2.1).abs());
    }
    (c * 0.42 - 0.32).clamp(0.0, 1.6)
}

/// How far the nearest and the next of the spots scattered through space are.
fn spots(p: P) -> (f32, f32) {
    let i = p.map(floor);
    let (mut a, mut b) = (9.0_f32, 9.0_f32);
    for x in -1..2 {
        for y in -1..2 {
            for z in -1..2 {
                let g = [i[0] + x as f32, i[1] + y as f32, i[2] + z as f32];
                let k = hash(g[0] + g[2] * 7.3, g[1] + g[2] * 3.1);
                let o = [k, part(k * 57.31), part(k * 113.7)];
                let d = sub([g[0] + 0.15 + o[0] * 0.7, g[1] + 0.15 + o[1] * 0.7, g[2] + 0.15 + o[2] * 0.7], p);
                let l = dot(d, d);
                if l < a {
                    (b, a) = (a, l);
                } else if l < b {
                    b = l;
                }
            }
        }
    }
    (a.sqrt(), b.sqrt())
}

/// The patterns of the skins, as the page's `PELT` draws them.
fn pelt(worn: u8, p: P, own: P, up: f32, beat: f32) -> P {
    match worn {
        1 => {
            let (d, _) = spots(scaled(p, 2.1));
            let ring = smooth(0.44, 0.39, d) * smooth(0.19, 0.25, d) * smooth(0.22, 0.36, noise(p[0] * 5.0 + p[2] * 4.0, p[1] * 5.0 + p[2] * 4.0));
            mix(mix(own, [0.7, 0.4, 0.14], smooth(0.27, 0.2, d)), [0.13, 0.06, 0.04], ring)
        }
        2 | 4 => {
            let tiger = worn == 2;
            let (often, bent) = if tiger { (7.5, 5.0) } else { (8.5, 4.0) };
            let w = wave(p[2] * often + noise(p[0] * 2.2 + p[2], p[1] * 2.2 + p[2]) * bent + p[0].abs() * 2.0);
            let own = if tiger { mix(own, [1.0, 0.95, 0.85], smooth(-0.2, -0.7, up)) } else { own };
            mix(own, [0.06, 0.045, 0.05], if tiger { smooth(0.35, 0.55, w) } else { smooth(-0.05, 0.12, w) })
        }
        3 => {
            let cloud = noise(p[0] * 1.7 + p[2] * 1.3, p[1] * 1.7 + p[2] * 1.3);
            let own = mix(own, mix([0.65, 0.2, 0.8], [0.15, 0.55, 0.95], noise(p[1] * 1.4, p[2] * 1.4)), smooth(0.45, 0.85, cloud));
            let c = p.map(|x| floor(x * 9.0));
            if hash(c[0] + c[2] * 7.3, c[1] + c[2] * 3.1) > 0.965 { plus(own, [1.1, 1.1, 1.0], 0.6 + 0.4 * beat) } else { own }
        }
        5 => {
            let (a, b) = spots(scaled(p, 1.7));
            mix(own, [0.6, 0.3, 0.1], smooth(0.06, 0.13, b - a))
        }
        6 => {
            let v = (noise(p[0] * 2.6 + p[2] * 1.9, p[1] * 2.6 + p[2] * 1.9) - 0.5).abs();
            plus([0.05, 0.07, 0.14], own, 1.5 * smooth(0.085, 0.02, v) * (0.75 + 0.35 * beat))
        }
        7 => mix(own, [1.0, 0.97, 0.92], smooth(0.36, 0.3, spots(scaled(p, 2.2)).0)),
        _ => [0.0, 2.1, 4.2].map(|k| 0.58 + 0.42 * wave(p[2] * 2.6 + p[1] * 1.4 + k)),
    }
}

fn times(a: P, b: P) -> P {
    [a[0] * b[0], a[1] * b[1], a[2] * b[2]]
}
fn scaled(a: P, k: f32) -> P {
    a.map(|x| x * k)
}
/// What is the same for the whole of one picture.
struct Light {
    water: Vec<P>,
    fogs: f32,
    time: f32,
    sun: P,
    air: Air,
    eye: P,
    px: f32,
}

impl Light {
    /// The water as it looks one way, by how far up that is.
    fn water(&self, up: f32) -> P {
        self.water[((up.clamp(-1.0, 1.0) * 0.5 + 0.5) * 255.0) as usize]
    }
    fn fog(&self, far: f32) -> f32 {
        let f = far * self.fogs;
        1.0 - fade(f * f * 1.35 + f * 0.25)
    }
}

fn water(up: f32, height: f32, air: Air) -> P {
    let up = up * 0.5 + 0.5;
    let deep = mix([0.012, 0.05, 0.15], [0.02, 0.13, 0.27], height);
    let mid = mix([0.02, 0.23, 0.36], [0.05, 0.42, 0.52], height);
    let c = mix(deep, mid, smooth(0.12, 0.56, up));
    let c = mix(c, [0.36, 0.86, 0.84], smooth(0.6, 1.02, up) * (0.45 + 0.55 * height));
    let c = mix(c, plus(times(c, [0.13, 0.14, 0.34]), [0.004, 0.006, 0.03], 1.0), air.night);
    mix(c, plus(scaled([0.3, 0.03, 0.05], 0.35 + up), c, 0.22), air.blood)
}

/// A ball as this picture needs it.
struct Seen {
    ball: Ball,
    /// Neighbours with their places, sizes and colours.
    near: [(P, f32, P); 4],
    count: usize,
    reach: f32,
    far2: f32,
    /// The nearest any of it can be.
    near2: f32,
    small: f32,
    beat: f32,
    bounds: [usize; 4],
}

impl Seen {
    /// Where a ray meets it, which way the skin faces there, and its colour. Where a neighbour is near the light runs
    /// from one skin over to the other, so that no seam is seen between them.
    fn meet(&self, d: P, b: f32, nearest: f32) -> Option<(f32, P, P)> {
        let ball = &self.ball;
        let q = b * b - self.far2 + ball.r * ball.r;
        if q < 0.0 {
            return None;
        }
        let t = b - q.sqrt();
        if t <= 0.0 || t >= nearest {
            return None;
        }
        let p = scaled(d, t);
        let mut n = scaled(sub(p, ball.at), 1.0 / ball.r);
        let mut tone = ball.tone;
        if self.count > 0 && self.small > 2.5 {
            let mut sum = 1.0;
            for (at, r, other) in &self.near[..self.count] {
                let way = sub(p, *at);
                let far2 = dot(way, way);
                let edge = r + self.reach * 1.5;
                if far2 < edge * edge {
                    let far = far2.sqrt();
                    let k = ((edge - far) / (self.reach * 1.5)).min(1.0);
                    let k = k * k * 0.95;
                    n = plus(n, way, k / far.max(1e-3));
                    tone = plus(tone, *other, k);
                    sum += k;
                }
            }
            if sum > 1.0 {
                (n, tone) = (unit(n), scaled(tone, 1.0 / sum));
            }
        }
        Some((t, n, tone))
    }

    fn colour(&self, d: P, (t, n, base): (f32, P, P), by: &Light) -> P {
        let ball = &self.ball;
        let p = scaled(d, t);
        let world = plus(p, by.eye, 1.0);
        let lit = 1.0 - by.air.night * 0.72;
        let day = 0.5 + 0.5 * dot(n, by.sun);
        let face = (-dot(n, d)).clamp(0.0, 1.0);
        let edge = (1.0 - face).max(0.0);
        let rim = edge * edge * edge.sqrt();
        let glance = (dot(d, by.sun) - 2.0 * dot(d, n) * dot(n, by.sun)).max(0.0);
        let mut shine = if glance > 0.9 { let s = glance * glance; let s = s * s; let s = s * s; let s = s * s; let s = s * s; s * s } else { 0.0 };
        let tint = by.water(n[1]);
        let mut web = if self.small > 12.0 && n[1] > 0.15 { caustic(world[0] + world[1] * 0.4, world[2] + world[1] * 0.4, by.time) * n[1] } else { 0.0 };
        let (mut kind, mut base) = (ball.kind, base);
        if kind > 9 {
            // About its own way, so that the pattern turns with the body.
            if self.small > 3.0 {
                let w = ball.way;
                let a = if w[1].abs() > 0.97 { [1.0, 0.0, 0.0] } else { unit(cross([0.0, 1.0, 0.0], w)) };
                let q = sub(p, ball.at);
                let shift = ball.r * 7.0 + 20.0;
                base = pelt(kind - 10, [dot(q, a) + shift, dot(q, cross(w, a)) + shift, dot(q, w) + shift], base, n[1], wave(by.time * 3.0 + ball.r * 9.0));
            }
            kind = FLESH;
        }
        let mut out = match kind {
            FLESH => {
                // Light goes in, and what is inside glows through it.
                let heart = plus(ball.at, ball.way, ball.r * 0.18);
                let off = len(sub(plus(p, d, dot(sub(heart, p), d)), heart)) / ball.r;
                let (core, shell) = (smooth(0.52, 0.12, off), smooth(0.2, 0.95, off));
                let sore = ball.more.max(0.0);
                let o = scaled(base, (0.3 + 0.72 * day * day) * lit);
                let o = mix(o, plus(scaled(tint, 0.75), base, 0.3 * lit), 0.34 * (1.0 - shell * 0.5));
                let mut o = plus(o, mix(base, [1.0, 0.96, 0.8], 0.55), core * self.beat * (1.0 - sore * 0.4));
                if self.small > 12.0 {
                    o = plus(o, base, smooth(0.62, 0.82, noise(n[0] * 5.0 + n[2] * 3.0 + ball.r * 30.0 + 40.0, n[1] * 5.0 + n[2] * 3.0 + 40.0)) * 0.22 * lit);
                }
                let o = plus(o, plus([0.25, 0.5, 0.5], base, 0.55), rim * (0.85 + by.air.night * 0.5));
                plus(o, [1.0, 0.3, 0.2], sore * 0.5)
            }
            EYE => {
                // Wet: it looks along its way.
                let a = dot(n, ball.way);
                let e = (0.175 / self.small.max(1.0)).max(0.012);
                let white = scaled([0.97, 0.98, 1.0], (0.5 + 0.5 * day) * (lit * 0.7 + 0.3));
                let iris = scaled(base, 0.6 + 0.6 * day + 0.35 * smooth(0.95, 0.74, a));
                let o = mix(white, [0.05, 0.05, 0.09], smooth(0.64 - e, 0.64 + e, a));
                let o = mix(o, iris, smooth(0.69 - e, 0.69 + e, a));
                let o = mix(o, [0.015, 0.012, 0.03], smooth(0.84 - e, 0.84 + e, a));
                let spot = unit(plus(plus(ball.way, [0.0, 1.0, 0.0], 0.42), d, -0.5));
                let o = plus(o, [1.0; 3], smooth(0.955, 0.975, dot(n, spot)));
                if n[1] > 1.3 - ball.more * 2.6 { scaled(base, (0.35 + 0.5 * day) * lit) } else { plus(o, tint, rim * 0.5) }
            }
            HARD => {
                let band = 0.5 + 0.5 * wave(dot(n, ball.way) * 16.0);
                shine *= 1.6;
                plus(scaled(base, (0.78 + 0.3 * band * ball.more) * (0.25 + 0.9 * day) * lit), tint, 0.16 + rim * 0.7)
            }
            LIGHT => {
                shine = 0.0;
                scaled(mix(base, [1.0; 3], 0.55 * face), 1.25)
            }
            MOUTH => {
                shine *= 0.4;
                mix([0.35, 0.03, 0.08], [0.05, 0.0, 0.03], face)
            }
            GLAND => {
                let drops = smooth(0.55, 0.75, noise(n[0] * 3.4 + n[2] * 3.4 + 20.0, n[1] * 3.4 + n[2] * 3.4 - by.time * 0.5));
                let o = plus(scaled(base, (0.35 + 0.55 * day) * lit), mix(base, [1.0; 3], 0.4), drops * 0.55);
                plus(o, base, rim)
            }
            ROCK => {
                let g = noise(world[0] * 2.3 + world[1] * 1.7, world[2] * 2.3 + world[1] * 1.7) * 0.6 + noise(world[0] * 6.0, world[1] * 6.0) * 0.3;
                shine *= 0.15;
                web *= 1.6;
                plus(scaled(base, (0.35 + 0.65 * g) * (0.22 + 0.78 * day) * lit), tint, rim * 0.35)
            }
            BUBBLE => {
                shine *= 2.0;
                let o = mix(scaled(by.water(d[1] * 0.8 + n[1] * 0.2), 1.15), scaled(base, (0.5 + 0.6 * day) * lit), 0.18 + 0.6 * edge);
                plus(o, [0.8, 1.0, 1.0], rim * 0.9)
            }
            _ => {
                // A belly: crumbs hang in it.
                let q = scaled(sub(plus(p, d, ball.r * 0.5), ball.at), 3.2 / ball.r);
                let bits = smooth(0.68, 0.8, noise(q[0] + q[2] + 20.0, q[1] + by.time * 0.15 + 20.0));
                let o = plus(mix(scaled(base, (0.35 + 0.5 * day) * lit), tint, 0.3), [1.0, 0.75, 0.35], bits * 0.75);
                plus(o, plus(base, [0.3; 3], 1.0), rim * 0.8)
            }
        };
        out = plus(plus(out, [1.0, 1.0, 0.95], shine * lit), [0.7, 1.0, 0.9], web * 0.28 * lit);
        mix(out, mix(by.water(d[1]), [0.01, 0.01, 0.03], by.air.murk), by.fog(t))
    }
}

impl Stage {
    #[must_use]
    pub fn new(w: usize, h: usize) -> Self {
        let coarse = (w / COARSE + 2) * (h / COARSE + 2);
        Self {
            w,
            h,
            air: Air::default(),
            deep: 38.0,
            balls: Vec::new(),
            sparks: Vec::new(),
            eye: [0.0; 3],
            right: [1.0, 0.0, 0.0],
            up: [0.0, 1.0, 0.0],
            ahead: [0.0, 0.0, 1.0],
            half: 0.5,
            wide: 0.9,
            px: vec![[0.0; 3]; w * h],
            far: vec![0.0; w * h],
            back: vec![[0.0; 3]; coarse],
        }
    }

    /// Begins a picture seen from `eye` along `ahead`; `half` is the tangent of half the height of the view.
    pub fn begin(&mut self, eye: P, ahead: P, half: f32) {
        self.eye = eye;
        self.ahead = unit(ahead);
        self.right = unit(cross([0.0, 1.0, 0.0], self.ahead));
        self.up = cross(self.ahead, self.right);
        self.half = half;
        self.wide = half * self.w as f32 / self.h as f32;
        self.balls.clear();
        self.sparks.clear();
    }

    #[allow(clippy::too_many_arguments)]
    /// One more sphere; its number, for others to join it, or -1 when there are too many.
    pub fn add(&mut self, at: P, r: f32, tone: P, kind: u8, near: [i32; 4], way: P, more: f32) -> i32 {
        if self.balls.len() >= MOST {
            return -1;
        }
        self.balls.push(Ball { at: sub(at, self.eye), r, tone, kind, near, way, more });
        self.balls.len() as i32 - 1
    }

    pub fn spark(&mut self, at: P, size: f32, tone: P, much: f32, dark: f32) {
        self.sparks.push(Spark { at: sub(at, self.eye), size, tone: scaled(tone, much), dark: dark * much });
    }

    /// Where a place is in the picture, of 1 across and down, and how far ahead.
    #[must_use]
    pub fn place(&self, at: P) -> (f32, f32, f32) {
        let v = sub(at, self.eye);
        let z = dot(v, self.ahead);
        let k = 1.0 / z.abs().max(0.01);
        ((1.0 + dot(v, self.right) * k / self.wide) / 2.0, (1.0 - dot(v, self.up) * k / self.half) / 2.0, z)
    }

    fn seen(&self, sight: f32, time: f32) -> Vec<Seen> {
        let px = self.h as f32 / 2.0 / self.half;
        let mut all: Vec<Seen> = self
            .balls
            .iter()
            .filter_map(|ball| {
                let far2 = dot(ball.at, ball.at);
                let far = far2.sqrt();
                if far > sight * 1.6 + ball.r || far < ball.r * 1.05 {
                    return None;
                }
                let mut near = [([0.0; 3], 0.0, [0.0; 3]); 4];
                let mut count = 0;
                for n in ball.near {
                    if let Some(other) = usize::try_from(n).ok().and_then(|n| self.balls.get(n)) {
                        near[count] = (other.at, other.r, other.tone);
                        count += 1;
                    }
                }
                let reach = if count == 0 { 0.0 } else { (ball.r * 0.62).min(0.55) };
                let whole = ball.r;
                let (x, y, z) = (dot(ball.at, self.right), dot(ball.at, self.up), dot(ball.at, self.ahead));
                if z < whole * 1.02 + 0.1 {
                    return None;
                }
                let span = |c: f32, lens: f32, size: usize| {
                    let (low, high) = (c - whole, c + whole);
                    let least = low / if low > 0.0 { z + whole } else { z - whole };
                    let most = high / if high > 0.0 { z - whole } else { z + whole };
                    let of = |v: f32| (v / lens * 0.5 + 0.5) * size as f32;
                    (of(least).clamp(0.0, size as f32) as usize, (of(most).ceil().clamp(0.0, size as f32)) as usize)
                };
                let (x0, x1) = span(x, self.wide, self.w);
                // Down the picture is down the world.
                let (y0, y1) = span(-y, self.half, self.h);
                (x0 < x1 && y0 < y1).then(|| Seen { ball: *ball, near, count, reach, far2, near2: far - ball.r, small: ball.r * px / far.max(0.1), beat: 0.42 + 0.14 * wave(time * 2.2 + ball.r * 40.0), bounds: [x0, y0, x1, y1] })
            })
            .collect();
        // The nearest first: what they hide is then never worked out.
        all.sort_by(|a, b| a.far2.total_cmp(&b.far2));
        all
    }

    fn ground(&self, d: P, by: &Light) -> P {
        let mut c = water(d[1], (self.eye[1] / self.deep).clamp(0.0, 1.0), self.air);
        let lit = (1.0 - self.air.night * 0.85) * (1.0 - self.air.blood * 0.6);
        if d[1] < -0.001 {
            let t = self.eye[1] / -d[1];
            let (x, z, f) = (self.eye[0] + d[0] * t, self.eye[2] + d[2] * t, by.fog(t));
            if f < 0.985 {
                let dunes = noise(x * 0.045, z * 0.045) * 0.6 + noise(x * 0.16, z * 0.16) * 0.3;
                let ripple = wave(x * 1.1 + noise(x * 0.22, z * 0.22) * 7.0 + z * 0.5) * 0.5 + 0.5;
                let sand = scaled(mix([0.13, 0.26, 0.33], [0.5, 0.56, 0.45], dunes), 0.72 + 0.22 * ripple);
                let sand = scaled(sand, 1.0 - 0.84 * self.air.night);
                let sand = mix(sand, times(sand, [1.25, 0.4, 0.36]), self.air.blood);
                c = mix(plus(sand, [0.55, 0.85, 0.7], caustic(x, z, by.time) * 0.32 * lit), c, f);
            }
        } else {
            let t = (self.deep - self.eye[1]) / d[1].max(0.02);
            let web = caustic((self.eye[0] + d[0] * t) * 0.7, (self.eye[2] + d[2] * t) * 0.7, by.time);
            c = plus(c, [0.6, 0.95, 0.9], web * (-t * 0.016).exp() * 0.5 * lit * smooth(0.05, 0.5, d[1]));
        }
        // Shafts of light, that sway about the place the sun is.
        let along = dot(d, by.sun);
        if along > -0.7 {
            let s1 = unit(cross(by.sun, [0.0, 0.0, 1.0]));
            let s2 = cross(s1, by.sun);
            let (x, y) = (dot(d, s1), dot(d, s2));
            let l = (x * x + y * y).sqrt().max(1e-4);
            let (x, y) = (x / l, y / l);
            let shaft = noise(x * 5.5 + by.time * 0.06, y * 5.5 + by.time * 0.06) * noise(x * 12.0 - by.time * 0.05 + 7.0, y * 12.0 - by.time * 0.05 + 7.0);
            let shaft = smooth(0.16, 0.62, shaft) * smooth(-0.7, 0.88, along);
            c = plus(c, [0.42, 0.82, 0.76], shaft * 0.5 * lit * (0.4 + self.eye[1] / self.deep * 0.6).clamp(0.0, 1.0));
        }
        mix(c, [0.01, 0.01, 0.03], self.air.murk)
    }

    /// Draws all that was told of since `begin`. `sight` is how far one sees.
    pub fn end(&mut self, time: f32, sight: f32) {
        let height = (self.eye[1] / self.deep).clamp(0.0, 1.0);
        let air = self.air;
        let by = Light { water: (0..256).map(|n| water(n as f32 / 127.5 - 1.0, height, air)).collect(), fogs: 1.0 / sight, time: time % 1000.0, sun: unit([0.3, 1.0, 0.24]), air, eye: self.eye, px: self.h as f32 / 2.0 / self.half };
        let seen = self.seen(sight, by.time);
        let (w, h) = (self.w, self.h);
        let (cw, ch) = (w / COARSE + 2, h / COARSE + 2);
        let (mut px, mut far, mut back) = (std::mem::take(&mut self.px), std::mem::take(&mut self.far), std::mem::take(&mut self.back));
        let ray = |x: f32, y: f32| plus(plus(self.ahead, self.right, (x / w as f32 * 2.0 - 1.0) * self.wide), self.up, (1.0 - y / h as f32 * 2.0) * self.half);
        let coarse = |rows: &mut [P], from: usize| {
            for (n, c) in rows.iter_mut().enumerate() {
                *c = self.ground(unit(ray((n % cw * COARSE) as f32, ((from + n / cw) * COARSE) as f32)), &by);
            }
        };
        let paint = |px: &mut [P], far: &mut [f32], back: &[P], from: usize| {
            let rows = px.len() / w;
            for y in 0..rows {
                let (cy, fy) = ((from + y) / COARSE, ((from + y) % COARSE) as f32 / COARSE as f32);
                for x in 0..w {
                    let (cx, fx) = (x / COARSE, (x % COARSE) as f32 / COARSE as f32);
                    let n = cy * cw + cx;
                    px[y * w + x] = mix(mix(back[n], back[n + 1], fx), mix(back[n + cw], back[n + cw + 1], fx), fy);
                }
            }
            far.fill(f32::MAX);
            for one in &seen {
                let [x0, y0, x1, y1] = one.bounds;
                for y in y0.max(from)..y1.min(from + rows) {
                    let row = ray(0.5, y as f32 + 0.5);
                    let step = scaled(self.right, 2.0 * self.wide / w as f32);
                    let (from2, cone) = (one.near2, one.far2 - one.ball.r * one.ball.r);
                    for x in x0..x1 {
                        let n = (y - from) * w + x;
                        // Most of what is asked is hidden or beside it: that is told before any root is taken.
                        if far[n] <= from2 {
                            continue;
                        }
                        let v = plus(row, step, x as f32);
                        let (b, l2) = (dot(v, one.ball.at), dot(v, v));
                        if b * b < cone * l2 {
                            continue;
                        }
                        let k = 1.0 / l2.sqrt();
                        let (d, b) = (scaled(v, k), b * k);
                        if let Some(met) = one.meet(d, b, far[n])
                            && d[1] * met.0 + self.eye[1] >= 0.0
                        {
                            far[n] = met.0;
                            px[n] = one.colour(d, met, &by);
                        }
                    }
                }
            }
            for spark in &self.sparks {
                self.glow(spark, px, far, from, &by);
            }
        };
        let (upper, middle) = (h / 2, ch / 2);
        std::thread::scope(|threads| {
            let (a, b) = back.split_at_mut(middle * cw);
            threads.spawn(|| coarse(a, 0));
            coarse(b, middle);
        });
        std::thread::scope(|threads| {
            let ((a, b), (fa, fb), back) = (px.split_at_mut(upper * w), far.split_at_mut(upper * w), &back);
            threads.spawn(|| paint(a, fa, back, 0));
            paint(b, fb, back, upper);
        });
        (self.px, self.far, self.back) = (px, far, back);
    }

    fn glow(&self, spark: &Spark, px: &mut [P], far: &[f32], from: usize, by: &Light) {
        let z = dot(spark.at, self.ahead);
        if z < 0.6 {
            return;
        }
        let away = len(spark.at);
        let size = spark.size.abs() * by.px / z;
        let thin = (size / 0.75).min(1.0) * (1.0 - by.fog(away)) * smooth(0.6, 3.5, z);
        if thin < 0.01 {
            return;
        }
        let r = size.clamp(0.75, self.h as f32 * 0.4);
        let (cx, cy) = ((dot(spark.at, self.right) / z / self.wide + 1.0) * 0.5 * self.w as f32, (1.0 - dot(spark.at, self.up) / z / self.half) * 0.5 * self.h as f32);
        let rows = px.len() / self.w;
        let clip = |v: f32, end: usize| v.clamp(0.0, end as f32) as usize;
        for y in clip(cy - r, from + rows).max(from)..clip(cy + r + 1.0, from + rows) {
            for x in clip(cx - r, self.w)..clip(cx + r + 1.0, self.w) {
                let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
                let d2 = (dx * dx + dy * dy) / (r * r);
                let n = (y - from) * self.w + x;
                if d2 >= 1.0 || far[n] < away {
                    continue;
                }
                let d = d2.sqrt();
                let a = thin * if spark.size < 0.0 { (1.0 - d) * (1.0 - d * 0.4) } else { smooth(1.0, 0.0, d) * 0.45 + smooth(0.42, 0.3, d) * 0.75 };
                px[n] = plus(scaled(px[n], 1.0 - (spark.dark * a).min(1.0)), spark.tone, a);
            }
        }
    }

    /// `enlarge` to just twice the size, the commonest: whole rows of numbers at a time.
    fn double(&self, into: &mut [[u8; 4]], wide: usize, left: usize, top: usize) {
        let (w, h) = (self.w, self.h);
        let own: Vec<[u16; 4]> = self.px.iter().map(|p| [(p[0] * 255.0 + 0.5) as u8 as u16, (p[1] * 255.0 + 0.5) as u8 as u16, (p[2] * 255.0 + 0.5) as u8 as u16, 255]).collect();
        let mut row = vec![[0_u16; 4]; w];
        for y in 0..h * 2 {
            let near = y / 2;
            let other = if y % 2 == 0 { near.saturating_sub(1) } else { (near + 1).min(h - 1) };
            let (a, b) = (&own[near * w..(near + 1) * w], &own[other * w..(other + 1) * w]);
            for ((to, a), b) in row.as_flattened_mut().iter_mut().zip(a.as_flattened()).zip(b.as_flattened()) {
                *to = a * 3 + b;
            }
            let line = &mut into[(top + y) * wide + left..(top + y) * wide + left + w * 2];
            line[0] = row[0].map(|c| (c >> 2) as u8);
            line[w * 2 - 1] = row[w - 1].map(|c| (c >> 2) as u8);
            for (to, pair) in line[1..w * 2 - 1].as_chunks_mut::<2>().0.iter_mut().zip(row.windows(2)) {
                for c in 0..4 {
                    to[0][c] = ((pair[0][c] * 3 + pair[1][c]) >> 4) as u8;
                    to[1][c] = ((pair[0][c] + pair[1][c] * 3) >> 4) as u8;
                }
            }
        }
    }

    /// The picture stretched over a box of a larger one, `wide` pixels across, softly between its own pixels.
    pub fn enlarge(&self, into: &mut [[u8; 4]], wide: usize, (left, top, w, h): (usize, usize, usize, usize)) {
        if (w, h) == (self.w * 2, self.h * 2) {
            self.double(into, wide, left, top);
            return;
        }
        let of = |n: usize, size: usize, own: usize| {
            let at = ((n as f32 + 0.5) * own as f32 / size as f32 - 0.5).clamp(0.0, own as f32 - 1.001);
            (at as usize, (at.fract() * 128.0) as u32)
        };
        let columns: Vec<(usize, u32)> = (0..w).map(|x| of(x, w, self.w)).collect();
        // Each row of its own is made whole numbers and stretched across once, and then used for all it lies under.
        let across = |from: usize| -> Vec<[u32; 3]> {
            let own: Vec<[u32; 3]> = self.px[from * self.w..(from + 1) * self.w].iter().map(|p| p.map(|c| u32::from((c * 255.0 + 0.5) as u8))).collect();
            columns.iter().map(|&(n, k)| { let (a, b) = (own[n], own[n + 1]); [a[0] * (128 - k) + b[0] * k, a[1] * (128 - k) + b[1] * k, a[2] * (128 - k) + b[2] * k] }).collect()
        };
        let (mut at, mut upper, mut lower) = (0, across(0), across(1));
        for y in 0..h {
            let (from, k) = of(y, h, self.h);
            if from == at + 1 {
                (at, upper) = (from, lower);
                lower = across(from + 1);
            } else if from != at {
                (at, upper, lower) = (from, across(from), across(from + 1));
            }
            let line = &mut into[(top + y) * wide + left..(top + y) * wide + left + w];
            for ((to, a), b) in line.iter_mut().zip(&upper).zip(&lower) {
                let of = |c: usize| ((a[c] * (128 - k) + b[c] * k) >> 14) as u8;
                *to = [of(0), of(1), of(2), 255];
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ball_stands_where_it_is_and_hides_what_is_behind() {
        let mut stage = Stage::new(160, 90);
        stage.begin([0.0, 15.0, 0.0], [0.0, 0.0, 1.0], 0.5);
        stage.add([0.0, 15.0, 10.0], 1.0, [1.0, 0.0, 0.0], LIGHT, [-1; 4], [0.0, 0.0, 1.0], 0.0);
        stage.add([0.0, 15.0, 20.0], 1.5, [0.0, 0.0, 1.0], LIGHT, [-1; 4], [0.0, 0.0, 1.0], 0.0);
        stage.add([3.0, 17.0, 10.0], 0.5, [0.0, 1.0, 0.0], LIGHT, [-1; 4], [0.0, 0.0, 1.0], 0.0);
        stage.end(1.0, 60.0);
        let (x, y, z) = stage.place([3.0, 17.0, 10.0]);
        assert!(x > 0.5 && y < 0.5 && (z - 10.0).abs() < 0.01, "to the right and above: {x} {y}");
        let at = |x: f32, y: f32| stage.px[(y * 90.0) as usize * 160 + (x * 160.0) as usize];
        assert!(at(0.5, 0.5)[0] > at(0.5, 0.5)[2], "the near one is seen");
        assert!(at(x, y)[1] > 1.0, "{:?}", at(x, y));
        let mut out = vec![[0; 4]; 320 * 180];
        stage.enlarge(&mut out, 320, (0, 0, 320, 180));
        assert!(out.iter().all(|p| p[3] == 255));
    }
}
