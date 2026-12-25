//! What the music answers: a blow, a birth, a gift, a loss, the plunge into hell; the change of a motif that
//! evolves; and the four notes that belong to one creature alone.

use super::perform::Put;
use super::*;

/// Two stings of one kind closer than this are one gesture.
const TOGETHER: u64 = RATE as u64 * 3 / 2;

impl Composer {
    /// The next sixteenth of the bar that is playing.
    fn soon(clock: &Clock, now: u64) -> i32 {
        (clock.tick_of(now) / 3 + 1) * 3
    }

    pub fn sting(&mut self, sting: Sting, c: &Controls, clock: &Clock, now: u64, out: &mut Sink) {
        let two_bars = (clock.next_bar().saturating_sub(clock.at(0))) * 2;
        let family = self.cur.section.family();
        // A fall or a rise already being played is not announced a second time.
        let told = |at: u64| at != u64::MAX && now.saturating_sub(at) < two_bars;
        if (sting == Sting::Hell && told(self.hell_hit_at)) || (sting == Sting::Gold && told(self.gold_hit_at)) {
            return;
        }
        let kind = sting as u8;
        if self.last_sting == kind && now.saturating_sub(self.last_sting_at) < TOGETHER {
            self.run = self.run.saturating_add(1);
        } else {
            self.run = 0;
        }
        self.last_sting = kind;
        self.last_sting_at = now;
        let turn = self.rot[usize::from(kind)];
        self.rot[usize::from(kind)] = (turn + 1) % 3;
        let quiet = if self.run >= 2 { 0.7 } else { 1.0 };
        // Many of one kind at once become a cascade; past a few they are only its echo.
        if self.run > 5 && !matches!(sting, Sting::Boom | Sting::Hell | Sting::Gold) {
            return;
        }
        let tick = Self::soon(clock, now) + if matches!(sting, Sting::Good | Sting::Born | Sting::Ill) { 6 * i32::from(self.run) } else { 0 };
        let mut x = Ctx { c, clock, out };
        let x = &mut x;
        x.out.events.push(Event::new(now, Kind::LeadDuck, 0, 1.0, 0));
        match sting {
            Sting::Good => self.good(x, tick, turn, quiet, family == 2),
            Sting::Born => self.born(x, tick, quiet, family == 2),
            Sting::Ill => self.ill(x, tick, now, quiet),
            Sting::Boom => self.boom(x, tick, now, family == 1 || c.h8 >= 0.6),
            Sting::Gold => {
                self.gold_hit_at = now;
                self.gold_cell(x, tick, Timbre::Glock, 0.8, STING | CHROMATIC);
                self.gliss(x, tick, 14, 0.7, STING);
                Self::sign(x, tick, Kind::Swell, 0.7, 30);
            }
            Sting::Hell => {
                self.hell_hit_at = now;
                self.hell_hit(x, tick);
            }
            Sting::Evolve => self.evolve(x, tick, now),
            Sting::Wonder => self.wonder(x, tick),
            Sting::Loss => self.lost(x, tick),
        }
    }

    /// The head of the island's own song, on the chord of the moment: someone has helped.
    fn good(&mut self, x: &mut Ctx, tick: i32, turn: u8, quiet: f32, hell: bool) {
        self.hope_bar = self.bars + 8;
        self.doubled = true;
        let third = self.over(tick).third();
        let line = if hell {
            // There is no third in hell: a fifth, the root, the fourth, the fifth above.
            [(0, 3, -5), (3, 9, 0), (12, 6, 5), (18, 24, 7)]
        } else {
            [(0, 3, -5), (3, 9, third), (12, 6, 2), (18, 24, 0)]
        };
        let near = if turn == 1 { 78 } else { 84 };
        let tm = if turn == 1 { Timbre::Piano } else { Timbre::Celesta };
        let p = Put::new(0, 0, 0, 1.0 * quiet, 10, tm).flagged(STING);
        self.call(x, tick, &line, near, p);
        if turn == 2 {
            self.call(x, tick + 24, &[(0, 3, 7), (3, 3, 12), (6, 12, 14)], near, Put { vel: 0.4 * quiet, ..p });
        }
        if !hell {
            self.roll(x, tick, 5, 0.7 * quiet, STING);
        }
        let over = self.over(tick);
        let root = over.root(55);
        self.horn(x, 1, false, Put::new(tick, 30, root, 0.45 * quiet, 12, Timbre::Horn).flagged(STING));
        self.horn(x, 2, false, Put::new(tick, 30, over.fit(root + 7), 0.45 * quiet, 12, Timbre::Horn).flagged(STING));
    }

