//! The conductor: the form of the music, its melodies, its accompaniment, its answers to what happens in the
//! world, and the composed ways from one state of the world to another. It works only at bar lines, at stings
//! and at changes of stage; what it writes are events with the sample each falls on.

use crate::score::{self, Bar2, Section, N};
use crate::theory::{bass_note, in_mask, lead_voices, nearest, pitch, rotate, snap, ChordSym, Key, Quality, Rung, Voicing};
use crate::voices::{Artic, DrumKind, Preset, Reed, Rng, SR};
use crate::{Chord, Note, Sting, RATE};

mod blows;
mod perform;

pub const THEME: u8 = 1;
pub const STING: u8 = 2;
pub const SLUR: u8 = 4;
pub const TRANSITION: u8 = 8;
pub const CHROMATIC: u8 = 16;
pub const GRACE: u8 = 32;
pub const FAR: u8 = 64;

/// The world as the music hears it: every value followed slowly, none raw.
#[derive(Debug, Clone, Copy)]
pub struct Controls {
    pub h2: f32,
    pub h8: f32,
    pub h30: f32,
    pub trend: f32,
    pub night: f32,
    pub rain: f32,
    pub snow: f32,
    pub fire: f32,
    pub season: u8,
    pub stage: u8,
}

#[derive(Debug, Clone, Copy)]
pub enum Kind {
    Str { voice: u8, artic: Artic },
    StrLevel { voice: u8 },
    StrDull,
    Choir { oo: bool },
    Bass { pizz: bool },
    Harp { harmonic: bool },
    HarpDamp,
    Struck(Preset),
    Lead { voice: u8, reed: Reed, slur: bool },
    LeadOff { voice: u8 },
    LeadDuck,
    Horn { voice: u8, brass: bool },
    Drum(DrumKind),
    Swell,
    Shaker,
    Boom,
    Release,
    Duck,
    Bird,
    BirdsQuiet,
}

#[derive(Debug, Clone, Copy)]
pub struct Event {
    pub at: u64,
    pub kind: Kind,
    pub midi: u8,
    pub vel: f32,
    pub len: u32,
    pub pan: f32,
    pub far: bool,
    pub keep: bool,
}

impl Event {
    pub const fn new(at: u64, kind: Kind, midi: u8, vel: f32, len: u32) -> Self {
        Self { at, kind, midi, vel, len, pan: 0.0, far: false, keep: false }
    }
}

/// What is to happen, soonest last, so that the next thing is taken from the end.
pub struct Events {
    ring: [Event; 256],
    len: usize,
    pub lost: u32,
}

impl Events {
    pub const fn new() -> Self {
        Self { ring: [Event::new(0, Kind::Release, 0, 0.0, 0); 256], len: 0, lost: 0 }
    }

    pub fn push(&mut self, e: Event) {
        if self.len == self.ring.len() {
            self.lost += 1;
            return;
        }
        let mut at = 0;
        while at < self.len && self.ring[at].at > e.at {
            at += 1;
        }
        self.ring.copy_within(at..self.len, at + 1);
        self.ring[at] = e;
        self.len += 1;
    }

    pub fn next_at(&self) -> u64 {
        if self.len == 0 { u64::MAX } else { self.ring[self.len - 1].at }
    }

    pub fn pop_due(&mut self, now: u64) -> Option<Event> {
        if self.len > 0 && self.ring[self.len - 1].at <= now {
            self.len -= 1;
            return Some(self.ring[self.len]);
        }
        None
    }

    /// Forget what was written for a bar that will not be played to its end.
    pub fn drop_cancellable(&mut self) {
        let mut kept = 0;
        for i in 0..self.len {
            if self.ring[i].keep || matches!(self.ring[i].kind, Kind::StrLevel { .. } | Kind::Choir { .. }) {
                self.ring[kept] = self.ring[i];
                kept += 1;
            }
        }
        self.len = kept;
    }
}

/// The last things written, for whoever wants to read the score: the oldest give way.
pub struct Ring<T: Copy, const M: usize> {
    items: [T; M],
    head: usize,
    len: usize,
}

impl<T: Copy, const M: usize> Ring<T, M> {
    pub const fn new(blank: T) -> Self {
        Self { items: [blank; M], head: 0, len: 0 }
    }

    pub fn push(&mut self, item: T) {
        self.items[(self.head + self.len) % M] = item;
        if self.len < M {
            self.len += 1;
        } else {
            self.head = (self.head + 1) % M;
        }
    }

    pub fn drain(&mut self, out: &mut [T]) -> usize {
        let n = self.len.min(out.len());
        for slot in out.iter_mut().take(n) {
            *slot = self.items[self.head];
            self.head = (self.head + 1) % M;
        }
        self.len -= n;
        n
    }
}

pub struct Sink {
    pub events: Events,
    pub notes: Ring<Note, 512>,
    pub chords: Ring<Chord, 64>,
}

/// The bar that is playing: the sample every tick of it falls on.
pub struct Clock {
    pub ticks: [u64; 49],
    pub tempo: f32,
    frac: f64,
    last: f64,
    pub lilt: bool,
}

impl Clock {
    pub const fn new() -> Self {
        Self { ticks: [0; 49], tempo: 60.0, frac: 0.0, last: 3675.0, lilt: false }
    }

    /// Lay out the bar that starts at `start`: the tempo moves to `target` by at most `slew` a beat, and with
    /// `ease` the last two beats hold back.
    pub fn plan(&mut self, start: u64, target: f32, slew: f32, ease: bool) {
        let mut at = start as f64 + self.frac;
        for beat in 0..4 {
            self.tempo += (target - self.tempo).clamp(-slew, slew);
            let bpm = if ease && beat >= 2 { self.tempo * 0.96 } else { self.tempo };
            let tick = 60.0 / f64::from(bpm.max(30.0)) * f64::from(RATE) / 12.0;
            for k in 0..12 {
                self.ticks[beat * 12 + k] = at as u64;
                at += tick;
            }
            self.last = tick;
        }
        self.ticks[48] = at as u64;
        self.frac = at - (at as u64) as f64;
    }

    pub fn at(&self, tick: i32) -> u64 {
        let tick = tick.max(0);
        if tick > 48 {
            return self.ticks[48] + (f64::from(tick - 48) * self.last) as u64;
        }
        let off = tick % 12;
        let swung = match off {
            3 => 4,
            6 => 8,
            9 => 10,
            o => o,
        };
        self.ticks[(if self.lilt && tick < 48 { tick - off + swung } else { tick }) as usize]
    }

    pub fn span(&self, tick: i32, len: i32) -> u32 {
        self.at(tick + len).saturating_sub(self.at(tick)) as u32
    }

    pub const fn next_bar(&self) -> u64 {
        self.ticks[48]
    }

    /// The tick that is sounding at `now`.
    pub fn tick_of(&self, now: u64) -> i32 {
        let mut t = 0;
        while t < 47 && self.ticks[t + 1] <= now {
            t += 1;
        }
        t as i32
    }

    /// The bar ends early, at this tick: something has broken in.
    pub fn cut(&mut self, tick: usize) {
        let at = self.ticks[tick.min(48)];
        self.ticks[tick.min(48)..].fill(at);
        self.frac = 0.0;
    }
}

