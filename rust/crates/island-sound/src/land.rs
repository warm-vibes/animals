//! The elements that are somewhere: fire, water at a shore, wind in the crowns of a wood. Each is one voice for
//! all the places of its kind, loud and bright by the nearest of them and spread between the ears as they lie;
//! the single sounds in it, a crack of wood or a bubble, come from one place of them.

use crate::compose::Controls;
use crate::scene::{dullness, reach, Ears, SourceKind, SLOTS};
use crate::voices::{ctl, decay, lfo, pan, pole, sin32, step, table, Buf, Rng, Svf, BLOCK, SR, TINY};

const TICK: f32 = BLOCK as f32 / SR;

/// How loud each is with its source beside the camera.
mod mix {
    pub const FIRE: f32 = 1.8;
    pub const CRACK: f32 = 1.5;
    pub const WATER: f32 = 2.4;
    pub const LEAVES: f32 = 1.2;
}

/// A value that strolls between 0 and 1: every so often it picks where to go next, and goes there softly.
#[derive(Clone, Copy)]
struct Stroll {
    now: f32,
    to: f32,
    left: f32,
    every: f32,
    k: f32,
}

impl Stroll {
    fn new(every: f32) -> Self {
        Self { now: 0.5, to: 0.5, left: 0.0, every, k: ctl(every * 1.5) }
    }

    fn walk(&mut self, rng: &mut Rng) -> f32 {
        self.left -= TICK;
        if self.left <= 0.0 {
            self.left = self.every * (0.5 + rng.unit());
            self.to = rng.unit();
        }
        self.now += (self.to - self.now) * self.k;
        self.now
    }
}

/// All the places of one kind together: what reaches each ear, and how bright.
#[derive(Clone, Copy, Default)]
struct Spread {
    l: f32,
    r: f32,
    to: [f32; 2],
    a: f32,
    a_to: f32,
    /// How far off the loudest of them is, for the room.
    near: f32,
}

impl Spread {
    fn look(&mut self, ears: &Ears, kind: SourceKind) {
        let (mut l, mut r, mut most, mut near) = (0.0, 0.0, 0.0_f32, 0.0);
        for s in ears.slots.iter().filter(|s| s.used && s.src.kind == kind) {
            let g = ears.gain(s);
            // What is far off is a point; what is near is all around.
            let (pl, pr) = pan(s.pan * (1.0 - 0.35 * s.near));
            l += g * g * pl * pl;
            r += g * g * pr * pr;
            if g > most {
                (most, near) = (g, s.near);
            }
        }
        self.to = [f32::sqrt(l).min(1.0), f32::sqrt(r).min(1.0)];
        if most > 0.0 {
            self.near = near;
            self.a_to = dullness(near);
        }
    }

    fn silent(&self) -> bool {
        self.l + self.r + self.to[0] + self.to[1] < 1.0e-5
    }

    #[inline]
    fn glide(&mut self) {
        self.l += (self.to[0] - self.l) * 0.0008;
        self.r += (self.to[1] - self.r) * 0.0008;
        self.a += (self.a_to - self.a) * 0.0008;
    }
}

/// A fibre that gives way: a grain of noise a few thousandths of a second long, through a narrow gap.
#[derive(Clone, Copy, Default)]
struct Crack {
    env: f32,
    fall: f32,
    gap: Svf,
    pl: f32,
    pr: f32,
    wet: f32,
}

/// The thud of a pop: a low tone that falls and dies.
#[derive(Clone, Copy, Default)]
struct Thud {
    ph: u32,
    inc: f32,
    env: f32,
    pl: f32,
    pr: f32,
}

struct Fire {
    rng: Rng,
    grain: Rng,
    at: Spread,
    breath: [Stroll; 2],
    lick: [Stroll; 2],
    temper: Stroll,
    g_low: [f32; 2],
    g_mid: [f32; 2],
    g_to: [[f32; 2]; 2],
    low: [[f32; 2]; 2],
    mid: [Svf; 2],
    far: [f32; 2],
    /// The two poles of the roar, and the lid that keeps it soft however near it is.
    k: [f32; 3],
    cracks: [Crack; 10],
    turn: usize,
    /// Little cracks that follow a pop, and the place they come from.
    embers: f32,
    pop_in: f32,
    thud: Thud,
    hiss_in: f32,
    hiss: f32,
    hiss_to: f32,
    hiss_left: f32,
    hiss_band: Svf,
}

