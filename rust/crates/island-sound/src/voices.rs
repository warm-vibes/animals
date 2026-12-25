//! The instruments: a pad of slow chords, plucked strings, tones for flute, bass, bells and growls, a drum, and
//! the room they all sound in.

use std::f32::consts::TAU;
use std::sync::OnceLock;

const RATE: f32 = super::RATE as f32;
const TABLE: usize = 4096;

/// The sine of `turns` whole turns, from a table: the engine asks for it tens of times a sample.
pub fn sine(turns: f32) -> f32 {
    static WAVE: OnceLock<Vec<f32>> = OnceLock::new();
    let wave = WAVE.get_or_init(|| (0..=TABLE).map(|i| (i as f32 / TABLE as f32 * TAU).sin()).collect());
    let at = turns.rem_euclid(1.0) * TABLE as f32;
    let index = (at as usize).min(TABLE - 1);
    wave[index] + (wave[index + 1] - wave[index]) * (at - index as f32)
}

/// Chance for the music, apart from the world's.
pub struct Noise(u64);

impl Noise {
    pub const fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    pub const fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// In [0, 1).
    pub fn unit(&mut self) -> f32 {
        (self.next() >> 40) as f32 / 16_777_216.0
    }

    /// In [-1, 1).
    pub fn signed(&mut self) -> f32 {
        self.unit() * 2.0 - 1.0
    }
}

/// Eight slow voices: the notes of the chord come up as the notes of the last one go down.
#[derive(Default)]
pub struct Pad {
    voices: [(f32, f32, f32, f32); 8],
    turn: usize,
}

impl Pad {
    pub fn chord(&mut self, notes: [f32; 4], loud: f32) {
        for voice in &mut self.voices {
            voice.3 = 0.0;
        }
        for note in notes {
            self.turn = (self.turn + 1) % 8;
            let voice = &mut self.voices[self.turn];
            if voice.2 < 0.01 {
                voice.0 = note;
            } else {
                // Still sounding from two chords ago: taken over where it stands.
                voice.0 = note;
                voice.2 *= 0.3;
            }
            voice.3 = loud * 0.16;
        }
    }

    pub fn next(&mut self, dt: f32) -> (f32, f32) {
        let (mut left, mut right) = (0.0, 0.0);
        for (index, (hertz, phase, level, wanted)) in self.voices.iter_mut().enumerate() {
            *level += (*wanted - *level) * dt * if *wanted > *level { 0.9 } else { 0.5 };
            if *level < 0.0005 {
                continue;
            }
            *phase = (*phase + *hertz * dt).rem_euclid(64.0);
            // Two strings a hair apart, and a little of the octave above: slow beating, no edge.
            let voice = sine(*phase) + sine(*phase * 1.004) * 0.8 + sine(*phase * 2.0) * 0.22 + sine(*phase * 3.0) * 0.07;
            let pan = index as f32 / 7.0;
            left += voice * *level * (1.0 - pan * 0.7);
            right += voice * *level * (0.3 + pan * 0.7);
        }
        (left, right)
    }
}

/// A plucked string, by Karplus and Strong: a burst of noise going round a loop that dulls it.
#[derive(Default)]
pub struct Pluck {
    line: Vec<f32>,
    at: usize,
    level: f32,
    pan: f32,
}

impl Pluck {
    pub fn strike(&mut self, hertz: f32, loud: f32, pan: f32, seed: u64) {
        let length = ((RATE / hertz.max(40.0)) as usize).max(2);
        let mut noise = Noise::new(seed);
        self.line.clear();
        self.line.extend((0..length).map(|_| noise.signed() * loud));
        // Once through a mean, so that it is a string and not a snare.
        for i in 1..length {
            self.line[i] = (self.line[i] + self.line[i - 1]) * 0.5;
        }
        (self.at, self.level, self.pan) = (0, loud, pan);
    }

    pub const fn level(&self) -> f32 {
        self.level
    }

    pub fn next(&mut self) -> (f32, f32) {
        if self.level < 0.0004 || self.line.is_empty() {
            self.level = 0.0;
            return (0.0, 0.0);
        }
        let length = self.line.len();
        let out = self.line[self.at];
        let after = self.line[(self.at + 1) % length];
        self.line[self.at] = (out + after) * 0.4985;
        self.at = (self.at + 1) % length;
        self.level *= 0.999_93;
        (out * (0.5 - self.pan * 0.5), out * (0.5 + self.pan * 0.5))
    }
}

/// A tone with a shape in time: it waits, comes up, holds, and dies away; it may waver or growl.
#[derive(Default)]
pub struct Tone {
    hertz: f32,
    phase: f32,
    loud: f32,
    wait: f32,
    age: f32,
    rise: f32,
    hold: f32,
    fall: f32,
    waver: f32,
    /// How much of the tones above it sound with it: 0 pure, 1 a bell, 2 a growl.
    colour: u8,
}

