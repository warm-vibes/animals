//! The bar as it is played: the chords given to the strings and the bass, the figure under the melody, the
//! melody itself, and the drums and colours of each part of the form.

use super::*;

/// Every note is sent a little after its tick, so that a player may also come in a little early.
const LATE: i64 = 529;
/// The time between the notes of a rolled chord.
const ROLL: i64 = 1500;

/// A note on its way to an instrument.
#[derive(Clone, Copy)]
pub(super) struct Put {
    pub tick: i32,
    pub len: i32,
    pub midi: i32,
    pub vel: f32,
    pub voice: u8,
    pub tm: Timbre,
    pub flags: u8,
    /// Samples after its place in the bar.
    pub late: i64,
    pub pan: f32,
    /// The next note is slurred to this one.
    pub hold: bool,
}

impl Put {
    pub const fn new(tick: i32, len: i32, midi: i32, vel: f32, voice: u8, tm: Timbre) -> Self {
        Self { tick, len, midi, vel, voice, tm, flags: 0, late: 0, pan: 0.0, hold: false }
    }

    pub const fn flagged(mut self, flags: u8) -> Self {
        self.flags = flags;
        self
    }

    pub const fn after(mut self, late: i64) -> Self {
        self.late = late;
        self
    }

    pub const fn panned(mut self, pan: f32) -> Self {
        self.pan = pan;
        self
    }
}

/// What sounds at a moment: the chord, the rung it is heard in, and the tonic.
#[derive(Clone, Copy)]
pub(super) struct Over {
    pub chord: ChordSym,
    pub rung: Rung,
    pub tonic: u8,
}

impl Over {
    pub fn scale(&self) -> u16 {
        self.chord.scale_mask(self.rung)
    }

    /// The root of the chord in the octave nearest `near`.
    pub fn root(&self, near: i32) -> i32 {
        nearest(i32::from(self.tonic) + i32::from(self.chord.root), near, near - 6, near + 6)
    }

    /// The third of the chord; a chord without one is given the major third if its scale has it.
    pub fn third(&self) -> i32 {
        match self.chord.quality.third() {
            0 if self.scale() & rotate(1, (self.chord.root + 4).rem_euclid(12) as u8) != 0 => 4,
            0 => 3,
            t => i32::from(t),
        }
    }

    pub fn fit(&self, midi: i32) -> i32 {
        snap(midi, self.scale(), self.tonic, -1)
    }
}

/// How much a place in the bar weighs.
fn weight(tick: i32) -> f32 {
    match tick.rem_euclid(48) {
        0 => 1.0,
        24 => 0.85,
        12 | 36 => 0.7,
        t if t % 6 == 0 => 0.6,
        _ => 0.5,
    }
}

impl Composer {
    /// What will sound at a tick of this bar, or of the bar after it.
    pub(super) fn over(&self, tick: i32) -> Over {
        let at = (i32::from(self.bar_in) * 48 + tick) as i16;
        let end = i16::from(self.cur.nbars) * 48;
        if at >= end && self.has_next {
            return Over { chord: self.next.chord_at(at - end), rung: self.next.rung, tonic: self.key.tonic };
        }
        let turned = self.cur.section == Section::Bridge && self.bar_in == 1 && tick >= 48;
        Over { chord: self.cur.chord_at(at), rung: self.cur.rung, tonic: if turned { up_a_fourth(self.key.tonic) } else { self.key.tonic } }
    }

    pub(super) fn put(&mut self, x: &mut Ctx, p: Put) {
        let hell = self.cur.section.family() == 2;
        let wind = p.tm.wind();
        let loose = match p.tm {
            _ if hell => 88.0,
            Timbre::Horn => 0.0,
            _ if wind.is_some() => 265.0,
            _ => 440.0,
        };
        let at = (x.clock.at(p.tick) as i64 + LATE + p.late + (self.rng.signed() * loose) as i64).max(0) as u64;
        let mut len = x.clock.span(p.tick, p.len.max(1));
        if p.hold {
            len += 2200;
        } else if p.len >= 24 && wind.is_some() {
            len = len.saturating_sub(x.clock.span(p.tick, 4));
        }
        let kind = match p.tm {
            Timbre::Piano => Kind::Struck(Preset::Piano),
            Timbre::Celesta => Kind::Struck(Preset::Celesta),
            Timbre::Glock => Kind::Struck(Preset::Glock),
            Timbre::Kalimba => Kind::Struck(Preset::Kalimba),
            Timbre::MusicBox => Kind::Struck(Preset::MusicBox),
            Timbre::Tongue => Kind::Struck(Preset::Tongue),
            Timbre::Harp => Kind::Harp { harmonic: false },
            Timbre::Harmonic => Kind::Harp { harmonic: true },
            Timbre::Horn => Kind::Horn { voice: 0, brass: false },
            _ => Kind::Lead { voice: u8::from(p.voice != 0), reed: wind.unwrap_or(Reed::Clarinet), slur: p.flags & SLUR != 0 },
        };
        if p.tm == Timbre::Piano {
            // The pedal holds a little past the finger.
            len += SR as u32 / 3;
        }
        let mut e = Event::new(at, kind, p.midi.clamp(24, 108) as u8, p.vel, len);
        e.pan = p.pan;
        e.far = p.flags & FAR != 0;
        e.keep = p.flags & STING != 0;
        x.out.events.push(e);
        self.trace(x, p, at);
    }

    fn trace(&self, x: &mut Ctx, p: Put, at: u64) {
        x.out.notes.push(Note {
            at,
            bar: self.bars.wrapping_add_signed(p.tick.div_euclid(48)),
            tick: p.tick.rem_euclid(48) as u8,
            ticks: p.len as u16,
            voice: p.voice,
            midi: p.midi.clamp(0, 127) as u8,
            velocity: (p.vel * 100.0).clamp(1.0, 127.0) as u8,
            flags: p.flags,
        });
    }

    /// An event that is no melody: it is traced as the voice given.
    pub(super) fn low(&mut self, x: &mut Ctx, kind: Kind, p: Put) {
        let at = (x.clock.at(p.tick) as i64 + LATE + p.late).max(0) as u64;
        let mut e = Event::new(at, kind, p.midi.clamp(24, 108) as u8, p.vel, x.clock.span(p.tick, p.len.max(1)));
        e.keep = p.flags & STING != 0;
        x.out.events.push(e);
        self.trace(x, p, at);
    }

    /// Something that is no note: a swell, a change of vowel, a bird asked to sing.
    pub(super) fn sign(x: &mut Ctx, tick: i32, kind: Kind, vel: f32, ticks: i32) {
        let at = x.clock.at(tick) + LATE as u64;
        x.out.events.push(Event::new(at, kind, 0, vel, x.clock.span(tick, ticks.max(1))));
    }

    pub(super) fn drum(&mut self, x: &mut Ctx, tick: i32, kind: DrumKind, vel: f32, flags: u8) {
        let midi = i32::from(self.key.tonic) - if kind == DrumKind::High { 5 } else { 12 };
        let voice = if matches!(kind, DrumKind::Lub | DrumKind::Dub) { 15 } else { 14 };
        self.low(x, Kind::Drum(kind), Put::new(tick, 6, midi, vel, voice, Timbre::Tongue).flagged(flags));
    }

    pub(super) fn heartbeat(&mut self, x: &mut Ctx, tick: i32, vel: f32) {
        self.drum(x, tick, DrumKind::Lub, vel, 0);
        self.drum(x, tick + 4, DrumKind::Dub, vel * 0.56, 0);
    }

