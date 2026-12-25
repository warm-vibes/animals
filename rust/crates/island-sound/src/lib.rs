//! The island's music: one written theme under six lights, played by a small orchestra with a felt piano, and
//! never the same twice. While the world is well it goes through long calm chapters; a golden age raises it to
//! a hymn and a dance; hell hunts it with drums, and the way back is a major chord nobody dared hope for.
//! Under it the place itself: wind, rain, crickets at night, birds by day, all in the key of the moment; and what
//! is near the listener, told by `hear`: creatures that hum and talk without words, fire, water, a wood.
//!
//! One engine for a server's video and a viewer's browser: `render` fills stereo samples at `RATE`, and what
//! it fills does not depend on how the caller cuts its blocks.

mod compose;
mod creatures;
mod fx;
mod land;
mod nature;
mod scene;
mod score;
mod theory;
mod voices;

use compose::{Clock, Composer, Controls, Event, Events, Kind, Ring, Sink};
use fx::{Buses, Master, Reverb};
use nature::Place;
use scene::Scenery;
pub use scene::{Age, Feel, Scene, Source, SourceKind};
use score::Section;
use voices::{Band, BLOCK, SR};

pub const RATE: u32 = 44_100;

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
    /// How much burns, 0 to 1. It drives the music; it is heard as a fire only until `hear` tells where one is.
    pub fire: f32,
    /// 0 spring to 3 winter.
    pub season: u8,
}

impl Default for Mood {
    fn default() -> Self {
        Self { harmony: 0.7, stage: 0, night: 0.0, rain: 0.0, snow: 0.0, fire: 0.0, season: 0 }
    }
}

impl Mood {
    /// The same with every number where it belongs, whatever the caller sent.
    fn sane(self) -> Self {
        let d = Self::default();
        let keep = |v: f32, or: f32| if v.is_finite() { v.clamp(0.0, 1.0) } else { or };
        Self {
            harmony: keep(self.harmony, d.harmony),
            stage: if self.stage > 2 { 0 } else { self.stage },
            night: keep(self.night, 0.0),
            rain: keep(self.rain, 0.0),
            snow: keep(self.snow, 0.0),
            fire: keep(self.fire, 0.0),
            season: self.season % 4,
        }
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
    /// A kind of creature has changed into something new.
    Evolve,
    /// Something nobody has seen before.
    Wonder,
    /// Somebody loved is gone.
    Loss,
}

impl Sting {
    /// The sound of a line of the news by its tone, the same in the video and on a viewer's page.
    #[must_use]
    pub fn of(tone: &str) -> Self {
        match tone {
            "good" => Self::Good,
            "gold" => Self::Gold,
            "hell" => Self::Hell,
            "bad" => Self::Ill,
            "evolve" => Self::Evolve,
            "wonder" => Self::Wonder,
            "loss" => Self::Loss,
            _ => Self::Born,
        }
    }
}

/// So many stings are taken on one instant. What more has happened before any of them could be heard is left out:
/// all of it would sound at once.
const ON_ONE_INSTANT: u8 = 4;

/// A note as it was written, for whoever wants to read the score.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Note {
    /// The sample it starts on.
    pub at: u64,
    pub bar: u32,
    /// Its place in the bar, in 48ths, and its length in the same.
    pub tick: u8,
    pub ticks: u16,
    /// 0 lead, 1 answer, 2 second voice, 3 to 6 strings from the top, 7 bass, 8 harp, 9 piano, 10 celesta,
    /// 11 bells, 12 horn, 13 timpani, 14 drum, 15 heartbeat, 16 bird, 17 a creature's own motif, 18 a creature that
    /// speaks: the middle of its first sound.
    pub voice: u8,
    pub midi: u8,
    pub velocity: u8,
    /// 1 the theme, 2 a sting, 4 slurred, 8 a transition, 16 chromatic by design, 32 a grace note, 64 far off.
    pub flags: u8,
}

/// A chord as it was written.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Chord {
    pub at: u64,
    pub bar: u32,
    pub tick: u8,
    pub tonic: u8,
    /// 0 Lydian, the brightest, to 5 Phrygian.
    pub rung: u8,
    pub stage: u8,
    pub section: u8,
    pub energy: u8,
    pub unit: u8,
    /// Pitch classes: of the chord, of what a melody may rest on, of the whole scale over it.
    pub tones: u16,
    pub allowed: u16,
    pub scale: u16,
    pub bass: u8,
    pub tempo: f32,
    /// 1 starts a period, 2 starts a unit of four bars, 4 a way from one stage to another.
    pub flags: u8,
}

