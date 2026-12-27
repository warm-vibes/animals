//! The voices of the creatures: a wordless talk of hums, murmurs, questions and cries. A buzz like that of vocal
//! folds goes through three moving formants, so that it is always a mouth that is heard and never an instrument.
//! Every kind has its tongue, everybody its own throat and its own favourite word, and nobody says a thing the
//! same way twice. They hum in the key of the music.

use crate::compose::Controls;
use crate::land::pick;
use crate::scene::{dullness, Age, Ears, Feel, Slot, Source, SourceKind, SLOTS};
use crate::voices::{hz, lfo, pan, pole, saw, sin32, step, table, Buf, Rng, Svf, BLOCK, SR, TINY};

const TICK: f32 = BLOCK as f32 / SR;
/// How often the creatures think of what to say, in control ticks, and the seconds between two such thoughts.
const THINK: u32 = 32;
const THOUGHT: f32 = TICK * THINK as f32;
/// The most that sound at once, all together, and of those the most that merely chat.
const MOUTHS: usize = 8;
const CHATTING: usize = 2;
/// The most syllables of one utterance.
const MOST: usize = 9;
/// How loud a voice beside the camera is.
const VOICE: f32 = 0.66;
/// What changes for somebody is taken up only when they are at least so loud here: a cry given once in a life is
/// kept until the listener is near enough to hear it.
const HEARD: f32 = 0.01;
/// So many may whimper at once, one after another; past them one more in so many seconds, and nobody twice in so many.
const WHIMPERS: f32 = 3.0;
const WHIMPER_EVERY: f32 = 4.0;
const WHIMPER_AGAIN: f32 = 20.0;
/// No voice goes higher than this.
const TOP: f32 = 1500.0;

// ----------------------------------------------------------------------------------------------- the tongue

/// What a mouth can hold: open vowels, and two closed hums.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Vowel {
    A,
    E,
    I,
    O,
    U,
    Uh,
    M,
    N,
}

/// Three formants of a grown human-sized mouth in Hz, and how much of each is let out.
type Shape = [f32; 6];

impl Vowel {
    const fn shape(self) -> Shape {
        match self {
            Self::A => [760.0, 1280.0, 2650.0, 1.0, 0.75, 0.30],
            Self::E => [520.0, 1850.0, 2600.0, 1.0, 0.65, 0.35],
            Self::I => [310.0, 2250.0, 3000.0, 1.0, 0.50, 0.35],
            Self::O => [500.0, 880.0, 2500.0, 1.0, 0.75, 0.15],
            Self::U => [340.0, 760.0, 2300.0, 1.0, 0.50, 0.08],
            Self::Uh => [570.0, 1350.0, 2500.0, 1.0, 0.60, 0.22],
            Self::M => [265.0, 1000.0, 2200.0, 0.80, 0.10, 0.03],
            Self::N => [280.0, 1600.0, 2500.0, 0.75, 0.13, 0.05],
        }
    }
}

fn between(a: Shape, b: Shape, t: f32) -> Shape {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// How a syllable begins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Onset {
    /// At once, softly.
    Soft,
    M,
    N,
    H,
    Y,
    W,
    /// Lips that open with a little burst.
    P,
    /// A roll.
    R,
}

type Sound = (Onset, Vowel, Vowel);

/// What the kinds differ by.
struct Tongue {
    /// The middle of the voice, as a MIDI number.
    pitch: f32,
    /// How much shorter than a human's the mouth is.
    tract: f32,
    /// A syllable in seconds.
    pace: f32,
    /// How far the melody of the talk goes.
    range: f32,
    breath: f32,
    loud: f32,
    /// Up to where the buzz is bright.
    edge: f32,
    sounds: [Sound; 6],
    /// The fewest and the most syllables of a remark.
    long: (u32, u32),
}

const fn tongue(kind: SourceKind) -> &'static Tongue {
    use Onset::{Soft, H, M, N, P, R, W, Y};
    use Vowel as V;
    match kind {
        SourceKind::Fox => &Tongue {
            pitch: 61.5,
            tract: 1.20,
            pace: 0.145,
            range: 1.7,
            breath: 0.10,
            loud: 0.72,
            edge: 3800.0,
            sounds: [(N, V::I, V::A), (H, V::A, V::A), (Soft, V::E, V::E), (Y, V::A, V::E), (N, V::E, V::A), (H, V::E, V::I)],
            long: (2, 5),
        },
        SourceKind::Wolf => &Tongue {
            pitch: 43.5,
            tract: 0.86,
            pace: 0.36,
            range: 0.8,
            breath: 0.12,
            loud: 1.15,
            edge: 1900.0,
            sounds: [(Soft, V::O, V::U), (R, V::U, V::O), (W, V::O, V::Uh), (M, V::O, V::M), (H, V::A, V::O), (M, V::M, V::M)],
            long: (1, 3),
        },
        SourceKind::Hare => &Tongue {
            pitch: 72.0,
            tract: 1.50,
            pace: 0.085,
            range: 2.0,
            breath: 0.14,
            loud: 0.80,
            edge: 4500.0,
            sounds: [(P, V::I, V::I), (P, V::I, V::E), (P, V::Uh, V::I), (Soft, V::O, V::O), (P, V::E, V::E), (N, V::I, V::I)],
            long: (2, 6),
        },
        SourceKind::Grouse => &Tongue {
            pitch: 64.5,
            tract: 1.28,
            pace: 0.19,
            range: 1.2,
            breath: 0.10,
            loud: 0.82,
            edge: 2900.0,
            sounds: [(R, V::Uh, V::U), (R, V::U, V::U), (P, V::U, V::O), (Soft, V::U, V::U), (R, V::O, V::U), (P, V::O, V::Uh)],
            long: (2, 4),
        },
        _ => &Tongue {
            pitch: 51.5,
            tract: 1.0,
            pace: 0.29,
            range: 1.0,
            breath: 0.16,
            loud: 0.90,
            edge: 2200.0,
            sounds: [(M, V::M, V::Uh), (M, V::M, V::M), (H, V::O, V::U), (Soft, V::O, V::O), (M, V::A, V::Uh), (H, V::Uh, V::M)],
            long: (2, 4),
        },
    }
}