    pub(super) fn timpani(&mut self, x: &mut Ctx, tick: i32, step: i32, vel: f32, flags: u8) {
        let mut midi = i32::from(self.key.tonic) + step;
        while midi > 47 {
            midi -= 12;
        }
        self.low(x, Kind::Struck(Preset::Timpani), Put::new(tick, 24, midi, vel, 13, Timbre::Tongue).flagged(flags));
    }

    /// A roll that grows from `from` to the end of the bar.
    pub(super) fn timpani_roll(&mut self, x: &mut Ctx, from: i32, vel: f32) {
        let mut midi = self.key.tonic;
        while midi > 47 {
            midi -= 12;
        }
        let (start, end) = (x.clock.at(from), x.clock.at(48));
        let gap = (SR / 12.0) as u64;
        let mut at = start;
        while at + gap / 2 < end {
            let along = (at - start) as f32 / (end - start).max(1) as f32;
            let v = vel * (0.15 + 0.5 * along * along) * (0.85 + 0.3 * self.rng.unit());
            x.out.events.push(Event::new(at, Kind::Struck(Preset::Timpani), midi, v, gap as u32));
            at += gap + (self.rng.unit() * 500.0) as u64;
        }
        self.trace(x, Put::new(from, 48 - from, i32::from(midi), vel * 0.4, 13, Timbre::Tongue), start);
    }

    pub(super) fn horn(&mut self, x: &mut Ctx, voice: u8, brass: bool, p: Put) {
        self.low(x, Kind::Horn { voice, brass }, p);
    }

    /// The chord of a moment, let ring one string after another, `count` notes from the lowest up.
    pub(super) fn roll(&mut self, x: &mut Ctx, tick: i32, count: usize, vel: f32, flags: u8) {
        let tones = self.tones_at(tick);
        for (i, midi) in tones.into_iter().take(count).enumerate() {
            self.put(x, Put::new(tick, 24, midi, vel * (0.85 + 0.05 * i as f32), 8, Timbre::Harp).flagged(flags).after(ROLL * i as i64));
        }
    }

    /// A hand swept up the harp through the scale of the moment.
    pub(super) fn gliss(&mut self, x: &mut Ctx, tick: i32, count: i32, vel: f32, flags: u8) {
        let over = self.over(tick);
        let scale = over.chord.scale(over.rung);
        let base = i32::from(over.tonic) + if over.tonic > 54 { -12 } else { 0 };
        for i in 0..count {
            let along = i as f32 / count as f32;
            let p = Put::new(tick, 6, pitch(base, &scale, i + 4), vel * (0.45 + 0.55 * along), 8, Timbre::Harp);
            // The hand gathers speed.
            let late = (1700.0 * i as f32 * (1.0 - 0.25 * along)) as i64;
            self.put(x, p.flagged(flags).after(late));
        }
    }

    /// The tones a figure is made of: the bass an octave up, the fifth, the ninth, the third above it, the
    /// fifth above that, and the root two octaves up.
    fn tones_at(&self, tick: i32) -> [i32; 6] {
        let over = self.over(tick);
        let mut root = i32::from(over.tonic) + i32::from(over.chord.root);
        while root > 59 {
            root -= 12;
        }
        while root < 48 {
            root += 12;
        }
        let mut low = i32::from(over.tonic) + i32::from(over.chord.bass);
        while low > root + 5 {
            low -= 12;
        }
        while low < 45 {
            low += 12;
        }
        let ninth = if in_mask(root + 14, over.scale(), over.tonic) { root + 14 } else { root + 12 };
        let third = match over.chord.quality {
            Quality::Sus4 | Quality::Dom7Sus4 => root + 17,
            Quality::Sus2 => root + 14,
            Quality::Five | Quality::Cluster => root + 12,
            q => root + 12 + i32::from(q.third()),
        };
        [low, root + 7, ninth, third, root + 19, root + 24]
    }

    /// The bar is written: the harmony, what the part of the form asks for, and the melody over them.
    pub(super) fn write(&mut self, x: &mut Ctx) {
        let unit = usize::from(self.bar_in / 4).min(1);
        self.energy = self.cur.e[unit];
        if self.cur.section == Section::Bridge {
            if self.bar_in == 0 {
                self.new_chapter();
            }
            if self.bar_in == 2 {
                self.key.tonic = up_a_fourth(self.key.tonic);
                // A hand on the harp: nothing of the old key rings into the new one.
                Self::sign(x, 0, Kind::HarpDamp, 0.0, 1);
            }
        }
        self.lead_the_voices(x);
        match self.cur.section.family() {
            2 => self.hell(x),
            1 => self.gold(x),
            _ => self.calm(x),
        }
        self.melody(x);
    }

    /// The bridge out of a chapter changes one motif; every fourth one lets an old motif go for a fresh one.
    fn new_chapter(&mut self) {
        self.mutate();
        if self.chapter % 4 == 3 {
            let g = (self.chapter / 4 % 3) as usize;
            if let Some(w) = (0..6_u8).find(|w| !self.wild.contains(w)) {
                self.wild[g] = w;
                self.genome[g] = Cell::of(score::WILD[usize::from(w)]);
                self.uses[g] = 0;
                self.debut = g as u8;
            }
        }
    }

    /// The chords of this bar, led from where the voices stand, and noted for whoever reads the score.
    fn lead_the_voices(&mut self, x: &mut Ctx) {
        let (first, second) = self.cur.harm[usize::from(self.bar_in)];
        let floor = if self.cur.section.family() == 2 { 33 } else { 36 };
        let bar = i16::from(self.bar_in) * 48;
        self.halves = [self.voicing; 2];
        for (half, chord) in [Some(first), second].into_iter().enumerate() {
            let Some(chord) = chord else {
                self.halves[1] = self.halves[0];
                break;
            };
            let tick = half as i16 * 24;
            if chord != self.chord || self.key != self.led {
                let bass = bass_note(self.voicing.bass, chord, self.key, floor);
                let ninth = in_mask(i32::from(self.key.tonic) + i32::from(chord.root) + 2, chord.scale_mask(self.key.rung), self.key.tonic);
                let open = ninth && (x.c.snow > 0.3 || (x.c.season == 3 && self.rng.chance(0.3)));
                let lead = self.lead_at(bar + tick);
                self.voicing = lead_voices(&self.voicing, chord, self.key, bass, x.c.trend, lead, open);
                self.chord = chord;
                self.led = self.key;
            }
            self.halves[half] = self.voicing;
            let mut flags = 0;
            if half == 0 {
                flags |= u8::from(self.bar_in == 0) | (u8::from(self.bar_in.is_multiple_of(4)) << 1);
            }
            if matches!(self.cur.section, Section::Onset | Section::Rescue | Section::Relief | Section::Sunrise | Section::Fade) {
                flags |= 4;
            }
            let (rung, tonic) = (self.key.rung, self.key.tonic);
            x.out.chords.push(Chord {
                at: x.clock.at(i32::from(tick)),
                bar: self.bars,
                tick: tick as u8,
                tonic,
                rung: rung.index(),
                stage: self.cur.section.family(),
                section: self.cur.section as u8,
                energy: self.energy,
                unit: self.cur.units[usize::from(self.bar_in / 4).min(1)],
                tones: rotate(chord.tone_mask(rung), tonic),
                allowed: rotate(chord.allowed_mask(rung), tonic),
                scale: rotate(chord.scale_mask(rung), tonic),
                bass: self.voicing.bass,
                tempo: x.clock.tempo,
                flags,
            });
        }
        self.cscale = first.scale(self.key.rung);
    }

