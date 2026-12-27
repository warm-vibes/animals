//! The instruments and what they are made of: bowed strings with a choir in them, a bass, a harp, struck bars
//! and wires, reeds and a flute, horns, drums and noise. Nothing here allocates after `new`, and every voice
//! changes its settings only in `control`, so that the sound is the same however the caller cuts its blocks.

use crate::compose::{Event, Kind};
use std::f32::consts::{PI, TAU};
use std::sync::OnceLock;

pub const SR: f32 = crate::RATE as f32;
pub const BLOCK: usize = 32;
pub type Buf = [f32; BLOCK];
const TABLE: usize = 4096;
const TWO32: f32 = (1_u64 << 32) as f32;
const INV32: f32 = 1.0 / TWO32;
pub const TINY: f32 = 1.0e-18;
/// One cent as a part of a frequency.
const CENT: f32 = 0.000_577_6;
const NEVER: u64 = u64::MAX;

pub fn table() -> &'static [f32; TABLE + 1] {
    static WAVE: OnceLock<[f32; TABLE + 1]> = OnceLock::new();
    WAVE.get_or_init(|| {
        let mut t = [0.0; TABLE + 1];
        for (i, v) in t.iter_mut().enumerate() {
            *v = (i as f32 / TABLE as f32 * TAU).sin();
        }
        t
    })
}

/// The sine at a phase that goes once round in 2^32.
#[inline]
pub fn sin32(t: &[f32; TABLE + 1], phase: u32) -> f32 {
    let i = (phase >> 20) as usize;
    let f = (phase & 0xF_FFFF) as f32 * (1.0 / 1_048_576.0);
    t[i] + (t[i + 1] - t[i]) * f
}

pub fn hz(midi: f32) -> f32 {
    440.0 * ((midi - 69.0) / 12.0).exp2()
}

/// The phase a tone of `hertz` gains each sample.
pub fn step(hertz: f32) -> f32 {
    hertz * (TWO32 / SR)
}

/// The phase a slow wave of `hertz` gains each control tick.
pub fn lfo(hertz: f32) -> u32 {
    (hertz * BLOCK as f32 / SR * TWO32) as u32
}

/// The coefficient of a one-pole low-pass at `fc`.
pub fn pole(fc: f32) -> f32 {
    1.0 - (-TAU * fc.min(18_000.0) / SR).exp()
}

/// A per-sample approach that is all but there in `seconds`.
pub fn rate(seconds: f32) -> f32 {
    1.0 - (-3.0 / (seconds * SR)).exp()
}

/// The same for a value moved once a control tick.
pub fn ctl(seconds: f32) -> f32 {
    1.0 - (-3.0 * BLOCK as f32 / (seconds * SR)).exp()
}

/// What a ringing thing keeps each sample to fall 60 dB in `t60` seconds.
pub fn decay(t60: f32) -> f32 {
    (-6.9078 / (t60 * SR)).exp()
}

pub fn pan(p: f32) -> (f32, f32) {
    let a = (p.clamp(-1.0, 1.0) + 1.0) * (PI / 4.0);
    (a.cos(), a.sin())
}

pub fn boxed<const N: usize>() -> Box<[f32; N]> {
    match vec![0.0_f32; N].into_boxed_slice().try_into() {
        Ok(b) => b,
        Err(_) => unreachable!(),
    }
}

#[derive(Clone, Copy)]
pub struct Rng(u64);

impl Rng {
    pub const fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    pub const fn bits(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// In [0, 1).
    pub fn unit(&mut self) -> f32 {
        (self.bits() >> 40) as f32 * (1.0 / 16_777_216.0)
    }

    /// In [-1, 1).
    pub fn signed(&mut self) -> f32 {
        self.unit() * 2.0 - 1.0
    }

    pub fn below(&mut self, n: u32) -> u32 {
        ((self.bits() >> 33) as u32) % n.max(1)
    }

    pub fn chance(&mut self, p: f32) -> bool {
        self.unit() < p
    }
}

/// The trapezoidal state-variable filter.
#[derive(Clone, Copy, Default)]
pub struct Svf {
    k: f32,
    a1: f32,
    a2: f32,
    a3: f32,
    s1: f32,
    s2: f32,
}

impl Svf {
    pub fn at(fc: f32, q: f32) -> Self {
        let mut f = Self::default();
        f.set(fc, q);
        f
    }

    pub fn set(&mut self, fc: f32, q: f32) {
        let g = (PI * (fc / SR).clamp(0.0005, 0.45)).tan();
        self.k = 1.0 / q;
        self.a1 = 1.0 / (1.0 + g * (g + self.k));
        self.a2 = g * self.a1;
        self.a3 = g * self.a2;
    }

    /// The low and the band output, the band with a peak of one.
    #[inline]
    pub fn run(&mut self, x: f32) -> (f32, f32) {
        let v3 = x - self.s2;
        let v1 = self.a1 * self.s1 + self.a2 * v3;
        let v2 = self.s2 + self.a2 * self.s1 + self.a3 * v3;
        self.s1 = 2.0 * v1 - self.s1 + TINY;
        self.s2 = 2.0 * v2 - self.s2;
        (v2, v1 * self.k)
    }

    #[inline]
    pub fn band(&mut self, x: f32) -> f32 {
        self.run(x).1
    }

    #[inline]
    pub fn low(&mut self, x: f32) -> f32 {
        self.run(x).0
    }