    /// Somebody is here who was not here before.
    fn born(&mut self, x: &mut Ctx, tick: i32, quiet: f32, hell: bool) {
        let pan = self.rng.signed() * 0.3;
        // Each of a litter sings from the next tone of the chord.
        let over = self.over(tick);
        let lift = [0, 2, 4, 7, 9, 12][usize::from(self.run).min(5)];
        let night = x.c.night > 0.6 && !hell;
        let near = if night { 74 } else { 84 };
        let near = snap(over.root(near) + lift, over.chord.tone_mask(over.rung), over.tonic, 1).min(91);
        let p = Put::new(0, 0, 0, if hell { 0.4 } else { 0.75 } * quiet, 10, if night { Timbre::Piano } else { Timbre::Celesta });
        self.birth(x, tick, near, p.flagged(STING).panned(pan));
    }

    /// Something is wrong: the strings dull, and a reed sighs over a heartbeat.
    fn ill(&mut self, x: &mut Ctx, tick: i32, now: u64, quiet: f32) {
        x.out.events.push(Event::new(now, Kind::StrDull, 0, 0.7, 0));
        let over = self.over(tick);
        let bass = nearest(i32::from(over.tonic) + i32::from(over.chord.root), 42, 36, 50);
        self.low(x, Kind::Bass { pizz: true }, Put::new(tick, 20, bass, 0.9 * quiet, 7, Timbre::Cello).flagged(STING));
        self.drum(x, tick, DrumKind::Lub, 1.0, STING);
        self.drum(x, tick + 4, DrumKind::Dub, 0.56, STING);
        let tm = if x.c.night > 0.6 { Timbre::Clarinet } else { Timbre::CorAnglais };
        self.sigh(x, tick, 60, Put::new(0, 0, 0, 0.9 * quiet, 1, tm).flagged(STING));
    }

    /// The ground itself is struck. The first layer goes out at once, past the leveller; the horns answer.
    fn boom(&mut self, x: &mut Ctx, tick: i32, now: u64, kind: bool) {
        for (after, what, vel) in [(0, Kind::Boom, 1.0), (0, Kind::Duck, 0.5), (0, Kind::Drum(DrumKind::Low), 0.9), (1235, Kind::Drum(DrumKind::Low), 1.2), (300, Kind::Struck(Preset::TamTam), 0.55)] {
            let mut e = Event::new(now + after, what, 45, vel, RATE);
            e.keep = true;
            x.out.events.push(e);
        }
        for voice in 0..2 {
            x.out.events.push(Event::new(now, Kind::LeadOff { voice }, 0, 0.0, 0));
        }
        x.out.notes.push(Note { at: now, bar: self.bars, tick: x.clock.tick_of(now) as u8, ticks: 6, voice: 14, midi: 45, velocity: 127, flags: STING });
        x.out.events.push(Event::new(now, Kind::BirdsQuiet, 0, 1.0, 20 * RATE));
        let mut home = i32::from(self.key.tonic) - 12;
        if home < 40 {
            home += 12;
        }
        let line: &[(u8, i32)] = if kind { &[(0, 0), (1, 7)] } else { &[(0, 0), (1, 7), (2, 13)] };
        for &(voice, up) in line {
            let p = Put::new(tick, 30, home + up, 0.95, 12, Timbre::Horn).flagged(STING | CHROMATIC);
            self.horn(x, voice, true, p);
        }
        self.timpani(x, tick, 0, 1.0, STING);
        self.lead_rest = self.bars + 2;
    }