    /// The note the melody holds at a tick of the period.
    fn lead_at(&self, tick: i16) -> Option<u8> {
        self.cur.notes[..self.cur.n].iter().find(|n| n.voice == 0 && n.tick <= tick && tick < n.tick + n.len as i16).map(|n| n.midi)
    }

    /// How strongly each string voice plays from here on.
    pub(super) fn levels(&mut self, x: &mut Ctx, tick: i32, want: [f32; 4]) {
        for (v, level) in want.into_iter().enumerate() {
            if (level - self.levels[v]).abs() > 0.004 {
                self.levels[v] = level;
                Self::sign(x, tick, Kind::StrLevel { voice: v as u8 }, level, 1);
            }
        }
    }

    pub(super) fn choir(&mut self, x: &mut Ctx, tick: i32, amount: f32, oo: bool) {
        if (amount - self.choir).abs() > 0.004 || (amount > 0.0 && oo != self.choir_oo) {
            self.choir = amount;
            self.choir_oo = oo;
            Self::sign(x, tick, Kind::Choir { oo }, amount, 1);
        }
    }

    /// A string voice goes to a note, or stays where it is if it is there already.
    pub(super) fn bow(&mut self, x: &mut Ctx, tick: i32, v: usize, midi: u8, artic: Artic) {
        if self.levels[v] <= 0.0 || (self.bowed[v] == midi && self.artics[v] == artic) {
            return;
        }
        self.bowed[v] = midi;
        self.artics[v] = artic;
        let p = Put::new(tick, 48 - tick, i32::from(midi), self.levels[v].min(1.2), 3 + v as u8, Timbre::Cello);
        self.low(x, Kind::Str { voice: v as u8, artic }, p);
    }

    /// The four voices take the chords of the bar.
    pub(super) fn chorale(&mut self, x: &mut Ctx, artics: [Artic; 4]) {
        for half in 0..2_usize {
            for (v, artic) in artics.into_iter().enumerate() {
                let midi = self.halves[half].notes[v];
                self.bow(x, half as i32 * 24, v, midi, artic);
            }
        }
    }

    /// The bass under the bar, bowed or plucked.
    fn bass(&mut self, x: &mut Ctx, pizz: bool, vel: f32) {
        let halves = [self.halves[0].bass, self.halves[1].bass];
        if pizz {
            for (i, midi) in halves.into_iter().enumerate() {
                let p = Put::new(i as i32 * 24, 20, i32::from(midi), vel * if i == 0 { 1.0 } else { 0.8 }, 7, Timbre::Cello);
                self.low(x, Kind::Bass { pizz: true }, p);
            }
        } else if halves[0] == halves[1] {
            self.low(x, Kind::Bass { pizz: false }, Put::new(0, 46, i32::from(halves[0]), vel, 7, Timbre::Cello));
        } else {
            for (i, midi) in halves.into_iter().enumerate() {
                self.low(x, Kind::Bass { pizz: false }, Put::new(i as i32 * 24, 23, i32::from(midi), vel, 7, Timbre::Cello));
            }
        }
        // Now and then a step leads into the next bar.
        if pizz && self.bar_in + 1 < self.cur.nbars && self.cur.section != Section::Bridge && self.rng.chance(0.35) {
            let next = self.over(48);
            let here = i32::from(halves[1]);
            let to = i32::from(bass_note(halves[1], next.chord, Key { tonic: next.tonic, rung: next.rung }, 36));
            if to != here {
                let over = self.over(36);
                let from = snap(to + if here > to { 1 } else { -1 }, over.scale(), over.tonic, here - to);
                if (36..=50).contains(&from) && from != to {
                    self.low(x, Kind::Bass { pizz: true }, Put::new(36, 10, from, vel * 0.6, 7, Timbre::Cello).flagged(GRACE));
                }
            }
        }
    }

    /// What the harp or the piano plays under the bar.
    fn figure(&mut self, x: &mut Ctx) {
        if self.bar_in < self.cur.thin {
            return;
        }
        let (fig, tm) = (self.cur.fig, self.cur.pattern);
        let voice = if tm == Timbre::Piano { 9 } else { 8 };
        let base = i16::from(self.bar_in) * 48;
        let loud = (0.42 + 0.07 * f32::from(self.energy)) * if self.cur.lilt { 1.15 } else { 1.0 } * if tm == Timbre::Piano { 0.72 } else { 1.0 };
        let written: &[(u8, u8, f32)] = match fig {
            Fig::None => return,
            Fig::Harmonics => {
                self.harmonics(x);
                return;
            }
            Fig::Roll => {
                let tones = self.tones_at(0);
                for (i, midi) in tones.into_iter().take(4).enumerate() {
                    self.put(x, Put::new(0, 44, midi, loud * 1.1, voice, tm).after(ROLL * i as i64));
                }
                if self.bar_in % 2 == 1 {
                    self.put(x, Put::new(24, 24, tones[4], loud * 0.8, voice, tm));
                }
                return;
            }
            Fig::Rain => {
                self.raindrops(x, tm, voice, loud);
                return;
            }
            Fig::F1 => &score::F1,
            Fig::F2 => &score::F2,
            Fig::F3 => &score::F3,
            Fig::Cradle => &score::F5,
        };
        // A figure comes back unchanged twice at most; then it wears one small change.
        self.fig_count = self.fig_count.wrapping_add(1);
        let change = if self.fig_count.is_multiple_of(3) { 1 + self.rng.below(3) } else { 0 };
        let inner = 1 + self.rng.below(written.len() as u32 - 2) as usize;
        for (i, &(tick, tone, hard)) in written.iter().enumerate() {
            if change == 1 && i == inner {
                continue;
            }
            let i = if change == 2 && i == inner {
                inner + 1
            } else if change == 2 && i == inner + 1 {
                inner
            } else {
                i
            };
            let tone = if change == 2 { written[i].1 } else { tone };
            let tick = i32::from(tick);
            let mut midi = self.tones_at(tick)[usize::from(tone)];
            if change == 3 && tone >= 4 && midi <= 72 {
                midi += 12;
            }
            if self.lead_at(base + tick as i16).is_some_and(|l| i32::from(l) == midi) {
                midi -= 12;
            }
            let ring = if self.cur.lilt { 12 } else { 48 - tick.rem_euclid(24) };
            self.put(x, Put::new(tick, ring, midi, loud * hard, voice, tm));
        }
    }

    /// Drops: the fifth of the key again and again, five loudnesses against eight places, over a slow left hand.
    fn raindrops(&mut self, x: &mut Ctx, tm: Timbre, voice: u8, loud: f32) {
        const HARD: [f32; 5] = [0.9, 0.4, 0.6, 0.35, 0.7];
        for tick in [0, 24] {
            let tones = self.tones_at(tick);
            self.put(x, Put::new(tick, 24, tones[if tick == 0 { 0 } else { 1 }], loud * if tick == 0 { 1.0 } else { 0.7 }, voice, tm));
            if tick == 0 || self.bar_in % 2 == 1 {
                self.put(x, Put::new(tick, 24, tones[3], loud * 0.55, voice, tm).after(ROLL));
            }
        }
        for k in 0..8 {
            let hard = HARD[self.rain_step % 5];
            self.rain_step += 1;
            if hard < 0.5 && !self.rng.chance(0.2 + 0.7 * x.c.rain) {
                continue;
            }
            let over = self.over(k * 6);
            let drop = nearest(i32::from(over.tonic) + 7, 73, 67, 79);
            // The harder drops climb and fall through the chord, the soft ones keep to their one note.
            let climb = [0, 5, 8, 5, 12, 8][(self.rain_step / 2) % 6];
            let midi = if hard > 0.5 { snap(drop + climb, over.chord.tone_mask(over.rung), over.tonic, 1) } else { over.fit(drop) };
            self.put(x, Put::new(k * 6, 8, midi, loud * hard * 0.9, voice, tm));
        }
    }