/// The instruments a melody can be given to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Timbre {
    Flute,
    Clarinet,
    CorAnglais,
    Cello,
    Piano,
    Celesta,
    Horn,
    Harp,
    Harmonic,
    Glock,
    Kalimba,
    MusicBox,
    Tongue,
    Glass,
}

impl Timbre {
    /// The lowest and highest note it is given, and the middle of where it sings best.
    pub const fn range(self) -> (i32, i32, i32) {
        match self {
            Self::Flute => (67, 88, 79),
            Self::Clarinet => (55, 79, 67),
            Self::CorAnglais => (53, 74, 64),
            Self::Cello => (43, 67, 55),
            Self::Piano => (60, 88, 72),
            Self::Celesta | Self::MusicBox => (72, 96, 84),
            Self::Horn => (45, 69, 61),
            Self::Harp => (48, 84, 66),
            Self::Harmonic => (55, 79, 67),
            Self::Glock => (84, 103, 91),
            Self::Kalimba | Self::Glass => (60, 84, 72),
            Self::Tongue => (50, 74, 62),
        }
    }

    const fn wind(self) -> Option<Reed> {
        match self {
            Self::Flute => Some(Reed::Flute),
            Self::Clarinet => Some(Reed::Clarinet),
            Self::CorAnglais => Some(Reed::CorAnglais),
            Self::Cello => Some(Reed::Cello),
            Self::Glass => Some(Reed::Glass),
            _ => None,
        }
    }
}

/// A line of written notes, in scale steps: a motif, a phrase, eight bars of melody.
#[derive(Clone, Copy)]
pub struct Cell {
    n: [N; 48],
    len: usize,
}

impl Cell {
    const fn new() -> Self {
        Self { n: [N { tick: 0, len: 0, step: 0 }; 48], len: 0 }
    }

    fn of(src: &[N]) -> Self {
        let mut c = Self::new();
        for note in src {
            c.push(*note);
        }
        c
    }

    fn push(&mut self, note: N) {
        if self.len < self.n.len() {
            self.n[self.len] = note;
            self.len += 1;
        }
    }

    fn notes(&self) -> &[N] {
        &self.n[..self.len]
    }

    /// Add another line, `at` ticks on and `shift` steps up.
    fn add(&mut self, other: &Self, at: i16, shift: i8) {
        for note in other.notes() {
            self.push(N { tick: note.tick + at, len: note.len, step: note.step + shift });
        }
    }

    /// The notes that start in a span of ticks, counted from its start.
    fn slice(&self, from: i16, to: i16) -> Self {
        let mut c = Self::new();
        for note in self.notes() {
            if (from..to).contains(&note.tick) {
                c.push(N { tick: note.tick - from, len: note.len.min((to - note.tick) as u16), step: note.step });
            }
        }
        c
    }

    fn inverted(&self) -> Self {
        let mut c = *self;
        let axis = self.n[0].step;
        for note in &mut c.n[..self.len] {
            note.step = axis - (note.step - axis);
        }
        c
    }

    fn backwards(&self) -> Self {
        let mut c = *self;
        for i in 0..self.len {
            c.n[i].step = self.n[self.len - 1 - i].step;
        }
        c
    }

    fn augmented(&self) -> Self {
        let mut c = *self;
        for note in &mut c.n[..self.len] {
            note.tick *= 2;
            note.len *= 2;
        }
        c
    }

    /// The same a beat later, what falls off the end of its two bars left out.
    fn displaced(&self) -> Self {
        let mut c = Self::new();
        for note in self.notes() {
            if note.tick + 12 < 96 {
                c.push(N { tick: note.tick + 12, len: note.len.min((96 - note.tick - 12) as u16), step: note.step });
            }
        }
        c
    }

    /// The first long note turns about its upper neighbour.
    fn ornamented(&self) -> Self {
        let mut c = Self::new();
        let mut done = false;
        for note in self.notes() {
            if !done && note.len >= 18 && note.tick % 12 == 0 {
                c.push(N { tick: note.tick, len: 6, step: note.step });
                c.push(N { tick: note.tick + 6, len: 6, step: note.step + 1 });
                c.push(N { tick: note.tick + 12, len: note.len - 12, step: note.step });
                done = true;
            } else {
                c.push(*note);
            }
        }
        c
    }

    fn end(&self) -> i16 {
        self.notes().iter().map(|n| n.tick + n.len as i16).max().unwrap_or(0)
    }

    /// Whether a child of the genome may live: singable, short, at rest on a note of the chord of home.
    fn viable(&self) -> bool {
        if self.len < 3 || self.len > 8 {
            return false;
        }
        let steps = self.notes().iter().map(|n| n.step);
        let (lo, hi) = (steps.clone().min().unwrap_or(0), steps.clone().max().unwrap_or(0));
        let last = self.n[self.len - 1].step.rem_euclid(7);
        let plain = self.notes().iter().filter(|n| matches!(n.step.rem_euclid(7), 0 | 1 | 2 | 4 | 5)).count();
        let leaps = self.notes().windows(2).all(|w| (w[1].step - w[0].step).abs() <= 5);
        let order = self.notes().windows(2).all(|w| w[1].tick >= w[0].tick + w[0].len as i16);
        hi - lo <= 8 && matches!(last, 0 | 1 | 2 | 4) && plain * 5 >= self.len * 3 && leaps && order && self.notes().iter().any(|n| n.len >= 18) && self.end() <= 96
    }
}

/// The figures the harp or the piano plays under a melody.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fig {
    None,
    Harmonics,
    Roll,
    F1,
    F2,
    F3,
    Rain,
    Cradle,
}

#[derive(Clone, Copy)]
struct PNote {
    tick: i16,
    len: u16,
    midi: u8,
    vel: f32,
    voice: u8,
    timbre: Timbre,
    flags: u8,
}

/// Eight bars or so, planned whole before they start.
#[derive(Clone, Copy)]
struct Period {
    section: Section,
    idx: u8,
    nbars: u8,
    harm: [Bar2; 9],
    rung: Rung,
    e: [u8; 2],
    fig: Fig,
    pattern: Timbre,
    lead: Timbre,
    answer: Timbre,
    notes: [PNote; 96],
    n: usize,
    closed: bool,
    units: [u8; 2],
    thin: u8,
    lilt: bool,
    sub: u8,
    celesta: bool,
}

const BLANK_CHORD: ChordSym = ChordSym { root: 0, quality: Quality::Add9, bass: 0 };

impl Period {
    const fn blank(section: Section, idx: u8, rung: Rung) -> Self {
        Self {
            section,
            idx,
            nbars: 8,
            harm: [(BLANK_CHORD, None); 9],
            rung,
            e: [1, 1],
            fig: Fig::None,
            pattern: Timbre::Harp,
            lead: Timbre::Flute,
            answer: Timbre::Clarinet,
            notes: [PNote { tick: 0, len: 0, midi: 0, vel: 0.0, voice: 0, timbre: Timbre::Flute, flags: 0 }; 96],
            n: 0,
            closed: false,
            units: [0, 0],
            thin: 0,
            lilt: false,
            sub: 0,
            celesta: false,
        }
    }

    fn set_harm(&mut self, bars: &[Bar2]) {
        self.harm[..bars.len()].copy_from_slice(bars);
        self.nbars = bars.len() as u8;
    }