pub struct Music {
    seed: u64,
    now: u64,
    mood: Mood,
    c: Controls,
    clock: Clock,
    composer: Composer,
    sink: Sink,
    band: Band,
    place: Place,
    scenery: Scenery,
    room: Reverb,
    master: Master,
    buses: Buses,
    started: bool,
    alone: bool,
    /// The sample the last stings came on, and how many came on it.
    stung: (u64, u8),
    /// How often the sound had to be begun afresh because a number in it was no number.
    wrecks: u32,
}

/// A value that follows another, all but there in three times `seconds`.
fn follow(value: &mut f32, to: f32, seconds: f32) {
    *value += (to - *value) * (BLOCK as f32 / (seconds * SR));
}

impl Music {
    #[must_use]
    pub fn new(seed: u64) -> Self {
        let mood = Mood::default();
        Self {
            seed,
            now: 0,
            mood,
            c: Controls { h2: 0.7, h8: 0.7, h30: 0.7, trend: 0.0, night: 0.0, rain: 0.0, snow: 0.0, fire: 0.0, season: 0, stage: 0 },
            clock: Clock::new(),
            composer: Composer::new(seed),
            sink: Sink { events: Events::new(), notes: Ring::new(Note::default()), chords: Ring::new(Chord::default()) },
            band: Band::new(seed),
            place: Place::new(seed),
            scenery: Scenery::new(seed),
            room: Reverb::new(),
            master: Master::new(),
            buses: Buses::new(),
            started: false,
            alone: false,
            stung: (0, 0),
            wrecks: 0,
        }
    }

    pub fn set(&mut self, mood: Mood) {
        self.mood = mood.sane();
    }

    /// What is around the listener now, as it is seen from the camera: call it several times a second. What has
    /// left the scene fades, what is too far is not heard at all, and what changes its feeling may cry out.
    pub fn hear(&mut self, scene: &Scene) {
        self.scenery.ears.hear(scene);
    }

    /// For whoever tunes the place: the band falls silent, and only the world is heard.
    #[doc(hidden)]
    pub const fn leave_alone(&mut self, alone: bool) {
        self.alone = alone;
    }

    pub fn sting(&mut self, sting: Sting) {
        self.start();
        self.stung = if self.stung.0 == self.now { (self.now, self.stung.1.saturating_add(1)) } else { (self.now, 1) };
        if self.stung.1 > ON_ONE_INSTANT {
            return;
        }
        self.scenery.step_back();
        self.composer.sting(sting, &self.c, &self.clock, self.now, &mut self.sink);
    }

    /// The four notes of one kind of creature: the same number is always the same tune.
    pub fn motif(&mut self, id: u32) {
        self.start();
        self.composer.motif(id, &self.c, &self.clock, self.now, &mut self.sink);
    }

    /// The bar that is playing and the tick of it, 48 to a bar.
    #[must_use]
    pub fn beat(&self) -> (u32, u8) {
        (self.composer.bars, self.clock.tick_of(self.now) as u8)
    }

    /// Beats a minute.
    #[must_use]
    pub const fn tempo(&self) -> f32 {
        self.clock.tempo
    }

    /// The notes written since the last look, the oldest first; the last 512 are kept.
    pub fn trace(&mut self, out: &mut [Note]) -> usize {
        self.sink.notes.drain(out)
    }

    /// The chords written since the last look; the last 64 are kept.
    pub fn chords(&mut self, out: &mut [Chord]) -> usize {
        self.sink.chords.drain(out)
    }

    /// For whoever tunes the band: the loudness of each group of instruments since the last look in dB, what
    /// the leveller hears and does, samples clamped at the end, notes lost, and times the sound was begun afresh.
    #[doc(hidden)]
    pub fn probe(&mut self) -> [f32; 13] {
        let mut out = [0.0; 13];
        let frames = self.band.frames.max(1) as f64 * 2.0;
        for (o, sum) in out.iter_mut().zip(self.band.sums) {
            *o = (10.0 * (sum / frames + 1.0e-12).log10()) as f32;
        }
        out[8..].copy_from_slice(&[self.master.heard, self.master.lifted(), self.master.clamps as f32, self.sink.events.lost as f32, self.wrecks as f32]);
        self.band.sums = [0.0; voices::GROUPS];
        self.band.frames = 0;
        self.band.probe = true;
        out
    }

