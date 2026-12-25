//! The room the band plays in, and the last stage before the listener: tilt, glue, the leveller that gives each
//! state of the world its loudness, and a limiter that looks ahead so that nothing ever leaves over full scale.

use crate::voices::{boxed, ctl, lfo, pole, sin32, table, Buf, BLOCK, SR, TINY};

pub struct Buses {
    pub l: Buf,
    pub r: Buf,
    pub send: Buf,
    pub pl: Buf,
    pub pr: Buf,
    pub dl: Buf,
    pub dr: Buf,
}

impl Buses {
    pub const fn new() -> Self {
        Self { l: [0.0; BLOCK], r: [0.0; BLOCK], send: [0.0; BLOCK], pl: [0.0; BLOCK], pr: [0.0; BLOCK], dl: [0.0; BLOCK], dr: [0.0; BLOCK] }
    }

    pub fn clear(&mut self, n: usize) {
        for b in [&mut self.l, &mut self.r, &mut self.send, &mut self.pl, &mut self.pr, &mut self.dl, &mut self.dr] {
            b[..n].fill(0.0);
        }
    }
}

const LENS: [usize; 8] = [1031, 1327, 1523, 1871, 2053, 2311, 2539, 2803];

/// Eight delay lines that feed one another: a hall with no flutter and no metal in it.
pub struct Reverb {
    hp: f32,
    hp_a: f32,
    pre: Box<[f32; 2048]>,
    ap1: Box<[f32; 256]>,
    ap2: Box<[f32; 512]>,
    lines: [Box<[f32; 4096]>; 8],
    w: usize,
    damp: [f32; 8],
    g: [f32; 8],
    a: f32,
    t60: f32,
    corner: f32,
    pub t60_to: f32,
    pub corner_to: f32,
    pub level: f32,
    wob: [u32; 2],
    md: [f32; 2],
    md_to: [f32; 2],
    out: [f32; 2],
    out_a: f32,
    tick: u32,
}

impl Reverb {
    pub fn new() -> Self {
        let mut r = Self {
            hp: 0.0,
            hp_a: pole(180.0),
            pre: boxed(),
            ap1: boxed(),
            ap2: boxed(),
            lines: std::array::from_fn(|_| boxed()),
            w: 0,
            damp: [0.0; 8],
            g: [0.0; 8],
            a: 0.5,
            t60: 2.6,
            corner: 5000.0,
            t60_to: 2.6,
            corner_to: 5000.0,
            level: 0.2,
            wob: [0, 1 << 31],
            md: [8.0; 2],
            md_to: [8.0; 2],
            out: [0.0; 2],
            out_a: pole(9000.0),
            tick: 0,
        };
        r.tune();
        r
    }

    fn tune(&mut self) {
        for (g, len) in self.g.iter_mut().zip(LENS) {
            *g = (-6.9078 * len as f32 / (self.t60 * SR)).exp();
        }
        self.a = pole(self.corner);
    }

    pub fn control(&mut self) {
        let t = table();
        self.t60 += (self.t60_to - self.t60) * ctl(4.0);
        self.corner += (self.corner_to - self.corner) * ctl(4.0);
        self.tick = self.tick.wrapping_add(1);
        if self.tick.is_multiple_of(16) {
            self.tune();
        }
        for j in 0..2 {
            self.wob[j] = self.wob[j].wrapping_add(lfo([0.31, 0.47][j]));
            self.md_to[j] = 8.0 + 6.0 * sin32(t, self.wob[j]);
        }
    }