    #[inline]
    pub fn high(&mut self, x: f32) -> f32 {
        let (l, b) = self.run(x);
        x - b - l
    }
}

#[inline]
fn blep(t: f32, dt: f32) -> f32 {
    if t < dt {
        let x = t / dt;
        x + x - x * x - 1.0
    } else if t > 1.0 - dt {
        let x = (t - 1.0) / dt;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}

#[inline]
pub fn saw(phase: u32, d: u32) -> f32 {
    let t = phase as f32 * INV32;
    2.0 * t - 1.0 - blep(t, d as f32 * INV32)
}

// ---------------------------------------------------------------------------------------------- strings

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Artic {
    Sustain,
    Tremolo,
    Spiccato,
    Pizz,
}

#[derive(Clone, Copy)]
struct Bow {
    ph: [u32; 2],
    inc: f32,
    want: f32,
    glide: f32,
    det: [f32; 2],
    drift: [u32; 2],
    drift_inc: [u32; 2],
    vib: u32,
    swell: u32,
    swell_inc: u32,
    trem: u32,
    trem_inc: u32,
    lp: [f32; 2],
    a: f32,
    cut: f32,
    env: f32,
    env_to: f32,
    env_rate: f32,
    level: f32,
    level_to: f32,
    amp: f32,
    amp_to: f32,
    acc: f32,
    artic: Artic,
    born: u64,
    decay_at: u64,
    off_at: u64,
    dip: f32,
    pl: f32,
    pr: f32,
}

pub struct Strings {
    v: [Bow; 4],
    /// The cutoff the section asks for, and how bright the world is.
    pub cut: f32,
    pub bright: f32,
    pub attack: f32,
    pub level_rate: f32,
    pub gain: f32,
    ill: f32,
    vib_inc: u32,
    hp: [f32; 2],
    hp_a: f32,
    pres: [Svf; 2],
    line: Box<[f32; 2048]>,
    w: usize,
    tap: [f32; 2],
    tap_to: [f32; 2],
    wob: [u32; 2],
    bow: Svf,
    rng: Rng,
    follow: f32,
    form: [Svf; 3],
    form_g: [f32; 3],
    choir: f32,
    choir_to: f32,
    vowel: f32,
    vowel_to: f32,
}

impl Strings {
    pub fn new(seed: u64) -> Self {
        let mut rng = Rng::new(seed ^ 0x5712);
        let pans = [-0.45, -0.15, 0.15, 0.40];
        let v = std::array::from_fn(|i| {
            let (pl, pr) = pan(pans[i]);
            Bow {
                ph: [rng.bits() as u32, rng.bits() as u32],
                inc: 0.0,
                want: 0.0,
                glide: 0.001,
                det: [1.0; 2],
                drift: [rng.bits() as u32, rng.bits() as u32],
                drift_inc: [lfo(0.1 + 0.2 * rng.unit()), lfo(0.1 + 0.2 * rng.unit())],
                vib: rng.bits() as u32,
                swell: rng.bits() as u32,
                swell_inc: lfo(0.13 + 0.027 * i as f32),
                trem: rng.bits() as u32,
                trem_inc: lfo(5.6 + 0.3 * i as f32),
                lp: [0.0; 2],
                a: 0.2,
                cut: 2000.0,
                env: 0.0,
                env_to: 0.0,
                env_rate: 0.0,
                level: 0.0,
                level_to: 0.0,
                amp: 0.0,
                amp_to: 0.0,
                acc: 1.0,
                artic: Artic::Sustain,
                born: 0,
                decay_at: NEVER,
                off_at: NEVER,
                dip: 1.0,
                pl,
                pr,
            }
        });
        Self {
            v,
            cut: 2600.0,
            bright: 1.0,
            attack: 0.6,
            level_rate: ctl(1.2),
            gain: mix::STRINGS,
            ill: 1.0,
            vib_inc: lfo(5.4),
            hp: [0.0; 2],
            hp_a: pole(120.0),
            pres: [Svf::at(2800.0, 1.2); 2],
            line: boxed(),
            w: 0,
            tap: [617.0, 926.0],
            tap_to: [617.0, 926.0],
            wob: [0, 1 << 30],
            bow: Svf::at(3200.0, 0.8),
            rng,
            follow: 0.0,
            form: [Svf::at(700.0, 5.0), Svf::at(1150.0, 7.0), Svf::at(2700.0, 9.0)],
            form_g: [1.0, 0.56, 0.2],
            choir: 0.0,
            choir_to: 0.0,
            vowel: 0.0,
            vowel_to: 0.0,
        }
    }

    pub fn note(&mut self, voice: usize, midi: u8, artic: Artic, vel: f32, len: u32, now: u64) {
        let attack = self.attack;
        let v = &mut self.v[voice & 3];
        let f = step(hz(f32::from(midi)));
        match artic {
            Artic::Sustain | Artic::Tremolo => {
                if v.env * v.amp < 1.0e-4 || v.want <= 0.0 {
                    v.inc = f;
                }
                let leap = v.want > 0.0 && (f / v.want > 1.13 || v.want / f > 1.13);
                v.glide = rate(if leap { 0.16 } else { 0.08 });
                if leap && v.env > 0.3 {
                    v.dip = 0.7;
                }
                v.want = f;
                v.env_to = 1.0;
                v.env_rate = rate(attack);
                v.decay_at = NEVER;
                v.off_at = NEVER;
                v.acc = 1.0;
            }
            Artic::Spiccato | Artic::Pizz => {
                v.inc = f;
                v.want = f;
                v.env_to = 1.0;
                v.env_rate = rate(0.006);
                v.decay_at = now + 300;
                v.off_at = now + u64::from(len.max(600));
                v.cut = 2700.0;
                v.acc = vel;
            }
        }
        if v.artic != artic || matches!(artic, Artic::Spiccato | Artic::Pizz) {
            v.born = now;
        }
        v.artic = artic;
    }

    pub fn level(&mut self, voice: usize, gain: f32) {
        self.v[voice & 3].level_to = gain;
    }

    pub fn set_choir(&mut self, amount: f32, oo: bool) {
        self.choir_to = amount.clamp(0.0, 1.0);
        self.vowel_to = if oo { 1.0 } else { 0.0 };
    }

    /// A sickness passes over the strings: they dull and come back.
    pub fn dull(&mut self, to: f32) {
        self.ill = to.clamp(0.3, 1.0);
    }

    pub fn control(&mut self, now: u64) {
        let t = table();
        self.ill += (1.0 - self.ill) * 0.0006;
        let vib_cents = 4.0 + if self.choir > 0.3 { 6.0 } else { 0.0 };
        for v in &mut self.v {
            v.level += (v.level_to - v.level) * self.level_rate;
            if now >= v.decay_at {
                let pizz = v.artic == Artic::Pizz;
                v.env_to = if pizz { 0.0 } else { 0.25 };
                v.env_rate = rate(if pizz { 0.18 } else { 0.11 });
                v.decay_at = NEVER;
            }
            if now >= v.off_at {
                v.env_to = 0.0;
                v.env_rate = rate(0.06);
                v.off_at = NEVER;
            }
            if v.env_to == 0.0 && v.env < 1.0e-5 {
                v.env = 0.0;
            }
            for k in 0..2 {
                v.drift[k] = v.drift[k].wrapping_add(v.drift_inc[k]);
            }
            v.vib = v.vib.wrapping_add(self.vib_inc);
            v.swell = v.swell.wrapping_add(v.swell_inc);
            let age = now.saturating_sub(v.born) as f32 / SR;
            let depth = if v.artic == Artic::Sustain { vib_cents * ((age - 0.3) * 3.0).clamp(0.0, 1.0) } else { 0.0 };
            let vb = depth * sin32(t, v.vib);
            v.det[0] = 1.0 + (6.0 + 3.0 * sin32(t, v.drift[0]) + vb) * CENT;
            v.det[1] = 1.0 + (-6.0 + 3.0 * sin32(t, v.drift[1]) + vb) * CENT;
            let swell = 1.0 + 0.115 * sin32(t, v.swell);
            let trem = if v.artic == Artic::Tremolo {
                v.trem = v.trem.wrapping_add(v.trem_inc);
                let s = sin32(t, v.trem);
                0.4 + 0.6 * s * s
            } else {
                1.0
            };
            v.dip += (1.0 - v.dip) * 0.012;
            v.amp_to = v.level * swell * trem * v.dip * v.acc;
            let (want, speed) = match v.artic {
                Artic::Spiccato | Artic::Pizz => (1200.0, 0.025),
                Artic::Tremolo => (self.cut * 1.3 * self.ill, 0.01),
                Artic::Sustain => (self.cut * self.bright * self.ill * (0.6 + 0.4 * v.level.min(1.0)), 0.01),
            };
            v.cut += (want - v.cut) * speed;
            v.a = pole(v.cut);
        }
        for j in 0..2 {
            self.wob[j] = self.wob[j].wrapping_add(lfo([0.31, 0.47][j]));
            self.tap_to[j] = [617.0, 926.0][j] + 110.0 * sin32(t, self.wob[j]);
        }
        self.choir += (self.choir_to - self.choir) * 0.004;
        self.vowel += (self.vowel_to - self.vowel) * 0.004;
        if self.choir > 0.001 {
            let o = self.vowel;
            self.form[0].set(700.0 - 370.0 * o, 5.0);
            self.form[1].set(1150.0 - 350.0 * o, 7.0);
            self.form[2].set(2700.0 - 200.0 * o, 9.0);
            self.form_g = [1.0, 0.56 - 0.2 * o, 0.2 - 0.12 * o];
        }
    }

    pub fn render(&mut self, n: usize, l: &mut Buf, r: &mut Buf, s: &mut Buf, send: f32) {
        let (mut tl, mut tr) = ([0.0_f32; BLOCK], [0.0_f32; BLOCK]);
        for v in &mut self.v {
            if v.env == 0.0 && v.env_to == 0.0 {
                continue;
            }
            for i in 0..n {
                v.inc += (v.want - v.inc) * v.glide;
                v.env += (v.env_to - v.env) * v.env_rate;
                v.amp += (v.amp_to - v.amp) * 0.004;
                let d0 = (v.inc * v.det[0]) as u32;
                let d1 = (v.inc * v.det[1]) as u32;
                v.ph[0] = v.ph[0].wrapping_add(d0);
                v.ph[1] = v.ph[1].wrapping_add(d1);
                let x = saw(v.ph[0], d0) + saw(v.ph[1], d1);
                v.lp[0] += v.a * (x - v.lp[0]);
                v.lp[1] += v.a * (v.lp[0] - v.lp[1]);
                let y = v.lp[1] * v.env * v.amp;
                tl[i] += y * v.pl;
                tr[i] += y * v.pr;
            }
        }
        let choir = self.choir;
        let g = self.gain;
        for i in 0..n {
            let (mut a, mut b) = (tl[i], tr[i]);
            self.hp[0] += self.hp_a * (a - self.hp[0]) + TINY;
            self.hp[1] += self.hp_a * (b - self.hp[1]) + TINY;
            a -= self.hp[0];
            b -= self.hp[1];
            a += 0.58 * self.pres[0].band(a);
            b += 0.58 * self.pres[1].band(b);
            let m = 0.5 * (a + b);
            self.follow += (m.abs() - self.follow) * 0.002;
            let air = self.bow.band(self.rng.signed()) * self.follow * 0.17;
            self.line[self.w] = m;
            let mut wet = [0.0_f32; 2];
            for j in 0..2 {
                self.tap[j] += (self.tap_to[j] - self.tap[j]) * 0.001;
                let d = self.tap[j];
                let whole = d as usize;
                let i0 = (self.w + 2048 - whole) & 2047;
                let i1 = (i0 + 2047) & 2047;
                wet[j] = self.line[i0] + (self.line[i1] - self.line[i0]) * (d - whole as f32);
            }
            self.w = (self.w + 1) & 2047;
            a = a * 0.8 + wet[0] * 0.35 + air;
            b = b * 0.8 + wet[1] * 0.35 + air;
            if choir > 0.001 {
                let f = self.form[0].band(m) * self.form_g[0] + self.form[1].band(m) * self.form_g[1] + self.form[2].band(m) * self.form_g[2];
                let keep = 1.0 - 0.45 * choir;
                a = a * keep + f * choir * 1.6;
                b = b * keep + f * choir * 1.6;
            }
            l[i] += a * g;
            r[i] += b * g;
            s[i] += (a + b) * 0.5 * g * (send + 0.25 * choir);
        }
    }
}

// ------------------------------------------------------------------------------------------------- bass

pub struct Bass {
    ph: u32,
    inc: f32,
    want: f32,
    env: f32,
    env_to: f32,
    rate: f32,
    amp: f32,
    amp_to: f32,
    off_at: u64,
    decay_at: u64,
}

impl Bass {
    pub const fn new() -> Self {
        Self { ph: 0, inc: 0.0, want: 0.0, env: 0.0, env_to: 0.0, rate: 0.0, amp: 0.0, amp_to: 0.0, off_at: NEVER, decay_at: NEVER }
    }

    pub fn note(&mut self, midi: u8, amp: f32, len: u32, pizz: bool, now: u64) {
        let f = step(hz(f32::from(midi)));
        if self.env < 0.02 {
            self.inc = f;
        }
        self.want = f;
        self.amp_to = amp;
        self.env_to = 1.0;
        if pizz {
            self.rate = rate(0.008);
            self.decay_at = now + 400;
            self.off_at = NEVER;
        } else {
            self.rate = rate(0.12);
            self.decay_at = NEVER;
            self.off_at = now + u64::from(len);
        }
    }

    pub fn release(&mut self, now: u64) {
        self.off_at = self.off_at.min(now);
    }

    pub fn control(&mut self, now: u64) {
        if now >= self.decay_at {
            self.env_to = 0.0;
            self.rate = rate(0.35);
            self.decay_at = NEVER;
        }
        if now >= self.off_at {
            self.env_to = 0.0;
            self.rate = rate(0.4);
            self.off_at = NEVER;
        }
        if self.env_to == 0.0 && self.env < 1.0e-5 {
            self.env = 0.0;
        }
    }

    pub fn render(&mut self, n: usize, l: &mut Buf, r: &mut Buf, s: &mut Buf, send: f32) {
        if self.env == 0.0 && self.env_to == 0.0 {
            return;
        }
        let t = table();
        for i in 0..n {
            self.inc += (self.want - self.inc) * 0.002;
            self.env += (self.env_to - self.env) * self.rate;
            self.amp += (self.amp_to - self.amp) * 0.004;
            self.ph = self.ph.wrapping_add(self.inc as u32);
            let y = sin32(t, self.ph) + 0.4 * sin32(t, self.ph.wrapping_mul(2)) + 0.2 * sin32(t, self.ph.wrapping_mul(3));
            let o = y * self.env * self.amp * 0.7;
            l[i] += o;
            r[i] += o;
            s[i] += o * send;
        }
    }
}

// ------------------------------------------------------------------------------------------------- harp

#[derive(Clone, Copy)]
pub struct Pluck {
    pub midi: u8,
    pub vel: f32,
    pub bright: f32,
    pub pan: f32,
    pub harmonic: bool,
    pub send: f32,
}

struct Wire {
    line: Box<[f32; 1024]>,
    w: usize,
    n: usize,
    c: f32,
    apx: f32,
    apy: f32,
    prev: f32,
    hb: f32,
    g: f32,
    level: f32,
    on: bool,
    rise: f32,
    fade: u16,
    pending: Option<Pluck>,
    pl: f32,
    pr: f32,
    send: f32,
    rng: Rng,
}

impl Wire {
    fn start(&mut self, p: Pluck) {
        let note = f32::from(p.midi) + if p.harmonic { 12.0 } else { 0.0 };
        let f = hz(note);
        let b = if p.harmonic { 0.3 } else { 0.9 - 0.6 * ((note - 36.0) / 55.0).clamp(0.0, 1.0) };
        self.hb = b * 0.5;
        let total = (SR / f - self.hb).clamp(4.0, 1000.0);
        let whole = (total - 0.5).floor();
        let d = total - whole;
        self.n = whole as usize;
        self.c = (1.0 - d) / (1.0 + d);
        let t60 = 5.0 - 3.4 * ((note - 40.0) / 50.0).clamp(0.0, 1.0);
        self.g = (-6.9078 / (f * t60)).exp();
        self.line.fill(0.0);
        let n = self.n;
        // The string as the finger leaves it: a bent line, the edge the finger gave it, and a little of the
        // finger's own roughness; the harder it is plucked, the sharper the edge.
        let a = pole(3000.0 + 6500.0 * p.bright.clamp(0.0, 1.0));
        let at = if p.harmonic { 0.5 } else { 0.21 };
        let (mut z, mut zz) = (0.0, 0.0);
        let mut tmp = [0.0_f32; 1024];
        for pass in 0..2 {
            for (i, v) in tmp.iter_mut().take(n).enumerate() {
                let x = i as f32 / n as f32;
                let (bent, edge) = if x < at { (x / at, 1.0) } else { ((1.0 - x) / (1.0 - at), -at / (1.0 - at)) };
                z += a * (edge + 0.25 * self.rng.signed() - z);
                zz += a * (z - zz);
                if pass == 1 {
                    *v = (bent - 0.5) + 0.55 * zz;
                }
            }
        }
        let mean = tmp[..n].iter().sum::<f32>() / n as f32;
        let peak = tmp[..n].iter().fold(1.0e-6_f32, |m, v| m.max((v - mean).abs()));
        let scale = p.vel * if p.harmonic { 0.7 } else { 1.0 } / peak;
        for (i, v) in tmp[..n].iter().enumerate() {
            self.line[(self.w + 1024 - n + i) & 1023] = (v - mean) * scale;
        }
        self.rise = 0.0;
        // The filters of the loop start where the string is, or its first time round begins with a jump.
        let last = (tmp[n - 1] - mean) * scale;
        self.apx = last;
        self.apy = last;
        self.prev = last;
        self.level = p.vel.max(0.01);
        self.on = true;
        self.fade = 0;
        (self.pl, self.pr) = pan(p.pan);
        self.send = p.send;
    }

    fn rest(&mut self) {
        self.on = false;
        self.line.fill(0.0);
        self.apx = 0.0;
        self.apy = 0.0;
        self.prev = 0.0;
    }

    fn render(&mut self, n: usize, l: &mut Buf, r: &mut Buf, s: &mut Buf) {
        if !self.on {
            return;
        }
        for i in 0..n {
            let y = self.line[(self.w + 1024 - self.n) & 1023];
            let f = y + self.hb * (self.prev - y);
            self.prev = y;
            let a = self.c * f + self.apx - self.c * self.apy;
            self.apx = f;
            self.apy = a;
            self.line[self.w] = a * self.g + TINY;
            self.w = (self.w + 1) & 1023;
            let ay = y.abs();
            self.level = if ay > self.level { ay } else { self.level * 0.9997 };
            self.rise = (self.rise + 0.016).min(1.0);
            let mut o = y * self.rise;
            if self.fade > 0 {
                o *= f32::from(self.fade) / 220.0;
                self.fade -= 1;
                if self.fade == 0 {
                    match self.pending.take() {
                        Some(p) => self.start(p),
                        None => {
                            self.rest();
                            l[i] += o * self.pl;
                            r[i] += o * self.pr;
                            s[i] += o * self.send;
                            return;
                        }
                    }
                }
            }
            l[i] += o * self.pl;
            r[i] += o * self.pr;
            s[i] += o * self.send;
        }
    }
}

pub struct Harp {
    s: [Wire; 8],
}

impl Harp {
    pub fn new(seed: u64) -> Self {
        Self {
            s: std::array::from_fn(|i| Wire {
                line: boxed(),
                w: 0,
                n: 100,
                c: 0.0,
                apx: 0.0,
                apy: 0.0,
                prev: 0.0,
                hb: 0.2,
                g: 0.99,
                level: 0.0,
                on: false,
                rise: 1.0,
                fade: 0,
                pending: None,
                pl: 0.7,
                pr: 0.7,
                send: 0.3,
                rng: Rng::new(seed ^ (0x4A00 + i as u64)),
            }),
        }
    }

    pub fn pluck(&mut self, p: Pluck) {
        if let Some(free) = self.s.iter_mut().find(|w| !w.on) {
            free.start(p);
            return;
        }
        let mut best = 8;
        let mut least = f32::MAX;
        for (i, w) in self.s.iter().enumerate() {
            if w.fade == 0 && w.pending.is_none() && w.level < least {
                least = w.level;
                best = i;
            }
        }
        if best < 8 {
            self.s[best].fade = 220;
            self.s[best].pending = Some(p);
        }
    }

    /// Let every string go: a hand laid on the harp.
    pub fn damp(&mut self) {
        for w in &mut self.s {
            if w.on && w.fade == 0 {
                w.fade = 220;
            }
        }
    }

    pub fn control(&mut self) {
        for w in &mut self.s {
            if w.on && w.level < 1.5e-4 && w.fade == 0 {
                w.rest();
            }
        }
    }

    pub fn render(&mut self, n: usize, l: &mut Buf, r: &mut Buf, s: &mut Buf) {
        for w in &mut self.s {
            w.render(n, l, r, s);
        }
    }
}

// ----------------------------------------------------------------------------------------------- struck

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    Piano,
    Celesta,
    Glock,
    Timpani,
    TamTam,
    Kalimba,
    MusicBox,
    Tongue,
}

#[derive(Clone, Copy)]
pub struct Hit {
    pub preset: Preset,
    pub midi: u8,
    pub vel: f32,
    pub gain: f32,
    pub pan: f32,
    pub len: u32,
    pub send: f32,
}

#[derive(Clone, Copy, Default)]
struct Mode {
    c2: f32,
    r: f32,
    a1: f32,
    a2: f32,
    y1: f32,
    y2: f32,
}

#[derive(Clone, Copy)]
struct Modal {
    preset: Preset,
    /// The softness of the hammer: the blow comes in over a millisecond or three, not at once.
    rise: f32,
    rise_by: f32,
    m: [Mode; 6],
    n: usize,
    on: bool,
    born: u64,
    end_at: u64,
    damp_at: u64,
    t60: f32,
    amp0: f32,
    pl: f32,
    pr: f32,
    send: f32,
    burst: u32,
    inv_len: f32,
    bp: Svf,
    thump: f32,
    fade: u16,
    pending: Option<Hit>,
    rng: Rng,
}

impl Modal {
    fn strength(&self, now: u64) -> f32 {
        if !self.on {
            return 0.0;
        }
        self.amp0 * (-6.9078 * now.saturating_sub(self.born) as f32 / (self.t60 * SR)).exp()
    }