// ----------------------------------------------------------------------------------------------- the throat

/// What is one's own: made from the id, the size and the age, so it needs no keeping.
#[derive(Clone, Copy)]
struct Throat {
    pitch: f32,
    tract: f32,
    pace: f32,
    breath: f32,
    wave: f32,
    depth: f32,
    creak: f32,
    loud: f32,
    edge: f32,
    range: f32,
    /// The word one is known by.
    word: [Sound; 3],
    word_len: usize,
}

impl Throat {
    fn of(s: &Source) -> Self {
        let t = tongue(s.kind);
        let mut own = Rng::new((u64::from(s.id) << 8 | s.kind as u64) ^ 0x5EED_0F1E);
        for _ in 0..4 {
            own.bits();
        }
        let (up, small, quick, creak) = match s.age {
            Age::Young => (5.5, 1.16, 0.82, 0.0),
            Age::Grown => (0.0, 1.0, 1.0, 0.0),
            Age::Old => (-1.8, 0.98, 1.22, 0.45 + 0.25 * own.unit()),
        };
        let size = s.size.log2();
        Self {
            pitch: t.pitch + own.signed() * 2.6 + up - 6.0 * size,
            tract: t.tract * (1.0 + 0.07 * own.signed()) * small * (-0.3 * size).exp2(),
            pace: t.pace * (0.86 + 0.3 * own.unit()) * quick * (0.2 * size).exp2(),
            breath: t.breath * (0.6 + 0.9 * own.unit()) + if s.age == Age::Old { 0.08 } else { 0.0 },
            wave: 4.6 + 1.5 * own.unit() - if s.age == Age::Old { 0.7 } else { 0.0 },
            depth: 0.16 + 0.16 * own.unit() + if s.age == Age::Old { 0.12 } else { 0.0 },
            creak,
            loud: t.loud,
            edge: t.edge * (0.85 + 0.35 * own.unit()),
            range: t.range,
            word: std::array::from_fn(|_| t.sounds[own.below(6) as usize]),
            word_len: 2 + own.below(2) as usize,
        }
    }
}

// ----------------------------------------------------------------------------------------------- what is said

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Say {
    /// A remark to nobody in particular.
    Murmur,
    Question,
    Answer,
    /// "Oh!"
    Oh,
    Chuckle,
    /// A little tune of one's own, in the key of the music.
    Hum,
    /// The tune a mother has for her young.
    Lullaby,
    /// A mouth full of grass, and content with it.
    Munch,
    Sigh,
    Snore,
    Gasp,
    /// The cries of a flight.
    Alarm,
    /// Low, to oneself, on a trail.
    Stalk,
    Coo,
    Whimper,
    LastBreath,
    FirstCry,
    /// What everyone says to a newborn.
    Aww,
    Howl,
}

#[derive(Clone, Copy)]
struct Syllable {
    onset: Onset,
    from: Vowel,
    to: Vowel,
    len: f32,
    /// The silence after it.
    rest: f32,
    /// The pitch at its start, its middle and its end, in semitones from the middle of the voice.
    p: [f32; 3],
    loud: f32,
    /// How much of it is air: 1 is a whisper.
    air: f32,
    wave: f32,
    roll: f32,
    /// Goes over into the next without a break.
    tied: bool,
}

impl Syllable {
    const fn of(sound: Sound, len: f32, p: [f32; 3]) -> Self {
        Self { onset: sound.0, from: sound.1, to: sound.2, len, rest: 0.0, p, loud: 1.0, air: 0.0, wave: 0.3, roll: 0.0, tied: false }
    }
}

#[derive(Clone, Copy)]
struct Line {
    s: [Syllable; MOST],
    n: usize,
    loud: f32,
    /// How much more of it the room gives back.
    room: f32,
}

impl Line {
    const fn new(loud: f32) -> Self {
        Self { s: [Syllable::of((Onset::Soft, Vowel::M, Vowel::M), 0.1, [0.0; 3]); MOST], n: 0, loud, room: 0.0 }
    }

    const fn push(&mut self, s: Syllable) {
        if self.n < MOST {
            self.s[self.n] = s;
            self.n += 1;
        }
    }

    fn seconds(&self) -> f32 {
        self.s[..self.n].iter().map(|s| s.len + s.rest).sum()
    }
}

/// The key of the music just now.
#[derive(Clone, Copy)]
struct Key {
    tonic: u8,
    scale: [i8; 7],
}

impl Key {
    /// The `k`th of the five notes that go with any chord, counted from the tonic nearest to `around`.
    fn note(&self, around: f32, k: i32) -> f32 {
        let mut tonic = f32::from(self.tonic % 12);
        while tonic + 8.0 < around {
            tonic += 12.0;
        }
        let degree = [0, 1, 2, 4, 5][k.rem_euclid(5) as usize];
        tonic + 12.0 * k.div_euclid(5) as f32 + f32::from(self.scale[degree])
    }
}

/// The melody of a remark: from 0 at its start to 1 at its end, in semitones.
fn tells(u: f32) -> f32 {
    1.8 - 4.6 * u
}

fn asks(u: f32) -> f32 {
    if u < 0.55 { 0.5 - 2.5 * u } else { -0.9 + (u - 0.55) * 14.0 }
}

fn agrees(u: f32) -> f32 {
    -1.5 + 4.5 * u - 2.0 * u * u
}

/// `n` syllables of talk along a melody, with one's own word in it now and then.
fn talk(l: &mut Line, n: u32, th: &Throat, kind: SourceKind, melody: fn(f32) -> f32, rng: &mut Rng) {
    let sounds = &tongue(kind).sounds;
    let own = rng.chance(0.45);
    let accent = rng.below(n);
    for i in 0..n {
        let sound = if own { th.word[i as usize % th.word_len] } else { sounds[rng.below(6) as usize] };
        let last = i + 1 == n;
        let stress = if i == accent { 1.0 } else { 0.0 };
        let len = th.pace * (0.75 + 0.5 * rng.unit() + 0.25 * stress) * if last { 1.45 } else { 1.0 };
        let at = |u: f32| (melody((i as f32 + u) / n as f32) + 1.6 * stress * (1.0 - (2.0 * u - 1.0).abs())) * th.range;
        let off = rng.signed() * 0.5;
        l.push(Syllable {
            rest: if last { 0.0 } else { th.pace * (0.06 + 0.3 * rng.unit() * rng.unit()) },
            loud: 0.72 + 0.28 * stress + 0.08 * rng.signed(),
            wave: if last { 0.8 } else { 0.1 },
            roll: if sound.0 == Onset::R { 0.85 } else { 0.0 },
            ..Syllable::of(sound, len, [at(0.0) + off, at(0.5) + off, at(1.0) + off])
        });
    }
}