    /// The world as it is at the first sound is where the music begins, not somewhere it has to travel to.
    fn start(&mut self) {
        if self.started {
            return;
        }
        self.started = true;
        let m = self.mood;
        self.c = Controls { h2: m.harmony, h8: m.harmony, h30: m.harmony, trend: 0.0, night: m.night, rain: m.rain, snow: m.snow, fire: m.fire, season: m.season, stage: m.stage };
        self.composer.bar(&self.c, &mut self.clock, self.now, &mut self.sink);
    }

    /// Once every 32 samples: the world is followed, and whatever depends on it moves a little.
    fn control(&mut self, sounding: bool) {
        let m = self.mood;
        let c = &mut self.c;
        follow(&mut c.h2, m.harmony, 2.0);
        follow(&mut c.h8, m.harmony, 8.0);
        follow(&mut c.h30, m.harmony, 30.0);
        c.trend = c.h8 - c.h30;
        follow(&mut c.night, m.night, 4.0);
        follow(&mut c.rain, m.rain, 2.0);
        follow(&mut c.snow, m.snow, 2.0);
        follow(&mut c.fire, m.fire, 2.0);
        c.season = m.season;
        if m.stage != c.stage {
            c.stage = m.stage;
            if m.stage == 2 {
                self.composer.plunge(&self.c, &mut self.clock, self.now, &mut self.sink);
            }
        }
        let c = &self.c;
        let section = self.composer.section();
        let family = section.family();
        let still = matches!(section, Section::Clearing | Section::Stillness);
        let (tonic, scale) = self.composer.air();
        let ears = &self.scenery.ears;
        self.place.close = ears.close;
        self.place.open = if ears.told { 1.25 - 0.6 * ears.close } else { 1.0 };
        self.place.wood = self.scenery.land.wood();
        self.place.control(c, tonic, scale, family, if still { 1.4 } else { 1.0 });
        for i in 0..self.place.nsung {
            self.sink.notes.push(Note { at: self.now, bar: self.composer.bars, tick: self.clock.tick_of(self.now) as u8, ticks: 6, voice: 16, midi: self.place.sung[i], velocity: 30, flags: 0 });
        }
        self.place.nsung = 0;
        if sounding {
            self.scenery.control(c, tonic, scale);
            for said in &mut self.scenery.creatures.said {
                if let Some(s) = said.take() {
                    self.sink.notes.push(Note { at: self.now, bar: self.composer.bars, tick: self.clock.tick_of(self.now) as u8, ticks: 6, voice: 18, midi: s.midi, velocity: s.loud, flags: 0 });
                }
            }
            self.light(section);
            self.band.control(self.now);
            self.room.control();
            self.master.control();
        }
    }