impl Fire {
    fn new(seed: u64) -> Self {
        Self {
            rng: Rng::new(seed ^ 0xF1_4E),
            grain: Rng::new(seed ^ 0xF1_4F),
            at: Spread::default(),
            breath: [Stroll::new(1.1), Stroll::new(1.4)],
            lick: [Stroll::new(0.13), Stroll::new(0.16)],
            temper: Stroll::new(1.8),
            g_low: [0.0; 2],
            g_mid: [0.0; 2],
            g_to: [[0.0; 2]; 2],
            low: [[0.0; 2]; 2],
            mid: [Svf::at(420.0, 0.8), Svf::at(470.0, 0.8)],
            far: [0.0; 2],
            k: [pole(190.0), pole(380.0), pole(1100.0)],
            cracks: [Crack::default(); 10],
            turn: 0,
            embers: 0.0,
            pop_in: 2.0,
            thud: Thud::default(),
            hiss_in: 5.0,
            hiss: 0.0,
            hiss_to: 0.0,
            hiss_left: 0.0,
            hiss_band: Svf::at(4200.0, 0.9),
        }
    }

    /// One of the places that burn, the louder the likelier: its loudness, its side, its nearness.
    fn somewhere(&mut self, ears: &Ears) -> Option<(f32, f32, f32)> {
        let mut w = [0.0_f32; SLOTS];
        for (w, s) in w.iter_mut().zip(&ears.slots) {
            if s.used && s.src.kind == SourceKind::Fire {
                *w = ears.gain(s);
            }
        }
        let i = pick(&w, &mut self.rng)?;
        Some((w[i], ears.slots[i].pan, ears.slots[i].near))
    }

    fn crack(&mut self, from: (f32, f32, f32), size: f32) {
        let (gain, side, near) = from;
        // Small ones are high and short, big ones lower and longer.
        let tone = (1100.0 + 5200.0 * self.rng.unit() * (1.3 - size)).min(reach(near) * 1.2);
        let long = 0.0009 + 0.0040 * size * (0.4 + self.rng.unit());
        self.turn = (self.turn + 1) % self.cracks.len();
        let c = &mut self.cracks[self.turn];
        c.gap.set(tone, 1.3);
        c.env = size * gain * mix::CRACK;
        c.fall = (-1.0 / (long * SR)).exp();
        (c.pl, c.pr) = pan(side + self.rng.signed() * 0.25);
        c.wet = 0.10 + 0.4 * (1.0 - near);
    }

    fn control(&mut self, ears: &Ears) {
        self.at.look(ears, SourceKind::Fire);
        if self.at.silent() {
            return;
        }
        for c in 0..2 {
            let breath = self.breath[c].walk(&mut self.rng);
            let lick = self.lick[c].walk(&mut self.rng);
            self.g_to[0][c] = 0.55 + 0.75 * breath;
            self.g_to[1][c] = (0.25 + 0.75 * breath) * (0.35 + 0.9 * lick * lick);
            self.mid[c].set(330.0 + 260.0 * breath + 60.0 * lick, 0.8);
        }
        // Wood cracks in fits: a while of almost nothing, then a flurry.
        let temper = self.temper.walk(&mut self.rng);
        let often = 4.0 + 44.0 * temper * temper * temper + 26.0 * self.embers;
        self.embers *= 1.0 - TICK / 0.16;
        if self.rng.chance(often * TICK)
            && let Some(from) = self.somewhere(ears)
        {
            let u = self.rng.unit();
            self.crack(from, 0.10 + 0.5 * u * u);
        }
        self.pop_in -= TICK;
        if self.pop_in <= 0.0 {
            self.pop_in = 2.5 + 7.0 * self.rng.unit();
            if let Some(from) = self.somewhere(ears) {
                self.crack(from, 0.8);
                self.embers = 0.5 + 0.5 * self.rng.unit();
                let (pl, pr) = pan(from.1);
                self.thud = Thud { ph: 0, inc: step(210.0 + 160.0 * self.rng.unit()), env: 0.16 * from.0, pl, pr };
            }
        }
        // Sap boils out of a log now and then.
        self.hiss_in -= TICK;
        if self.hiss_in <= 0.0 {
            self.hiss_in = 7.0 + 11.0 * self.rng.unit();
            self.hiss_left = 0.4 + 0.9 * self.rng.unit();
            self.hiss_band.set(3300.0 + 1800.0 * self.rng.unit(), 0.9);
        }
        self.hiss_left -= TICK;
        self.hiss_to = if self.hiss_left > 0.0 { 0.007 + 0.004 * self.rng.unit() } else { 0.0 };
    }