    pub fn process(&mut self, n: usize, send: &Buf, l: &mut Buf, r: &mut Buf) {
        for i in 0..n {
            let mut x = send[i];
            self.hp += self.hp_a * (x - self.hp) + TINY;
            x -= self.hp;
            let w = self.w;
            self.pre[w & 2047] = x;
            x = self.pre[(w + 2048 - 1103) & 2047];
            let d1 = self.ap1[(w + 256 - 142) & 255];
            let y1 = d1 - 0.6 * x;
            self.ap1[w & 255] = x + 0.6 * y1;
            let d2 = self.ap2[(w + 512 - 379) & 511];
            let y2 = d2 - 0.6 * y1;
            self.ap2[w & 511] = y1 + 0.6 * y2;
            let x = y2 * 0.35;
            let mut v = [0.0_f32; 8];
            let mut sum = 0.0;
            for k in 0..8 {
                let read = if k == 0 || k == 4 {
                    let j = k / 4;
                    self.md[j] += (self.md_to[j] - self.md[j]) * 0.001;
                    let whole = self.md[j] as usize;
                    let i0 = (w + 8192 - LENS[k] - whole) & 4095;
                    let i1 = (i0 + 4095) & 4095;
                    self.lines[k][i0] + (self.lines[k][i1] - self.lines[k][i0]) * (self.md[j] - whole as f32)
                } else {
                    self.lines[k][(w + 4096 - LENS[k]) & 4095]
                };
                self.damp[k] += self.a * (read - self.damp[k]);
                v[k] = self.damp[k];
                sum += v[k];
            }
            sum *= 0.25;
            for k in 0..8 {
                self.lines[k][w & 4095] = x + (v[k] - sum) * self.g[k] + TINY;
            }
            self.w = (w + 1) & 8191;
            self.out[0] += self.out_a * (v[0] - v[2] + v[4] - v[6] - self.out[0]);
            self.out[1] += self.out_a * (v[1] - v[3] + v[5] - v[7] - self.out[1]);
            l[i] += self.out[0] * self.level;
            r[i] += self.out[1] * self.level;
        }
    }
}

const CEILING: f32 = 0.89;
/// What brings the band to about the loudness the leveller wants, so that it has little to do.
const TRIM: f32 = 1.65;

pub struct Master {
    k: [f32; 5],
    hp: [f32; 2],
    lo: [f32; 2],
    hi: [f32; 2],
    pub lo_g: f32,
    pub hi_g: f32,
    duck: f32,
    duck_to: f32,
    cms: f32,
    comp: f32,
    comp_to: f32,
    wh: [f32; 2],
    ws: [f32; 2],
    lms: f32,
    /// The loudness the music should have now, in LUFS as the leveller hears it.
    pub target: f32,
    pub heard: f32,
    lev_db: f32,
    lev: f32,
    lev_to: f32,
    delay: [[f32; 2]; 64],
    dw: usize,
    maxes: [f32; 8],
    mi: usize,
    cur: f32,
    cnt: u8,
    held: f32,
    lim: f32,
    pub clamps: u64,
    pub fade: f32,
    pub bad: bool,
}

impl Master {
    pub fn new() -> Self {
        Self {
            k: [pole(30.0), pole(150.0), pole(6000.0), pole(60.0), pole(1500.0)],
            hp: [0.0; 2],
            lo: [0.0; 2],
            hi: [0.0; 2],
            lo_g: -0.2,
            hi_g: 0.33,
            duck: 1.0,
            duck_to: 1.0,
            cms: 0.0,
            comp: 1.0,
            comp_to: 1.0,
            wh: [0.0; 2],
            ws: [0.0; 2],
            lms: 0.0,
            target: -19.5,
            heard: -70.0,
            lev_db: 0.0,
            lev: 1.0,
            lev_to: 1.0,
            delay: [[0.0; 2]; 64],
            dw: 0,
            maxes: [0.0; 8],
            mi: 0,
            cur: 0.0,
            cnt: 0,
            held: 0.0,
            lim: 1.0,
            clamps: 0,
            fade: 1.0,
            bad: false,
        }
    }

    /// The music steps down at once for a blow, and comes back in a second and a half.
    pub fn duck(&mut self, to: f32) {
        self.duck_to = self.duck_to.min(to.clamp(0.2, 1.0));
    }

    /// How far the leveller lifts the music now, in dB.
    pub const fn lifted(&self) -> f32 {
        self.lev_db
    }