    /// One bell-like note of the harp every second bar.
    fn harmonics(&mut self, x: &mut Ctx) {
        if self.bar_in % 2 == 1 {
            return;
        }
        let over = self.over(0);
        let want = [7, 12, 14, 7][usize::from(self.bar_in / 2) % 4];
        let midi = snap(i32::from(self.key.tonic) + want, over.chord.tone_mask(over.rung), over.tonic, 1);
        self.put(x, Put::new(0, 48, midi, 0.7, 8, Timbre::Harmonic));
        if self.bar_in % 4 == 2 {
            let midi = snap(midi + 5, over.chord.tone_mask(over.rung), over.tonic, 1);
            self.put(x, Put::new(24, 24, midi, 0.5, 8, Timbre::Harmonic));
        }
    }

    /// The written lines of the period, as far as they fall in this bar.
    fn melody(&mut self, x: &mut Ctx) {
        let base = i16::from(self.bar_in) * 48;
        let last = self.bar_in + 1 == self.cur.nbars;
        let rests = self.bars <= self.lead_rest;
        let n = self.cur.n;
        let top = self.cur.notes[..n].iter().filter(|p| p.voice == 0).map(|p| p.midi).max().unwrap_or(0);
        let joined = |a: &PNote, b: &PNote| a.voice == b.voice && a.timbre == b.timbre && a.tick + a.len as i16 == b.tick && a.tick.div_euclid(48) == b.tick.div_euclid(48);
        for i in 0..n {
            let note = self.cur.notes[i];
            if !(base..base + 48).contains(&note.tick) || (rests && note.flags & THEME == 0) {
                continue;
            }
            let tick = i32::from(note.tick - base);
            let slur = i > 0 && joined(&self.cur.notes[i - 1], &note);
            let hold = i + 1 < n && joined(&note, &self.cur.notes[i + 1]);
            let w = weight(tick);
            let mut vel = note.vel * if note.timbre.wind().is_some() || note.timbre == Timbre::Horn { 0.86 + 0.14 * w } else { 0.62 + 0.3 * w };
            vel *= 1.0 + 0.08 * self.rng.signed();
            if note.voice == 0 && note.midi == top {
                vel *= 1.15;
            }
            if last {
                vel *= 0.8;
            }
            let midi = i32::from(note.midi);
            let mut p = Put::new(tick, i32::from(note.len), midi, vel, note.voice, note.timbre).flagged(note.flags | if slur { SLUR } else { 0 });
            p.hold = hold;
            self.put(x, p);
            if note.voice == 0 {
                self.double(x, &note, tick, vel);
            }
        }
    }

    /// What goes with the melody when much plays: bells on its strong notes, a horn an octave under it.
    fn double(&mut self, x: &mut Ctx, note: &PNote, tick: i32, vel: f32) {
        let strong = tick == 0 || tick == 24 || note.len >= 24;
        let midi = i32::from(note.midi);
        let gold = self.cur.section == Section::Hymn && self.cur.idx == 1;
        let bright = self.energy >= 4 || (self.cur.celesta && self.bar_in + 2 >= self.cur.nbars);
        if strong && !gold && bright && self.cur.section.family() == 0 && !matches!(note.timbre, Timbre::Celesta | Timbre::MusicBox) {
            let mut up = midi + 12;
            while up < 74 {
                up += 12;
            }
            if up <= 98 {
                self.put(x, Put::new(tick, 12, up, vel * 0.5, 10, Timbre::Celesta));
            }
        }
        let bloom = self.cur.section == Section::Bloom && self.cur.idx == 0 && x.c.night <= 0.5;
        if bloom || gold {
            let mut down = midi - 12;
            while down > 69 {
                down -= 12;
            }
            let p = Put::new(tick, i32::from(note.len) - 1, down, if gold { 0.75 } else { 0.5 }, 12, Timbre::Horn);
            self.put(x, p.flagged(note.flags & THEME));
        }
        if gold && strong {
            // The descant: a tone of the chord a third or more above, on bells, falling as the tune climbs.
            let over = self.over(tick);
            let mut up = snap(midi + 16 - (midi - 74).clamp(-4, 6), over.chord.tone_mask(over.rung), over.tonic, 1);
            while up < 84 {
                up += 12;
            }
            while up > 101 {
                up -= 12;
            }
            self.put(x, Put::new(tick, 24, up, 0.6, 11, Timbre::Glock));
        }
    }

    /// The first notes of the next period, where they come before its first bar.
    pub(super) fn pickups(&mut self, x: &mut Ctx) {
        for i in 0..self.next.n {
            let note = self.next.notes[i];
            if (-48..0).contains(&note.tick) {
                let p = Put::new(48 + i32::from(note.tick), i32::from(note.len), i32::from(note.midi), note.vel * 0.85, note.voice, note.timbre);
                self.put(x, p.flagged(note.flags));
            }
        }
    }

    /// A line of semitones from the root of the sounding chord, each bent into the scale of its own moment.
    pub(super) fn call(&mut self, x: &mut Ctx, tick: i32, line: &[(i32, i32, i32)], near: i32, p: Put) {
        let root = self.over(tick).root(near);
        for (i, &(on, len, rel)) in line.iter().enumerate() {
            let at = tick + on;
            let over = self.over(at);
            let mut one = p;
            one.tick = at;
            one.len = len;
            one.midi = if p.flags & CHROMATIC != 0 { root + rel } else { over.fit(root + rel) };
            one.vel = p.vel * (0.85 + 0.15 * weight(at));
            let next = line.get(i + 1).is_some_and(|n| n.0 == on + len);
            one.hold = next;
            if i > 0 && line[i - 1].0 + line[i - 1].1 == on {
                one.flags |= SLUR;
            }
            self.put(x, one);
        }
    }

    /// The Birth: the fifth, the root and the third, rising as a question that is its own answer.
    pub(super) fn birth(&mut self, x: &mut Ctx, tick: i32, near: i32, p: Put) {
        let third = self.over(tick + 8).third();
        self.call(x, tick, &[(0, 4, -5), (4, 4, 0), (8, 16, third)], near, p);
    }

    /// The Sigh: the note above the fifth, falling to it.
    pub(super) fn sigh(&mut self, x: &mut Ctx, tick: i32, near: i32, p: Put) {
        let over = self.over(tick);
        let fifth = over.root(near) + 7;
        let above = snap(fifth + 1, over.scale(), over.tonic, 1);
        let rel = above - over.root(near);
        self.call(x, tick, &[(0, 12, rel), (12, 24, 7)], near, p);
    }

