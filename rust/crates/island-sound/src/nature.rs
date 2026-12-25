//! The place itself, always there under the music: wind that hums in the key, rain and its tuned drops, the
//! hush of snow, fire, crickets by night and birds by day that sing in the scale of the moment.

use crate::compose::Controls;
use crate::fx::Buses;
use crate::voices::{ctl, decay, hz, lfo, pan, pole, sin32, step, table, Rng, Svf, BLOCK, SR, TINY};
use std::f32::consts::TAU;

#[derive(Clone, Copy, Default)]
struct Ring {
    a1: f32,
    a2: f32,
    y1: f32,
    y2: f32,
}

impl Ring {
    fn strike(&mut self, f: f32, t60: f32, amp: f32) {
        let w = TAU * f / SR;
        let r = decay(t60);
        self.a1 = 2.0 * r * w.cos();
        self.a2 = r * r;
        self.y1 = 0.0;
        self.y2 = -amp * w.sin() / r;
    }

    #[inline]
    fn tick(&mut self) -> f32 {
        let y = self.a1 * self.y1 - self.a2 * self.y2 + TINY;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

#[derive(Clone, Copy, Default)]
struct Drop {
    a: Ring,
    b: Ring,
    left: u32,
    pl: f32,
    pr: f32,
}

#[derive(Clone, Copy, Default)]
struct Chirp {
    ph: u32,
    inc: f32,
    want: f32,
    eph: u32,
    einc: u32,
    gap: u32,
    notes: [u8; 4],
    lens: [u16; 4],
    at: u8,
    n: u8,
    on: bool,
    amp: f32,
    pl: f32,
    pr: f32,
}

impl Chirp {
    fn next_note(&mut self, bend: f32) {
        if self.at >= self.n {
            self.on = false;
            return;
        }
        let i = usize::from(self.at);
        self.want = step(hz(f32::from(self.notes[i])));
        self.inc = self.want * bend;
        let frames = u32::from(self.lens[i]) * 44;
        self.eph = 0;
        self.einc = (1_u32 << 31) / frames.max(1);
        self.gap = frames / 3;
        self.at += 1;
    }
}

pub struct Place {
    rng: Rng,
    wind: [Svf; 2],
    hum: [Svf; 2],
    gust: [u32; 2],
    wind_g: f32,
    hum_tonic: u8,
    rain_lp: [f32; 2],
    rain_hp: [f32; 2],
    rain: f32,
    snow_hp: [f32; 2],
    snow: f32,
    k: [f32; 4],
    drops: [Drop; 4],
    drop_at: usize,
    fire: f32,
    burning: bool,
    crack: f32,
    crack_bp: Svf,
    crack_pan: f32,
    roar: Svf,
    rumble: f32,
    rumble_bp: Svf,
    cricket: f32,
    ck_amp: [f32; 2],
    ck_to: [f32; 2],
    ck_ph: [u32; 2],
    ck_inc: [u32; 2],
    trill: u32,
    swell: u32,
    birds: [Chirp; 2],
    bird_wait: f32,
    quiet: f32,
    room: f32,
    forward: f32,
    /// The notes the birds have just begun, for the trace: MIDI numbers.
    pub sung: [u8; 8],
    pub nsung: usize,
    cue: bool,
}

impl Place {
    pub fn new(seed: u64) -> Self {
        Self {
            rng: Rng::new(seed ^ 0x9A7E),
            wind: [Svf::at(500.0, 1.1), Svf::at(560.0, 1.1)],
            hum: [Svf::at(hz(74.0), 12.0), Svf::at(hz(81.0), 12.0)],
            gust: [0, 1 << 29],
            wind_g: 0.0,
            hum_tonic: 0,
            rain_lp: [0.0; 2],
            rain_hp: [0.0; 2],
            rain: 0.0,
            snow_hp: [0.0; 2],
            snow: 0.0,
            k: [pole(6500.0), pole(2500.0), pole(4000.0), pole(120.0)],
            drops: [Drop::default(); 4],
            drop_at: 0,
            fire: 0.0,
            burning: false,
            crack: 0.0,
            crack_bp: Svf::at(2500.0, 2.0),
            crack_pan: 0.5,
            roar: Svf::at(700.0, 0.7),
            rumble: 0.0,
            rumble_bp: Svf::at(240.0, 1.0),
            cricket: 0.0,
            ck_amp: [0.0; 2],
            ck_to: [0.0; 2],
            ck_ph: [0; 2],
            ck_inc: [step(4400.0) as u32, step(4420.0) as u32],
            trill: 0,
            swell: 0,
            birds: [Chirp::default(); 2],
            bird_wait: 4.0,
            quiet: 0.0,
            room: 0.0,
            forward: 1.0,
            sung: [0; 8],
            nsung: 0,
            cue: false,
        }
    }

    /// A bird is asked to answer, in the rest of a cadence.
    pub fn cue_bird(&mut self) {
        self.cue = true;
    }

    pub fn quiet_birds(&mut self, seconds: f32) {
        self.quiet = self.quiet.max(seconds);
    }

    fn sing(&mut self, tonic: u8, scale: &[i8; 7]) {
        let Some(slot) = self.birds.iter().position(|b| !b.on) else { return };
        let species = self.rng.below(3);
        let count = 2 + self.rng.below(3) as usize;
        let degrees = [0_usize, 1, 2, 4, 5];
        let mut d = self.rng.below(5) as usize;
        let mut b = Chirp { n: count as u8, on: true, amp: 0.035 + 0.03 * self.rng.unit(), ..Chirp::default() };
        for i in 0..count {
            let mut midi = i32::from(tonic) + i32::from(scale[degrees[d]]);
            while midi < 88 {
                midi += 12;
            }
            if midi > 100 {
                midi -= 12;
            }
            b.notes[i] = midi as u8;
            b.lens[i] = 120 + self.rng.below(100) as u16;
            if self.nsung < self.sung.len() {
                self.sung[self.nsung] = midi as u8;
                self.nsung += 1;
            }
            d = match species {
                0 => (d + 1) % 5,
                1 => (d + 4) % 5,
                _ => (d + 2 + self.rng.below(2) as usize) % 5,
            };
        }
        (b.pl, b.pr) = pan(self.rng.signed() * 0.8);
        b.next_note(if species == 1 { 1.12 } else { 0.87 });
        self.birds[slot] = b;
    }

    /// Once a control tick: the weather moves, and things that happen now and then are decided.
    pub fn control(&mut self, c: &Controls, tonic: u8, scale: &[i8; 7], family: u8, forward: f32) {
        let t = table();
        let tick = BLOCK as f32 / SR;
        let hell = family == 2;
        let winter = c.season == 3;
        self.forward += (forward - self.forward) * ctl(2.0);
        // Wind, in gusts, and its hum on the tonic and the fifth.
        self.gust[0] = self.gust[0].wrapping_add(lfo(0.07));
        self.gust[1] = self.gust[1].wrapping_add(lfo(0.031));
        let gust = 0.5 + 0.5 * sin32(t, self.gust[0]) * sin32(t, self.gust[1]);
        self.wind[0].set(300.0 + 600.0 * gust, 1.1);
        self.wind[1].set(340.0 + 560.0 * gust, 1.1);
        self.wind_g = (0.07 + 0.08 * gust) * (1.0 + c.snow) * self.forward;
        if tonic != self.hum_tonic {
            self.hum_tonic = tonic;
            self.hum[0].set(hz(f32::from(tonic) + 24.0), 12.0);
            self.hum[1].set(hz(f32::from(tonic) + 31.0), 12.0);
        }
        self.rain += (c.rain - self.rain) * 0.01;
        self.snow += (c.snow - self.snow) * 0.01;
        self.fire += (c.fire * if hell { 1.6 } else { 1.0 } - self.fire) * 0.01;
        // Tuned drops, in the scale of the chord, none in hell.
        if c.rain > 0.15 && !hell && self.rng.chance((0.5 + 3.5 * c.rain) * tick) {
            let degree = [0_usize, 1, 2, 4, 5][self.rng.below(5) as usize];
            let mut midi = i32::from(tonic) + i32::from(scale[degree]) + 36;
            while midi < 86 {
                midi += 12;
            }
            let f = hz(midi as f32);
            let amp = 0.012 + 0.018 * self.rng.unit();
            let d = &mut self.drops[self.drop_at];
            d.a.strike(f, 0.3, amp);
            d.b.strike(f * 2.76, 0.12, amp * 0.3);
            d.left = (0.6 * SR) as u32;
            (d.pl, d.pr) = pan(self.rng.signed() * 0.8);
            self.drop_at = (self.drop_at + 1) & 3;
        }
        if self.fire > 0.02 && self.rng.chance((2.0 + 40.0 * self.fire.min(1.0)) * tick) {
            self.crack = (0.3 + 0.7 * self.rng.unit()) * self.fire.min(1.2);
            self.crack_bp.set(1500.0 + 2500.0 * self.rng.unit(), 2.0);
            self.crack_pan = self.rng.unit();
        }
        self.burning = self.fire > 0.003 || self.crack > 1.0e-4;
        // Crickets: the fifth of the key near 4.4 kHz, trilled.
        let crickets = if c.night > 0.4 && !winter && !hell { (c.night - 0.4) / 0.6 } else { 0.0 };
        self.cricket += (crickets - self.cricket) * 0.005;
        if self.cricket > 0.001 {
            let mut note = f32::from(tonic) + 7.0;
            while note < 117.0 {
                note += 12.0;
            }
            self.ck_inc = [step(hz(note)) as u32, step(hz(note + 0.12)) as u32];
            self.trill = self.trill.wrapping_add(lfo(23.0));
            self.swell = self.swell.wrapping_add(lfo(0.9));
            let gate = (0.5 + 0.5 * sin32(t, self.trill)).powi(6);
            let slow = 0.5 + 0.5 * sin32(t, self.swell);
            self.ck_to = [gate * slow * self.cricket * 0.012, gate * (1.0 - 0.6 * slow) * self.cricket * 0.012];
        } else {
            self.ck_to = [0.0; 2];
        }
        // Birds, by day, in fair weather.
        self.quiet = (self.quiet - tick).max(0.0);
        let birds = c.night < 0.4 && !winter && c.rain < 0.3 && c.snow < 0.3 && !hell && self.quiet <= 0.0;
        self.bird_wait -= tick * if family == 1 { 2.0 } else { 1.0 } * if c.season == 0 { 1.3 } else { 1.0 };
        if birds && (self.bird_wait <= 0.0 || (self.cue && self.rng.chance(0.5))) {
            self.sing(tonic, scale);
            self.bird_wait = 5.0 + 8.0 * self.rng.unit();
        }
        self.cue = false;
        if self.bird_wait < -1.0 {
            self.bird_wait = 3.0;
        }
    }

    pub fn render(&mut self, n: usize, b: &mut Buses) {
        let t = table();
        let k = self.k;
        let fire = self.burning;
        let rain = self.rain > 0.003;
        let snow = self.snow > 0.003;
        for i in 0..n {
            let (na, nb) = (self.rng.signed(), self.rng.signed());
            // Wind and room.
            let hum = (self.hum[0].band(na) + self.hum[1].band(nb)) * 0.12 * self.wind_g;
            let mut l = self.wind[0].band(na) * self.wind_g + hum;
            let mut r = self.wind[1].band(nb) * self.wind_g + hum;
            self.room += 0.02 * (na - self.room) + TINY;
            l += self.room * 0.006;
            r += (na - nb) * 0.0004;
            if rain {
                for (c, x) in [na, nb].into_iter().enumerate() {
                    self.rain_lp[c] += k[0] * (x - self.rain_lp[c]);
                    self.rain_hp[c] += k[1] * (self.rain_lp[c] - self.rain_hp[c]);
                    let y = (self.rain_lp[c] - self.rain_hp[c]) * self.rain * 0.09;
                    if c == 0 {
                        l += y;
                    } else {
                        r += y;
                    }
                }
            }
            if snow {
                self.snow_hp[0] += k[2] * (na - self.snow_hp[0]);
                self.snow_hp[1] += k[2] * (nb - self.snow_hp[1]);
                l += (na - self.snow_hp[0]) * self.snow * 0.012;
                r += (nb - self.snow_hp[1]) * self.snow * 0.012;
            }
            if fire {
                let roar = self.roar.band(nb) * self.fire * 0.22;
                self.rumble += k[3] * (na - self.rumble) + TINY;
                let low = (self.rumble + self.rumble_bp.band(na) * 0.5) * self.fire * 0.5;
                let crack = self.crack_bp.band(na) * self.crack * 0.3;
                self.crack *= 0.9943;
                l += roar + low + crack * (1.0 - self.crack_pan);
                r += roar * 0.8 + low + crack * self.crack_pan;
            }
            if self.ck_to[0] + self.ck_to[1] + self.ck_amp[0] + self.ck_amp[1] > 1.0e-6 {
                for c in 0..2 {
                    self.ck_amp[c] += (self.ck_to[c] - self.ck_amp[c]) * 0.03;
                    self.ck_ph[c] = self.ck_ph[c].wrapping_add(self.ck_inc[c]);
                }
                l += sin32(t, self.ck_ph[0]) * self.ck_amp[0];
                r += sin32(t, self.ck_ph[1]) * self.ck_amp[1];
            }
            let mut wet = 0.0;
            for d in &mut self.drops {
                if d.left > 0 {
                    d.left -= 1;
                    let y = d.a.tick() + d.b.tick();
                    l += y * d.pl;
                    r += y * d.pr;
                    wet += y;
                }
            }
            for bird in &mut self.birds {
                if !bird.on {
                    continue;
                }
                if bird.eph >= (1 << 31) {
                    if bird.gap > 0 {
                        bird.gap -= 1;
                        continue;
                    }
                    bird.next_note(0.9);
                    if !bird.on {
                        continue;
                    }
                }
                bird.inc += (bird.want - bird.inc) * 0.002;
                bird.ph = bird.ph.wrapping_add(bird.inc as u32);
                bird.eph = bird.eph.saturating_add(bird.einc);
                let e = sin32(t, bird.eph.min(1 << 31));
                let y = (sin32(t, bird.ph) + 0.25 * sin32(t, bird.ph.wrapping_mul(2))) * e * e * bird.amp;
                l += y * bird.pl;
                r += y * bird.pr;
                wet += y;
            }
            b.pl[i] += l;
            b.pr[i] += r;
            b.send[i] += wet * 0.6;
        }
    }
}