    fn start(&mut self, h: Hit, now: u64) {
        let note = f32::from(h.midi);
        let f = hz(note);
        let vel = h.vel.clamp(0.05, 1.4);
        let mut list = [(0.0_f32, 0.0_f32, 0.0_f32); 6];
        let mut count = 0;
        let (mut burst, mut thump, mut bf) = (0.0_f32, 0.0_f32, 350.0_f32);
        let mut base = f;
        match h.preset {
            Preset::Piano => {
                let top = ((7000.0 / f) as usize).clamp(1, 5);
                let t = 6.0 * (-(note - 48.0) / 24.0).exp2();
                for k in 1..=top {
                    let n = k as f32;
                    list[count] = (n * (1.0 + 0.0004 * n * n).sqrt(), n.powf(-1.4) * vel.min(1.0).powf(0.35 * (n - 1.0)), t / (1.0 + 0.35 * (n - 1.0)));
                    count += 1;
                }
                list[count] = (1.0007, 0.5, t);
                count += 1;
                burst = 0.012;
                thump = 0.25;
            }
            Preset::Celesta => {
                let t = (2.2 * (880.0 / f).sqrt()).clamp(0.6, 3.0);
                list[..4].copy_from_slice(&[(1.0, 1.0, t), (2.0, 0.25, t / 2.0), (4.0, 0.10, t / 4.0), (6.3, 0.08, 0.08)]);
                count = 4;
            }
            Preset::Glock => {
                list[..4].copy_from_slice(&[(1.0, 1.0, 3.0), (2.756, 0.35, 1.6), (5.404, 0.18, 0.7), (8.933, 0.06, 0.3)]);
                count = 4;
            }
            Preset::Timpani => {
                list[..4].copy_from_slice(&[(1.0, 1.0, 1.6), (1.5, 0.63, 1.2), (1.98, 0.35, 0.8), (2.44, 0.2, 0.5)]);
                count = 4;
                burst = 0.012;
                thump = 0.3;
                bf = 300.0;
            }
            Preset::TamTam => {
                base = 90.0;
                list.copy_from_slice(&[(1.0, 1.0, 5.0), (1.48, 0.8, 4.5), (2.19, 0.7, 4.0), (2.83, 0.5, 3.5), (3.67, 0.4, 3.0), (4.51, 0.3, 2.5)]);
                count = 6;
                burst = 0.2;
                thump = 0.5;
                bf = 900.0;
            }
            Preset::Kalimba => {
                list[..4].copy_from_slice(&[(1.0, 1.0, 1.4), (2.0, 0.12, 0.6), (6.27, 0.25, 0.09), (17.5, 0.10, 0.03)]);
                count = 4;
            }
            Preset::MusicBox => {
                list[..4].copy_from_slice(&[(1.0, 1.0, 2.5), (2.005, 0.18, 1.3), (4.02, 0.10, 0.7), (6.27, 0.14, 0.25)]);
                count = 4;
            }
            Preset::Tongue => {
                list[..3].copy_from_slice(&[(1.0, 1.0, 3.0), (2.0, 0.4, 2.0), (3.01, 0.2, 1.0)]);
                count = 3;
            }
        }
        let total: f32 = list[..count].iter().map(|m| m.1).sum();
        let amp = vel * h.gain / total.max(0.1);
        self.n = 0;
        let mut longest = 0.05_f32;
        for &(ratio, gain, t60) in &list[..count] {
            let fm = base * ratio;
            if fm > 12_000.0 {
                continue;
            }
            let w = TAU * fm / SR;
            let r = decay(t60);
            self.m[self.n] = Mode { c2: 2.0 * w.cos(), r, a1: r * 2.0 * w.cos(), a2: r * r, y1: 0.0, y2: -amp * gain * w.sin() / r };
            self.n += 1;
            longest = longest.max(t60);
        }
        self.preset = h.preset;
        self.rise = 0.0;
        self.rise_by = if h.preset == Preset::Piano { 0.008 } else { 0.025 };
        self.on = true;
        self.born = now;
        self.t60 = list[0].2;
        self.amp0 = amp;
        self.end_at = now + (1.2 * longest * SR) as u64;
        self.damp_at = if h.preset == Preset::Piano { now + u64::from(h.len) } else { NEVER };
        (self.pl, self.pr) = pan(h.pan);
        self.send = h.send;
        self.burst = (burst * SR) as u32;
        self.inv_len = 1.0 / (burst * SR).max(1.0);
        self.bp = Svf::at(bf, 0.9);
        self.thump = thump * amp;
        self.fade = 0;
    }