    /// The Shadow: fixed steps from the tonic, low, whatever the scale says.
    pub(super) fn shadow(&mut self, x: &mut Ctx, tick: i32, stretch: i32, low: bool, vel: f32) {
        let mut base = i32::from(self.key.tonic);
        while base > 52 {
            base -= 12;
        }
        let mut at = tick;
        for (rel, len) in score::SHADOW {
            let len = i32::from(len) * stretch;
            let p = Put::new(at, len - 1, base + i32::from(rel), vel, 12, Timbre::Horn).flagged(CHROMATIC);
            if low {
                self.horn(x, 0, true, p);
                self.horn(x, 1, true, Put { midi: (p.midi - 12).max(31), vel: vel * 0.8, ..p });
            } else {
                self.put(x, Put { voice: 1, tm: Timbre::Cello, ..p });
            }
            at += len;
        }
    }

    // ------------------------------------------------------------------------------------------ calm

    fn calm(&mut self, x: &mut Ctx) {
        let c = *x.c;
        let section = self.cur.section;
        let e = self.energy;
        let soft = if c.snow > 0.3 { 0.8 } else { 1.0 } * if self.loss > self.bars { 0.84 } else { 1.0 };
        let mut want = match (section, e) {
            (Section::Rescue, _) => [[0.9; 4], [0.35; 4], [0.8; 4], [0.8; 4]][usize::from(self.bar_in).min(3)],
            (Section::Fade, _) => [0.75; 4],
            (_, 0) => [0.0, 0.0, 0.45, 0.45],
            (_, 1) => [0.42, 0.42, 0.45, 0.45],
            (_, 2) => [0.5; 4],
            (_, 3) => [0.62; 4],
            _ => [0.85, 0.8, 0.8, 0.8],
        };
        for w in &mut want {
            *w *= soft;
        }
        // A fire near by: the lowest strings tremble.
        let far_from_hell = !matches!(section, Section::Rescue | Section::Relief | Section::Clearing | Section::Stillness | Section::Fade);
        let trembles = c.fire > 0.15 && far_from_hell;
        if trembles {
            want[3] = 0.45 + 0.5 * c.fire;
        }
        self.levels(x, 0, want);
        self.choir(x, 0, if section == Section::Rescue && self.bar_in >= 2 { 0.5 } else { 0.0 }, section == Section::Rescue && self.bar_in == 2);
        self.chorale(x, [Artic::Sustain, Artic::Sustain, Artic::Sustain, if trembles { Artic::Tremolo } else { Artic::Sustain }]);
        match (section, e) {
            (Section::Rescue, _) if self.bar_in == 0 => self.bass(x, false, 0.9),
            (Section::Rescue, _) if self.bar_in == 1 => {}
            (_, 0) => {}
            (Section::Dawn, 1) if self.bar_in < 4 && self.cur.idx == 0 => {}
            (_, 1) => self.bass(x, false, 0.6),
            (_, 2) => self.bass(x, c.snow <= 0.3, if c.snow > 0.3 { 0.6 } else { 0.75 }),
            _ => self.bass(x, false, 0.8),
        }
        if self.bars == 1 {
            // The first sound anyone hears: the harp, rolled.
            self.roll(x, 0, 6, 0.55, 0);
        } else {
            self.figure(x);
        }
        self.colours(x, &c, far_from_hell);
        self.signs(x, &c);
    }

    /// What each part of a calm chapter has of its own.
    fn colours(&mut self, x: &mut Ctx, c: &Controls, far_from_hell: bool) {
        let bar = self.bar_in;
        let last = bar + 1 == self.cur.nbars;
        let night = c.night > 0.6;
        match (self.cur.section, self.cur.idx) {
            (Section::Bloom, 0 | 1) => {
                let peak = if self.cur.idx == 0 { 4 } else { 6 };
                if bar + 1 == peak {
                    Self::sign(x, 0, Kind::Swell, 0.6, 48);
                    if !night {
                        self.timpani_roll(x, 12, 0.5);
                    }
                }
                if bar == peak && !night {
                    self.timpani(x, 0, 0, 0.5, 0);
                }
                for half in 0..2_usize {
                    if half == 1 && self.halves[0] == self.halves[1] {
                        break;
                    }
                    let notes = self.halves[half].notes;
                    let ticks = if self.halves[0] == self.halves[1] { 46 } else { 23 };
                    for (voice, midi) in [(1_u8, notes[1]), (2, notes[2])] {
                        let midi = i32::from(midi) - if midi > 69 { 12 } else { 0 };
                        self.horn(x, voice, false, Put::new(half as i32 * 24, ticks, midi, 0.42, 12, Timbre::Horn));
                    }
                }
                if self.cur.idx == 1 && last && c.h8 > 0.8 {
                    self.gold_cell(x, 0, Timbre::Celesta, 0.4, CHROMATIC);
                }
            }
            (Section::Clearing, _) if bar == 6 => self.birth(x, 12, 67, Put::new(0, 0, 0, 0.6, 8, Timbre::Harmonic)),
            (Section::Stillness, _) if bar == 6 && c.h8 < 0.45 => self.shadow(x, 0, 1, false, 0.4),
            (Section::Bridge, _) => self.roll(x, 0, 5, 0.6, 0),
            (Section::Turn, _) => {
                let players = [Timbre::Flute, Timbre::Clarinet, Timbre::CorAnglais, Timbre::Celesta];
                let (old, new) = (players[usize::from((c.season + 3) & 3)], players[usize::from(c.season & 3)]);
                if bar == 0 || bar == 2 {
                    let (tm, tonic) = (if bar == 0 { old } else { new }, i32::from(self.key.tonic));
                    let (lo, hi, centre) = tm.range();
                    let home = nearest(tonic, centre, lo + 5, hi - 4);
                    let third = i32::from(self.cscale[2]);
                    let voice = if bar == 0 { 0 } else { 1 };
                    self.put(x, Put::new(12, 12, home - 5, 0.8, voice, tm).flagged(TRANSITION));
                    self.put(x, Put::new(24, 36, home + third, 0.8, voice, tm).flagged(TRANSITION));
                }
            }
            (Section::Rescue, _) => self.rescue(x),
            (Section::Relief, _) if bar == 5 => Self::sign(x, 24, Kind::Bird, 1.0, 1),
            _ => {}
        }
        if last {
            Self::sign(x, 20, Kind::Bird, 1.0, 1);
        }
        // A wounded land: its heart can be heard, and a sigh answers the end of a phrase.
        if far_from_hell && (c.h2 < 0.3 || c.fire > 0.4) {
            let vel = if c.h2 < 0.3 { 0.63 } else { 0.5 };
            self.heartbeat(x, 0, vel);
            self.heartbeat(x, 24, vel);
        }
        if far_from_hell && last && c.h2 < 0.3 && self.cur.section != Section::Bridge {
            self.sigh(x, 0, 60, Put::new(0, 0, 0, 0.6, 1, Timbre::CorAnglais));
        }
        if far_from_hell && c.fire > 0.5 && last {
            self.timpani_roll(x, 24, 0.5);
        }
        if far_from_hell && c.fire > 0.6 {
            for tick in [0, 18, 36] {
                self.drum(x, tick, DrumKind::Low, if tick == 0 { 0.4 } else { 0.3 }, 0);
            }
            for k in 0..16 {
                Self::sign(x, k * 3, Kind::Shaker, if k % 4 == 0 { 0.7 } else { 0.4 }, 1);
            }
        }
        // Snowflakes: single high notes, about one a bar when it snows hard.
        if c.snow > 0.15 {
            for tick in [6, 18, 30, 42] {
                if self.rng.chance(c.snow * 0.3) {
                    let over = self.over(tick);
                    let midi = over.fit(i32::from(over.tonic) + 36 + [0, 2, 4, 7, 9][self.rng.below(5) as usize]);
                    let pan = self.rng.signed() * 0.7;
                    self.put(x, Put::new(tick, 12, midi, 0.35, 10, Timbre::Celesta).panned(pan));
                }
            }
        }
    }