    /// The fall: metal, a double blow, the lowest horns a tritone apart, and four steps down.
    fn hell_hit(&mut self, x: &mut Ctx, tick: i32) {
        self.low(x, Kind::Struck(Preset::TamTam), Put::new(tick, 48, 45, 1.0, 13, Timbre::Tongue).flagged(STING | CHROMATIC));
        for (late, vel) in [(0, 0.8), (1235, 1.15), (3400, 0.7), (4630, 1.1)] {
            let p = Put::new(tick, 12, i32::from(self.key.tonic) - 12, vel, 14, Timbre::Tongue).flagged(STING | CHROMATIC).after(late);
            self.low(x, Kind::Drum(DrumKind::Low), p);
        }
        let mut home = i32::from(self.key.tonic) - 12;
        if home < 38 {
            home += 12;
        }
        let p = Put::new(tick, 10, home, 1.1, 12, Timbre::Horn).flagged(STING | CHROMATIC);
        self.horn(x, 1, true, Put { midi: home + 6, len: 30, ..p });
        self.horn(x, 2, true, Put { midi: home + 13, len: 30, vel: 0.95, ..p });
        self.horn(x, 0, true, p);
        for (i, up) in [7, 6, 5, 3, 0].into_iter().enumerate() {
            let len = if i == 4 { 30 } else { 5 };
            self.horn(x, 0, true, Put { tick: tick + 12 + 6 * i as i32, midi: home + up, len, ..p });
        }
        self.timpani(x, tick, 0, 1.1, STING | CHROMATIC);
    }

    /// A kind has changed: the Birth, answered at once by what it has become, held and not resolved.
    fn evolve(&mut self, x: &mut Ctx, tick: i32, now: u64) {
        self.birth(x, tick, 84, Put::new(0, 0, 0, 0.8, 10, Timbre::Celesta).flagged(STING));
        self.evolves += 1;
        let over = self.over(tick + 24);
        let third = over.third();
        let night = x.c.night > 0.6;
        let p = Put::new(0, 0, 0, 0.9, 1, if night { Timbre::Clarinet } else { Timbre::Flute }).flagged(STING);
        let near = if night { 64 } else { 74 };
        if self.evolves.is_multiple_of(7) {
            // The creatures have learned the island's own song.
            self.call(x, tick + 24, &[(0, 6, -5), (6, 12, third), (18, 6, 2), (24, 30, 0)], near + 4, p);
        } else {
            let fifth = 7;
            self.call(x, tick + 24, &[(0, 6, 0), (6, 6, third), (12, 6, fifth), (18, 36, 14)], near, p);
        }
        self.gliss(x, tick + 24, 6, 0.6, STING);
        if self.evolve_at == 0 || now.saturating_sub(self.evolve_at) > 30 * u64::from(RATE) {
            self.evolve_at = now.max(1);
            self.mutate();
        }
    }

    /// Something never seen: five notes that climb past the raised fourth and stop on the ninth, unanswered but
    /// for one far horn. A new instrument joins the band.
    fn wonder(&mut self, x: &mut Ctx, tick: i32) {
        let hell = self.cur.section.family() == 2;
        let minor = self.key.rung.index() >= 3;
        self.roll(x, tick, 6, 0.7, STING);
        let ups: [i32; 5] = if minor { [3, 5, 7, 10, 14] } else { [4, 6, 9, 11, 14] };
        let mut home = i32::from(self.key.tonic) + 24;
        if home + 14 > 96 {
            home -= 12;
        }
        for (i, up) in ups.into_iter().enumerate() {
            let len = if i == 4 { 36 } else { 6 };
            let p = Put::new(tick + 3 + 6 * i as i32, len, home + up, 0.65 + 0.06 * i as f32, 10, Timbre::Celesta).flagged(STING | CHROMATIC);
            self.put(x, p);
            if !hell && i % 2 == 0 {
                self.put(x, Put { midi: (home + up + 12).min(103), vel: 0.35, voice: 11, tm: Timbre::Glock, ..p });
            }
        }
        if !hell {
            let low = i32::from(self.key.tonic);
            let p = Put::new(tick + 36, 12, low, 0.6, 12, Timbre::Horn).flagged(STING | FAR);
            self.put(x, p);
            self.put(x, Put { tick: tick + 48, len: 30, midi: self.over(tick + 48).fit(low + 7), ..p });
        }
        self.cabinet = (self.cabinet + 1).min(4);
        self.cabinet_debut = true;
    }