    fn render(&mut self, n: usize, l: &mut Buf, r: &mut Buf, s: &mut Buf, now: u64) {
        if !self.on {
            return;
        }
        let mut tmp = [0.0_f32; BLOCK];
        let mut done = 0;
        while done < n {
            // Up to the end of a fade, where a waiting note takes the bars over.
            let run = if self.fade > 0 { (n - done).min(usize::from(self.fade)) } else { n - done };
            for m in &mut self.m[..self.n] {
                for v in &mut tmp[done..done + run] {
                    let y = m.a1 * m.y1 - m.a2 * m.y2 + TINY;
                    m.y2 = m.y1;
                    m.y1 = y;
                    *v += y;
                }
            }
            for v in &mut tmp[done..done + run] {
                self.rise = (self.rise + self.rise_by).min(1.0);
                *v *= self.rise;
                if self.burst > 0 {
                    let w = self.burst as f32 * self.inv_len;
                    *v += self.bp.band(self.rng.signed() * 4.0 * w * (1.0 - w)) * self.thump;
                    self.burst -= 1;
                }
                if self.fade > 0 {
                    *v *= f32::from(self.fade) / 220.0;
                    self.fade -= 1;
                }
            }
            done += run;
            if self.fade == 0
                && let Some(h) = self.pending.take()
            {
                self.start(h, now + done as u64);
            }
        }
        for i in 0..n {
            l[i] += tmp[i] * self.pl;
            r[i] += tmp[i] * self.pr;
            s[i] += tmp[i] * self.send;
        }
    }
}

pub struct Struck {
    v: [Modal; 10],
}

impl Struck {
    pub fn new(seed: u64) -> Self {
        Self {
            v: std::array::from_fn(|i| Modal {
                preset: Preset::Piano,
                rise: 1.0,
                rise_by: 0.02,
                m: [Mode::default(); 6],
                n: 0,
                on: false,
                born: 0,
                end_at: NEVER,
                damp_at: NEVER,
                t60: 1.0,
                amp0: 0.0,
                pl: 0.7,
                pr: 0.7,
                send: 0.3,
                burst: 0,
                inv_len: 1.0,
                bp: Svf::at(350.0, 0.9),
                thump: 0.0,
                fade: 0,
                pending: None,
                rng: Rng::new(seed ^ (0x7B00 + i as u64)),
            }),
        }
    }

    pub fn hit(&mut self, h: Hit, now: u64) {
        // A roll of the timpani keeps to three voices, so that it never silences the bells.
        let rolls = h.preset == Preset::Timpani && self.v.iter().filter(|v| v.on && v.preset == Preset::Timpani).count() >= 3;
        if !rolls && let Some(free) = self.v.iter_mut().find(|v| !v.on) {
            free.start(h, now);
            return;
        }
        let mut best = 10;
        let mut least = f32::MAX;
        for (i, v) in self.v.iter().enumerate() {
            let s = v.strength(now);
            if v.fade == 0 && v.pending.is_none() && s < least && (!rolls || v.preset == Preset::Timpani) {
                least = s;
                best = i;
            }
        }
        if best < 10 {
            self.v[best].fade = 220;
            self.v[best].pending = Some(h);
        }
    }