    /// Things that turn: the first rain, the first snow, nightfall and morning, each marked once.
    fn signs(&mut self, x: &mut Ctx, c: &Controls) {
        let now = [c.rain > 0.15, c.snow > 0.15, c.night > 0.5, false];
        if self.bars <= 1 {
            self.was = now;
            return;
        }
        let free = !matches!(self.cur.section, Section::Rescue | Section::Relief | Section::Fade);
        let tonic = i32::from(self.key.tonic);
        if now[0] != self.was[0] && free {
            self.was[0] = now[0];
            if now[0] {
                for (i, step) in [4, 2, 1, 0].into_iter().enumerate() {
                    let tick = 24 + 6 * i as i32;
                    let over = self.over(tick);
                    let midi = over.fit(pitch(tonic + 24, &self.cscale, step));
                    self.put(x, Put::new(tick, 12, midi, 0.5 - 0.06 * i as f32, 8, Timbre::Harp));
                }
            }
        }
        if now[1] != self.was[1] && free {
            self.was[1] = now[1];
            if now[1] {
                for (tick, up) in [(0, 36), (24, 43)] {
                    let midi = self.over(tick).fit(tonic + up);
                    self.put(x, Put::new(tick, 24, midi.min(103), 0.5, 11, Timbre::Glock));
                }
            }
        }
        if now[2] != self.was[2] && free && self.bar_in + 1 == self.cur.nbars {
            self.was[2] = now[2];
            if now[2] {
                for (tick, len, step) in [(0, 12, -3), (12, 12, 0), (24, 20, 1)] {
                    let midi = self.over(tick).fit(pitch(tonic, &self.cscale, step));
                    self.put(x, Put::new(tick, len, midi, 0.6, 1, Timbre::Horn).flagged(FAR));
                }
            } else {
                self.birth(x, 0, 79, Put::new(0, 0, 0, 0.7, 1, Timbre::Flute));
            }
        }
    }

    /// Out of hell, bar by bar: a last drum, an open fifth, and the major chord nobody dared hope for.
    fn rescue(&mut self, x: &mut Ctx) {
        let tonic = i32::from(self.key.tonic);
        match self.bar_in {
            0 => {
                self.drum(x, 0, DrumKind::Low, 0.8, TRANSITION);
                self.timpani(x, 0, 0, 0.5, TRANSITION);
            }
            1 => {
                for (tick, up) in [(0, 7), (12, 12), (24, 19)] {
                    self.put(x, Put::new(tick, 24, tonic + up, 0.55 + 0.004 * tick as f32, 8, Timbre::Harp).flagged(TRANSITION));
                }
                Self::sign(x, 0, Kind::Swell, 0.45, 48);
            }
            2 => self.roll(x, 0, 6, 0.75, TRANSITION),
            _ => {
                self.roll(x, 0, 4, 0.5, TRANSITION);
                self.birth(x, 12, 84, Put::new(0, 0, 0, 0.6, 10, Timbre::Celesta).flagged(TRANSITION));
            }
        }
    }

    // ---------------------------------------------------------------------------------------- golden

    /// Four quick notes with the raised fourth among them, onto the fifth: the sound of gold.
    pub(super) fn gold_cell(&mut self, x: &mut Ctx, tick: i32, tm: Timbre, vel: f32, flags: u8) {
        let mut home = i32::from(self.key.tonic) + 36;
        if home + 7 > 101 {
            home -= 12;
        }
        for (i, up) in [-5, 0, 2, 6].into_iter().enumerate() {
            self.put(x, Put::new(tick + 3 * i as i32, 3, home + up, vel * (0.7 + 0.08 * i as f32), 11, tm).flagged(flags));
        }
        self.put(x, Put::new(tick + 12, 36, home + 7, vel, 11, tm).flagged(flags));
    }

    fn gold(&mut self, x: &mut Ctx) {
        let c = *x.c;
        let (section, idx, bar) = (self.cur.section, self.cur.idx, self.bar_in);
        let night = c.night > 0.6;
        let tutti = section == Section::Hymn && idx == 1;
        let want = match section {
            Section::Sunrise => 0.9,
            Section::Hymn if tutti => 0.85,
            Section::Hymn => 0.62,
            Section::Glow => 0.55,
            _ => 0.5,
        };
        self.levels(x, 0, [want; 4]);
        self.choir(x, 0, match section {
            Section::Hymn if tutti => 0.6,
            Section::Glow => 0.3,
            Section::Sunrise => 0.4,
            _ => 0.0,
        }, section == Section::Glow);
        // Where the harmony lifts, the top voice climbs with it: one, two, three.
        let lift = self.cur.harm[usize::from(bar)].1.is_some_and(|s| s.root == 10);
        if lift {
            let mut home = i32::from(self.key.tonic) + 24;
            if home > 80 {
                home -= 12;
            }
            for (half, up) in [(0, 0), (1, 2)] {
                self.halves[half].notes[0] = (home + up) as u8;
                self.halves[half].notes[1] = self.halves[half].notes[1].min((home + up) as u8);
            }
            self.voicing.notes = self.halves[1].notes;
        }
        self.chorale(x, [Artic::Sustain; 4]);
        match section {
            Section::Dance => self.bass(x, true, 0.85),
            _ => self.bass(x, false, 0.9),
        }
        self.figure(x);
        match section {
            Section::Sunrise => {
                if bar + idx == 0 {
                    self.gliss(x, 0, 14, 0.8, TRANSITION);
                    self.timpani_roll(x, 12, 0.7);
                    Self::sign(x, 0, Kind::Swell, 0.9, 96);
                } else {
                    self.horns_in_chorale(x, 0.8, true);
                    self.timpani(x, 0, -4, 0.6, TRANSITION);
                    self.timpani(x, 24, -2, 0.7, TRANSITION);
                }
            }
            Section::Hymn => {
                self.horns_in_chorale(x, if tutti { 0.75 } else { 0.5 }, false);
                if bar == 0 {
                    self.gold_cell(x, 12, if night { Timbre::Celesta } else { Timbre::Glock }, if tutti { 0.8 } else { 0.7 }, TRANSITION);
                    if !night {
                        self.timpani(x, 0, 0, 0.8, TRANSITION);
                    }
                }
                if !night && (tutti || bar >= 6) {
                    match bar {
                        3 => self.timpani(x, 24, 7, 0.55, 0),
                        4 => self.timpani(x, 0, 0, 0.6, 0),
                        6 => self.timpani(x, 24, 7, 0.55, 0),
                        7 if !tutti => self.timpani_roll(x, 12, 0.6),
                        7 => self.timpani_roll(x, 0, 0.8),
                        8 => self.timpani(x, 0, 0, 0.85, 0),
                        _ => {}
                    }
                }
                if bar == 7 {
                    Self::sign(x, 0, Kind::Swell, if tutti { 0.9 } else { 0.7 }, 48);
                }
                if tutti && bar == 8 {
                    let tonic = i32::from(self.key.tonic);
                    let home = if tonic + 43 > 101 { tonic + 24 } else { tonic + 36 };
                    self.put(x, Put::new(0, 48, home + 4, 0.7, 11, Timbre::Glock));
                    self.put(x, Put::new(0, 48, home + 7, 0.6, 11, Timbre::Glock).after(ROLL));
                }
            }
            Section::Glow => {
                // One tone of the chord a beat, climbing, on the lightest bells there are.
                for beat in 0..4 {
                    let over = self.over(beat * 12);
                    let step = beat + 4 * i32::from(bar % 2);
                    let near = over.root(75) + [0, 4, 7, 11, 14, 16, 19, 14][step as usize];
                    let midi = snap(near, over.chord.tone_mask(over.rung), over.tonic, 1).min(98);
                    self.put(x, Put::new(beat * 12, 24, midi, 0.42 + 0.03 * step as f32, 10, Timbre::Celesta));
                }
                if bar.is_multiple_of(2) {
                    self.roll(x, 0, 5, 0.5, 0);
                }
                Self::sign(x, 12, Kind::Bird, 1.0, 1);
            }
            Section::Dance => {
                if bar == 6 && !night {
                    self.timpani(x, 0, -4, 0.55, 0);
                    self.timpani(x, 24, -2, 0.6, 0);
                    Self::sign(x, 0, Kind::Swell, 0.6, 48);
                }
                if bar == 7 && !night {
                    self.timpani(x, 0, 0, 0.7, 0);
                }
                // A little bell on the weak beats keeps the feet moving.
                if self.cur.idx == 0 {
                    for tick in [12, 36] {
                        let over = self.over(tick);
                        let midi = snap(over.root(90), over.chord.tone_mask(over.rung), over.tonic, 1).clamp(84, 101);
                        self.put(x, Put::new(tick, 12, midi, 0.3, 11, if night { Timbre::Celesta } else { Timbre::Glock }));
                    }
                }
            }
            _ => {}
        }
    }