impl Tone {
    pub fn flute(hertz: f32, loud: f32, seconds: f32) -> Self {
        Self { hertz, loud, rise: 0.09, hold: seconds * 0.8, fall: 0.35, waver: 0.006, ..Self::default() }
    }

    pub fn bass(hertz: f32, loud: f32) -> Self {
        Self { hertz, loud, rise: 0.02, hold: 0.5, fall: 0.9, ..Self::default() }
    }

    pub fn bell(hertz: f32, loud: f32, after: f32) -> Self {
        Self { hertz, loud, wait: after, rise: 0.004, hold: 0.0, fall: 1.6, colour: 1, ..Self::default() }
    }

    pub fn growl(hertz: f32, loud: f32) -> Self {
        Self { hertz, loud, rise: 0.05, hold: 0.9, fall: 1.4, waver: 0.004, colour: 2, ..Self::default() }
    }

    /// How loud it is now, for choosing which to give up.
    pub fn level(&self) -> f32 {
        if self.loud <= 0.0 || self.age > self.rise + self.hold + self.fall * 3.0 { 0.0 } else { self.loud * self.shape() }
    }

    fn shape(&self) -> f32 {
        if self.age < self.rise {
            self.age / self.rise.max(0.0001)
        } else if self.age < self.rise + self.hold {
            1.0
        } else {
            (-(self.age - self.rise - self.hold) / self.fall.max(0.01) * 3.0).exp()
        }
    }

    pub fn next(&mut self, dt: f32) -> f32 {
        if self.loud <= 0.0 {
            return 0.0;
        }
        if self.wait > 0.0 {
            self.wait -= dt;
            return 0.0;
        }
        self.age += dt;
        let shape = self.shape();
        if self.age > self.rise + self.hold && shape < 0.0008 {
            self.loud = 0.0;
            return 0.0;
        }
        let waver = 1.0 + self.waver * sine(self.age * 5.2);
        self.phase = (self.phase + self.hertz * waver * dt).rem_euclid(64.0);
        let voice = match self.colour {
            1 => sine(self.phase) + sine(self.phase * 2.76) * 0.4 + sine(self.phase * 5.4) * 0.18,
            2 => (sine(self.phase) + sine(self.phase * 2.0) * 0.6 + sine(self.phase * 3.0) * 0.45 + sine(self.phase * 4.0) * 0.25 + sine(self.phase * 1.007) * 0.8).tanh(),
            _ => sine(self.phase) + sine(self.phase * 2.0) * 0.16 + sine(self.phase * 3.0) * 0.05,
        };
        voice * shape * self.loud
    }
}

/// A big drum: a low tone falling, with a slap of noise at its head.
#[derive(Default)]
pub struct Drum {
    low: f32,
    loud: f32,
    age: f32,
    phase: f32,
}

impl Drum {
    pub const fn hit(&mut self, low: f32, loud: f32) {
        (self.low, self.loud, self.age, self.phase) = (low, loud, 0.0, 0.0);
    }

    pub fn level(&self) -> f32 {
        self.loud * (-self.age * 7.0).exp()
    }

    pub fn next(&mut self, dt: f32, noise: &mut Noise) -> f32 {
        if self.loud <= 0.0 {
            return 0.0;
        }
        self.age += dt;
        let body = (-self.age * 7.0).exp();
        if body < 0.001 {
            self.loud = 0.0;
            return 0.0;
        }
        self.phase += self.low * (1.0 + 1.6 * (-self.age * 26.0).exp()) * dt;
        (sine(self.phase) * body + noise.signed() * (-self.age * 70.0).exp() * 0.35) * self.loud * 0.5
    }
}

/// The room: four loops that feed themselves and two that smear, a side, after Schroeder.
pub struct Reverb {
    combs: [(Vec<f32>, usize, f32); 8],
    passes: [(Vec<f32>, usize); 4],
}

impl Reverb {
    pub fn new() -> Self {
        let comb = |n: usize| (vec![0.0; n], 0, 0.0);
        let pass = |n: usize| (vec![0.0; n], 0);
        Self {
            combs: [comb(1557), comb(1617), comb(1491), comb(1422), comb(1580), comb(1640), comb(1514), comb(1445)],
            passes: [pass(225), pass(556), pass(248), pass(579)],
        }
    }

    pub fn next(&mut self, dry: f32) -> (f32, f32) {
        let mut sides = [0.0_f32; 2];
        for (index, (line, at, dull)) in self.combs.iter_mut().enumerate() {
            let out = line[*at];
            *dull = out * 0.7 + *dull * 0.3;
            line[*at] = dry + *dull * 0.86;
            *at = (*at + 1) % line.len();
            sides[index / 4] += out;
        }
        for (index, (line, at)) in self.passes.iter_mut().enumerate() {
            let side = &mut sides[index / 2];
            let kept = line[*at];
            let out = kept - *side;
            line[*at] = *side + kept * 0.5;
            *at = (*at + 1) % line.len();
            *side = out;
        }
        (sides[0] * 0.25, sides[1] * 0.25)
    }
}