    pub fn control(&mut self, now: u64) {
        for v in &mut self.v {
            if !v.on {
                continue;
            }
            if now >= v.damp_at {
                let d = decay(0.18);
                for m in &mut v.m[..v.n] {
                    m.r *= d;
                    m.a1 = m.r * m.c2;
                    m.a2 = m.r * m.r;
                }
                v.damp_at = NEVER;
                v.end_at = v.end_at.min(now + (0.3 * SR) as u64);
                v.t60 = 0.18;
            }
            if now >= v.end_at && v.fade == 0 && v.pending.is_none() {
                v.on = false;
                v.m = [Mode::default(); 6];
                v.n = 0;
            }
        }
    }

    pub fn render(&mut self, n: usize, l: &mut Buf, r: &mut Buf, s: &mut Buf, now: u64) {
        for v in &mut self.v {
            v.render(n, l, r, s, now);
        }
    }
}

// ------------------------------------------------------------------------------------------------- lead

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reed {
    Flute,
    Clarinet,
    CorAnglais,
    Cello,
    Glass,
}

#[derive(Clone, Copy)]
pub struct Tone {
    pub reed: Reed,
    pub midi: u8,
    pub amp: f32,
    pub len: u32,
    pub slur: bool,
    pub pan: f32,
    pub send: f32,
}

#[derive(Clone, Copy)]
struct Wind {
    ph: u32,
    inc: f32,
    want: f32,
    glide: f32,
    pm: f32,
    pg: [f32; 6],
    hn: [u32; 6],
    np: usize,
    osc: u8,
    f1: Svf,
    f2: Svf,
    g1: f32,
    g2: f32,
    g3: f32,
    low1: f32,
    lp: f32,
    lpa: f32,
    nf: Svf,
    ng: f32,
    chiff: f32,
    env: f32,
    env_to: f32,
    rate: f32,
    release: f32,
    amp: f32,
    amp_to: f32,
    amp_now: f32,
    reed: Reed,
    on: bool,
    born: u64,
    off_at: u64,
    pending: Option<Tone>,
    dip: f32,
    vib: u32,
    vib_inc: u32,
    vib_depth: f32,
    vib_from: f32,
    scoop: f32,
    wob: u32,
    pl: f32,
    pr: f32,
    send: f32,
    rng: Rng,
}

impl Wind {
    fn start(&mut self, t: Tone, now: u64) {
        let note = f32::from(t.midi);
        let f = hz(note);
        self.reed = t.reed;
        self.pg = [0.0; 6];
        self.hn = [1; 6];
        self.np = 0;
        self.osc = 0;
        self.ng = 0.0;
        self.scoop = 0.0;
        self.vib_depth = 0.0;
        self.vib_from = 0.3;
        self.low1 = 0.0;
        match t.reed {
            Reed::Flute => {
                self.pg[..4].copy_from_slice(&[1.0, if note > 84.0 { 0.16 } else { 0.28 }, 0.14, 0.07]);
                self.hn[..4].copy_from_slice(&[1, 2, 3, 4]);
                self.np = 4;
                self.nf = Svf::at((2.2 * f).clamp(1500.0, 5000.0), 1.5);
                self.ng = 0.3;
                self.vib_inc = lfo(5.0);
                self.vib_depth = 9.0;
                self.vib_from = 0.25;
                self.scoop = 15.0;
                self.rate = rate(0.07);
                self.release = rate(0.18);
            }
            Reed::Clarinet => {
                self.pg.copy_from_slice(&[1.0, 0.04, 0.45, 0.22, 0.1, 0.05]);
                self.hn.copy_from_slice(&[1, 2, 3, 5, 7, 9]);
                self.np = 6;
                self.nf = Svf::at(2500.0, 1.0);
                self.ng = 0.1;
                self.rate = rate(0.05);
                self.release = rate(0.15);
            }
            Reed::CorAnglais => {
                self.osc = 1;
                self.f1 = Svf::at(950.0, 4.0);
                self.f2 = Svf::at(2400.0, 5.0);
                self.g1 = 1.0;
                self.g2 = 0.4;
                self.g3 = 0.25;
                self.lpa = pole(900.0);
                self.nf = Svf::at(3000.0, 1.0);
                self.ng = 0.03;
                self.vib_inc = lfo(4.6);
                self.vib_depth = 8.0;
                self.rate = rate(0.055);
                self.release = rate(0.16);
            }
            Reed::Cello => {
                self.osc = 2;
                self.f1 = Svf::at(1600.0, 0.9);
                self.f2 = Svf::at(280.0, 1.0);
                self.low1 = 1.0;
                self.g1 = 0.0;
                self.g2 = 0.6;
                self.g3 = 0.0;
                self.lpa = pole(900.0);
                self.nf = Svf::at(3200.0, 0.8);
                self.ng = 0.06;
                self.vib_inc = lfo(5.5);
                self.vib_depth = 12.0;
                self.rate = rate(0.12);
                self.release = rate(0.3);
            }
            Reed::Glass => {
                self.pg[..2].copy_from_slice(&[1.0, 0.08]);
                self.hn[..2].copy_from_slice(&[1, 3]);
                self.np = 2;
                self.rate = rate(0.5);
                self.release = rate(0.6);
            }
        }
        let fresh = step(f);
        self.inc = fresh;
        self.want = fresh;
        self.glide = rate(0.03);
        self.env_to = 1.0;
        self.amp_to = t.amp;
        if !self.on {
            self.amp = t.amp;
            self.amp_now = t.amp;
        }
        self.born = now;
        self.off_at = now + u64::from(t.len);
        self.on = true;
        self.chiff = 1.0;
        self.dip = 1.0;
        (self.pl, self.pr) = pan(t.pan);
        self.send = t.send;
    }

    fn note(&mut self, t: Tone, now: u64) {
        if self.on && self.env > 0.02 {
            if t.slur && self.reed == t.reed && self.pending.is_none() && self.env_to > 0.0 {
                self.want = step(hz(f32::from(t.midi)));
                self.glide = rate(if t.reed == Reed::Cello { 0.06 } else { 0.03 });
                self.dip = 0.8;
                self.amp_to = t.amp;
                self.off_at = now + u64::from(t.len);
                return;
            }
            self.pending = Some(t);
            self.env_to = 0.0;
            self.rate = rate(0.006);
            return;
        }
        self.pending = None;
        self.start(t, now);
    }

    fn control(&mut self, now: u64, duck: f32, t: &[f32; TABLE + 1]) {
        if !self.on {
            return;
        }
        if self.env < 0.004
            && let Some(p) = self.pending.take()
        {
            self.start(p, now);
        }
        if now >= self.off_at && self.pending.is_none() {
            self.env_to = 0.0;
            self.rate = self.release;
            self.off_at = NEVER;
        }
        if self.env_to == 0.0 && self.env < 1.0e-4 && self.pending.is_none() {
            self.on = false;
            self.env = 0.0;
            self.f1 = Svf::default();
            self.f2 = Svf::default();
            self.nf = Svf::default();
            self.lp = 0.0;
            return;
        }
        let age = now.saturating_sub(self.born) as f32 / SR;
        self.vib = self.vib.wrapping_add(self.vib_inc);
        self.wob = self.wob.wrapping_add(lfo(4.0));
        let depth = self.vib_depth * ((age - self.vib_from) * 2.8).clamp(0.0, 1.0);
        self.scoop *= 0.96;
        self.pm = 1.0 + (depth * sin32(t, self.vib) - self.scoop) * CENT;
        self.chiff *= 0.97;
        self.dip += (1.0 - self.dip) * 0.02;
        let wobble = if self.reed == Reed::Glass { 1.0 + 0.1 * sin32(t, self.wob) } else { 1.0 };
        self.amp_now = self.amp_to * self.dip * duck * wobble;
    }