/// A tune of held hums in the key: `steps` walks the five notes.
fn tune(l: &mut Line, steps: &[i32], long: f32, th: &Throat, key: &Key, open: bool, rng: &mut Rng) {
    use Vowel as V;
    let n = steps.len();
    for (i, k) in steps.iter().enumerate() {
        let note = key.note(th.pitch - 1.0, *k) - th.pitch;
        let last = i + 1 == n;
        let sound = match rng.below(4) {
            _ if !open => (Onset::M, V::M, V::M),
            0 => (Onset::M, V::M, V::O),
            1 => (Onset::M, V::U, V::M),
            _ => (Onset::M, V::M, V::M),
        };
        let len = long * (0.8 + 0.35 * rng.unit()) * if last { 1.9 } else { 1.0 };
        // Every note is found from just under it, the last one is let sink.
        let p = [note - 0.7, note, if last { note - 0.4 } else { note }];
        l.push(Syllable { wave: 1.0, loud: if last { 0.85 } else { 0.95 }, tied: !last && rng.chance(0.6), rest: if last { 0.0 } else { 0.03 }, ..Syllable::of(sound, len, p) });
    }
}

/// What is said, sound by sound. The same dice give the same words and the same tune to any throat, which is how
/// an answer takes up what was asked; `turn` moves a tune along the scale.
fn line(say: Say, who: &Source, th: &Throat, key: &Key, turn: i32, rng: &mut Rng) -> Line {
    use Onset::{Soft, H, M, N, R, W, Y};
    use Vowel as V;
    let kind = who.kind;
    let (least, most) = tongue(kind).long;
    let pace = th.pace;
    let mut l = Line::new(0.7);
    match say {
        Say::Murmur => talk(&mut l, least + rng.below(most - least + 1), th, kind, tells, rng),
        Say::Question => {
            talk(&mut l, 1 + rng.below(least + 1), th, kind, asks, rng);
            l.loud = 0.7;
        }
        Say::Answer => {
            if rng.chance(0.4) {
                // "Mm-hmm."
                l.push(Syllable { rest: 0.03, ..Syllable::of((M, V::M, V::M), 0.12 + pace * 0.4, [-0.8, -1.0, -1.4]) });
                l.push(Syllable { wave: 0.6, ..Syllable::of((H, V::M, V::M), 0.16 + pace * 0.7, [1.5, 3.2, 2.2]) });
            } else {
                talk(&mut l, 1 + rng.below(least + 1), th, kind, agrees, rng);
            }
        }
        Say::Oh => {
            l.loud = 0.75;
            let jump = 3.0 + 2.0 * rng.unit();
            l.push(Syllable { wave: 0.4, ..Syllable::of((Soft, V::O, V::U), 0.13 + pace * 0.6, [jump * 0.4, jump, -1.5]) });
        }
        Say::Chuckle => {
            let n = 3 + rng.below(3);
            let vowel = [V::A, V::E, V::Uh][rng.below(3) as usize];
            for i in 0..n {
                let p = (3.5 - 1.5 * i as f32) * th.range * 0.8 + rng.signed() * 0.4;
                let onset = if i == 0 && kind == SourceKind::Fox { N } else { H };
                l.push(Syllable { rest: 0.035 + 0.02 * rng.unit(), loud: 1.0 - 0.12 * i as f32, air: 0.12, ..Syllable::of((onset, vowel, vowel), 0.075 + pace * 0.25, [p + 1.0, p, p - 1.2]) });
            }
        }
        Say::Hum => {
            l.loud = 0.72;
            let mut k = rng.below(4) as i32;
            let mut steps = [0; 5];
            let n = 3 + rng.below(3) as usize;
            for s in &mut steps[..n] {
                *s = k + turn;
                k = (k + [-2, -1, -1, 1, 1, 2][rng.below(6) as usize]).clamp(-1, 4);
            }
            steps[n - 1] = turn + [0, 2, 3][rng.below(3) as usize];
            tune(&mut l, &steps[..n], 0.24 + 0.55 * pace, th, key, true, rng);
        }
        Say::Lullaby => {
            l.loud = 0.68;
            // Always down in the end, as to somebody who should sleep.
            let steps = [[4, 3, 2, 3, 2, 0], [2, 3, 2, 1, 1, 0], [3, 4, 3, 2, 1, 0]][rng.below(3) as usize];
            tune(&mut l, &steps[..4 + rng.below(3) as usize], 0.34 + 0.6 * pace, th, key, rng.chance(0.5), rng);
        }
        Say::Munch => {
            l.loud = 0.5;
            for _ in 0..2 + rng.below(3) {
                let p = -2.0 + rng.signed();
                l.push(Syllable { rest: 0.10 + 0.08 * rng.unit(), loud: 0.7 + 0.2 * rng.unit(), air: 0.2, ..Syllable::of((N, V::Uh, V::M), 0.07 + 0.12 * pace, [p + 0.8, p, p - 0.8]) });
            }
            l.push(Syllable { wave: 0.5, ..Syllable::of((M, V::M, V::M), 0.28 + pace * 0.8, [0.0, 1.8, -0.8]) });
        }
        Say::Sigh => {
            l.loud = 0.5;
            let v = [V::A, V::Uh, V::O][rng.below(3) as usize];
            l.push(Syllable { air: 0.92, loud: 0.30, rest: 0.10, ..Syllable::of((H, V::I, V::E), 0.32, [0.0, 2.0, 3.0]) });
            l.push(Syllable { air: 0.45, wave: 0.3, ..Syllable::of((H, v, V::U), 0.5 + pace * 1.4, [3.0, 0.0, -5.0]) });
        }
        Say::Snore => {
            l.loud = 0.4;
            l.push(Syllable { air: 0.55, roll: 0.7, loud: 0.55, rest: 0.22, ..Syllable::of((Soft, V::M, V::N), 0.65 + pace * 0.6, [-5.0, -4.0, -2.0]) });
            l.push(Syllable { air: 0.85, loud: 0.5, ..Syllable::of((W, V::U, V::U), 0.7 + pace * 0.6, [6.0, 5.0, 2.0]) });
        }
        Say::Gasp => {
            l.loud = 0.9;
            let up = 5.0 + 3.0 * rng.unit();
            l.push(Syllable { air: 0.75, rest: 0.02, loud: 0.7, ..Syllable::of((H, V::E, V::A), 0.10 + 0.2 * pace, [0.0, up * 0.6, up]) });
            l.push(Syllable { air: 0.15, ..Syllable::of((Soft, V::A, V::E), 0.11 + 0.35 * pace, [up, up + 1.5, up - 3.0]) });
        }
        Say::Alarm => {
            l.loud = 0.85;
            for i in 0..2 + rng.below(3) {
                let up = 6.0 + 2.5 * rng.unit() - 0.6 * i as f32;
                let sound = [(Y, V::A, V::E), (H, V::A, V::A), (Soft, V::I, V::E)][rng.below(3) as usize];
                l.push(Syllable { rest: 0.05 + 0.06 * rng.unit(), air: 0.22, wave: 0.0, ..Syllable::of(sound, 0.07 + 0.32 * pace, [up - 2.5, up + 1.0, up - 3.0]) });
            }
        }
        Say::Stalk => {
            l.loud = 0.42;
            if kind == SourceKind::Fox {
                for i in 0..2 {
                    let p = -3.0 - 1.5 * i as f32;
                    l.push(Syllable { rest: 0.08, air: 0.35, ..Syllable::of((H, V::E, V::E), 0.10, [p + 1.0, p, p - 1.0]) });
                }
            } else {
                l.push(Syllable { roll: 0.75, air: 0.18, wave: 0.0, ..Syllable::of((R, V::U, V::O), 0.55 + 0.9 * pace, [-5.0, -3.5 + rng.unit(), -6.0]) });
            }
        }
        Say::Coo => {
            l.loud = 0.62;
            if kind == SourceKind::Grouse {
                l.push(Syllable { roll: 0.95, tied: true, ..Syllable::of((R, V::Uh, V::U), 0.42 + 0.2 * rng.unit(), [-2.0, -1.0, 0.0]) });
            }
            let top = 3.5 + 2.5 * rng.unit();
            l.push(Syllable { wave: 0.8, tied: true, ..Syllable::of((Soft, V::U, V::O), 0.20 + 0.8 * pace, [-1.0, top * 0.7, top]) });
            l.push(Syllable { wave: 1.3, air: 0.1, ..Syllable::of((Soft, V::O, V::U), 0.30 + 1.1 * pace, [top, top - 1.5, if rng.chance(0.5) { top + 2.0 } else { -2.0 }]) });
        }
        Say::Whimper => {
            l.loud = 0.55;
            for i in 0..1 + rng.below(3) {
                let p = 5.0 - 1.4 * i as f32 + rng.unit();
                l.push(Syllable { wave: 2.0, air: 0.25, rest: 0.10 + 0.12 * rng.unit(), loud: 0.95 - 0.18 * i as f32, ..Syllable::of((M, V::I, V::Uh), 0.20 + 0.6 * pace, [p - 0.5, p + 0.8, p - 3.5]) });
            }
        }
        Say::LastBreath => {
            l.loud = 0.55;
            l.room = 0.35;
            l.push(Syllable { air: 0.35, wave: 1.6, loud: 0.8, rest: 0.45, ..Syllable::of((M, V::U, V::Uh), 0.45 + pace, [3.0, 2.0, 0.0]) });
            l.push(Syllable { air: 0.65, wave: 1.0, loud: 0.6, ..Syllable::of((H, V::Uh, V::U), 1.3 + pace, [0.5, -2.5, -7.0]) });
        }
        Say::FirstCry => {
            l.loud = 0.85;
            l.room = 0.15;
            l.push(Syllable { air: 0.6, loud: 0.5, rest: 0.12, ..Syllable::of((H, V::I, V::I), 0.09, [2.0, 4.0, 5.0]) });
            for i in 0..2 + rng.below(2) {
                let p = 2.0 + 1.5 * i as f32;
                l.push(Syllable { wave: 2.2, rest: 0.09, air: 0.08, ..Syllable::of((W, V::A, V::E), 0.20 + 0.5 * pace + 0.06 * i as f32, [p - 3.0, p + 2.0, p - 2.0]) });
            }
            l.push(Syllable { wave: 1.0, loud: 0.8, ..Syllable::of((M, V::M, V::I), 0.22 + 0.4 * pace, [1.0, 2.0, 7.0]) });
        }
        Say::Aww => {
            l.loud = 0.6;
            l.room = 0.1;
            let top = 4.0 + 2.0 * rng.unit();
            l.push(Syllable { wave: 0.6, air: 0.15, ..Syllable::of((Soft, V::A, V::O), 0.42 + 1.1 * pace, [top - 2.0, top, -2.5]) });
        }
        Say::Howl => {
            l.loud = 0.42;
            l.room = 0.6;
            // Everyone in the pack holds a note of its own, and all of them are in the key.
            let top = key.note(th.pitch + 11.0, [0, 3, 2, 4, -1][turn.rem_euclid(5) as usize]) - th.pitch;
            let held = 1.3 + 1.3 * rng.unit();
            l.push(Syllable { tied: true, wave: 0.0, loud: 0.75, ..Syllable::of((W, V::U, V::O), 0.55 + 0.25 * rng.unit(), [top - 9.0, top - 3.0, top + 0.6]) });
            if rng.chance(0.4) {
                // A break in the voice, a step up and home again.
                l.push(Syllable { tied: true, wave: 0.6, ..Syllable::of((Soft, V::O, V::O), 0.45, [top + 2.2, top + 2.0, top]) });
            }
            l.push(Syllable { tied: true, wave: 1.4, ..Syllable::of((Soft, V::O, V::O), held, [top, top, top - 0.3]) });
            l.push(Syllable { wave: 0.8, air: 0.2, loud: 0.8, ..Syllable::of((Soft, V::O, V::U), 0.8 + 0.4 * rng.unit(), [top - 0.3, top - 2.5, top - 8.0]) });
        }
    }
    l
}