    /// A death: two notes that fall, and a heart that beats once.
    fn lost(&mut self, x: &mut Ctx, tick: i32) {
        let third = self.over(tick).third();
        self.call(x, tick, &[(0, 18, third), (18, 30, 0)], 62, Put::new(0, 0, 0, 0.85, 1, Timbre::CorAnglais).flagged(STING));
        self.drum(x, tick, DrumKind::Lub, 1.0, STING);
        self.loss = self.bars + 2;
    }

    /// Four notes that are one kind of creature and no other.
    pub fn motif(&mut self, id: u32, c: &Controls, clock: &Clock, now: u64, out: &mut Sink) {
        let tick = Self::soon(clock, now);
        let mut x = Ctx { c, clock, out };
        let order = score::MOTIF_ORDERS[(id % 12) as usize];
        let rhythm = score::MOTIF_RHYTHMS[(id / 12 % 4) as usize];
        let tm = [Timbre::Celesta, Timbre::Kalimba, Timbre::MusicBox, Timbre::Harmonic][(id / 48 % 4) as usize];
        let high = (id / 192).is_multiple_of(2);
        let near = match (tm, high) {
            (Timbre::Harmonic, true) => 67,
            (Timbre::Harmonic, false) => 60,
            (Timbre::Kalimba, true) => 76,
            (Timbre::Kalimba, false) => 66,
            (_, true) => 86,
            (_, false) => 78,
        };
        let over = self.over(tick);
        let root = over.root(near);
        let tones = [-5, 0, 2, over.third(), 7];
        let mut at = tick;
        for (i, (which, len)) in order.into_iter().zip(rhythm).enumerate() {
            let here = self.over(at);
            let midi = here.fit(root + tones[usize::from(which)]);
            let p = Put::new(at, i32::from(len), midi, 0.7 + 0.05 * i as f32, 17, tm).flagged(STING);
            self.put(&mut x, p);
            at += i32::from(len);
        }
    }

    /// One change to one motif of the three: a child that can be sung replaces its parent, one that cannot is
    /// not born.
    pub(super) fn mutate(&mut self) {
        let g = self.rng.below(3) as usize;
        for _ in 0..12 {
            let parent = self.genome[g];
            let mut child = parent;
            let i = self.rng.below(parent.len.max(2) as u32 - 1) as usize;
            match self.rng.below(6) {
                0 => child.n[i].step += if self.rng.chance(0.5) { 1 } else { -1 },
                1 => {
                    let (a, b) = (parent.n[i], parent.n[i + 1]);
                    if a.tick + a.len as i16 == b.tick {
                        child.n[i].len = b.len;
                        child.n[i + 1].tick = a.tick + b.len as i16;
                        child.n[i + 1].len = a.len;
                    }
                }
                2 => {
                    let other = self.genome[(g + 1 + self.rng.below(2) as usize) % 3];
                    child = parent.slice(0, 48);
                    child.add(&other.slice(48, 96), 48, 0);
                }
                3 => child = parent.inverted(),
                4 => child = parent.backwards(),
                _ => child = parent.ornamented(),
            }
            if child.viable() && child.notes() != parent.notes() {
                self.genome[g] = child;
                self.uses[g] = 0;
                self.debut = g as u8;
                return;
            }
        }
    }

    /// The world has fallen. Nothing waits for the bar line: the next sixteenth is the blow, the next beat is
    /// the first of a new bar.
    pub fn plunge(&mut self, c: &Controls, clock: &mut Clock, now: u64, out: &mut Sink) {
        if self.bars == 0 || matches!(self.cur.section, Section::Rescue) || self.cur.section.family() == 2 {
            return;
        }
        let tick = Self::soon(clock, now);
        out.events.drop_cancellable();
        out.events.push(Event::new(now, Kind::Release, 0, 0.0, 0));
        out.events.push(Event::new(now, Kind::HarpDamp, 0, 0.0, 0));
        let said = self.hell_hit_at != u64::MAX && now.saturating_sub(self.hell_hit_at) < 4 * u64::from(RATE);
        if !said {
            let mut x = Ctx { c, clock: &*clock, out };
            self.hell_hit(&mut x, tick);
            self.hell_hit_at = now;
        }
        let beat = (clock.tick_of(now) / 12 + 1) * 12;
        clock.cut(beat as usize);
        self.cur.nbars = self.bar_in + 1;
        self.hell_step = 6;
        self.next = self.plan(Section::Onset, 0, c);
        self.has_next = true;
    }
}