    fn render(&mut self, n: usize, l: &mut Buf, r: &mut Buf, s: &mut Buf, t: &[f32; TABLE + 1]) {
        if !self.on {
            return;
        }
        for i in 0..n {
            self.inc += (self.want - self.inc) * self.glide;
            let d = (self.inc * self.pm) as u32;
            self.ph = self.ph.wrapping_add(d);
            let mut y = 0.0;
            for k in 0..self.np {
                y += self.pg[k] * sin32(t, self.ph.wrapping_mul(self.hn[k]));
            }
            if self.osc != 0 {
                let mut x = saw(self.ph, d);
                if self.osc == 1 {
                    x -= saw(self.ph.wrapping_add(773_094_113), d);
                }
                self.lp += self.lpa * (x - self.lp) + TINY;
                let (low, band) = self.f1.run(x);
                y += low * self.low1 + band * self.g1 + self.f2.band(x) * self.g2 + self.lp * self.g3;
            }
            if self.ng > 0.0 {
                y += self.nf.band(self.rng.signed()) * self.ng * (1.0 + 3.0 * self.chiff);
            }
            self.env += (self.env_to - self.env) * self.rate;
            self.amp += (self.amp_now - self.amp) * 0.003;
            let o = y * self.env * self.amp;
            l[i] += o * self.pl;
            r[i] += o * self.pr;
            s[i] += o * self.send;
        }
    }
}

pub struct Lead {
    v: [Wind; 2],
    duck: f32,
    duck_to: f32,
    duck_until: u64,
}

impl Lead {
    pub fn new(seed: u64) -> Self {
        Self {
            v: std::array::from_fn(|i| Wind {
                ph: 0,
                inc: 0.0,
                want: 0.0,
                glide: 0.001,
                pm: 1.0,
                pg: [0.0; 6],
                hn: [1; 6],
                np: 0,
                osc: 0,
                f1: Svf::default(),
                f2: Svf::default(),
                g1: 0.0,
                g2: 0.0,
                g3: 0.0,
                low1: 0.0,
                lp: 0.0,
                lpa: 0.1,
                nf: Svf::default(),
                ng: 0.0,
                chiff: 0.0,
                env: 0.0,
                env_to: 0.0,
                rate: 0.0,
                release: 0.001,
                amp: 0.0,
                amp_to: 0.0,
                amp_now: 0.0,
                reed: Reed::Flute,
                on: false,
                born: 0,
                off_at: NEVER,
                pending: None,
                dip: 1.0,
                vib: 0,
                vib_inc: lfo(5.0),
                vib_depth: 0.0,
                vib_from: 0.3,
                scoop: 0.0,
                wob: 0,
                pl: 0.7,
                pr: 0.7,
                send: 0.3,
                rng: Rng::new(seed ^ (0x1EAD + i as u64)),
            }),
            duck: 1.0,
            duck_to: 1.0,
            duck_until: 0,
        }
    }

    pub fn note(&mut self, voice: usize, t: Tone, now: u64) {
        self.v[voice & 1].note(t, now);
    }

    pub fn off(&mut self, voice: usize, now: u64) {
        let v = &mut self.v[voice & 1];
        v.pending = None;
        v.off_at = v.off_at.min(now);
    }

    /// The lead steps back for a moment, for something that has just happened.
    pub fn step_back(&mut self, now: u64) {
        self.duck_to = 0.7;
        self.duck_until = now + (0.4 * SR) as u64;
    }

    pub fn control(&mut self, now: u64) {
        if now >= self.duck_until {
            self.duck_to = 1.0;
        }
        self.duck += (self.duck_to - self.duck) * if self.duck_to < self.duck { 0.2 } else { 0.006 };
        let t = table();
        let duck = self.duck;
        for v in &mut self.v {
            v.control(now, duck, t);
        }
    }

    pub fn render(&mut self, n: usize, l: &mut Buf, r: &mut Buf, s: &mut Buf) {
        let t = table();
        for v in &mut self.v {
            v.render(n, l, r, s, t);
        }
    }
}

// ------------------------------------------------------------------------------------------------ horns

#[derive(Clone, Copy)]
pub struct Call {
    pub midi: u8,
    /// How hard it is blown, 0.3 soft to 1.2 with all the breath there is.
    pub blow: f32,
    pub amp: f32,
    pub len: u32,
    pub brass: bool,
    pub pan: f32,
    pub send: f32,
}

#[derive(Clone, Copy)]
struct Fm {
    cph: u32,
    mph: u32,
    inc: f32,
    pm: f32,
    idx: f32,
    idx_to: f32,
    cube: f32,
    lp: f32,
    lpa: f32,
    env: f32,
    env_to: f32,
    rate: f32,
    amp: f32,
    amp_to: f32,
    on: bool,
    born: u64,
    off_at: u64,
    pending: Option<Call>,
    scoop: f32,
    pl: f32,
    pr: f32,
    send: f32,
}

impl Fm {
    fn start(&mut self, c: Call, now: u64) {
        self.inc = step(hz(f32::from(c.midi)));
        let b = c.blow;
        let mut idx = if b < 0.75 { 0.4 + (b - 0.4).max(0.0) * 2.3 } else { 1.2 + (b - 0.75).min(0.4) * 3.7 };
        if c.brass {
            idx = (idx * 1.6).min(4.0);
        }
        self.idx_to = idx;
        self.idx = idx * if b > 0.8 { 1.3 } else { 1.0 };
        self.cube = if c.brass { 1.0 / 3.0 } else { 0.0 };
        self.lpa = pole(1200.0 + 1600.0 * b.clamp(0.0, 1.0));
        self.env_to = 1.0;
        self.rate = rate(if b > 0.8 { 0.025 } else { 0.07 });
        self.amp_to = c.amp;
        if !self.on {
            self.amp = c.amp;
        }
        self.on = true;
        self.born = now;
        self.off_at = now + u64::from(c.len);
        self.scoop = 15.0;
        (self.pl, self.pr) = pan(c.pan);
        self.send = c.send;
    }

    fn note(&mut self, c: Call, now: u64) {
        if self.on && self.env > 0.02 {
            self.pending = Some(c);
            self.env_to = 0.0;
            self.rate = rate(0.008);
            return;
        }
        self.pending = None;
        self.start(c, now);
    }

    fn control(&mut self, now: u64) {
        if !self.on {
            return;
        }
        if self.env < 0.004
            && let Some(p) = self.pending.take()
        {
            self.start(p, now);
        }
        if now >= self.off_at && self.pending.is_none() {
            self.env_to = 0.0;
            self.rate = rate(0.25);
            self.off_at = NEVER;
        }
        if self.env_to == 0.0 && self.env < 1.0e-4 && self.pending.is_none() {
            self.on = false;
            self.env = 0.0;
            self.lp = 0.0;
            return;
        }
        self.scoop *= 0.975;
        self.pm = 1.0 - self.scoop * CENT;
    }

    fn render(&mut self, n: usize, l: &mut Buf, r: &mut Buf, s: &mut Buf, t: &[f32; TABLE + 1]) {
        if !self.on {
            return;
        }
        for i in 0..n {
            let d = (self.inc * self.pm) as u32;
            self.cph = self.cph.wrapping_add(d);
            self.mph = self.mph.wrapping_add(d);
            self.idx += (self.idx_to - self.idx) * 0.0006;
            let m = sin32(t, self.mph) * self.idx;
            let y = sin32(t, self.cph.wrapping_add((m * (TWO32 / TAU)) as i64 as u32));
            let y = y - y * y * y * self.cube;
            self.lp += self.lpa * (y - self.lp) + TINY;
            self.env += (self.env_to - self.env) * self.rate;
            self.amp += (self.amp_to - self.amp) * 0.003;
            let o = self.lp * self.env * self.amp;
            l[i] += o * self.pl;
            r[i] += o * self.pr;
            s[i] += o * self.send;
        }
    }
}

pub struct Horns {
    v: [Fm; 3],
}

impl Horns {
    pub fn new() -> Self {
        Self {
            v: [Fm {
                cph: 0,
                mph: 0,
                inc: 0.0,
                pm: 1.0,
                idx: 0.4,
                idx_to: 0.4,
                cube: 0.0,
                lp: 0.0,
                lpa: 0.2,
                env: 0.0,
                env_to: 0.0,
                rate: 0.0,
                amp: 0.0,
                amp_to: 0.0,
                on: false,
                born: 0,
                off_at: NEVER,
                pending: None,
                scoop: 0.0,
                pl: 0.7,
                pr: 0.7,
                send: 0.3,
            }; 3],
        }
    }

    pub fn note(&mut self, voice: usize, c: Call, now: u64) {
        self.v[voice % 3].note(c, now);
    }

    pub fn release(&mut self, now: u64) {
        for v in &mut self.v {
            v.pending = None;
            v.off_at = v.off_at.min(now);
        }
    }

    pub fn control(&mut self, now: u64) {
        for v in &mut self.v {
            v.control(now);
        }
    }