    fn chord_at(&self, tick: i16) -> ChordSym {
        let bar = (tick.max(0) / 48).min(i16::from(self.nbars) - 1) as usize;
        match self.harm[bar] {
            (_, Some(second)) if tick.rem_euclid(48) >= 24 => second,
            (first, _) => first,
        }
    }

    fn push(&mut self, note: PNote) {
        if self.n < self.notes.len() {
            self.notes[self.n] = note;
            self.n += 1;
        }
    }
}

/// Who plays a line, as which voice of the score, and how strongly.
#[derive(Clone, Copy)]
struct Part {
    tm: Timbre,
    voice: u8,
    flags: u8,
    vel: f32,
}

struct Ctx<'a> {
    c: &'a Controls,
    clock: &'a Clock,
    out: &'a mut Sink,
}

pub struct Composer {
    rng: Rng,
    key: Key,
    chapter: u32,
    template: usize,
    slot: usize,
    opening: bool,
    cur: Period,
    next: Period,
    has_next: bool,
    bar_in: u8,
    /// Bars played since the start, whatever they were.
    pub bars: u32,
    family_bars: u32,
    hell_step: u8,
    gold_step: u8,
    hymn_at: u64,
    gold_until: u64,
    now: u64,
    voicing: Voicing,
    chord: ChordSym,
    cscale: [i8; 7],
    levels: [f32; 4],
    artics: [Artic; 4],
    recent: [u8; 3],
    genome: [Cell; 3],
    wild: [u8; 3],
    uses: [u8; 3],
    /// The melodies of the last half hour, each as one number, so that none comes back whole.
    sung: [u64; 48],
    songs: usize,
    debut: u8,
    last_lead: Timbre,
    last_form: u8,
    fig_count: u32,
    rain_step: usize,
    energy: u8,
    choir: f32,
    choir_oo: bool,
    rot: [u8; 9],
    last_sting: u8,
    last_sting_at: u64,
    run: u8,
    hope_bar: u32,
    evolve_at: u64,
    evolves: u32,
    cabinet: u8,
    cabinet_debut: bool,
    hell_hit_at: u64,
    gold_hit_at: u64,
    /// How the voices stand in each half of the bar.
    halves: [Voicing; 2],
    /// The key the voices were last led in, and the note each string holds: 0 for none.
    led: Key,
    bowed: [u8; 4],
    /// Until which bar the strings mourn.
    loss: u32,
    soft_drums: bool,
    lead_rest: u32,
    was: [bool; 4],
    season: u8,
    h_then: f32,
    plea_turn: u8,
    doubled: bool,
}

fn mood_rung(h: f32, from: Rung) -> Rung {
    // Each threshold leans 0.04 toward staying where the music is.
    let i = from.index();
    let at = |edge: f32, rung: u8| if i >= rung { edge + 0.04 } else { edge - 0.04 };
    if h >= at(0.60, 2) {
        Rung::Ionian
    } else if h >= at(0.45, 3) {
        Rung::Mixolydian
    } else if h >= at(0.30, 4) {
        Rung::Dorian
    } else {
        Rung::Aeolian
    }
}

const HELL_CYCLE: [(Section, u8); 7] =
    [(Section::Pursuit, 0), (Section::Pursuit, 1), (Section::Dread, 0), (Section::Pursuit, 0), (Section::Pursuit, 1), (Section::Plea, 0), (Section::Surge, 0)];
const ASHES_CYCLE: [(Section, u8); 5] = [(Section::Dread, 0), (Section::Plea, 0), (Section::Dread, 0), (Section::Pursuit, 9), (Section::Plea, 0)];

impl Composer {
    pub fn new(seed: u64) -> Self {
        let tonic = 50 + (seed % 5) as u8;
        let blank = Period::blank(Section::Dawn, 1, Rung::Ionian);
        Self {
            rng: Rng::new(seed ^ 0xC0DE),
            key: Key { tonic, rung: Rung::Ionian },
            chapter: 0,
            template: (seed % 3) as usize,
            slot: 1,
            opening: true,
            cur: blank,
            next: blank,
            has_next: false,
            bar_in: 0,
            bars: 0,
            family_bars: 0,
            hell_step: 0,
            gold_step: 0,
            hymn_at: 0,
            gold_until: 0,
            now: 0,
            voicing: Voicing { notes: [tonic + 24, tonic + 16, tonic + 7, tonic], bass: tonic - 12, guide: tonic + 24 },
            chord: BLANK_CHORD,
            cscale: Rung::Ionian.scale(),
            levels: [0.0; 4],
            artics: [Artic::Sustain; 4],
            recent: [0; 3],
            genome: [Cell::of(score::WILD[0]), Cell::of(score::WILD[2]), Cell::of(score::WILD[5])],
            wild: [0, 2, 5],
            uses: [0; 3],
            sung: [0; 48],
            songs: 0,
            debut: 255,
            last_lead: Timbre::Clarinet,
            last_form: 0,
            fig_count: 0,
            rain_step: 0,
            energy: 1,
            choir: 0.0,
            choir_oo: false,
            rot: [0; 9],
            last_sting: 255,
            last_sting_at: 0,
            run: 0,
            hope_bar: 0,
            evolve_at: 0,
            evolves: 0,
            cabinet: 0,
            cabinet_debut: false,
            hell_hit_at: u64::MAX,
            gold_hit_at: u64::MAX,
            halves: [Voicing { notes: [tonic + 24, tonic + 16, tonic + 7, tonic], bass: tonic - 12, guide: tonic + 24 }; 2],
            led: Key { tonic: 0, rung: Rung::Ionian },
            bowed: [0; 4],
            loss: 0,
            soft_drums: false,
            lead_rest: 0,
            was: [false; 4],
            season: 0,
            h_then: 0.7,
            plea_turn: 0,
            doubled: false,
        }
    }

    pub const fn section(&self) -> Section {
        self.cur.section
    }

    pub const fn ashes(&self) -> bool {
        self.cur.section.family() == 2 && self.family_bars > 210
    }

    /// The scale of the bar, for what sings outside the score: the birds and the drops.
    pub const fn air(&self) -> (u8, &[i8; 7]) {
        (self.key.tonic, &self.cscale)
    }

    /// The strings have lost their place, and must be told their notes again.
    pub const fn forget(&mut self) {
        self.bowed = [0; 4];
        self.levels = [0.0; 4];
        self.choir = 0.0;
    }

    fn hope(&self, c: &Controls) -> f32 {
        let rain = if c.fire > 0.2 { 0.15 * c.rain } else { 0.0 };
        let good = if self.bars < self.hope_bar { 0.1 } else { 0.0 };
        ((c.h2 / 0.25).clamp(0.0, 1.0) + rain + good).clamp(0.0, 1.0)
    }

    /// How hard hell plays, 1 to 4.
    fn level(&self, c: &Controls) -> u8 {
        let intensity = (0.6 + 0.4 * c.fire - 0.5 * self.hope(c)).clamp(0.0, 1.0);
        if intensity < 0.35 {
            1
        } else if intensity < 0.55 {
            2
        } else if intensity < 0.75 {
            3
        } else {
            4
        }
    }