    fn render(&mut self, n: usize, l: &mut Buf, r: &mut Buf, send: &mut Buf) {
        if self.at.silent() && self.thud.env < 1.0e-5 {
            return;
        }
        let t = table();
        let far = 0.04 + 0.12 * (1.0 - self.at.near);
        for i in 0..n {
            self.at.glide();
            let noise = [self.grain.signed(), self.grain.signed()];
            self.hiss += (self.hiss_to - self.hiss) * 0.000_12;
            let hiss = self.hiss_band.band(noise[0] - noise[1]) * self.hiss;
            let mut y = [0.0; 2];
            for c in 0..2 {
                self.g_low[c] += (self.g_to[0][c] - self.g_low[c]) * 0.01;
                self.g_mid[c] += (self.g_to[1][c] - self.g_mid[c]) * 0.01;
                let low = &mut self.low[c];
                low[0] += self.k[0] * (noise[c] - low[0]) + TINY;
                low[1] += self.k[1] * (low[0] - low[1]) + TINY;
                let roar = low[1] * 0.26 * self.g_low[c] + self.mid[c].band(noise[c]) * 0.30 * self.g_mid[c];
                self.far[c] += self.at.a.min(self.k[2]) * (roar - self.far[c]) + TINY;
                y[c] = (self.far[c] + hiss * self.at.near) * mix::FIRE;
            }
            y[0] *= self.at.l;
            y[1] *= self.at.r;
            let mut wet = (y[0] + y[1]) * far;
            for c in &mut self.cracks {
                if c.env > 1.0e-5 {
                    let v = c.gap.band(noise[1]) * c.env;
                    c.env *= c.fall;
                    y[0] += v * c.pl;
                    y[1] += v * c.pr;
                    wet += v * c.wet;
                }
            }
            if self.thud.env > 1.0e-5 {
                let v = sin32(t, self.thud.ph) * self.thud.env;
                self.thud.ph = self.thud.ph.wrapping_add(self.thud.inc as u32);
                self.thud.inc *= 0.9998;
                self.thud.env *= 0.9988;
                y[0] += v * self.thud.pl;
                y[1] += v * self.thud.pr;
                wet += v * 0.1;
            }
            l[i] += y[0];
            r[i] += y[1];
            send[i] += wet;
        }
    }
}

/// One of the weights, the heavier the likelier.
pub fn pick(w: &[f32], rng: &mut Rng) -> Option<usize> {
    let all: f32 = w.iter().sum();
    if all <= 1.0e-6 {
        return None;
    }
    let mut left = rng.unit() * all;
    let mut last = None;
    for (i, w) in w.iter().enumerate().filter(|(_, w)| **w > 0.0) {
        last = Some(i);
        left -= w;
        if left <= 0.0 {
            break;
        }
    }
    last
}

/// A bubble that comes up and is gone: a short tone that rises.
#[derive(Clone, Copy, Default)]
struct Bubble {
    ph: u32,
    inc: f32,
    up: f32,
    env: f32,
    fall: f32,
    soft: f32,
    pl: f32,
    pr: f32,
}

