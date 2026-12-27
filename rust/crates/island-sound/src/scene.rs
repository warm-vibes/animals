//! What is around the listener: the creatures and the elements the caller sees from its camera, how near each of
//! them is, and how that turns into loudness and dullness. The voices and the land read it; nobody else does.

use crate::compose::Controls;
use crate::creatures::Creatures;
use crate::fx::Buses;
use crate::land::Land;
use crate::voices::{ctl, pole, Buf, BLOCK};

/// The most sources that are heard at once; of a longer list the nearest are taken.
pub const MOST: usize = 24;
/// Those that are here, and room for those that have just gone and still fade.
pub const SLOTS: usize = 32;
/// What is no nearer than this makes no sound at all.
const EDGE: f32 = 0.06;

/// What makes a sound in a place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SourceKind {
    #[default]
    Deer,
    Fox,
    Wolf,
    Hare,
    Grouse,
    /// A place that burns.
    Fire,
    /// A shore.
    Water,
    /// The crowns of a wood, for the wind to move.
    Trees,
}

impl SourceKind {
    #[must_use]
    pub const fn is_creature(self) -> bool {
        !matches!(self, Self::Fire | Self::Water | Self::Trees)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Age {
    Young,
    #[default]
    Grown,
    Old,
}

/// What a creature is doing or feeling, as far as it can be heard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Feel {
    #[default]
    Calm,
    Grazing,
    Resting,
    /// Afraid, or running for its life.
    Afraid,
    Hunting,
    Courting,
    /// A parent with its young beside it.
    WithYoung,
    Hurt,
    Dying,
    Newborn,
}

/// One thing that sounds. Of a fire, a shore or a wood only the kind, the id, the pan and the nearness matter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Source {
    pub kind: SourceKind,
    /// Whoever keeps its number keeps its voice.
    pub id: u32,
    /// -1 left to 1 right.
    pub pan: f32,
    /// 0 at the edge of hearing to 1 beside the camera.
    pub near: f32,
    /// 1 is usual for its kind.
    pub size: f32,
    pub age: Age,
    pub feel: Feel,
}

impl Default for Source {
    fn default() -> Self {
        Self { kind: SourceKind::Deer, id: 0, pan: 0.0, near: 0.0, size: 1.0, age: Age::Grown, feel: Feel::Calm }
    }
}

impl Source {
    /// The same with every number where it belongs, or nothing if it cannot be heard.
    fn sane(self) -> Option<Self> {
        let near = if self.near.is_finite() { self.near.min(1.0) } else { 0.0 };
        let pan = if self.pan.is_finite() { self.pan.clamp(-1.0, 1.0) } else { 0.0 };
        let size = if self.size.is_finite() { self.size.clamp(0.4, 2.5) } else { 1.0 };
        (near > EDGE).then_some(Self { near, pan, size, ..self })
    }
}

/// Everything that is heard from the camera at a moment. Fill it several times a second; between two of them the
/// sound moves smoothly from one to the other.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Scene {
    /// 0 far above the land to 1 right among the animals.
    pub close: f32,
    pub sources: Vec<Source>,
}

/// A source as it is followed from one scene to the next.
#[derive(Debug, Clone, Copy, Default)]
pub struct Slot {
    pub src: Source,
    pub used: bool,
    here: bool,
    /// The nearness and the side it is heard at now, on their way to where it is.
    pub near: f32,
    pub pan: f32,
    /// Changes whenever the slot is given to somebody else.
    pub serial: u32,
    /// What it felt when it was last looked at.
    pub was: Option<Feel>,
    /// The seconds before it may speak again of its own accord, before it can be startled again, and before a new
    /// hurt makes it whimper again.
    pub wait: f32,
    pub startled: f32,
    pub sore: f32,
}

pub struct Ears {
    pub slots: [Slot; SLOTS],
    /// Whether the caller has told of a scene at all.
    pub told: bool,
    pub close: f32,
    close_to: f32,
    /// How much of what is down there reaches the listener.
    pub lens: f32,
    serial: u32,
    k: f32,
}

impl Ears {
    pub fn new() -> Self {
        Self { slots: [Slot::default(); SLOTS], told: false, close: 1.0, close_to: 1.0, lens: 1.0, serial: 0, k: ctl(0.5) }
    }