    /// The tempo the bar should move to, how fast it may move there, and whether its end holds back.
    fn tempo(&self, c: &Controls) -> (f32, f32, bool) {
        let p = &self.cur;
        let last = self.bar_in + 1 == p.nbars;
        match p.section.family() {
            2 => {
                let fast = (100.0 + 16.0 * c.fire - 12.0 * self.hope(c)).clamp(88.0, 116.0);
                match p.section {
                    Section::Plea => (58.0, 12.0, false),
                    Section::Onset => (fast, 7.0, false),
                    Section::Pursuit if p.idx == 9 => (88.0, 12.0, false),
                    _ => (fast, if self.bar_in == 0 { 12.0 } else { 0.5 }, false),
                }
            }
            1 => (66.0 * (1.0 - 0.05 * c.night), 1.5, last && p.section != Section::Sunrise),
            _ if p.section == Section::Rescue => (60.0, 6.0, false),
            _ => {
                let season = [2.0, 0.0, -2.0, -4.0][usize::from(c.season & 3)];
                let t = (60.0 + season) * (1.0 - 0.08 * c.night) * (1.0 - 0.06 * c.snow) * (1.0 - 0.03 * c.rain) * (1.0 + 0.10 * c.fire);
                (t.clamp(50.0, 68.0), 0.5, last && p.nbars >= 8)
            }
        }
    }

    /// The bar that starts now: the form moves on, the clock is laid out, the bar is written.
    pub fn bar(&mut self, c: &Controls, clock: &mut Clock, now: u64, out: &mut Sink) {
        self.now = now;
        let want = c.stage.min(2);
        if self.bars == 0 {
            self.season = c.season;
            // Whoever comes in the middle of a golden age, or of hell, hears that at once.
            let (section, idx) = match want {
                2 => (Section::Onset, 0),
                1 => (Section::Sunrise, 0),
                _ => (Section::Dawn, 1),
            };
            self.hell_step = 6;
            self.opening = want == 0;
            if want == 0 {
                self.key.rung = mood_rung(c.h8, Rung::Ionian);
            }
            self.cur = self.plan(section, idx, c);
            self.begin(c);
        } else {
            self.bar_in += 1;
            let family = self.cur.section.family();
            let fixed = matches!(self.cur.section, Section::Onset | Section::Rescue | Section::Sunrise | Section::Fade);
            let ended = self.bar_in >= self.cur.nbars;
            let broken = !fixed && !ended && family != want && !(family == 1 && want == 0);
            if broken || (ended && self.has_next && self.next.section.family() != want && self.next.section != Section::Rescue) {
                self.has_next = false;
            }
            if ended || broken {
                if !self.has_next {
                    let (section, idx) = self.advance(c);
                    self.next = self.plan(section, idx, c);
                }
                if broken {
                    out.events.push(Event::new(now, Kind::Release, 0, 0.0, 0));
                }
                self.cur = self.next;
                self.has_next = false;
                self.bar_in = 0;
                self.begin(c);
            }
        }
        self.bars += 1;
        self.family_bars += 1;
        let (target, slew, ease) = self.tempo(c);
        clock.lilt = self.cur.lilt;
        clock.plan(now, target, slew, ease);
        let mut x = Ctx { c, clock: &*clock, out };
        self.write(&mut x);
        if self.bar_in + 1 == self.cur.nbars {
            let (section, idx) = self.advance(c);
            self.next = self.plan(section, idx, c);
            self.has_next = true;
            self.pickups(&mut x);
        }
    }

    /// A period has become the one that plays.
    fn begin(&mut self, c: &Controls) {
        let p = &self.cur;
        self.key.rung = p.rung;
        let family = p.section.family();
        match p.section {
            Section::Onset | Section::Sunrise | Section::Rescue | Section::Fade => self.family_bars = 0,
            Section::Hymn if p.idx == 0 => self.hymn_at = self.now,
            _ => {}
        }
        if family == 1 {
            self.gold_until = self.now + 600 * u64::from(RATE);
        }
        if p.idx == 0 {
            self.h_then = c.h2;
        }
        self.lead_rest = 0;
    }

    /// What comes after the period that is playing.
    fn advance(&mut self, c: &Controls) -> (Section, u8) {
        let want = c.stage.min(2);
        let section = self.cur.section;
        let family = section.family();
        if want == 2 && family != 2 {
            self.hell_step = 6;
            return (Section::Onset, 0);
        }
        if want != 2 && family == 2 {
            return (Section::Rescue, 0);
        }
        if want == 1 && family == 0 {
            return (Section::Sunrise, u8::from(section == Section::Rescue));
        }
        if want == 0 && family == 1 {
            return (Section::Fade, 0);
        }
        match family {
            2 => {
                if self.family_bars > 210 {
                    self.hell_step = (self.hell_step + 1) % 5;
                    return ASHES_CYCLE[usize::from(self.hell_step)];
                }
                self.hell_step = (self.hell_step + 1) % 7;
                let (next, idx) = HELL_CYCLE[usize::from(self.hell_step)];
                if next == Section::Surge && self.hope(c) > 0.5 { (Section::Dread, 0) } else { (next, idx) }
            }
            1 => {
                let long = self.family_bars > 165;
                match (section, self.cur.idx) {
                    (Section::Sunrise, _) => (Section::Hymn, 0),
                    (Section::Hymn, 0) => (Section::Hymn, 1),
                    (Section::Hymn, _) => (Section::Glow, 0),
                    (Section::Glow, 0) if long => (Section::Glow, 1),
                    (Section::Glow, _) => (Section::Dance, 0),
                    (Section::Dance, 0) if !long => (Section::Dance, 1),
                    _ => {
                        self.gold_step = self.gold_step.wrapping_add(1);
                        if self.now.saturating_sub(self.hymn_at) > 180 * u64::from(RATE) { (Section::Hymn, 0) } else { (Section::Glow, 0) }
                    }
                }
            }
            _ => self.advance_calm(c),
        }
    }

    fn advance_calm(&mut self, c: &Controls) -> (Section, u8) {
        let section = self.cur.section;
        match section {
            Section::Rescue => return (Section::Relief, 0),
            Section::Relief | Section::Fade => {
                self.slot = 0;
                return (Section::Clearing, 0);
            }
            _ => {}
        }
        if section != Section::Turn && self.cur.idx + 1 < section.periods() && !(self.opening && section == Section::Dawn) {
            return (section, self.cur.idx + 1);
        }
        self.opening = false;
        if c.season & 3 != self.season && section != Section::Turn && section != Section::Bridge {
            self.season = c.season & 3;
            if self.slot >= 6 {
                self.slot = 8;
            }
            return (Section::Turn, 0);
        }
        self.slot += 1;
        if self.slot >= 10 {
            self.slot = 0;
            self.chapter += 1;
            self.template = (self.template + 1 + self.rng.below(2) as usize) % 3;
        }
        let mut next = score::TEMPLATES[self.template][self.slot];
        if next == Section::Bloom && c.h8 < 0.45 {
            next = Section::Thicket;
        }
        (next, 0)
    }