struct Water {
    rng: Rng,
    grain: Rng,
    at: Spread,
    /// Two waves that come in by turns, each to its own ear a little more.
    wave: [f32; 2],
    long: [f32; 2],
    tall: [f32; 2],
    g: [f32; 2],
    g_to: [f32; 2],
    body: [Svf; 2],
    lace: [Svf; 2],
    foam: [f32; 2],
    bubbles: [Bubble; 4],
    turn: usize,
}

impl Water {
    fn new(seed: u64) -> Self {
        Self {
            rng: Rng::new(seed ^ 0xAA_71),
            grain: Rng::new(seed ^ 0xAA_72),
            at: Spread::default(),
            wave: [0.0, 0.5],
            long: [4.2, 5.1],
            tall: [0.8, 0.6],
            g: [0.0; 2],
            g_to: [0.0; 2],
            body: [Svf::at(500.0, 0.7), Svf::at(560.0, 0.7)],
            lace: [Svf::at(2400.0, 0.8), Svf::at(2700.0, 0.8)],
            foam: [0.0; 2],
            bubbles: [Bubble::default(); 4],
            turn: 0,
        }
    }

    fn control(&mut self, ears: &Ears) {
        self.at.look(ears, SourceKind::Water);
        if self.at.silent() {
            return;
        }
        for c in 0..2 {
            self.wave[c] += TICK / self.long[c];
            if self.wave[c] >= 1.0 {
                self.wave[c] = 0.0;
                self.long[c] = 3.0 + 3.0 * self.rng.unit();
                self.tall[c] = 0.4 + 0.6 * self.rng.unit();
            }
            // It gathers slowly, laps over, and runs back with a lace of foam.
            let u = self.wave[c];
            let swell = if u < 0.35 { u / 0.35 } else { 1.0 - (u - 0.35) / 0.65 };
            let e = swell * swell * self.tall[c];
            self.g_to[c] = 0.12 + 0.88 * e;
            self.foam[c] = if u < 0.35 { 0.25 * e } else { 0.6 * e };
            self.body[c].set(330.0 + 700.0 * e, 0.7);
            self.lace[c].set(1900.0 + 1500.0 * u, 0.8);
        }
        let near = (self.at.l + self.at.r) * 0.5;
        let busy = 0.4 + 3.0 * self.foam[0].max(self.foam[1]);
        if near > 0.02 && self.rng.chance(busy * TICK) {
            let b = &mut self.bubbles[self.turn];
            self.turn = (self.turn + 1) & 3;
            let f = 420.0 + 900.0 * self.rng.unit();
            let (pl, pr) = pan((self.at.r - self.at.l) + 0.5 * self.rng.signed());
            *b = Bubble { ph: 0, inc: step(f), up: 1.0 + 0.000_12 * (0.5 + self.rng.unit()), env: (0.012 + 0.03 * self.rng.unit()) * near, fall: decay(0.09 + 0.09 * self.rng.unit()), soft: 0.0, pl, pr };
        }
    }

    fn render(&mut self, n: usize, l: &mut Buf, r: &mut Buf, send: &mut Buf) {
        if self.at.silent() {
            return;
        }
        let t = table();
        for i in 0..n {
            self.at.glide();
            let mut y = [0.0; 2];
            for c in 0..2 {
                let x = self.grain.signed();
                self.g[c] += (self.g_to[c] - self.g[c]) * 0.002;
                y[c] = self.body[c].band(x) * self.g[c] * 0.085 + self.lace[c].band(x) * self.g[c] * self.foam[c] * 0.075;
            }
            // Each ear hears a little of the other's wave.
            let (a, b) = (y[0] * 0.8 + y[1] * 0.35, y[1] * 0.8 + y[0] * 0.35);
            y = [a * self.at.l * mix::WATER, b * self.at.r * mix::WATER];
            let mut wet = 0.0;
            for b in &mut self.bubbles {
                if b.env > 1.0e-5 {
                    b.soft += (1.0 - b.soft) * 0.01;
                    let v = sin32(t, b.ph) * b.env * b.soft;
                    b.ph = b.ph.wrapping_add(b.inc as u32);
                    b.inc *= b.up;
                    b.env *= b.fall;
                    y[0] += v * b.pl;
                    y[1] += v * b.pr;
                    wet += v * 0.35;
                }
            }
            l[i] += y[0];
            r[i] += y[1];
            send[i] += wet + (y[0] + y[1]) * 0.05;
        }
    }
}