    pub fn render(&mut self, n: usize, l: &mut Buf, r: &mut Buf, s: &mut Buf) {
        let t = table();
        for v in &mut self.v {
            v.render(n, l, r, s, t);
        }
    }
}

// ------------------------------------------------------------------------------------------------ drums

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrumKind {
    Low,
    High,
    Lub,
    Dub,
}

#[derive(Clone, Copy)]
struct Drum {
    ph: u32,
    ph2: u32,
    inc: f32,
    pm: f32,
    pk: f32,
    a1: f32,
    d1: f32,
    a2: f32,
    d2: f32,
    att: f32,
    slap: f32,
    bp: Svf,
    on: bool,
    pl: f32,
    pr: f32,
    send: f32,
    rng: Rng,
}

pub struct Drums {
    v: [Drum; 6],
}

impl Drums {
    pub fn new(seed: u64) -> Self {
        Self {
            v: std::array::from_fn(|i| Drum {
                ph: 0,
                ph2: 0,
                inc: 0.0,
                pm: 0.0,
                pk: 0.99,
                a1: 0.0,
                d1: 0.99,
                a2: 0.0,
                d2: 0.99,
                att: 0.0,
                slap: 0.0,
                bp: Svf::at(1600.0, 1.0),
                on: false,
                pl: 0.7,
                pr: 0.7,
                send: 0.25,
                rng: Rng::new(seed ^ (0xD200 + i as u64)),
            }),
        }
    }

    pub fn hit(&mut self, kind: DrumKind, tonic: u8, amp: f32, send: f32) {
        let mut best = 0;
        let mut least = f32::MAX;
        for (i, d) in self.v.iter().enumerate() {
            let level = if d.on { d.a1 } else { -1.0 };
            if level < least {
                least = level;
                best = i;
            }
        }
        let d = &mut self.v[best];
        let low = hz(f32::from(tonic) - 12.0);
        let (f, fall, t60, second, slap, p) = match kind {
            DrumKind::Low => (low, 0.8, 0.5, 0.35, 0.35, 0.0),
            DrumKind::High => (low * 1.5, 0.8, 0.45, 0.35, 0.3, 0.2),
            DrumKind::Lub => (55.0, 0.45, 0.18, 0.3, 0.0, 0.0),
            DrumKind::Dub => (60.0, 0.4, 0.15, 0.3, 0.0, 0.0),
        };
        d.inc = step(f);
        d.pm = fall;
        d.pk = (-1.0 / (if slap > 0.0 { 0.012 } else { 0.007 } * SR)).exp();
        d.a1 = amp;
        d.d1 = decay(t60);
        d.a2 = amp * second;
        d.d2 = decay(t60 * 0.5);
        d.att = 0.0;
        d.slap = amp * slap;
        d.ph = 0;
        d.ph2 = 0;
        d.on = true;
        (d.pl, d.pr) = pan(p);
        d.send = send;
    }

    pub fn control(&mut self) {
        for d in &mut self.v {
            if d.on && d.a1 < 1.0e-4 {
                d.on = false;
            }
        }
    }