    pub fn hear(&mut self, scene: &Scene) {
        self.close_to = if scene.close.is_finite() { scene.close.clamp(0.0, 1.0) } else { 0.0 };
        if !self.told {
            self.told = true;
            self.close = self.close_to;
        }
        let mut best = [Source::default(); MOST];
        let mut n = 0;
        for s in scene.sources.iter().filter_map(|s| s.sane()) {
            if n < MOST {
                best[n] = s;
                n += 1;
            } else if let Some(far) = best.iter_mut().min_by(|a, b| a.near.total_cmp(&b.near))
                && far.near < s.near
            {
                *far = s;
            }
        }
        for slot in &mut self.slots {
            slot.here = false;
        }
        for s in &best[..n] {
            let known = self.slots.iter().position(|o| o.used && !o.here && o.src.id == s.id && o.src.kind == s.kind);
            let i = known.unwrap_or_else(|| self.room_for_one());
            let slot = &mut self.slots[i];
            if known.is_none() {
                self.serial = self.serial.wrapping_add(1);
                *slot = Slot { near: s.near, pan: s.pan, serial: self.serial, used: true, ..Slot::default() };
            }
            slot.src = *s;
            slot.here = true;
        }
    }

    /// Who only tells how much burns, and not where, hears one fire in the middle.
    pub fn suppose(&mut self, fire: f32) {
        if self.told {
            return;
        }
        let near = EDGE + (1.0 - EDGE) * (fire * 0.8).sqrt();
        let one = &mut self.slots[0];
        one.src = Source { kind: SourceKind::Fire, id: u32::MAX, near, ..Source::default() };
        one.here = fire > 0.01;
        one.used |= one.here;
    }

    /// A free slot, or that of the one who has gone and is all but silent: there are more slots than sources.
    fn room_for_one(&self) -> usize {
        let last = |s: &Slot| if s.used { s.near } else { -1.0 };
        let gone = self.slots.iter().enumerate().filter(|(_, s)| !s.here);
        gone.min_by(|a, b| last(a.1).total_cmp(&last(b.1))).map_or(0, |(i, _)| i)
    }

    fn control(&mut self) {
        self.close += (self.close_to - self.close) * self.k;
        let c = self.close;
        self.lens = if c < 0.02 { 0.0 } else { c * c * (3.0 - 2.0 * c) };
        for s in self.slots.iter_mut().filter(|s| s.used) {
            let to = if s.here { s.src.near } else { 0.0 };
            s.near += (to - s.near) * self.k;
            s.pan += (s.src.pan - s.pan) * self.k;
            if !s.here && s.near <= EDGE {
                s.used = false;
            }
        }
    }

    /// How loud a source is, 0 to 1.
    pub fn gain(&self, s: &Slot) -> f32 {
        let x = ((s.near - EDGE) / (1.0 - EDGE)).max(0.0);
        x * x * self.lens
    }
}

/// Up to where a sound keeps its brightness on its way here: air and leaves take the top first.
pub fn reach(near: f32) -> f32 {
    450.0 * (5.32 * near).exp2()
}

/// The coefficient of the low-pass of a distance.
pub fn dullness(near: f32) -> f32 {
    pole(reach(near))
}

/// The living place around the listener, and its step back for a blow of the music.
pub struct Scenery {
    pub ears: Ears,
    pub creatures: Creatures,
    pub land: Land,
    hush: f32,
    hush_to: f32,
    back: f32,
}

impl Scenery {
    pub fn new(seed: u64) -> Self {
        Self { ears: Ears::new(), creatures: Creatures::new(seed), land: Land::new(seed), hush: 1.0, hush_to: 1.0, back: ctl(2.2) }
    }

    /// Everything begins again from rest, but what is around stays known.
    pub fn begin_afresh(&mut self, seed: u64) {
        self.creatures = Creatures::new(seed);
        self.land = Land::new(seed);
    }

    /// The music has something to say.
    pub fn step_back(&mut self) {
        self.hush_to = self.hush_to.min(0.55);
    }

    pub fn control(&mut self, c: &Controls, tonic: u8, scale: &[i8; 7]) {
        self.hush_to += (1.0 - self.hush_to) * self.back;
        self.ears.suppose(c.fire);
        self.ears.control();
        self.creatures.control(&mut self.ears, c, tonic, scale);
        self.land.control(&self.ears, c);
    }

    pub fn render(&mut self, n: usize, b: &mut Buses) {
        let (mut l, mut r, mut send): (Buf, Buf, Buf) = ([0.0; BLOCK], [0.0; BLOCK], [0.0; BLOCK]);
        self.creatures.render(n, &mut l, &mut r, &mut send);
        self.land.render(n, &mut l, &mut r, &mut send);
        for i in 0..n {
            self.hush += (self.hush_to - self.hush) * 0.004;
            b.pl[i] += l[i] * self.hush;
            b.pr[i] += r[i] * self.hush;
            b.send[i] += send[i] * self.hush;
        }
    }
}