    pub fn control(&mut self) {
        self.duck_to += (1.0 - self.duck_to) * ctl(1.5);
        self.fade = (self.fade + 0.0145).min(1.0);
        // Glue: two to one above -20 dB with a soft knee, never more than 4 dB.
        let level = 10.0 * (self.cms + 1.0e-12).log10();
        let over = level + 20.0;
        let cut = if over < -3.0 {
            0.0
        } else if over < 3.0 {
            (over + 3.0) * (over + 3.0) / 24.0
        } else {
            over * 0.5
        };
        self.comp_to = 10.0_f32.powf(-cut.min(4.0) / 20.0);
        // The leveller: slow, bounded, and still when there is nothing to hear.
        self.heard = -0.691 + 10.0 * (self.lms + 1.0e-12).log10();
        if self.heard > -40.0 {
            let want = (self.target - self.heard).clamp(-5.0, 4.0);
            self.lev_db += (want - self.lev_db).clamp(-0.000_218, 0.000_218);
        }
        self.lev_to = 10.0_f32.powf(self.lev_db / 20.0);
    }

    /// The music, the place and the blows, to `out` as left and right by turns.
    pub fn process(&mut self, n: usize, b: &Buses, out: &mut [f32]) {
        let k = self.k;
        for i in 0..n {
            let mut x = [b.l[i] * TRIM, b.r[i] * TRIM];
            for c in 0..2 {
                let mut v = x[c];
                self.hp[c] += k[0] * (v - self.hp[c]) + TINY;
                v -= self.hp[c];
                self.lo[c] += k[1] * (v - self.lo[c]) + TINY;
                v += self.lo_g * self.lo[c];
                self.hi[c] += k[2] * (v - self.hi[c]) + TINY;
                v += self.hi_g * (v - self.hi[c]);
                x[c] = v;
            }
            self.duck += (self.duck_to - self.duck) * 0.004;
            self.cms += 0.000_76 * ((x[0] * x[0] + x[1] * x[1]) * 0.5 - self.cms);
            self.comp += (self.comp_to - self.comp) * if self.comp_to < self.comp { 0.0023 } else { 0.000_23 };
            let pre = self.duck * self.comp;
            let mut heard = 0.0;
            for c in 0..2 {
                let v = x[c] * pre;
                self.wh[c] += k[3] * (v - self.wh[c]) + TINY;
                let h = v - self.wh[c];
                self.ws[c] += k[4] * (h - self.ws[c]) + TINY;
                let w = h + 0.585 * (h - self.ws[c]);
                heard += w * w;
                x[c] = v;
            }
            self.lms += 0.000_007_56 * (heard - self.lms);
            self.lev += (self.lev_to - self.lev) * 0.0005;
            let g = self.lev * self.fade;
            let now = [x[0] * g + b.pl[i] + b.dl[i], x[1] * g + b.pr[i] + b.dr[i]];
            let peak = now[0].abs().max(now[1].abs());
            self.cur = self.cur.max(peak);
            self.cnt += 1;
            if self.cnt == 8 {
                self.maxes[self.mi] = self.cur;
                self.mi = (self.mi + 1) & 7;
                self.cur = 0.0;
                self.cnt = 0;
                self.held = self.maxes.iter().fold(0.0, |m, v| m.max(*v));
            }
            let most = self.cur.max(self.held);
            let want = if most > CEILING { CEILING / most } else { 1.0 };
            self.lim += (want - self.lim) * if want < self.lim { 0.1 } else { 0.0003 };
            let old = self.delay[(self.dw + 8) & 63];
            self.delay[self.dw] = now;
            self.dw = (self.dw + 1) & 63;
            let top = old[0].abs().max(old[1].abs());
            let g = if top * self.lim > CEILING { CEILING / top } else { self.lim };
            let mut o = [old[0] * g, old[1] * g];
            for v in &mut o {
                if !v.is_finite() {
                    *v = 0.0;
                    self.bad = true;
                } else if v.abs() > 0.98 {
                    *v = v.clamp(-0.98, 0.98);
                    self.clamps += 1;
                }
            }
            out[2 * i] = o[0];
            out[2 * i + 1] = o[1];
        }
    }
}