struct Leaves {
    rng: Rng,
    grain: Rng,
    at: Spread,
    gust: Stroll,
    flutter: [Stroll; 2],
    slow: u32,
    g: [f32; 2],
    g_to: [f32; 2],
    rustle: [Svf; 2],
    bough: [Svf; 2],
    bough_g: f32,
    far: [f32; 2],
}

impl Leaves {
    fn new(seed: u64) -> Self {
        Self {
            rng: Rng::new(seed ^ 0x1EAF),
            grain: Rng::new(seed ^ 0x1EB0),
            at: Spread::default(),
            gust: Stroll::new(2.6),
            flutter: [Stroll::new(0.11), Stroll::new(0.14)],
            slow: 0,
            g: [0.0; 2],
            g_to: [0.0; 2],
            rustle: [Svf::at(3000.0, 0.7), Svf::at(3300.0, 0.7)],
            bough: [Svf::at(620.0, 1.6), Svf::at(700.0, 1.6)],
            bough_g: 0.5,
            far: [0.0; 2],
        }
    }

    fn control(&mut self, ears: &Ears, c: &Controls) {
        self.at.look(ears, SourceKind::Trees);
        if self.at.silent() {
            return;
        }
        self.slow = self.slow.wrapping_add(lfo(0.045));
        let gust = self.gust.walk(&mut self.rng) * (0.65 + 0.35 * sin32(table(), self.slow));
        // Dry leaves of autumn whisper higher; bare boughs of winter only sigh.
        let (leaf, tone) = match c.season {
            3 => (0.25, 0.8),
            2 => (1.0, 1.25),
            _ => (0.85, 1.0),
        };
        self.bough_g = if c.season == 3 { 0.9 } else { 0.5 };
        for i in 0..2 {
            let flutter = self.flutter[i].walk(&mut self.rng);
            self.g_to[i] = (0.10 + 0.9 * gust * gust) * (0.7 + 0.3 * flutter) * leaf;
            self.rustle[i].set((2300.0 + 1500.0 * gust) * tone + 250.0 * i as f32, 0.7);
            self.bough[i].set(430.0 + 330.0 * gust + 70.0 * i as f32, 1.6);
        }
    }

    fn render(&mut self, n: usize, l: &mut Buf, r: &mut Buf, send: &mut Buf) {
        if self.at.silent() {
            return;
        }
        for i in 0..n {
            self.at.glide();
            let mut y = [0.0; 2];
            for c in 0..2 {
                let x = self.grain.signed();
                self.g[c] += (self.g_to[c] - self.g[c]) * 0.002;
                let wind = (self.rustle[c].band(x) * 0.075 + self.bough[c].band(x) * 0.09 * self.bough_g) * self.g[c];
                self.far[c] += self.at.a * (wind - self.far[c]) + TINY;
                y[c] = self.far[c] * mix::LEAVES;
            }
            l[i] += y[0] * self.at.l;
            r[i] += y[1] * self.at.r;
            send[i] += (y[0] * self.at.l + y[1] * self.at.r) * 0.08;
        }
    }
}

pub struct Land {
    fire: Fire,
    water: Water,
    leaves: Leaves,
}

impl Land {
    pub fn new(seed: u64) -> Self {
        Self { fire: Fire::new(seed), water: Water::new(seed), leaves: Leaves::new(seed) }
    }

    pub fn control(&mut self, ears: &Ears, c: &Controls) {
        self.fire.control(ears);
        self.water.control(ears);
        self.leaves.control(ears, c);
    }

    /// How deep in a wood the listener is, 0 to 1.
    pub fn wood(&self) -> f32 {
        self.leaves.at.l.max(self.leaves.at.r)
    }

    pub fn render(&mut self, n: usize, l: &mut Buf, r: &mut Buf, send: &mut Buf) {
        self.fire.render(n, l, r, send);
        self.water.render(n, l, r, send);
        self.leaves.render(n, l, r, send);
    }
}
