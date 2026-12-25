//! The world's music, written as it plays and never the same twice: slow chords, a harp and a flute while the
//! world is well; brighter and fuller in a golden age; faster, darker and with drums as it comes apart. Under it
//! the place itself: wind, rain, fire, crickets at night, birds by day. A blow of any kind has its own sound.
//!
//! One engine for a server's video and a viewer's browser: `render` fills stereo samples at `RATE`.

mod voices;

use voices::{sine, Drum, Noise, Pad, Pluck, Reverb, Tone};

pub const RATE: u32 = 44_100;
const STEPS: usize = 16;

/// What the music is told of the world.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mood {
    /// 0 hell to 1 a golden age.
    pub harmony: f32,
    /// 0 calm, 1 golden, 2 hell.
    pub stage: u8,
    /// 0 noon to 1 midnight.
    pub night: f32,
    pub rain: f32,
    pub snow: f32,
    /// How much burns, 0 to 1.
    pub fire: f32,
    /// 0 spring to 3 winter.
    pub season: u8,
}

impl Default for Mood {
    fn default() -> Self {
        Self { harmony: 0.7, stage: 0, night: 0.0, rain: 0.0, snow: 0.0, fire: 0.0, season: 0 }
    }
}

/// A sound for something that has just happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sting {
    Good,
    Ill,
    Boom,
    Gold,
    Hell,
    Born,
}

const MAJOR: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];
const DORIAN: [i32; 7] = [0, 2, 3, 5, 7, 9, 10];
const PHRYGIAN: [i32; 7] = [0, 1, 3, 5, 7, 8, 10];
/// Four bars of chords by the degree each stands on, for each of the three tempers.
const WAYS: [[[usize; 4]; 3]; 3] =
    [[[0, 4, 5, 3], [0, 3, 1, 4], [5, 3, 0, 4]], [[0, 3, 0, 6], [0, 2, 6, 3], [0, 5, 3, 6]], [[0, 1, 0, 4], [0, 5, 1, 0], [0, 3, 1, 4]]];

fn hertz(note: i32) -> f32 {
    440.0 * 2.0_f32.powf((note - 69) as f32 / 12.0)
}

pub struct Music {
    seed: u64,
    mood: Mood,
    /// How far from peace the music is now, 0 to 1: it follows the world slowly.
    tension: f32,
    step: usize,
    bar: usize,
    into_step: f32,
    way: [usize; 4],
    temper: usize,
    /// The flute's phrase for this bar: the step each note starts on and its place in the scale.
    phrase: Vec<(usize, i32, usize)>,
    last_degree: i32,
    pad: Pad,
    plucks: Vec<Pluck>,
    tones: Vec<Tone>,
    drums: Vec<Drum>,
    noise: Noise,
    reverb: Reverb,
    wind: f32,
    rain: f32,
    crackle: f32,
    chirp: f32,
    clock: f32,
}

impl Music {
    #[must_use]
    pub fn new(seed: u64) -> Self {
        Self {
            seed,
            mood: Mood::default(),
            tension: 0.3,
            step: STEPS - 1,
            bar: 0,
            into_step: f32::MAX,
            way: WAYS[0][0],
            temper: 0,
            phrase: Vec::new(),
            last_degree: 4,
            pad: Pad::default(),
            plucks: (0..14).map(|_| Pluck::default()).collect(),
            tones: (0..12).map(|_| Tone::default()).collect(),
            drums: (0..4).map(|_| Drum::default()).collect(),
            noise: Noise::new(seed),
            reverb: Reverb::new(),
            wind: 0.0,
            rain: 0.0,
            crackle: 0.0,
            chirp: 0.0,
            clock: 0.0,
        }
    }

    pub const fn set(&mut self, mood: Mood) {
        self.mood = mood;
    }

    fn throw(&mut self) -> f32 {
        self.noise.unit()
    }