    /// Two horns, or three, on the inner voices of the chords.
    fn horns_in_chorale(&mut self, x: &mut Ctx, vel: f32, three: bool) {
        let same = self.halves[0] == self.halves[1];
        for half in 0..if same { 1 } else { 2_usize } {
            let notes = self.halves[half].notes;
            for (voice, from) in [(0_u8, 0_usize), (1, 1), (2, 2)] {
                if voice == 0 && !three {
                    continue;
                }
                let mut midi = i32::from(notes[from]);
                while midi > 69 {
                    midi -= 12;
                }
                let p = Put::new(half as i32 * 24, if same { 46 } else { 23 }, midi, vel, 12, Timbre::Horn);
                self.horn(x, voice, false, p);
            }
        }
    }

    // ------------------------------------------------------------------------------------------ hell

    fn hell(&mut self, x: &mut Ctx) {
        let c = *x.c;
        let level = self.level(&c);
        self.choir(x, 0, match self.cur.section {
            Section::Plea => if (2..4).contains(&self.bar_in) { 0.7 } else { 0.5 },
            Section::Pursuit | Section::Surge if level >= 3 => 0.4,
            _ => 0.0,
        }, self.cur.section == Section::Plea && !(2..4).contains(&self.bar_in));
        match self.cur.section {
            Section::Onset => self.onset(x),
            Section::Pursuit => self.pursuit(x, level, c.h2),
            Section::Dread => self.dread(x),
            Section::Plea => self.plea(x),
            _ => self.surge(x, level),
        }
    }

    fn onset(&mut self, x: &mut Ctx) {
        if self.bar_in == 0 {
            self.levels(x, 0, [0.55, 0.55, 0.6, 0.6]);
            self.levels(x, 24, [0.95; 4]);
            self.chorale(x, [Artic::Tremolo; 4]);
            self.timpani_roll(x, 0, 0.9);
            Self::sign(x, 0, Kind::Swell, 1.0, 48);
            self.shadow(x, 6, 1, true, 0.9);
            self.low(x, Kind::Bass { pizz: false }, Put::new(0, 47, i32::from(self.halves[0].bass), 0.9, 7, Timbre::Cello));
        } else {
            self.chorale(x, [Artic::Tremolo; 4]);
            self.levels(x, 24, [0.0, 0.0, 0.9, 0.9]);
            self.ostinato(x, 8, 16, 0.9, false);
            for tick in [0, 24, 42] {
                self.drum(x, tick, DrumKind::Low, 0.8, 0);
            }
        }
    }

    /// The low strings running in octaves on the root of the chord.
    fn ostinato(&mut self, x: &mut Ctx, from: i32, to: i32, loud: f32, top: bool) {
        let over = self.over(0);
        let scale = over.chord.scale(over.rung);
        let home = nearest(i32::from(over.tonic) + i32::from(over.chord.root), 44, 38, 50);
        let place = scale.iter().position(|s| *s == over.chord.root.rem_euclid(12));
        let row = score::OSTINATO[usize::from(self.bar_in % 2)];
        for s in from..to {
            let step = row[s as usize];
            if step < 0 {
                continue;
            }
            let midi = match place {
                Some(d) => pitch(home - i32::from(scale[d]), &scale, d as i32 + i32::from(step)),
                None => home + [0, 1, 3, 5][step as usize & 3],
            };
            let accent = matches!(s, 0 | 6 | 12);
            let vel = loud * if accent { 1.0 } else { 0.62 };
            let mut voices = [(3_u8, midi), (2, midi + 12), (1, midi + 24)].into_iter();
            for (v, midi) in voices.by_ref().take(if top { 3 } else { 2 }) {
                let p = Put::new(s * 3, 3, midi, vel, 3 + v, Timbre::Cello).flagged(if place.is_none() { CHROMATIC } else { 0 });
                self.low(x, Kind::Str { voice: v, artic: Artic::Spiccato }, p);
                self.bowed[usize::from(v)] = 0;
            }
        }
    }

    fn taiko(&mut self, x: &mut Ctx, level: u8, from: i32, to: i32, loud: f32) {
        let row = score::TAIKO[usize::from(level.clamp(1, 3)) - 1];
        for s in from..to {
            let (kind, vel) = match row[s as usize] {
                2 => (DrumKind::Low, if s == 0 { 1.0 } else { 0.85 }),
                1 => (DrumKind::High, if s % 4 == 0 { 0.6 } else { 0.45 }),
                _ => continue,
            };
            let vel = vel * loud * (0.94 + 0.12 * self.rng.unit());
            self.drum(x, s * 3, kind, vel, 0);
        }
        if level >= 3 {
            for s in from..to {
                Self::sign(x, s * 3, Kind::Shaker, if s % 4 == 0 { 1.0 } else { 0.55 }, 1);
            }
        }
    }

    /// Eight strokes that grow into the next bar.
    fn fill(&mut self, x: &mut Ctx) {
        for s in 8..16 {
            let vel = 0.35 + 0.08 * (s - 8) as f32;
            self.drum(x, s * 3, DrumKind::High, vel, 0);
        }
    }

    fn driving_bass(&mut self, x: &mut Ctx, vel: f32) {
        let midi = i32::from(self.halves[0].bass);
        for (tick, v) in [(0, 1.0), (18, 0.8), (36, 0.9)] {
            self.low(x, Kind::Bass { pizz: true }, Put::new(tick, 14, midi, vel * v, 7, Timbre::Cello));
        }
    }