    pub fn render(&mut self, n: usize, l: &mut Buf, r: &mut Buf, s: &mut Buf) {
        let t = table();
        for d in &mut self.v {
            if !d.on {
                continue;
            }
            for i in 0..n {
                d.pm *= d.pk;
                let step = (d.inc * (1.0 + d.pm)) as u32;
                d.ph = d.ph.wrapping_add(step);
                d.ph2 = d.ph2.wrapping_add(step + (step >> 1));
                d.att = (d.att + 0.0076).min(1.0);
                let mut y = sin32(t, d.ph) * d.a1 + sin32(t, d.ph2) * d.a2;
                d.a1 = d.a1 * d.d1 + TINY;
                d.a2 = d.a2 * d.d2 + TINY;
                if d.slap > 1.0e-4 {
                    y += d.bp.band(d.rng.signed()) * d.slap;
                    d.slap *= 0.9972;
                }
                let o = y * d.att;
                l[i] += o * d.pl;
                r[i] += o * d.pr;
                s[i] += o * d.send;
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------- noises

/// A cymbal that swells, a shaker, and the blow of a Boom.
pub struct NoisePerc {
    rng: Rng,
    sh_rng: Rng,
    bm_rng: Rng,
    sh_on: bool,
    bm_on: bool,
    /// The last breath of noise, so that a swell hisses rather than crackles.
    sw_was: f32,
    sw_t: f32,
    sw_inc: f32,
    sw_peak: f32,
    sw_env: f32,
    sw_on: bool,
    sw_hp: Svf,
    sw_bp: Svf,
    sh_env: f32,
    sh_in: f32,
    sh_bp: Svf,
    bm_env: f32,
    bm_in: f32,
    bm_lp: Svf,
    bm_fc: f32,
    sub_ph: u32,
    sub_f: f32,
    sub_env: f32,
    sub_in: f32,
    crack: f32,
    crack_bp: Svf,
}

impl NoisePerc {
    pub fn new(seed: u64) -> Self {
        Self {
            rng: Rng::new(seed ^ 0xC1A5),
            sh_rng: Rng::new(seed ^ 0x5A4E),
            bm_rng: Rng::new(seed ^ 0xB003),
            sh_on: false,
            bm_on: false,
            sw_was: 0.0,
            sw_t: 0.0,
            sw_inc: 0.0,
            sw_peak: 0.0,
            sw_env: 0.0,
            sw_on: false,
            sw_hp: Svf::at(3000.0, 0.7),
            sw_bp: Svf::at(7500.0, 1.2),
            sh_env: 0.0,
            sh_in: 0.0,
            sh_bp: Svf::at(7000.0, 1.5),
            bm_env: 0.0,
            bm_in: 0.0,
            bm_lp: Svf::at(6000.0, 0.7),
            bm_fc: 300.0,
            sub_ph: 0,
            sub_f: 38.0,
            sub_env: 0.0,
            sub_in: 0.0,
            crack: 0.0,
            crack_bp: Svf::at(2000.0, 0.7),
        }
    }

    pub fn swell(&mut self, len: u32, peak: f32) {
        self.sw_t = (self.sw_env / peak.max(0.001)).clamp(0.0, 0.9).sqrt();
        self.sw_inc = 1.0 / len.max(1000) as f32;
        self.sw_peak = peak;
        self.sw_on = true;
    }

    pub fn shake(&mut self, amp: f32) {
        self.sh_in = amp * 0.1;
        self.sh_on = true;
    }

    pub fn boom(&mut self, amp: f32) {
        self.bm_on = true;
        self.bm_in = amp * 0.05;
        self.bm_fc = 6000.0;
        self.sub_in = amp * 0.01;
        self.sub_f = 90.0;
        self.crack = amp;
    }

    pub fn control(&mut self) {
        if self.bm_env > 1.0e-4 || self.bm_in > 0.0 {
            self.bm_fc += (300.0 - self.bm_fc) * 0.006;
            self.bm_lp.set(self.bm_fc, 0.7);
        }
        self.sub_f += (38.0 - self.sub_f) * 0.008;
        if self.sw_env < 1.0e-5 && !self.sw_on {
            self.sw_env = 0.0;
        }
        // Whether a noise still sounds is decided here alone, so that no block of the caller's can move it.
        if self.sh_env < 1.0e-5 && self.sh_in < 1.0e-6 {
            self.sh_on = false;
        }
        if self.bm_env.max(self.sub_env) < 1.0e-5 && self.bm_in.max(self.sub_in) < 1.0e-6 && self.crack < 1.0e-4 {
            self.bm_on = false;
        }
    }

    /// The cymbal and the shaker, into the music.
    pub fn render(&mut self, n: usize, l: &mut Buf, r: &mut Buf, s: &mut Buf) {
        if self.sw_env > 0.0 || self.sw_on {
            for i in 0..n {
                if self.sw_on {
                    self.sw_t += self.sw_inc;
                    self.sw_env = self.sw_peak * self.sw_t * self.sw_t;
                    if self.sw_t >= 1.0 {
                        self.sw_on = false;
                    }
                } else {
                    self.sw_env *= 0.999_895;
                }
                let white = self.rng.signed();
                let x = (white + self.sw_was) * 0.6;
                self.sw_was = white;
                let y = (self.sw_hp.high(x) * 0.5 + self.sw_bp.band(x)) * self.sw_env;
                l[i] += y * 0.6;
                r[i] += y * 0.8;
                s[i] += y * 0.4;
            }
        }
        if self.sh_on {
            for i in 0..n {
                self.sh_env = self.sh_env * 0.9982 + self.sh_in;
                self.sh_in *= 0.9;
                let y = self.sh_bp.band(self.sh_rng.signed()) * self.sh_env;
                l[i] += y * 0.55;
                r[i] += y * 0.83;
                s[i] += y * 0.2;
            }
        }
    }

    /// The blow, which goes round the leveller.
    pub fn render_boom(&mut self, n: usize, l: &mut Buf, r: &mut Buf, s: &mut Buf) {
        if !self.bm_on {
            return;
        }
        let t = table();
        let inc = step(self.sub_f) as u32;
        for i in 0..n {
            self.bm_env = self.bm_env * 0.999_74 + self.bm_in;
            self.bm_in *= 0.95;
            self.sub_env = self.sub_env * 0.999_83 + self.sub_in;
            self.sub_in *= 0.99;
            let x = self.bm_rng.signed();
            let mut y = self.bm_lp.low(x) * self.bm_env * 0.3;
            if self.crack > 1.0e-4 {
                y += self.crack_bp.band(x) * self.crack * 0.2;
                self.crack *= 0.9975;
            }
            self.sub_ph = self.sub_ph.wrapping_add(inc);
            y += (sin32(t, self.sub_ph) + 0.35 * sin32(t, self.sub_ph.wrapping_mul(2)) + 0.2 * sin32(t, self.sub_ph.wrapping_mul(3))) * self.sub_env * 0.5;
            l[i] += y;
            r[i] += y;
            s[i] += y * 0.25;
        }
    }
}

// ------------------------------------------------------------------------------------------------- band

/// Where each instrument sits: its level at a plain mezzo-forte, and how much of it goes to the room.
pub mod mix {
    pub const STRINGS: f32 = 0.068;
    pub const STRINGS_SEND: f32 = 0.4;
    pub const BASS: f32 = 0.09;
    pub const BASS_PIZZ: f32 = 0.2;
    pub const BASS_SEND: f32 = 0.12;
    pub const HARP: f32 = 0.22;
    pub const HARP_SEND: f32 = 0.35;
    pub const PIANO: f32 = 0.29;
    pub const CELESTA: f32 = 0.17;
    pub const GLOCK: f32 = 0.11;
    pub const CABINET: f32 = 0.13;
    pub const TIMPANI: f32 = 0.3;
    pub const TAMTAM: f32 = 0.3;
    pub const FLUTE: f32 = 0.135;
    pub const CLARINET: f32 = 0.115;
    pub const COR: f32 = 0.26;
    pub const CELLO: f32 = 0.2;
    pub const GLASS: f32 = 0.13;
    pub const LEAD_SEND: f32 = 0.4;
    pub const HORN: f32 = 0.14;
    pub const TAIKO: f32 = 0.42;
    pub const HEART: f32 = 0.16;
    pub const SWELL: f32 = 0.05;
    pub const SHAKER: f32 = 0.05;
    pub const BOOM: f32 = 0.9;
}

pub const GROUPS: usize = 8;

pub struct Band {
    pub strings: Strings,
    pub bass: Bass,
    pub harp: Harp,
    pub struck: Struck,
    pub lead: Lead,
    pub horns: Horns,
    pub drums: Drums,
    pub noise: NoisePerc,
    /// Mean squares by group since the last look, when someone is looking.
    pub probe: bool,
    pub sums: [f64; GROUPS],
    pub frames: u64,
}

impl Band {
    pub fn new(seed: u64) -> Self {
        Self {
            strings: Strings::new(seed),
            bass: Bass::new(),
            harp: Harp::new(seed),
            struck: Struck::new(seed),
            lead: Lead::new(seed),
            horns: Horns::new(),
            drums: Drums::new(seed),
            noise: NoisePerc::new(seed),
            probe: false,
            sums: [0.0; GROUPS],
            frames: 0,
        }
    }

    pub fn dispatch(&mut self, e: &Event, now: u64, tonic: u8) {
        let note = f32::from(e.midi);
        match e.kind {
            Kind::Str { voice, artic } => self.strings.note(usize::from(voice), e.midi, artic, e.vel, e.len, now),
            Kind::StrLevel { voice } => self.strings.level(usize::from(voice), e.vel),
            Kind::StrDull => self.strings.dull(e.vel),
            Kind::Choir { oo } => self.strings.set_choir(e.vel, oo),
            Kind::Bass { pizz } => self.bass.note(e.midi, e.vel * if pizz { mix::BASS_PIZZ } else { mix::BASS }, e.len, pizz, now),
            Kind::Harp { harmonic } => {
                let p = -0.45 + 0.6 * (note - 36.0) / 55.0 + e.pan;
                self.harp.pluck(Pluck { midi: e.midi, vel: e.vel * mix::HARP, bright: e.vel * 0.8, pan: p, harmonic, send: mix::HARP_SEND });
            }
            Kind::HarpDamp => self.harp.damp(),
            Kind::Struck(preset) => {
                let (gain, p, send) = match preset {
                    Preset::Piano => (mix::PIANO, ((note - 66.0) / 60.0).clamp(-0.3, 0.3), 0.4),
                    Preset::Celesta => (mix::CELESTA, 0.4 + 0.15 * ((note - 84.0) / 12.0).clamp(-1.0, 1.0), 0.5),
                    Preset::Glock => (mix::GLOCK, 0.3, 0.55),
                    Preset::Timpani => (mix::TIMPANI, 0.0, 0.4),
                    Preset::TamTam => (mix::TAMTAM, -0.2, 0.5),
                    Preset::Kalimba | Preset::MusicBox | Preset::Tongue => (mix::CABINET, 0.35 * ((note - 72.0) / 12.0).clamp(-1.0, 1.0), 0.4),
                };
                let send = if e.far { 1.4 } else { send };
                self.struck.hit(Hit { preset, midi: e.midi, vel: e.vel, gain, pan: p + e.pan, len: e.len, send }, now);
            }
            Kind::Lead { voice, reed, slur } => {
                let (gain, p, send) = match reed {
                    Reed::Flute => (mix::FLUTE, -0.15, mix::LEAD_SEND),
                    Reed::Clarinet => (mix::CLARINET, 0.2, mix::LEAD_SEND),
                    Reed::CorAnglais => (mix::COR, 0.1, mix::LEAD_SEND),
                    Reed::Cello => (mix::CELLO, 0.3, 0.3),
                    Reed::Glass => (mix::GLASS, 0.0, 0.5),
                };
                self.lead.note(usize::from(voice), Tone { reed, midi: e.midi, amp: e.vel * gain, len: e.len, slur, pan: p + e.pan, send }, now);
            }
            Kind::LeadOff { voice } => self.lead.off(usize::from(voice), now),
            Kind::LeadDuck => self.lead.step_back(now),
            Kind::Horn { voice, brass } => {
                let p = [-0.4, -0.3, -0.2][usize::from(voice) % 3];
                let (amp, send) = if e.far { (e.vel * mix::HORN * 0.3, 0.9) } else { (e.vel * mix::HORN, 0.5) };
                self.horns.note(usize::from(voice), Call { midi: e.midi, blow: e.vel, amp, len: e.len, brass, pan: p, send }, now);
            }
            Kind::Drum(kind) => {
                let heart = matches!(kind, DrumKind::Lub | DrumKind::Dub);
                self.drums.hit(kind, tonic, e.vel * if heart { mix::HEART } else { mix::TAIKO }, if heart { 0.2 } else { 0.25 });
            }
            Kind::Swell => self.noise.swell(e.len, e.vel * mix::SWELL),
            Kind::Shaker => self.noise.shake(e.vel * mix::SHAKER),
            Kind::Boom => self.noise.boom(e.vel * mix::BOOM),
            Kind::Release => {
                self.lead.off(0, now);
                self.lead.off(1, now);
                self.horns.release(now);
                self.bass.release(now);
            }
            Kind::Duck | Kind::Bird | Kind::BirdsQuiet => {}
        }
    }

    pub fn control(&mut self, now: u64) {
        self.strings.control(now);
        self.bass.control(now);
        self.harp.control();
        self.struck.control(now);
        self.lead.control(now);
        self.horns.control(now);
        self.drums.control();
        self.noise.control();
    }

    /// The next `n` frames of every instrument, into the music bus and the room's send.
    pub fn render(&mut self, n: usize, b: &mut crate::fx::Buses, now: u64) {
        let mut group = 0;
        let (mut tl, mut tr) = ([0.0_f32; BLOCK], [0.0_f32; BLOCK]);
        macro_rules! pour {
            ($body:expr) => {{
                tl[..n].fill(0.0);
                tr[..n].fill(0.0);
                $body;
                for i in 0..n {
                    b.l[i] += tl[i];
                    b.r[i] += tr[i];
                }
                if self.probe {
                    let mut sum = 0.0_f32;
                    for i in 0..n {
                        sum += tl[i] * tl[i] + tr[i] * tr[i];
                    }
                    self.sums[group] += f64::from(sum);
                }
                group += 1;
            }};
        }
        pour!(self.strings.render(n, &mut tl, &mut tr, &mut b.send, mix::STRINGS_SEND));
        pour!(self.bass.render(n, &mut tl, &mut tr, &mut b.send, mix::BASS_SEND));
        pour!(self.harp.render(n, &mut tl, &mut tr, &mut b.send));
        pour!(self.struck.render(n, &mut tl, &mut tr, &mut b.send, now));
        pour!(self.lead.render(n, &mut tl, &mut tr, &mut b.send));
        pour!(self.horns.render(n, &mut tl, &mut tr, &mut b.send));
        pour!(self.drums.render(n, &mut tl, &mut tr, &mut b.send));
        pour!(self.noise.render(n, &mut tl, &mut tr, &mut b.send));
        debug_assert_eq!(group, GROUPS);
        self.noise.render_boom(n, &mut b.dl, &mut b.dr, &mut b.send);
        self.frames += n as u64;
    }
}