    fn scale(&self) -> &'static [i32; 7] {
        [&MAJOR, &DORIAN, &PHRYGIAN][self.temper]
    }

    /// The note `degree` steps up the scale from the key, octaves and all.
    fn note(&self, degree: i32) -> i32 {
        let key = 50 + (self.seed % 5) as i32;
        key + self.scale()[degree.rem_euclid(7) as usize] + 12 * degree.div_euclid(7)
    }

    fn tone(&mut self, tone: Tone) {
        if let Some(free) = self.tones.iter_mut().min_by(|a, b| a.level().total_cmp(&b.level())) {
            *free = tone;
        }
    }

    fn pluck(&mut self, note: i32, loud: f32, pan: f32) {
        let seed = self.noise.next();
        if let Some(free) = self.plucks.iter_mut().min_by(|a, b| a.level().total_cmp(&b.level())) {
            free.strike(hertz(note), loud, pan, seed);
        }
    }

    fn drum(&mut self, low: f32, loud: f32) {
        if let Some(free) = self.drums.iter_mut().min_by(|a, b| a.level().total_cmp(&b.level())) {
            free.hit(low, loud);
        }
    }

    pub fn sting(&mut self, sting: Sting) {
        let bell = |note: i32, after: f32, loud: f32| Tone::bell(hertz(note), loud, after);
        match sting {
            Sting::Good => {
                for (n, degree) in [0, 2, 4, 7].into_iter().enumerate() {
                    let tone = bell(self.note(degree) + 24, n as f32 * 0.09, 0.2);
                    self.tone(tone);
                }
            }
            Sting::Born => {
                for (n, degree) in [4, 7].into_iter().enumerate() {
                    let tone = bell(self.note(degree) + 24, n as f32 * 0.12, 0.13);
                    self.tone(tone);
                }
            }
            Sting::Gold => {
                for (n, degree) in [0, 2, 4, 6, 7, 9].into_iter().enumerate() {
                    let tone = bell(self.note(degree) + 24, n as f32 * 0.07, 0.17);
                    self.tone(tone);
                }
            }
            Sting::Ill | Sting::Hell => {
                let root = self.note(0) - 24;
                self.tone(Tone::growl(hertz(root), 0.3));
                self.tone(Tone::growl(hertz(root + if sting == Sting::Hell { 6 } else { 1 }), 0.24));
                self.drum(52.0, 0.9);
            }
            Sting::Boom => {
                self.drum(34.0, 1.5);
                self.drum(60.0, 1.0);
                self.crackle = 1.0;
                self.tone(Tone::growl(hertz(self.note(0) - 24), 0.35));
            }
        }
    }

    /// What starts on a step of the bar: the chord, the bass, the harp, the flute, the drums.
    fn on_step(&mut self) {
        self.step = (self.step + 1) % STEPS;
        let t = self.tension;
        if self.step == 0 {
            self.bar += 1;
            if self.bar.is_multiple_of(4) {
                // A new way through the chords, in the temper the world is in now.
                self.temper = if t < 0.36 { 0 } else if t < 0.68 { 1 } else { 2 };
                self.way = WAYS[self.temper][(self.throw() * 3.0) as usize % 3];
            }
            let degree = self.way[self.bar % 4] as i32;
            let high = if self.mood.stage == 1 { 12 } else { 0 };
            let chord = [self.note(degree) - 12, self.note(degree + 2) - 12, self.note(degree + 4) - 12, self.note(degree + 7) - 12 + high];
            self.pad.chord(chord.map(hertz), 0.5 - 0.2 * t);
            self.tone(Tone::bass(hertz(self.note(degree) - 24), 0.3));
            self.compose(degree);
        }
        let degree = self.way[self.bar % 4] as i32;
        if self.step == 8 && t > 0.3 {
            self.tone(Tone::bass(hertz(self.note(degree + 4) - 24), 0.22));
        }
        // The harp: a few notes while all is well, a steady run in a golden age, a low hurry in trouble.
        let golden = self.mood.stage == 1;
        let plays = if t > 0.62 { true } else if golden { self.step.is_multiple_of(2) } else { self.step.is_multiple_of(2) && self.throw() < 0.42 - 0.2 * self.mood.night };
        if plays {
            let climb = [0, 2, 4, 7, 9, 7, 4, 2][(self.step / if t > 0.62 { 1 } else { 2 }) % 8];
            let octave = if t > 0.62 { -12 } else { 12 };
            let loud = if self.step.is_multiple_of(4) { 0.2 } else { 0.13 } * (0.7 + 0.5 * t);
            let pan = self.throw() * 1.2 - 0.6;
            let note = self.note(degree + climb) + octave;
            self.pluck(note, loud, pan);
        }
        if let Some(&(_, at, long)) = self.phrase.iter().find(|(on, ..)| *on == self.step) {
            let seconds = long as f32 * self.step_seconds();
            let note = self.note(at) + 12;
            self.tone(Tone::flute(hertz(note), 0.11 + 0.05 * (1.0 - t), seconds));
        }
        if t > 0.5 {
            let hard = t > 0.8;
            let beats: &[usize] = if hard { &[0, 3, 6, 8, 11, 14] } else { &[0, 8] };
            if beats.contains(&self.step) {
                self.drum(if self.step == 0 { 48.0 } else { 62.0 }, (t - 0.4) * if self.step == 0 { 1.2 } else { 0.8 });
            }
        }
    }

    /// The flute's phrase for a bar: sometimes none, else a few notes that walk the scale from a note of the chord.
    fn compose(&mut self, chord: i32) {
        self.phrase.clear();
        let t = self.tension;
        if self.throw() > 0.66 - 0.3 * t {
            return;
        }
        let mut at = chord + [0, 2, 4][(self.throw() * 3.0) as usize % 3];
        if (at - self.last_degree).abs() > 5 {
            at = self.last_degree + (at - self.last_degree).signum() * 2;
        }
        let mut step = if self.throw() < 0.5 { 0 } else { 2 };
        while step < STEPS {
            let long = [2, 2, 4, 4, 6][(self.throw() * 5.0) as usize % 5].min(STEPS - step);
            self.phrase.push((step, at, long));
            step += long;
            at += [-2, -1, -1, 1, 1, 2][(self.throw() * 6.0) as usize % 6];
            at = at.clamp(chord - 3, chord + 9);
            if self.throw() < 0.25 {
                step += 2;
            }
        }
        self.last_degree = at;
    }

    fn step_seconds(&self) -> f32 {
        let beats = 64.0 + 44.0 * self.tension + if self.mood.stage == 1 { 8.0 } else { 0.0 };
        60.0 / beats / 4.0
    }

    /// The next samples, left and right by turns, each within -1 to 1.
    pub fn render(&mut self, out: &mut [f32]) {
        let dt = 1.0 / RATE as f32;
        for pair in out.as_chunks_mut::<2>().0 {
            let wanted = match self.mood.stage {
                2 => 1.0,
                1 => 0.08,
                _ => (1.0 - self.mood.harmony).clamp(0.0, 1.0) * 0.85 + 0.25 * self.mood.fire,
            };
            self.tension += (wanted.min(1.0) - self.tension) * dt * 0.12;
            self.into_step += dt;
            if self.into_step >= self.step_seconds() {
                self.into_step = if self.into_step > 10.0 { 0.0 } else { self.into_step - self.step_seconds() };
                self.on_step();
            }
            self.clock += dt;
            let (mut left, mut right, mut wet) = (0.0, 0.0, 0.0);
            let pad = self.pad.next(dt);
            left += pad.0;
            right += pad.1;
            wet += (pad.0 + pad.1) * 0.35;
            for pluck in &mut self.plucks {
                let (l, r) = pluck.next();
                left += l;
                right += r;
                wet += (l + r) * 0.4;
            }
            for tone in &mut self.tones {
                let v = tone.next(dt);
                left += v;
                right += v;
                wet += v * 0.5;
            }
            for drum in &mut self.drums {
                let v = drum.next(dt, &mut self.noise);
                left += v;
                right += v;
                wet += v * 0.25;
            }
            // The place itself.
            let white = self.noise.signed();
            let gust = 0.5 + 0.5 * sine(self.clock * 0.07) * sine(self.clock * 0.031 + 0.3);
            self.wind += (white - self.wind) * (0.012 + 0.02 * gust);
            let air = self.wind * (0.05 + 0.07 * gust + 0.1 * self.mood.snow);
            self.rain += (white - self.rain) * 0.45;
            let wet_air = (white - self.rain) * 0.09 * self.mood.rain;
            if self.noise.unit() < self.mood.fire * 0.004 {
                self.crackle = 1.0;
            }
            self.crackle *= 0.9985;
            let burning = white * self.crackle * self.crackle * 0.22 + self.wind * self.mood.fire * 0.25;
            // Crickets by night, a bird now and then by day, neither in winter.
            let mut small = 0.0;
            if self.mood.season != 3 {
                let trill = (sine(self.clock * 23.0) * 0.5 + 0.5).powi(6) * (sine(self.clock * 0.9) * 0.5 + 0.5);
                small += sine(self.clock * 4400.0) * trill * 0.012 * self.mood.night;
                if self.chirp <= 0.0 && self.noise.unit() < 0.000_012 * (1.0 - self.mood.night) * (1.0 - self.tension) {
                    self.chirp = 0.22;
                }
                if self.chirp > 0.0 {
                    self.chirp -= dt;
                    small += sine(self.clock * (2600.0 + 1400.0 * sine(self.chirp * 21.0))) * self.chirp * 0.16;
                }
            }
            let place = air + wet_air + burning + small;
            let (rl, rr) = self.reverb.next(wet * 0.5);
            let both = |dry: f32, room: f32| ((dry + place + room * 0.55) * 0.9).tanh();
            *pair = [both(left, rl), both(right, rr)];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(music: &mut Music, seconds: f32) -> Vec<f32> {
        let mut out = vec![0.0; (seconds * RATE as f32) as usize * 2];
        for block in out.chunks_mut(2940) {
            music.render(block);
        }
        out
    }

    fn loudness(samples: &[f32]) -> f32 {
        (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt()
    }

    #[test]
    fn it_plays_within_bounds_and_in_blocks_as_in_one() {
        let (mut a, mut b) = (Music::new(3), Music::new(3));
        let blocks = play(&mut a, 6.0);
        let mut whole = vec![0.0; blocks.len()];
        b.render(&mut whole);
        assert_eq!(blocks, whole);
        assert!(blocks.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
        let level = loudness(&blocks);
        assert!((0.02..0.5).contains(&level), "{level}");
        assert!(blocks.chunks(2).any(|p| (p[0] - p[1]).abs() > 0.01), "the two ears differ");
    }

    #[test]
    fn trouble_is_faster_and_louder_than_peace_and_a_blow_is_heard() {
        let mut calm = Music::new(5);
        calm.set(Mood { harmony: 0.95, ..Mood::default() });
        let mut hell = Music::new(5);
        hell.set(Mood { harmony: 0.05, stage: 2, fire: 0.8, ..Mood::default() });
        play(&mut calm, 30.0);
        play(&mut hell, 30.0);
        assert!(hell.step_seconds() < calm.step_seconds() * 0.8);
        assert!(hell.tension > 0.85 && calm.tension < 0.2);
        let (quiet, loud) = (loudness(&play(&mut calm, 8.0)), loudness(&play(&mut hell, 8.0)));
        assert!(loud > quiet * 1.15, "{quiet} {loud}");
        let before = loudness(&play(&mut calm, 0.6));
        calm.sting(Sting::Boom);
        assert!(loudness(&play(&mut calm, 0.6)) > before * 1.5);
    }
}