    /// What the world does to the colour of the sound: the strings, the room, the shelf, the loudness.
    fn light(&mut self, section: Section) {
        let c = &self.c;
        let family = section.family();
        let s = &mut self.band.strings;
        let muted = if c.snow > 0.3 { 0.65 } else { 1.0 } * if c.rain > 0.3 && family == 0 { 0.8 } else { 1.0 } * if section == Section::Plea { 0.7 } else { 1.0 };
        s.cut = match family {
            2 => 2300.0,
            1 => 6500.0,
            _ => 3900.0,
        };
        s.bright = (0.7 + 0.4 * c.h2.max(if family == 2 { 0.5 } else { 0.0 })) * (1.0 - 0.3 * c.night) * muted * if c.season == 1 { 1.05 } else { 1.0 };
        s.gain = voices::mix::STRINGS * if family == 2 { 2.0 } else { 1.0 };
        s.attack = if family == 2 { 0.25 } else { 0.6 } * if c.snow > 0.3 || c.season == 3 { 1.5 } else { 1.0 };
        let cold = c.night.max(c.snow);
        (self.room.t60_to, self.room.corner_to) = match (family, section) {
            (2, Section::Dread | Section::Plea) => (3.6, 3500.0),
            (2, _) => (2.4, 3500.0),
            (1, _) => (3.0, 6500.0),
            _ => (2.6 + 0.7 * cold, 5500.0 - 1000.0 * cold),
        };
        let wet = 0.30 * (1.0 + 0.25 * c.night + 0.19 * c.rain + 0.4 * c.snow) * if family == 2 { 0.8 } else { 1.0 };
        self.room.level += (wet - self.room.level) * 0.0005;
        let dark = (0.3 * c.night + 0.2 * c.rain).min(0.45);
        self.master.hi_g = if family == 2 { 0.33 } else { (if family == 1 { 0.85 } else { 0.6 }) * (1.0 - dark) };
        self.master.lo_g += (if family == 2 { 0.0 } else { -0.2 } - self.master.lo_g) * 0.0005;
        self.master.target = match section {
            Section::Clearing | Section::Stillness => -21.0,
            Section::Dawn | Section::Afterglow | Section::Lullaby | Section::Relief => -18.5,
            Section::Bloom => -16.0,
            Section::Hymn | Section::Sunrise => -15.5,
            Section::Glow => -17.5,
            Section::Dance => -16.0,
            Section::Onset | Section::Pursuit | Section::Surge => if self.composer.ashes() { -15.5 } else { -13.3 },
            Section::Dread => -17.0,
            Section::Plea => -18.0,
            _ => -17.0,
        } - if family == 0 { 1.5 * c.night + c.snow } else { 0.0 };
    }

    /// Begin the bar if it is due, give what is due to its player, and say how long nothing else happens.
    fn turn_the_page(&mut self, most: usize, sounding: bool) -> usize {
        if self.now >= self.clock.next_bar() {
            self.composer.bar(&self.c, &mut self.clock, self.now, &mut self.sink);
        }
        while let Some(e) = self.sink.events.pop_due(self.now) {
            match e.kind {
                Kind::Bird => self.place.cue_bird(),
                Kind::BirdsQuiet => self.place.quiet_birds(e.len as f32 / SR),
                _ if !sounding => {}
                Kind::Duck => self.master.duck(e.vel),
                _ => self.play(&e),
            }
        }
        let to = self.clock.next_bar().min(self.sink.events.next_at()).saturating_sub(self.now).max(1);
        most.min(BLOCK - (self.now % BLOCK as u64) as usize).min(usize::try_from(to).unwrap_or(BLOCK))
    }

    fn play(&mut self, e: &Event) {
        self.band.dispatch(e, self.now, self.composer.air().0);
    }

    /// The next samples, left and right by turns, each within -1 to 1.
    pub fn render(&mut self, out: &mut [f32]) {
        self.start();
        let frames = out.len() / 2;
        let mut done = 0;
        while done < frames {
            if self.now.is_multiple_of(BLOCK as u64) {
                self.control(true);
            }
            let n = self.turn_the_page(frames - done, true);
            let b = &mut self.buses;
            b.clear(n);
            self.band.render(n, b, self.now);
            if self.alone {
                b.clear(n);
            }
            self.place.render(n, b);
            self.scenery.render(n, b);
            self.room.process(n, &b.send, &mut b.l, &mut b.r);
            self.master.process(n, b, &mut out[2 * done..2 * (done + n)]);
            if self.master.bad {
                self.begin_afresh();
            }
            self.now += n as u64;
            done += n;
        }
    }

    /// Turn the pages without playing them: the score of an hour in a moment, for tests and tuning. What is
    /// rendered afterwards begins from silence.
    #[doc(hidden)]
    pub fn skim(&mut self, frames: usize) {
        self.start();
        let mut done = 0;
        while done < frames {
            if self.now.is_multiple_of(BLOCK as u64) {
                self.control(false);
            }
            let n = self.turn_the_page(frames - done, false);
            self.now += n as u64;
            done += n;
        }
    }

    /// A number that is no number has got into the sound: every instrument starts from rest and fades in.
    fn begin_afresh(&mut self) {
        self.wrecks += 1;
        self.band = Band::new(self.seed);
        self.place = Place::new(self.seed);
        self.scenery.begin_afresh(self.seed);
        self.room = Reverb::new();
        let target = self.master.target;
        self.master = Master::new();
        self.master.target = target;
        self.master.fade = 0.0;
        self.composer.forget();
    }
}

#[cfg(test)]
mod tests;