// ----------------------------------------------------------------------------------------------- the mouth

/// One voice that sounds: the buzz, the breath and the formants of whoever speaks through it.
#[derive(Clone, Copy)]
struct Mouth {
    on: bool,
    slot: usize,
    serial: u32,
    chat: bool,
    th: Throat,
    line: Line,
    at: usize,
    t: f32,
    rng: Rng,
    // What control sets and render follows.
    pitch: f32,
    inc: f32,
    inc_to: f32,
    ph: u32,
    odd: bool,
    cycle: f32,
    shake: f32,
    vib: u32,
    roll: u32,
    form: [Svf; 3],
    shape: Shape,
    g: [f32; 3],
    g_to: [f32; 3],
    amp: f32,
    amp_to: f32,
    voiced: f32,
    voiced_to: f32,
    air: f32,
    air_to: f32,
    creak: f32,
    tilt: f32,
    tilt_a: f32,
    hiss: f32,
    far: [f32; 2],
    far_a: f32,
    pl: f32,
    pr: f32,
    wet: f32,
}

fn soft(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

impl Mouth {
    fn new(seed: u64) -> Self {
        Self {
            on: false,
            slot: 0,
            serial: 0,
            chat: false,
            th: Throat::of(&Source::default()),
            line: Line::new(0.0),
            at: 0,
            t: 0.0,
            rng: Rng::new(seed),
            pitch: 0.0,
            inc: 0.0,
            inc_to: 0.0,
            ph: 0,
            odd: false,
            cycle: 1.0,
            shake: 1.0,
            vib: 0,
            roll: 0,
            form: [Svf::default(); 3],
            shape: Vowel::M.shape(),
            g: [0.0; 3],
            g_to: [0.0; 3],
            amp: 0.0,
            amp_to: 0.0,
            voiced: 0.0,
            voiced_to: 0.0,
            air: 0.0,
            air_to: 0.0,
            creak: 0.0,
            tilt: 0.0,
            tilt_a: 0.2,
            hiss: 0.0,
            far: [0.0; 2],
            far_a: 0.5,
            pl: 0.7,
            pr: 0.7,
            wet: 0.0,
        }
    }

    fn speak(&mut self, slot: usize, serial: u32, chat: bool, th: Throat, line: Line) {
        let first = line.s[0];
        *self = Self {
            on: true,
            slot,
            serial,
            chat,
            th,
            line,
            pitch: first.p[0],
            shape: opening(first.onset, first.from).unwrap_or_else(|| first.from.shape()),
            ph: self.rng.bits() as u32,
            vib: self.rng.bits() as u32,
            tilt_a: pole(th.edge),
            creak: th.creak,
            ..Self::new(self.rng.bits())
        };
        self.inc = step(hz(th.pitch + self.pitch).min(TOP));
        self.inc_to = self.inc;
    }

    /// Where the voice is in what it says: the mouth, the pitch, the loudness of this moment.
    fn control(&mut self, ears: &Ears) {
        self.t += TICK;
        while self.at < self.line.n && self.t >= self.line.s[self.at].len + self.line.s[self.at].rest {
            self.t -= self.line.s[self.at].len + self.line.s[self.at].rest;
            self.at += 1;
        }
        if self.at >= self.line.n {
            self.amp_to = 0.0;
            if self.amp < 1.0e-5 || self.t > 0.5 {
                self.on = false;
            }
            return;
        }
        let s = self.line.s[self.at];
        let u = (self.t / s.len).min(1.0);
        // The mouth.
        let mut shape = between(s.from.shape(), s.to.shape(), soft(u));
        if let Some(shut) = opening(s.onset, s.from) {
            let opens = match s.onset {
                Onset::M | Onset::N => soft((self.t - 0.03) / 0.06),
                _ => soft(self.t / (s.len * 0.5).min(0.12)),
            };
            shape = between(shut, shape, opens);
        }
        for (now, to) in self.shape.iter_mut().zip(shape) {
            *now += (to - *now) * 0.06;
        }
        // The pitch, with a wave that grows in as a held note goes on.
        let line = if u < 0.5 { s.p[0] + (s.p[1] - s.p[0]) * soft(u * 2.0) } else { s.p[1] + (s.p[2] - s.p[1]) * soft(u * 2.0 - 1.0) };
        self.pitch += (line - self.pitch) * 0.05;
        self.vib = self.vib.wrapping_add(lfo(self.th.wave));
        let wave = sin32(table(), self.vib) * self.th.depth * s.wave * soft((self.t - 0.08) / 0.25);
        let f0 = hz(self.th.pitch + self.pitch + wave).min(TOP);
        self.inc_to = step(f0);
        for k in 0..3 {
            // A singer opens the mouth so that the lowest formant is never under the note.
            let f = (self.shape[k] * self.th.tract).max(if k == 0 { f0 * 1.05 } else { 0.0 });
            self.form[k].set(f, [4.5, 8.0, 10.0][k]);
            // The buzz falls with its overtones, and is lifted back most of the way: a phone has to say it too.
            self.g_to[k] = self.shape[3 + k] * (f / f0).max(1.0).powf(0.7);
        }
        // The loudness.
        let rise = if self.at > 0 && self.line.s[self.at - 1].tied { 1.0 } else { soft(self.t / (s.len * 0.3).min(0.035)) };
        let fall = if s.tied { 1.0 } else { soft((s.len - self.t) / (s.len * 0.45).min(0.12)) };
        let shut = if s.onset == Onset::P && self.t < 0.012 { 0.0 } else { 1.0 };
        self.roll = self.roll.wrapping_add(lfo(23.0 + 2.0 * self.th.tract));
        let beat = 0.5 + 0.5 * sin32(table(), self.roll);
        let roll = 1.0 - s.roll * beat * beat;
        self.amp_to = self.line.loud * s.loud * self.th.loud * rise * fall * shut * roll * VOICE;
        let puff = match s.onset {
            Onset::H => 1.0 - soft(self.t / 0.07),
            Onset::P => 0.8 * (1.0 - soft((self.t - 0.012) / 0.02)),
            _ => 0.0,
        };
        self.air_to = (self.th.breath + s.air * 0.9 + puff * 0.8).min(1.3);
        self.voiced_to = (1.0 - s.air * 0.95) * (1.0 - 0.85 * puff);
        // The way to the listener.
        let slot = &ears.slots[self.slot];
        if !slot.used || slot.serial != self.serial {
            self.amp_to = 0.0;
            return;
        }
        self.amp_to *= ears.gain(slot);
        self.far_a = dullness(slot.near);
        (self.pl, self.pr) = pan(slot.pan);
        self.wet = 0.10 + 0.5 * (1.0 - slot.near) + self.line.room;
    }

    fn render(&mut self, n: usize, l: &mut Buf, r: &mut Buf, send: &mut Buf) {
        for i in 0..n {
            let before = self.ph;
            self.inc += (self.inc_to - self.inc) * 0.03;
            let inc = self.inc * self.shake;
            self.ph = self.ph.wrapping_add(inc as u32);
            if self.ph < before {
                // No two beats of a throat are the same, and an old one drops every other.
                self.odd = !self.odd;
                self.shake = 1.0 + 0.006 * self.rng.signed() * (1.0 + 2.5 * self.creak);
                self.cycle = (1.0 + 0.05 * self.rng.signed()) * if self.odd { 1.0 - self.creak } else { 1.0 };
            }
            self.amp += (self.amp_to - self.amp) * 0.008;
            self.voiced += (self.voiced_to - self.voiced) * 0.01;
            self.air += (self.air_to - self.air) * 0.01;
            let buzz = saw(self.ph, inc as u32) * self.cycle;
            self.tilt += self.tilt_a * (buzz - self.tilt) + TINY;
            // The breath comes in puffs as the folds open.
            let gate = if self.ph < 1 << 31 { 1.0 } else { 0.45 };
            self.hiss += 0.45 * (self.rng.signed() - self.hiss);
            let x = self.tilt * self.voiced + self.hiss * self.air * gate * 0.8;
            let mut y = self.tilt * self.voiced * 0.10;
            for k in 0..3 {
                self.g[k] += (self.g_to[k] - self.g[k]) * 0.01;
                let v = self.form[k].band(x) * self.g[k];
                y += if k == 1 { -v } else { v };
            }
            y *= self.amp;
            self.far[0] += self.far_a * (y - self.far[0]) + TINY;
            self.far[1] += self.far_a * (self.far[0] - self.far[1]) + TINY;
            let y = self.far[1];
            l[i] += y * self.pl;
            r[i] += y * self.pr;
            send[i] += y * self.wet;
        }
    }
}

/// The mouth as it is before some sounds open.
const fn opening(onset: Onset, to: Vowel) -> Option<Shape> {
    match onset {
        Onset::M | Onset::P => Some(Vowel::M.shape()),
        Onset::N => Some(Vowel::N.shape()),
        Onset::Y => Some(Vowel::I.shape()),
        Onset::W => Some(Vowel::U.shape()),
        Onset::R => Some(Vowel::Uh.shape()),
        Onset::H => Some(to.shape()),
        Onset::Soft => None,
    }
}

// ----------------------------------------------------------------------------------------------- the company

/// Something that will be said in a moment.
#[derive(Clone, Copy)]
struct Plan {
    wait: f32,
    slot: usize,
    serial: u32,
    say: Say,
    dice: u64,
    turn: i32,
    /// How many times it has gone back and forth already.
    round: u8,
}

/// A voice as it began, for the trace: the middle of its first sound, and how loud it reached the listener.
#[derive(Debug, Clone, Copy)]
pub struct Said {
    pub midi: u8,
    pub loud: u8,
}

pub struct Creatures {
    rng: Rng,
    mouths: [Mouth; MOUTHS],
    plans: [Option<Plan>; 12],
    ticks: u32,
    /// The seconds before anyone speaks of its own accord, and how much has been said lately.
    gap: f32,
    tired: f32,
    /// A quiet stretch goes on for so long, and the next one comes in so long.
    lull: f32,
    next_lull: f32,
    howl_in: f32,
    /// How many have whimpered lately.
    pained: f32,
    /// Who has already given its first cry or its last breath.
    once: [(u32, u8); 64],
    once_at: usize,
    pub said: [Option<Said>; 8],
}

impl Creatures {
    pub fn new(seed: u64) -> Self {
        let mut rng = Rng::new(seed ^ 0xC0A1);
        Self {
            mouths: std::array::from_fn(|_| Mouth::new(rng.bits())),
            plans: [None; 12],
            ticks: 0,
            gap: 1.2,
            tired: 0.0,
            lull: 0.0,
            next_lull: 40.0,
            howl_in: 5.0,
            pained: 0.0,
            once: [(0, 0); 64],
            once_at: 0,
            said: [None; 8],
            rng,
        }
    }

    pub fn control(&mut self, ears: &mut Ears, c: &Controls, tonic: u8, scale: &[i8; 7]) {
        self.ticks = self.ticks.wrapping_add(1);
        if self.ticks.is_multiple_of(THINK) {
            self.think(ears, c, &Key { tonic, scale: *scale });
        }
        for m in self.mouths.iter_mut().filter(|m| m.on) {
            m.control(ears);
        }
    }

    pub fn render(&mut self, n: usize, l: &mut Buf, r: &mut Buf, send: &mut Buf) {
        for m in self.mouths.iter_mut().filter(|m| m.on) {
            m.render(n, l, r, send);
        }
    }

    fn plan(&mut self, slot: usize, s: &Slot, say: Say, wait: f32) {
        let dice = self.rng.bits();
        self.put(Plan { wait, slot, serial: s.serial, say, dice, turn: 0, round: 0 });
    }

    fn put(&mut self, plan: Plan) {
        if let Some(free) = self.plans.iter_mut().find(|p| p.is_none()) {
            *free = Some(plan);
        }
    }

    /// Whether this has not happened to that one yet.
    fn first(&mut self, s: &Source, what: u8) -> bool {
        let mark = (s.id, what * 8 + s.kind as u8 + 1);
        if self.once.contains(&mark) {
            return false;
        }
        self.once[self.once_at] = mark;
        self.once_at = (self.once_at + 1) & 63;
        true
    }

    fn think(&mut self, ears: &mut Ears, c: &Controls, key: &Key) {
        self.react(ears);
        for i in 0..self.plans.len() {
            let Some(plan) = &mut self.plans[i] else { continue };
            plan.wait -= THOUGHT;
            if plan.wait <= 0.0 {
                let plan = *plan;
                self.plans[i] = None;
                self.speak(ears, &plan, false, key);
            }
        }
        self.howls(ears, c);
        self.chat(ears, c, key);
    }

    /// What has changed for somebody is heard at once.
    fn react(&mut self, ears: &mut Ears) {
        // A whole litter does not cry in one voice.
        let mut cry = 0.3;
        self.pained = (self.pained - THOUGHT / WHIMPER_EVERY).max(0.0);
        for i in 0..SLOTS {
            let s = ears.slots[i];
            if !s.used || !s.src.kind.is_creature() || s.was == Some(s.src.feel) || ears.gain(&s) < HEARD {
                continue;
            }
            ears.slots[i].was = Some(s.src.feel);
            match s.src.feel {
                // The fear of one goes through all of them in a third of a second.
                Feel::Afraid if s.was.is_some() && s.startled <= 0.0 => {
                    ears.slots[i].startled = 9.0;
                    let wait = 0.35 * self.rng.unit();
                    self.plan(i, &s, Say::Gasp, wait);
                    self.gap = self.gap.min(1.2);
                }
                Feel::Newborn if self.first(&s.src, 1) => {
                    if cry > 2.5 {
                        continue;
                    }
                    self.plan(i, &s, Say::FirstCry, cry);
                    cry += 0.9;
                    let mut wait = 1.9;
                    for (j, o) in ears.slots.iter().enumerate() {
                        let near = o.used && j != i && o.src.kind == s.src.kind && !matches!(o.src.feel, Feel::Newborn | Feel::Afraid | Feel::Dying | Feel::Hurt);
                        if near && wait < 3.2 {
                            self.plan(j, o, Say::Aww, wait);
                            wait += 0.35 + 0.4 * self.rng.unit();
                        }
                    }
                    self.gap = self.gap.max(4.0);
                }
                Feel::Dying if self.first(&s.src, 2) => {
                    self.plan(i, &s, Say::LastBreath, 0.3);
                    // Nobody chats over it.
                    self.lull = self.lull.max(6.0);
                }
                // Whoever was hurt before the listener came has whimpered already, and tells of it in its small talk.
                // Of a herd struck down at once a few are heard, one after another.
                Feel::Hurt if s.was.is_some() && s.sore <= 0.0 && self.pained <= WHIMPERS - 1.0 => {
                    ears.slots[i].sore = WHIMPER_AGAIN;
                    self.plan(i, &s, Say::Whimper, 0.25 + 0.6 * self.pained);
                    self.pained += 1.0;
                }
                _ => {}
            }
        }
    }

    /// By night a wolf that is at peace lifts its head, and the pack answers it, each on a note of its own.
    fn howls(&mut self, ears: &Ears, c: &Controls) {
        let sings = |s: &Slot| s.used && s.src.kind == SourceKind::Wolf && s.src.age != Age::Young && matches!(s.src.feel, Feel::Calm | Feel::Resting | Feel::Hunting | Feel::Courting) && ears.gain(s) > 0.0;
        if c.night < 0.5 || !ears.slots.iter().any(sings) {
            return;
        }
        self.howl_in -= THOUGHT;
        if self.howl_in > 0.0 {
            return;
        }
        self.howl_in = 45.0 + 50.0 * self.rng.unit();
        let start = self.rng.below(SLOTS as u32) as usize;
        let (mut wait, mut turn) = (0.0, self.rng.below(2) as i32);
        for k in 0..SLOTS {
            let i = (start + k) % SLOTS;
            let s = ears.slots[i];
            if sings(&s) && wait < 8.0 {
                let dice = self.rng.bits();
                self.put(Plan { wait, slot: i, serial: s.serial, say: Say::Howl, dice, turn, round: 9 });
                wait += 1.4 + 1.5 * self.rng.unit();
                turn += 1;
            }
        }
        self.gap = self.gap.max(wait + 3.0);
    }

    /// The small talk: seldom enough to be missed, with stretches of quiet, and more of it the closer one is.
    fn chat(&mut self, ears: &mut Ears, c: &Controls, key: &Key) {
        self.tired = (self.tired - THOUGHT / 25.0).max(0.0);
        self.lull = (self.lull - THOUGHT).max(0.0);
        self.next_lull -= THOUGHT;
        if self.next_lull <= 0.0 {
            self.lull = self.lull.max(7.0 + 9.0 * self.rng.unit());
            self.next_lull = 40.0 + 45.0 * self.rng.unit();
        }
        let mut w = [0.0; SLOTS];
        let (mut near, mut fear) = (0.0_f32, false);
        for s in &mut ears.slots {
            s.wait -= THOUGHT;
            s.startled -= THOUGHT;
            s.sore -= THOUGHT;
        }
        for (w, s) in w.iter_mut().zip(&ears.slots) {
            if !s.used || !s.src.kind.is_creature() {
                continue;
            }
            let g = ears.gain(s);
            if g < 0.004 {
                continue;
            }
            near += 1.0;
            let keen = match s.src.feel {
                Feel::Afraid => 3.0,
                Feel::Courting | Feel::WithYoung | Feel::Hurt => 1.6,
                Feel::Resting => 0.5,
                Feel::Hunting => 0.4,
                Feel::Dying => 0.0,
                _ => 1.0,
            };
            fear |= s.src.feel == Feel::Afraid;
            if s.wait <= 0.0 {
                *w = g.sqrt() * keen;
            }
        }
        self.gap -= THOUGHT;
        if self.gap > 0.0 || (self.lull > 0.0 && !fear) || self.mouths.iter().filter(|m| m.on && m.chat).count() >= CHATTING {
            return;
        }
        let Some(i) = pick(&w, &mut self.rng) else {
            self.gap = 0.4;
            return;
        };
        let s = ears.slots[i];
        let say = self.habit(&s.src, c);
        let plan = Plan { wait: 0.0, slot: i, serial: s.serial, say, dice: self.rng.bits(), turn: 0, round: 0 };
        let long = self.speak(ears, &plan, true, key);
        ears.slots[i].wait = if fear { 1.5 + 2.0 * self.rng.unit() } else { 7.0 + 8.0 * self.rng.unit() };
        self.gap = long
            + if fear {
                0.5 + 1.2 * self.rng.unit()
            } else {
                // Two alone talk on; a whole herd would only be a noise.
                let crowd = 1.0 + 0.06 * (near - 4.0).max(0.0);
                (1.4 + 3.6 * self.rng.unit()) * (1.0 + self.tired) * (2.0 - ears.close) * crowd * (1.0 + 0.6 * c.night)
            };
        if !fear {
            self.tired = (self.tired + 0.22).min(1.6);
        }
    }

    /// What one says of its own accord, by what it is doing.
    fn habit(&mut self, s: &Source, c: &Controls) -> Say {
        let u = self.rng.unit();
        let of = |list: &[(f32, Say)]| {
            let mut left = u;
            for (w, say) in list {
                left -= w;
                if left < 0.0 {
                    return *say;
                }
            }
            Say::Murmur
        };
        let laughs = matches!(s.kind, SourceKind::Fox | SourceKind::Hare);
        match s.feel {
            Feel::Calm if laughs => of(&[(0.30, Say::Question), (0.25, Say::Chuckle), (0.12, Say::Hum), (0.10, Say::Oh)]),
            Feel::Calm if s.kind == SourceKind::Grouse => of(&[(0.35, Say::Coo), (0.20, Say::Question), (0.10, Say::Hum)]),
            Feel::Calm => of(&[(0.28, Say::Question), (0.28, Say::Hum), (0.08, Say::Sigh), (0.06, Say::Oh)]),
            Feel::Grazing => of(&[(0.45, Say::Munch), (0.25, Say::Hum), (0.10, Say::Question)]),
            Feel::Resting if c.night > 0.5 => of(&[(0.45, Say::Snore), (0.35, Say::Sigh), (0.20, Say::Hum)]),
            Feel::Resting => of(&[(0.45, Say::Sigh), (0.35, Say::Hum), (0.08, Say::Snore)]),
            Feel::Afraid => of(&[(0.80, Say::Alarm), (0.20, Say::Gasp)]),
            Feel::Hunting => Say::Stalk,
            Feel::Courting => of(&[(0.65, Say::Coo), (0.15, Say::Hum), (0.10, Say::Question)]),
            Feel::WithYoung => of(&[(0.60, Say::Lullaby), (0.15, Say::Hum), (0.10, Say::Question)]),
            Feel::Hurt | Feel::Dying => Say::Whimper,
            Feel::Newborn => of(&[(0.45, Say::Question), (0.25, Say::Oh), (0.15, Say::Chuckle)]),
        }
    }

    /// Say it, if there is a mouth free and somebody to hear it, and think who might answer. The length of it.
    fn speak(&mut self, ears: &Ears, plan: &Plan, chat: bool, key: &Key) -> f32 {
        let s = ears.slots[plan.slot];
        let gain = ears.gain(&s);
        if !s.used || s.serial != plan.serial || gain < 0.002 {
            return 0.0;
        }
        let Some(m) = self.mouths.iter().position(|m| !m.on) else { return 0.0 };
        let th = Throat::of(&s.src);
        let mut dice = Rng::new(plan.dice);
        let l = line(plan.say, &s.src, &th, key, plan.turn, &mut dice);
        let long = l.seconds();
        self.mouths[m].speak(plan.slot, s.serial, chat, th, l);
        let said = Said { midi: (th.pitch + l.s[0].p[1]).clamp(0.0, 127.0) as u8, loud: (gain * l.loud * 127.0) as u8 };
        if let Some(free) = self.said.iter_mut().find(|s| s.is_none()) {
            *free = Some(said);
        }
        self.reply(ears, plan, &s, long);
        long
    }

    /// Someone near takes it up: the same words in its own voice, or its own thought about them.
    fn reply(&mut self, ears: &Ears, plan: &Plan, s: &Slot, long: f32) {
        let (chance, back) = match plan.say {
            Say::Murmur => (0.45, Say::Answer),
            Say::Question => (0.85, Say::Answer),
            Say::Answer => (0.30, Say::Answer),
            Say::Oh => (0.40, Say::Question),
            Say::Chuckle => (0.50, Say::Chuckle),
            Say::Hum => (0.40, Say::Hum),
            Say::Lullaby => (0.70, Say::Oh),
            Say::Coo => (0.70, Say::Coo),
            Say::Whimper => (0.35, Say::Murmur),
            _ => return,
        };
        if plan.round >= 3 || !self.rng.chance(chance / (1.0 + 0.6 * f32::from(plan.round))) {
            return;
        }
        let mut w = [0.0; SLOTS];
        for (i, (w, o)) in w.iter_mut().zip(&ears.slots).enumerate() {
            let free = o.used && i != plan.slot && o.src.kind.is_creature() && matches!(o.src.feel, Feel::Calm | Feel::Grazing | Feel::Resting | Feel::Courting | Feel::WithYoung | Feel::Newborn);
            let kin = if o.src.kind == s.src.kind { 1.0 } else { 0.12 };
            // The young answer a lullaby.
            let kin = if plan.say == Say::Lullaby && !(o.src.age == Age::Young || o.src.feel == Feel::Newborn) { 0.0 } else { kin };
            let g = ears.gain(o);
            if free && g > 0.01 {
                *w = g.sqrt() * kin;
            }
        }
        let Some(to) = pick(&w, &mut self.rng) else { return };
        // A tune is taken up with the same dice, a step or two along; talk is answered in one's own words.
        let tune = matches!(plan.say, Say::Hum);
        let dice = if tune { plan.dice } else { self.rng.bits() };
        let turn = if tune { (plan.turn + [-1, 1][self.rng.below(2) as usize]).clamp(-1, 1) } else { 0 };
        let wait = long + 0.12 + 0.4 * self.rng.unit();
        self.put(Plan { wait, slot: to, serial: ears.slots[to].serial, say: back, dice, turn, round: plan.round + 1 });
        self.gap = self.gap.max(wait + 1.5);
    }
}