    fn pursuit(&mut self, x: &mut Ctx, level: u8, h2: f32) {
        let ashes = self.cur.idx == 9;
        let half = self.cur.idx == 1;
        let bar = self.bar_in;
        let loud = if ashes { 0.8 } else { 1.0 };
        let tonic = i32::from(self.key.tonic);
        // The last bar holds its breath: over an open fifth a piano asks, and stops before its last note.
        if bar == 7 && (half || level < 4) {
            self.levels(x, 0, [0.3, 0.3, 0.45, 0.45]);
            self.chorale(x, [Artic::Sustain; 4]);
            self.low(x, Kind::Bass { pizz: false }, Put::new(0, 40, i32::from(self.halves[0].bass), 0.6, 7, Timbre::Cello));
            self.put(x, Put::new(12, 12, tonic + 19, 0.7, 9, Timbre::Piano));
            self.put(x, Put::new(24, 24, tonic + 24, 0.75, 9, Timbre::Piano));
            self.soft_drums = h2 - self.h_then > 0.02;
            if self.soft_drums {
                // Someone has answered: the major third, from far away.
                self.put(x, Put::new(36, 24, tonic + 40, 0.5, 11, Timbre::Glock).flagged(CHROMATIC));
            }
            return;
        }
        let drums = if self.soft_drums && bar == 0 { 0.7 } else { 1.0 };
        let tremolo = if level >= 2 { 0.62 } else { 0.0 };
        self.levels(x, 0, [tremolo, if level >= 4 { 0.8 } else { tremolo }, 0.85 * loud, 1.0 * loud]);
        if level >= 2 {
            for v in 0..if level >= 4 { 1 } else { 2 } {
                let midi = self.halves[0].notes[v];
                self.bow(x, 0, v, midi, Artic::Tremolo);
            }
        }
        self.ostinato(x, 0, 16, 1.0, level >= 4);
        self.driving_bass(x, 0.9 * loud);
        self.taiko(x, level, 0, if bar == 3 { 8 } else { 16 }, drums * loud);
        if bar == 3 {
            self.fill(x);
        }
        if (bar == 0 && level >= 2) || (half && bar == 6) {
            Self::sign(x, 0, Kind::Swell, 0.55, 90);
        }
        if matches!(bar, 1 | 5) && level >= 2 {
            // The alarm: the Sigh, blown hard.
            for (tick, len, rel) in [(12, 11, 8), (24, 20, 7)] {
                let p = Put::new(tick, len, tonic + rel - if tonic + rel > 66 { 12 } else { 0 }, 0.95, 12, Timbre::Horn);
                self.horn(x, 2, false, p.flagged(CHROMATIC));
            }
        }
        if bar == 3 {
            if half {
                let base = if tonic > 52 { tonic - 12 } else { tonic };
                let mut at = 0;
                for (rel, len) in score::SHADOW_ANSWER {
                    let p = Put::new(at, i32::from(len.min(12)) - 1, base + i32::from(rel), 0.85, 12, Timbre::Horn).flagged(CHROMATIC);
                    self.horn(x, 0, true, p);
                    at += 12;
                }
            } else {
                self.shadow(x, 0, 1, true, 0.95);
            }
        }
        if half && bar < 2 && level < 4 {
            // A lone piano, high over the running, remembers the tune.
            for note in &score::THEME[1..5] {
                if (note.tick / 48) as u8 == bar {
                    let midi = pitch(tonic + 24, &self.cscale, i32::from(note.step));
                    self.put(x, Put::new(i32::from(note.tick % 48), i32::from(note.len), midi, 0.8, 9, Timbre::Piano).flagged(FAR));
                }
            }
        }
    }

    fn dread(&mut self, x: &mut Ctx) {
        let bar = self.bar_in;
        self.levels(x, 0, [0.42, 0.42, 0.4, 0.5]);
        self.chorale(x, [Artic::Tremolo, Artic::Tremolo, Artic::Sustain, Artic::Sustain]);
        self.low(x, Kind::Bass { pizz: false }, Put::new(0, 47, i32::from(self.halves[0].bass), 0.7, 7, Timbre::Cello));
        for beat in 0..4 {
            self.heartbeat(x, beat * 12, if beat % 2 == 0 { 1.0 } else { 0.75 });
        }
        let tonic = i32::from(self.key.tonic);
        if matches!(bar, 1 | 5) {
            self.put(x, Put::new(0, 24, tonic - 11, 0.75, 9, Timbre::Piano).flagged(CHROMATIC));
            self.put(x, Put::new(24, 40, tonic - 12, 0.6, 9, Timbre::Piano).flagged(CHROMATIC));
        }
        if bar == 3 {
            self.shadow(x, 0, 1, false, 0.7);
        }
        if bar == 7 {
            Self::sign(x, 0, Kind::Swell, 0.7, 48);
            self.timpani_roll(x, 24, 0.6);
        }
    }

    fn plea(&mut self, x: &mut Ctx) {
        let bar = self.bar_in;
        let swell = if bar == 2 { 0.8 } else { 0.6 };
        self.levels(x, 0, [swell; 4]);
        self.chorale(x, [Artic::Sustain; 4]);
        self.bass(x, false, 0.7);
        self.heartbeat(x, 0, 0.7);
        self.heartbeat(x, 24, 0.55);
        if self.cur.sub == 0 && matches!(bar, 5 | 7) {
            self.sigh(x, 0, 60, Put::new(0, 0, 0, 0.75, 0, Timbre::CorAnglais));
        }
        if self.cur.sub == 1 && bar == 6 {
            self.sigh(x, 0, 60, Put::new(0, 0, 0, 0.8, 0, Timbre::CorAnglais));
        }
        if bar.is_multiple_of(2) {
            self.roll(x, 0, 4, 0.4, 0);
        }
    }

    fn surge(&mut self, x: &mut Ctx, level: u8) {
        let bar = self.bar_in;
        let level = level.max(2);
        let charge = bar >= 4;
        self.levels(x, 0, [0.75, 0.75, 0.95, 1.05]);
        for v in 0..2 {
            let midi = self.halves[0].notes[v];
            self.bow(x, 0, v, midi, Artic::Tremolo);
        }
        if bar < 7 {
            self.ostinato(x, 0, 16, 1.0, false);
            self.driving_bass(x, 1.0);
            self.taiko(x, level, 0, if bar == 6 { 8 } else { 16 }, 1.0);
            if !charge {
                self.timpani(x, 0, 0, 0.8, 0);
                self.timpani(x, 24, 7, 0.65, 0);
            }
            if bar == 6 {
                self.fill(x);
                Self::sign(x, 0, Kind::Swell, 1.0, 72);
            }
            if bar == 0 || bar == 2 {
                self.shadow(x, 0, 1, true, 1.0);
            }
            return;
        }
        // Up to the edge, one blow from everybody, and nothing under the feet for a beat.
        self.ostinato(x, 0, 8, 1.1, false);
        self.driving_bass(x, 1.0);
        self.taiko(x, level, 0, 8, 1.0);
        self.drum(x, 24, DrumKind::Low, 1.1, 0);
        self.drum(x, 24, DrumKind::High, 0.8, 0);
        self.timpani(x, 24, 0, 1.0, 0);
        self.low(x, Kind::Struck(Preset::TamTam), Put::new(24, 24, 45, 0.7, 13, Timbre::Tongue).flagged(CHROMATIC));
        self.levels(x, 26, [0.2; 4]);
    }
}

/// The key a fourth above, kept inside one octave of tonics.
pub(super) const fn up_a_fourth(tonic: u8) -> u8 {
    if tonic + 5 > 59 { tonic - 7 } else { tonic + 5 }
}