    fn pick_unit(&mut self, rung: Rung, open: bool, c: &Controls) -> &'static score::Unit {
        let all = score::units(rung);
        let mut total = 0.0;
        let weight = |u: &score::Unit, recent: &[u8; 3]| {
            if u.open != open || recent.contains(&u.id) {
                return 0.0;
            }
            let soft = matches!(u.bars[0].0.root, 5 | 8 | 9);
            if soft && (c.night > 0.5 || c.rain > 0.3) { 3.0 } else { 1.0 }
        };
        for u in all {
            total += weight(u, &self.recent);
        }
        let mut roll = self.rng.unit() * total;
        let mut chosen = all.iter().find(|u| u.open == open).unwrap_or(&all[0]);
        for u in all {
            let w = weight(u, &self.recent);
            if w > 0.0 {
                chosen = u;
                if roll < w {
                    break;
                }
                roll -= w;
            }
        }
        chosen
    }

    fn remember(&mut self, units: [u8; 2]) {
        self.recent = [self.recent[2], units[0], units[1]];
    }

    fn choose_lead(&mut self, c: &Controls) -> Timbre {
        let (h, s) = (c.h8, c.season & 3);
        let boost = |on: bool, by: f32| if on { by } else { 1.0 };
        let cabinet = [Timbre::Kalimba, Timbre::Kalimba, Timbre::MusicBox, Timbre::Tongue, Timbre::Glass][usize::from(self.cabinet.min(4))];
        let all = [Timbre::Flute, Timbre::Clarinet, Timbre::CorAnglais, Timbre::Cello, Timbre::Piano, Timbre::Celesta, cabinet];
        let mut w = [
            if c.night > 0.6 || h < 0.45 { 0.0 } else { (1.0 - c.night) * (1.0 - c.rain) * boost(s == 0, 1.5) },
            (0.6 + 0.4 * c.rain + 0.3 * c.night) * boost(s == 1, 1.5),
            (0.2 + 1.2 * (0.6 - h).max(0.0) + 0.3 * c.night) * boost(s == 2, 1.5),
            (0.2 + (0.5 - h).max(0.0)) * boost(s == 2, 1.3),
            0.4 + 0.5 * c.night + 0.4 * c.rain,
            if c.snow > 0.15 || s == 3 || c.night > 0.6 { (0.1 + 0.8 * c.snow) * boost(s == 3, 1.5) } else { 0.0 },
            if self.cabinet > 0 { 0.15 } else { 0.0 },
        ];
        if self.opening && self.bars < 10 && w[0] > 0.0 {
            // By day the theme is first heard on the flute.
            self.last_lead = Timbre::Flute;
            return Timbre::Flute;
        }
        if self.cabinet_debut {
            self.cabinet_debut = false;
            self.last_lead = cabinet;
            return cabinet;
        }
        for (i, t) in all.iter().enumerate() {
            if *t == self.last_lead {
                w[i] = 0.0;
            }
        }
        let total: f32 = w.iter().sum();
        let mut roll = self.rng.unit() * total;
        let mut pick = Timbre::Clarinet;
        for (i, t) in all.iter().enumerate() {
            if w[i] > 0.0 {
                pick = *t;
                if roll < w[i] {
                    break;
                }
                roll -= w[i];
            }
        }
        self.last_lead = pick;
        pick
    }

    fn answer_for(&mut self, lead: Timbre, c: &Controls) -> Timbre {
        let coin = self.rng.chance(0.5);
        match lead {
            Timbre::Flute => if coin { Timbre::Clarinet } else { Timbre::Harp },
            Timbre::Clarinet => if c.night < 0.5 && c.rain < 0.3 { Timbre::Flute } else { Timbre::Celesta },
            Timbre::CorAnglais => if coin { Timbre::Cello } else { Timbre::Harp },
            Timbre::Cello => Timbre::Piano,
            Timbre::Piano => Timbre::Celesta,
            Timbre::Celesta => Timbre::Harmonic,
            _ => Timbre::Clarinet,
        }
    }

    /// Give a line of steps its pitches over the period's chords, on one instrument, and write it into the
    /// period. A note on a strong place is moved onto what its chord allows; no leap is wider than a sixth
    /// but the first, none is a tritone. The line is refused whole if it would span more than a tenth.
    fn lay(&self, p: &mut Period, line: &Cell, at: i16, part: Part) -> bool {
        let Part { tm, voice, flags, vel } = part;
        if line.len == 0 {
            return true;
        }
        let scale = p.rung.scale();
        let (lo, hi, centre) = tm.range();
        let (mut least, mut most) = (i32::MAX, i32::MIN);
        for note in line.notes() {
            let o = pitch(0, &scale, i32::from(note.step));
            least = least.min(o);
            most = most.max(o);
        }
        let tonic = i32::from(self.key.tonic);
        let mut base = tonic;
        let mut best = i32::MAX;
        for k in -1..5 {
            let b = tonic + 12 * k;
            let cost = (b + (least + most) / 2 - centre).abs() + if b + least >= lo && b + most <= hi { 0 } else { 100 };
            if cost < best {
                best = cost;
                base = b;
            }
        }
        let start = p.n;
        let mut prev: Option<(i32, i16)> = None;
        let (mut low, mut high) = (i32::MAX, i32::MIN);
        for (i, note) in line.notes().iter().enumerate() {
            let tick = at + note.tick;
            let chord = p.chord_at(tick);
            let mut m = pitch(base, &chord.scale(p.rung), i32::from(note.step));
            let place = tick.rem_euclid(48);
            let strong = place == 0 || place == 24 || note.len >= 24;
            let direction = if i > 0 { i32::from(note.step - line.n[i - 1].step) } else { 0 };
            if tick >= 0 && strong && flags & (CHROMATIC | THEME) == 0 {
                let mask = if place == 0 { chord.tone_mask(p.rung) } else { chord.allowed_mask(p.rung) };
                m = snap(m, mask, self.key.tonic, direction);
            }
            if let Some((q, end)) = prev
                && tick - end < 12
                && flags & THEME == 0
            {
                let wide = (m - q).abs();
                if wide == 6 || wide > if i == 1 { 12 } else { 9 } {
                    let mask = if strong { chord.allowed_mask(p.rung) } else { chord.scale_mask(p.rung) };
                    let toward = if m > q { -1 } else { 1 };
                    for d in 1..9 {
                        let w = (m + toward * d - q).abs();
                        if in_mask(m + toward * d, mask, self.key.tonic) && w != 6 && w <= 9 {
                            m += toward * d;
                            break;
                        }
                    }
                }
            }
            while m < lo {
                m += 12;
            }
            while m > hi {
                m -= 12;
            }
            let len = match line.notes().get(i + 1) {
                Some(after) => note.len.min((after.tick - note.tick).max(1) as u16),
                None => note.len,
            };
            low = low.min(m);
            high = high.max(m);
            p.push(PNote { tick, len, midi: m as u8, vel, voice, timbre: tm, flags });
            prev = Some((m, tick + len as i16));
        }
        if high - low > 16 {
            p.n = start;
            return false;
        }
        true
    }

    fn sequence(&mut self, c: &Controls) -> i8 {
        if c.season & 3 == 0 || c.trend > 0.03 {
            1
        } else if c.season & 3 == 2 || c.trend < -0.03 || self.rng.chance(0.5) {
            -1
        } else {
            1
        }
    }

    /// A motif of the genome as it comes back this time: each return wears one change.
    fn varied(&mut self, g: usize, c: &Controls) -> Cell {
        let base = self.genome[g];
        let k = self.uses[g];
        self.uses[g] = k.wrapping_add(1);
        let mut shifted = Cell::new();
        match k % 6 {
            1 => base.displaced(),
            2 => base.inverted(),
            3 if c.season & 3 == 0 => base.ornamented(),
            4 => {
                shifted.add(&base, 0, 1);
                shifted
            }
            5 => {
                shifted.add(&base, 0, -1);
                shifted
            }
            _ => base,
        }
    }

    fn cadence(&mut self, line: &mut Cell, a: &Cell) {
        if self.rng.chance(0.5) {
            line.add(&Cell::of(&score::THEME[score::TAIL]), 0, 0);
        } else {
            line.add(&a.slice(0, 48), 288, 0);
            line.push(N { tick: 336, len: 36, step: 0 });
        }
    }

    /// Bend the last note of a phrase to the second or the fifth, so that it asks for an answer.
    fn open_end(line: &mut Cell) {
        if line.len == 0 {
            return;
        }
        let last = line.len - 1;
        let s = line.n[last].step;
        let mut best = 1;
        for cand in [1_i8, 4, -3, 8, -6] {
            if (cand - s).abs() < (best - s).abs() {
                best = cand;
            }
        }
        line.n[last].step = best;
    }

    fn wild_period(&mut self, g: usize, c: &Controls) -> Cell {
        let a = self.varied(g, c);
        let seq = self.sequence(c);
        let mut line = Cell::new();
        let form = if self.last_form == 0 && self.rng.chance(0.5) { 1 } else { 0 };
        self.last_form = form;
        line.add(&a, 0, 0);
        let mut second = Cell::new();
        second.add(&a, 0, seq);
        if form == 0 {
            Self::open_end(&mut second);
            line.add(&second, 96, 0);
            line.add(&a, 192, 0);
        } else {
            line.add(&second, 96, 0);
            let head = a.slice(0, 48);
            line.add(&head, 192, 0);
            line.add(&head, 240, 1);
        }
        self.cadence(&mut line, &a);
        line
    }

    fn plan(&mut self, section: Section, idx: u8, c: &Controls) -> Period {
        let mut p = Period::blank(section, idx, self.key.rung);
        match section.family() {
            2 => self.plan_hell(&mut p, c),
            1 => self.plan_gold(&mut p, c),
            _ => {
                for _ in 0..6 {
                    p = Period::blank(section, idx, self.key.rung);
                    self.plan_calm(&mut p, c);
                    if self.is_new(&p) {
                        break;
                    }
                }
            }
        }
        p
    }

    /// Whether the lead of a period has not been heard of late; what is new is remembered.
    fn is_new(&mut self, p: &Period) -> bool {
        let mut sum = 0xcbf2_9ce4_8422_2325_u64;
        let mut count = 0;
        for n in p.notes[..p.n].iter().filter(|n| n.voice == 0 && n.flags & THEME == 0 && n.tick >= 0) {
            for part in [n.tick as u64, u64::from(n.midi.wrapping_sub(self.key.tonic))] {
                sum = (sum ^ part).wrapping_mul(0x0100_0000_01b3);
            }
            count += 1;
        }
        if count < 3 {
            return true;
        }
        if self.sung.contains(&sum) {
            return false;
        }
        self.sung[self.songs % 48] = sum;
        self.songs += 1;
        true
    }

    fn plan_calm(&mut self, p: &mut Period, c: &Controls) {
        use Section::{Afterglow, Bloom, Bridge, Clearing, Dawn, Dialogue, Fade, Lullaby, Relief, Rescue, Song, Stillness, Stream, Thicket, Turn};
        let old = self.key.rung;
        let was_calm = !matches!(old, Rung::Lydian | Rung::Phrygian);
        let h = c.h8 - 0.15 * c.fire - if c.season & 3 == 2 { 0.05 } else { 0.0 };
        let truth = mood_rung(h, old);
        let rung = if !was_calm || matches!(p.section, Rescue | Relief | Fade) || (p.section == Clearing && self.cur.section == Relief) {
            Rung::Ionian
        } else if truth.index() > old.index() {
            old.darker()
        } else if truth.index() < old.index() {
            old.brighter()
        } else {
            old
        };
        p.rung = rung;
        let pivot = was_calm && rung != old;
        let r = rung.index();
        match p.section {
            Clearing | Stillness => {
                p.set_harm(&score::pedal(rung));
                p.units = [40 + r, 45 + r];
            }
            Song | Bloom | Thicket if p.idx == 0 => {
                p.set_harm(&score::theme_harmony(rung));
                p.units = [60 + r, 70 + r];
            }
            Bridge => {
                p.set_harm(&score::BRIDGE);
                p.units = [80, 81];
            }
            Turn => {
                p.set_harm(if r >= 3 { &score::TURN_MINOR } else { &score::TURN });
                p.units = [82, 82];
            }
            Rescue => {
                p.sub = u8::from(c.stage == 1);
                p.set_harm(&score::RESCUE[..if p.sub == 1 { 2 } else { 4 }]);
                p.units = [83, 83];
            }
            Relief => {
                let theme = score::theme_harmony(Rung::Ionian);
                p.harm[..4].copy_from_slice(&theme[4..]);
                p.harm[4..8].copy_from_slice(&score::BENEDICTION);
                p.units = [84, 85];
            }
            Fade => {
                p.set_harm(&score::FADE);
                p.units = [86, 86];
            }
            _ => {
                let (first, id) = if pivot {
                    let darker = rung.index() > old.index();
                    (score::pivot(old, darker), 50 + old.index() * 2 + u8::from(darker))
                } else {
                    let u = self.pick_unit(rung, true, c);
                    (u.bars, u.id)
                };
                self.recent = [self.recent[1], self.recent[2], id];
                let second = self.pick_unit(rung, false, c);
                p.harm[..4].copy_from_slice(&first);
                p.harm[4..8].copy_from_slice(&second.bars);
                p.units = [id, second.id];
                self.recent = [self.recent[1], self.recent[2], second.id];
            }
        }
        if !matches!(p.section, Dawn | Stream | Dialogue | Lullaby | Afterglow) || (matches!(p.section, Song | Bloom | Thicket) && p.idx == 0) {
            self.remember(p.units);
        }
        if p.section == Afterglow && self.now < self.gold_until && self.gold_until > 600 * u64::from(RATE) {
            // The island remembers its golden age: the lift, in the strings alone.
            p.harm[6] = score::LIFT[0];
            p.harm[7] = score::LIFT[1];
        }
        let cap = if c.snow > 0.3 {
            2
        } else if c.h8 < 0.35 || c.night > 0.6 {
            3
        } else {
            5
        };
        let (e0, e1, mut fig) = match (p.section, p.idx) {
            (Clearing, _) => (0, 1, Fig::Harmonics),
            (Dawn, 0) => (1, 1, Fig::Roll),
            (Dawn, _) => (1, 2, Fig::F1),
            (Song, 0) | (Stream, 0) => (2, 3, Fig::F2),
            (Song, _) => (3, 2, Fig::F2),
            (Stream, _) => (3, 2, Fig::F1),
            (Dialogue, _) | (Thicket, _) => (3, 3, Fig::F2),
            (Stillness, _) => (0, 0, Fig::Harmonics),
            (Bloom, 0 | 1) => (4, 4, Fig::F2),
            (Bloom, _) => (3, 2, Fig::F1),
            (Lullaby, _) => (2, 2, Fig::Cradle),
            (Afterglow, _) => (2, 1, Fig::F1),
            (Relief, _) => (2, 2, Fig::F1),
            (Rescue | Fade, _) => (2, 2, Fig::None),
            _ => (1, 1, Fig::Roll),
        };
        p.e = [e0.min(cap), e1.min(cap)];
        if c.night > 0.6 && matches!(p.section, Song | Stream) {
            fig = Fig::Cradle;
        }
        if c.rain >= 0.15 && matches!(fig, Fig::F1 | Fig::F2) {
            fig = Fig::Rain;
        }
        if c.snow > 0.3 && fig != Fig::None {
            fig = Fig::Harmonics;
        }
        p.fig = fig;
        p.pattern = if c.night > 0.5 || c.rain > 0.3 || (c.season & 3 == 2 && c.h8 < 0.6) { Timbre::Piano } else { Timbre::Harp };
        let head = Cell::of(&score::THEME[score::HEAD]);
        let tail = Cell::of(&score::THEME[score::TAIL]);
        let theme = Cell::of(&score::THEME);
        let rising = c.h2 - self.h_then >= 0.05;
        match (p.section, p.idx) {
            (Dawn, 1) => {
                p.answer = self.answer_for(self.last_lead, c);
                let tm = p.answer;
                self.lay(p, &head, 240, Part { tm, voice: 1, flags: 0, vel: 0.75 });
            }
            (Song | Bloom | Thicket, 0) => {
                p.lead = if p.section == Thicket {
                    self.last_lead = if self.last_lead == Timbre::Cello { Timbre::CorAnglais } else { Timbre::Cello };
                    self.last_lead
                } else {
                    self.choose_lead(c)
                };
                let tm = p.lead;
                self.lay(p, &theme, 0, Part { tm, voice: 0, flags: THEME, vel: 1.0 });
                p.closed = true;
                if p.section == Bloom {
                    self.counter(p, c);
                }
            }
            (Song, _) => {
                p.answer = self.answer_for(self.last_lead, c);
                let tm = p.answer;
                self.lay(p, &head, 48, Part { tm, voice: 1, flags: 0, vel: 0.75 });
                let tm = p.answer;
                self.lay(p, &tail, 0, Part { tm, voice: 1, flags: 0, vel: 0.7 });
            }
            (Stream, 0) => {
                p.lead = self.choose_lead(c);
                let line = self.wild_period(0, c);
                let tm = p.lead;
                if !self.lay(p, &line, 0, Part { tm, voice: 0, flags: 0, vel: 0.95 }) {
                    let plain = self.genome[0];
                    let tm = p.lead;
                    self.lay(p, &plain, 0, Part { tm, voice: 0, flags: 0, vel: 0.95 });
                    let tm = p.lead;
                    self.lay(p, &tail, 0, Part { tm, voice: 0, flags: 0, vel: 0.95 });
                }
                p.closed = true;
                if self.debut == 0 {
                    self.debut = 255;
                    p.thin = 2;
                }
            }
            (Stream, _) => {
                if !self.rng.chance(0.35 + 0.25 * c.night + 0.15 * c.snow) {
                    p.lead = self.last_lead;
                    let a = self.varied(0, c);
                    let seq = self.sequence(c);
                    let mut line = Cell::new();
                    line.add(&a, 96, 0);
                    line.add(&a, 192, seq);
                    line.add(&tail, 0, 0);
                    let tm = p.lead;
                    p.closed = self.lay(p, &line, 0, Part { tm, voice: 0, flags: 0, vel: 0.9 });
                }
            }
            (Dialogue, 0) => {
                p.lead = self.choose_lead(c);
                p.answer = self.answer_for(p.lead, c);
                let a = self.varied(1, c);
                let seq = self.sequence(c);
                let mut call = Cell::new();
                call.add(&a, 0, 0);
                call.add(&a, 192, seq);
                call.add(&tail, 0, 0);
                let tm = p.lead;
                p.closed = self.lay(p, &call, 0, Part { tm, voice: 0, flags: 0, vel: 0.95 });
                let mut reply = Cell::new();
                reply.add(&a.inverted(), 96, 0);
                reply.add(&tail, 0, -5);
                let tm = p.answer;
                self.lay(p, &reply, 0, Part { tm, voice: 1, flags: 0, vel: 0.8 });
                if self.debut == 1 {
                    self.debut = 255;
                    p.thin = 2;
                }
            }
            (Dialogue, _) => {
                p.answer = self.answer_for(self.last_lead, c);
                let a = self.genome[1].inverted();
                let mut line = Cell::new();
                line.add(&a, 0, 0);
                line.add(&a, 96, -1);
                let tm = p.answer;
                self.lay(p, &line, 0, Part { tm, voice: 1, flags: 0, vel: 0.8 });
            }
            (Bloom | Thicket, 1) => {
                p.lead = self.answer_for(self.last_lead, c);
                if matches!(p.lead, Timbre::Harp | Timbre::Harmonic) {
                    p.lead = Timbre::Clarinet;
                }
                let seq = self.sequence(c);
                let leap = Cell::of(&score::THEME[score::LEAP]);
                let mut line = Cell::new();
                line.add(&head.slice(0, 96), 0, 0);
                line.add(&head, 96, seq);
                line.add(&leap, 192, 0);
                line.add(&leap, 240, seq);
                line.add(&tail, 0, 0);
                let tm = p.lead;
                p.closed = self.lay(p, &line, 0, Part { tm, voice: 0, flags: 0, vel: 1.0 });
            }
            (Bloom | Thicket, _) => {
                p.answer = Timbre::Celesta;
                let tm = p.answer;
                self.lay(p, &tail, -192, Part { tm, voice: 1, flags: 0, vel: 0.7 });
                self.lay(p, &tail, 0, Part { tm: Timbre::Harp, voice: 1, flags: 0, vel: 0.7 });
            }
            (Lullaby, i) => {
                p.lead = if c.snow > 0.15 || c.season & 3 == 3 || self.rng.chance(0.4) {
                    Timbre::Celesta
                } else if c.night > 0.4 || c.rain > 0.2 || self.last_lead == Timbre::Clarinet {
                    Timbre::Piano
                } else {
                    Timbre::Clarinet
                };
                self.last_lead = p.lead;
                let slow = if i == 0 { self.genome[2].augmented() } else { self.varied(2, c).augmented() };
                let mut second = Cell::new();
                second.add(&slow, 0, if i == 0 { 0 } else { self.sequence(c) });
                let last = second.len - 1;
                second.n[last].step = 0;
                second.n[last].len = second.n[last].len.max(24);
                let mut line = Cell::new();
                line.add(&slow, 0, 0);
                line.add(&second, 192, 0);
                let tm = p.lead;
                p.closed = self.lay(p, &line, 0, Part { tm, voice: 0, flags: 0, vel: 0.8 });
                if self.debut == 2 {
                    self.debut = 255;
                    p.thin = 2;
                }
            }
            (Afterglow, _) => {
                self.lay(p, &tail, 0, Part { tm: Timbre::Celesta, voice: 1, flags: 0, vel: 0.7 });
            }
            (Stillness, _) if c.h8 > 0.6 => {
                self.lay(p, &head, 192, Part { tm: Timbre::Horn, voice: 1, flags: FAR, vel: 0.6 });
            }
            (Rescue, _) if p.sub == 0 => {
                p.lead = self.choose_lead(c);
                let line = Cell::of(&[N { tick: 84, len: 12, step: -3 }, N { tick: 96, len: 72, step: 2 }]);
                let tm = p.lead;
                self.lay(p, &line, 0, Part { tm, voice: 0, flags: TRANSITION, vel: 1.0 });
            }
            (Relief, _) => {
                p.lead = self.last_lead;
                let mut half = Cell::new();
                half.add(&Cell::of(&score::THEME[10..]), -192, 0);
                let tm = p.lead;
                self.lay(p, &half, 0, Part { tm, voice: 0, flags: THEME, vel: 0.95 });
                self.lay(p, &tail, 0, Part { tm: Timbre::Celesta, voice: 1, flags: 0, vel: 0.7 });
                p.closed = true;
            }
            _ => {}
        }
        if (rising || self.doubled) && p.closed {
            p.celesta = true;
            self.doubled = false;
        }
    }

    /// A second voice under the theme: thirds and sevenths of the chords, in halves, where a cello sings.
    fn counter(&self, p: &mut Period, c: &Controls) {
        let tm = if c.night > 0.5 { Timbre::Horn } else { Timbre::Cello };
        let tonic = i32::from(self.key.tonic);
        let mut last = 57;
        for half in 0..15_i16 {
            let tick = half * 24;
            let chord = p.chord_at(tick);
            let mask = chord.tone_mask(p.rung);
            let mut best = last;
            let mut least = i32::MAX;
            for m in 45..=64 {
                if !in_mask(m, mask, self.key.tonic) {
                    continue;
                }
                let over = (m - tonic - i32::from(chord.root)).rem_euclid(12);
                let cost = (m - last).abs() * 2 + if matches!(over, 3 | 4 | 10 | 11) { 0 } else { 3 } + if m == last { 2 } else { 0 };
                if cost < least {
                    least = cost;
                    best = m;
                }
            }
            p.push(PNote { tick, len: 24, midi: best as u8, vel: 0.5, voice: 2, timbre: tm, flags: 0 });
            last = best;
        }
    }

    fn plan_gold(&mut self, p: &mut Period, c: &Controls) {
        p.rung = Rung::Lydian;
        p.lilt = true;
        p.e = [5, 5];
        p.fig = Fig::F3;
        let theme = score::theme_harmony(Rung::Lydian);
        match (p.section, p.idx) {
            (Section::Sunrise, i) => {
                p.set_harm(&score::SUNRISE[usize::from(i.min(1))..]);
                p.lilt = false;
                p.fig = Fig::None;
                p.units = [87, 87];
            }
            (Section::Hymn, 0) => {
                p.set_harm(&theme);
                p.lead = Timbre::Horn;
                p.fig = Fig::None;
                p.e = [4, 4];
                self.lay(p, &Cell::of(&score::THEME), 0, Part { tm: Timbre::Horn, voice: 0, flags: THEME, vel: 0.85 });
                p.closed = true;
                p.units = [60, 70];
            }
            (Section::Hymn, _) => {
                p.harm[..7].copy_from_slice(&theme[..7]);
                p.harm[7] = score::LIFT[0];
                p.harm[8] = score::LIFT[1];
                p.nbars = 9;
                p.lead = Timbre::Flute;
                let mut line = Cell::of(&score::THEME[..20]);
                line.push(N { tick: 336, len: 96, step: 0 });
                self.lay(p, &line, 0, Part { tm: Timbre::Flute, voice: 0, flags: THEME, vel: 1.1 });
                p.units = [60, 88];
            }
            (Section::Glow, _) => {
                p.harm[..4].copy_from_slice(&score::GLOW);
                p.harm[4..8].copy_from_slice(&score::GLOW);
                p.fig = Fig::None;
                p.e = [3, 3];
                let slow = Cell::of(&score::THEME[score::HEAD]).augmented();
                self.lay(p, &slow, 96, Part { tm: Timbre::Horn, voice: 1, flags: 0, vel: 0.7 });
                p.units = [89, 89];
            }
            (Section::Dance, 0) => {
                p.set_harm(&score::DANCE_HARMONY);
                p.lead = if self.gold_step.is_multiple_of(2) { Timbre::Flute } else { Timbre::Clarinet };
                let mut line = Cell::new();
                line.add(&Cell::of(&score::DANCE), 0, -7);
                let tm = p.lead;
                self.lay(p, &line, 0, Part { tm, voice: 0, flags: 0, vel: 1.0 });
                p.closed = true;
                p.units = [90, 91];
            }
            _ => {
                p.set_harm(&score::DANCE_HARMONY);
                p.lead = if self.gold_step.is_multiple_of(2) { Timbre::Clarinet } else { Timbre::Flute };
                let g = usize::from(self.gold_step % 3);
                let a = self.varied(g, c);
                let mut call = Cell::new();
                call.add(&a, 0, 0);
                call.add(&a, 192, 1);
                call.add(&Cell::of(&score::DANCE[37..]), 0, -7);
                let tm = p.lead;
                p.closed = self.lay(p, &call, 0, Part { tm, voice: 0, flags: 0, vel: 1.0 });
                let mut reply = Cell::new();
                reply.add(&a.inverted(), 96, 0);
                self.lay(p, &reply, 0, Part { tm: Timbre::Glock, voice: 1, flags: 0, vel: 0.7 });
                p.units = [90, 91];
            }
        }
    }

    fn plan_hell(&mut self, p: &mut Period, c: &Controls) {
        p.rung = Rung::Phrygian;
        p.e = [5, 5];
        match p.section {
            Section::Onset => p.set_harm(&score::ONSET),
            Section::Dread => p.set_harm(&score::DREAD),
            Section::Surge => p.set_harm(&score::SURGE),
            Section::Plea => {
                p.rung = Rung::Aeolian;
                let hope = self.hope(c) >= 0.5;
                p.sub = u8::from(hope);
                p.set_harm(if hope { &score::PLEA_HOPE } else { &score::PLEA });
                self.plea_turn = (self.plea_turn + 1) % 3;
                p.lead = [Timbre::CorAnglais, Timbre::Cello, Timbre::Piano][usize::from(self.plea_turn)];
                let tm = p.lead;
                self.lay(p, &Cell::of(&score::THEME[1..10]), 0, Part { tm, voice: 0, flags: THEME, vel: 0.9 });
                if hope {
                    let mut more = Cell::new();
                    more.add(&Cell::of(&score::THEME[11..17]), 0, if p.lead == Timbre::Piano { 0 } else { 7 });
                    let tm = if p.lead == Timbre::Cello { Timbre::CorAnglais } else { p.lead };
                    self.lay(p, &more, 0, Part { tm, voice: 0, flags: THEME, vel: 0.9 });
                }
            }
            _ => p.set_harm(&score::PURSUIT),
        }
        p.units = [92 + p.section as u8 - Section::Onset as u8, 92 + p.section as u8 - Section::Onset as u8];
    }
}
