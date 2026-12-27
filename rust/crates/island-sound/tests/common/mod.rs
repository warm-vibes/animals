//! The rules of the score, each measured on the notes and chords the engine says it wrote.

use island_sound::{Chord, Mood, Music, Note, Sting, RATE};

pub struct Check {
    pub ok: bool,
    pub said: String,
}

fn check(name: &str, ok: bool, value: impl std::fmt::Display) -> Check {
    Check { ok, said: format!("{} {name}: {value}", if ok { "ok  " } else { "FAIL" }) }
}

/// The steps from one sample to the next in a sound, where a click would be.
#[derive(Debug, Default, Clone, Copy)]
pub struct Clicks {
    /// The largest of all.
    pub step: f32,
    /// The largest away from the drums, and the frame it is at.
    pub away: (f32, usize),
    /// How many times its own neighbourhood of 23 ms the sharpest is, away from the drums, and the frame. A click
    /// stands out of what is around it; the edge of a loud string does not.
    pub sharp: (f32, usize),
}

impl Clicks {
    /// `quiet` is a sound that begins out of the quiet of a place: its first note stands out of it, and is let be.
    pub fn of(all: &[f32], notes: &[Note], quiet: bool) -> Self {
        // A blow is loud for 40 ms, and one second-long roll is a row of blows.
        let blows: Vec<(u64, u64)> = notes.iter().filter(|n| matches!(n.voice, 13 | 14)).map(|n| (n.at, if n.voice == 13 && n.ticks != 24 { u64::from(n.ticks) * 3700 } else { 0 })).collect();
        let boom = |frame: u64| blows.iter().any(|(at, long)| (at.saturating_sub(100)..at + long + 1764).contains(&frame));
        let mut out = Self::default();
        for (i, w) in all.windows(3).enumerate() {
            let d = (w[2] - w[0]).abs();
            out.step = out.step.max(d);
            if d > out.away.0 && !boom(i as u64 / 2) {
                out.away = (d, i / 2);
            }
        }
        for (k, part) in all.chunks(2048).enumerate() {
            let steps: Vec<f32> = part.windows(3).step_by(2).map(|w| (w[2] - w[0]).abs()).collect();
            let usual = (steps.iter().map(|d| d * d).sum::<f32>() / steps.len().max(1) as f32).sqrt().max(0.002);
            let most = steps.iter().fold(0.0_f32, |m, d| m.max(*d)) / usual;
            if most > out.sharp.0 && (k > 0 || !quiet) && !boom(k as u64 * 1024) && !boom(k as u64 * 1024 + 1023) {
                out.sharp = (most, k * 1024);
            }
        }
        out
    }
}

#[derive(Default)]
struct Score {
    notes: Vec<Note>,
    chords: Vec<Chord>,
}

impl Score {
    /// Turn the pages of a piece for so many seconds.
    fn go_on(&mut self, music: &mut Music, seconds: f32) {
        let mut notes = [Note::default(); 512];
        let mut chords = [Chord::default(); 64];
        for _ in 0..(seconds * 5.0).ceil() as u32 {
            music.skim(RATE as usize / 5);
            let n = music.trace(&mut notes);
            self.notes.extend_from_slice(&notes[..n]);
            let n = music.chords(&mut chords);
            self.chords.extend_from_slice(&chords[..n]);
        }
        self.notes.sort_by_key(|n| (n.bar, n.tick, n.voice));
    }

    fn of(seed: u64, seconds: f32, mood: Mood) -> Self {
        let mut music = Music::new(seed);
        music.set(mood);
        let mut score = Self::default();
        score.go_on(&mut music, seconds);
        score
    }

    fn chord_at(&self, bar: u32, tick: u8) -> Option<&Chord> {
        let i = self.chords.partition_point(|c| (c.bar, c.tick) <= (bar, tick));
        i.checked_sub(1).map(|i| &self.chords[i])
    }

    fn lead(&self) -> impl Iterator<Item = &Note> {
        self.notes.iter().filter(|n| n.voice == 0 && n.flags & STING == 0)
    }

    /// The bars each period covers.
    fn periods(&self) -> Vec<(u32, u32)> {
        let starts: Vec<u32> = self.chords.iter().filter(|c| c.flags & 1 != 0).map(|c| c.bar).collect();
        starts.windows(2).map(|w| (w[0], w[1])).collect()
    }
}

const THEME: u8 = 1;
const STING: u8 = 2;
const CHROMATIC: u8 = 16;
const GRACE: u8 = 32;

const fn has(mask: u16, midi: u8) -> bool {
    mask & (1 << (midi % 12)) != 0
}

fn share(part: usize, whole: usize) -> f32 {
    part as f32 / whole.max(1) as f32
}

fn melody_fits(name: &str, score: &Score, out: &mut Vec<Check>) {
    let (mut strong, mut allowed, mut tones) = (0, 0, 0);
    for n in score.lead().filter(|n| n.tick % 24 == 0 || n.ticks >= 24) {
        if let Some(c) = score.chord_at(n.bar, n.tick) {
            strong += 1;
            allowed += usize::from(has(c.allowed, n.midi));
            tones += usize::from(has(c.tones, n.midi));
        }
    }
    out.push(check(&format!("8 {name}: strong notes the chord allows, 0.85"), strong > 0 && share(allowed, strong) >= 0.85, share(allowed, strong)));
    out.push(check(&format!("8 {name}: strong notes of the chord itself, 0.70"), share(tones, strong) >= 0.70, share(tones, strong)));
    let strays: Vec<String> = score
        .notes
        .iter()
        .filter(|n| matches!(n.voice, 0 | 1 | 2 | 8 | 9 | 10 | 11 | 16) && n.flags & CHROMATIC == 0)
        .filter_map(|n| score.chord_at(n.bar, n.tick).filter(|c| !has(c.scale, n.midi)).map(|c| format!("v{} bar {} tick {} midi {} in section {}", n.voice, n.bar, n.tick, n.midi, c.section)))
        .collect();
    out.push(check(&format!("8 {name}: notes outside the scale, 0"), strays.is_empty(), format!("{} {:?}", strays.len(), &strays[..strays.len().min(6)])));
}

fn melody_moves(name: &str, score: &Score, out: &mut Vec<Check>) {
    let lead: Vec<&Note> = score.lead().collect();
    let at = |n: &Note| i64::from(n.bar) * 48 + i64::from(n.tick);
    let mut wide = Vec::new();
    let mut first = true;
    for w in lead.windows(2) {
        let gap = at(w[1]) - at(w[0]) - i64::from(w[0].ticks);
        if gap >= 12 {
            first = true;
            continue;
        }
        let d = w[1].midi.abs_diff(w[0].midi);
        if (d > if first { 12 } else { 9 } || d == 6) && w[1].flags & (CHROMATIC | THEME) == 0 {
            wide.push(format!("bar {} tick {}: {d}", w[1].bar, w[1].tick));
        }
        first = false;
    }
    out.push(check(&format!("9 {name}: leaps too wide or a tritone, 2 in 100"), share(wide.len(), lead.len()) <= 0.02, format!("{} of {} {:?}", wide.len(), lead.len(), &wide[..wide.len().min(5)])));
    let mut worst = 0;
    let (mut closed, mut home) = (0, 0);
    for (from, to) in score.periods() {
        let inside: Vec<&&Note> = lead.iter().filter(|n| (from..to).contains(&n.bar)).collect();
        let (Some(lo), Some(hi)) = (inside.iter().map(|n| n.midi).min(), inside.iter().map(|n| n.midi).max()) else { continue };
        // The pickup of the next period falls in the last bar and may belong to another instrument.
        let body: Vec<&&&Note> = inside.iter().filter(|n| n.bar + 1 < to || n.tick < 36).collect();
        if let (Some(a), Some(b)) = (body.iter().map(|n| n.midi).min(), body.iter().map(|n| n.midi).max()) {
            worst = worst.max(b - a);
        }
        if to - from == 8
            && hi > lo
            && let Some(end) = body.last().filter(|n| n.bar + 1 == to)
        {
            closed += 1;
            let tonic = score.chord_at(end.bar, end.tick).map_or(0, |c| c.tonic);
            home += usize::from(matches!((end.midi + 12 - tonic % 12) % 12, 0 | 3 | 4) && end.tick % 24 == 0);
        }
    }
    out.push(check(&format!("9 {name}: widest period in semitones, 16"), worst <= 16, worst));
    out.push(check(&format!("9 {name}: periods that come home, 0.9"), closed == 0 || share(home, closed) >= 0.9, format!("{home} of {closed}")));
}

fn form(score: &Score, out: &mut Vec<Check>) {
    let bars = score.chords.last().map_or(1, |c| c.bar) as usize;
    let sounding: usize = score.lead().map(|n| usize::from(n.ticks)).sum();
    let part = share(sounding, bars * 48);
    out.push(check("9 long calm: how much of the time the lead sounds, 0.25 to 0.55", (0.25..=0.55).contains(&part), part));
    let mut sung = vec![false; bars + 2];
    for n in score.lead() {
        sung[n.bar as usize] = true;
    }
    let empty = share(sung[1..=bars].iter().filter(|s| !**s).count(), bars);
    out.push(check("9 long calm: bars with no lead, 0.20", empty >= 0.20, empty));
    let tunes: Vec<Vec<(u32, u8, i16)>> = score
        .periods()
        .into_iter()
        .map(|(from, to)| {
            score
                .lead()
                .filter(|n| (from..to).contains(&n.bar) && n.flags & THEME == 0)
                .map(|n| (n.bar - from, n.tick, i16::from(n.midi) - i16::from(score.chord_at(n.bar, 0).map_or(0, |c| c.tonic))))
                .collect()
        })
        .collect();
    let mut same = 0;
    for (i, t) in tunes.iter().enumerate() {
        same += usize::from(t.len() > 2 && tunes[..i].iter().rev().take(38).any(|u| u == t));
    }
    out.push(check("10 long calm: melodies heard twice within 20 minutes, 0", same == 0, same));
    let mut themes: Vec<u64> = Vec::new();
    for n in score.lead().filter(|n| n.flags & THEME != 0) {
        if themes.last().is_none_or(|t| n.at > t + 60 * u64::from(RATE)) {
            themes.push(n.at);
        }
    }
    let seconds: Vec<u64> = themes.iter().map(|t| t / u64::from(RATE)).collect();
    let apart = seconds.windows(2).map(|w| w[1] - w[0]).min().unwrap_or(0);
    out.push(check("10 long calm: the theme, first by 45 s, at least twice, 150 s apart", seconds.len() >= 2 && seconds[0] <= 45 && apart >= 150, format!("{seconds:?}")));
    let units: Vec<u8> = score.chords.iter().filter(|c| c.flags & 2 != 0).map(|c| c.unit).collect();
    let again = units.windows(4).filter(|w| w[3] < 50 && w[..3].contains(&w[3]) && w[3] < 40).count();
    out.push(check("10 long calm: units of harmony back within three, 0", again == 0, again));
    let mut turns = Vec::new();
    for w in score.chords.windows(2) {
        if w[1].tonic != w[0].tonic {
            turns.push((w[1].bar, (w[1].tonic + 12 - w[0].tonic) % 12));
        }
    }
    let steady = turns.windows(2).all(|w| w[1].0 - w[0].0 == 132);
    out.push(check("10 long calm: a new key every 132 bars, a fourth up", !turns.is_empty() && steady && turns.iter().all(|t| t.1 == 5), format!("{turns:?}")));
    out.push(check("10 long calm: a Stillness comes", score.chords.iter().any(|c| c.section == 5), ""));
    let mut tempo = 0.0_f32;
    for w in score.chords.windows(2) {
        tempo = tempo.max((w[1].tempo - w[0].tempo).abs());
    }
    out.push(check("6 long calm: the most the tempo moves in a bar, 3", tempo <= 3.0, tempo));
}

fn voices_lead(name: &str, score: &Score, calm: bool, out: &mut Vec<Check>) {
    const RANGES: [(u8, u8); 4] = [(62, 84), (57, 74), (52, 69), (43, 62)];
    let mut now = [0_u8; 4];
    let (mut again, mut outside, mut crossed, mut moved, mut changes) = (0, 0, 0, 0_u32, 0_u32);
    let (mut bass_wrong, mut bass_out) = (0, 0);
    let mut strings: Vec<&Note> = score.notes.iter().filter(|n| (3..=7).contains(&n.voice) && n.flags & (STING | GRACE) == 0).collect();
    strings.sort_by_key(|n| (n.bar, n.tick));
    let mut i = 0;
    while i < strings.len() {
        let place = (strings[i].bar, strings[i].tick);
        let mut any = false;
        while i < strings.len() && (strings[i].bar, strings[i].tick) == place {
            let n = strings[i];
            i += 1;
            if n.voice == 7 {
                let c = score.chord_at(n.bar, n.tick);
                bass_wrong += usize::from(c.is_some_and(|c| c.bass % 12 != n.midi % 12));
                bass_out += usize::from(!(if calm { 36 } else { 33 }..=50).contains(&n.midi));
                continue;
            }
            let v = usize::from(n.voice - 3);
            again += usize::from(now[v] == n.midi);
            outside += usize::from(!(RANGES[v].0..=RANGES[v].1).contains(&n.midi));
            if now[v] > 0 {
                moved += u32::from(now[v].abs_diff(n.midi));
            }
            now[v] = n.midi;
            any = true;
        }
        changes += u32::from(any);
        // In the thinnest places the two upper voices rest and keep an old note in mind.
        if score.chord_at(place.0, place.1).is_some_and(|c| c.energy > 0) {
            crossed += usize::from(now.windows(2).any(|w| w[1] > w[0] && w[0] > 0));
        }
    }
    let mean = moved as f32 / (changes * 4).max(1) as f32;
    out.push(check(&format!("11 {name}: string voices crossed, out of range, struck again, 0"), crossed + outside + again == 0, format!("{crossed} {outside} {again}")));
    out.push(check(&format!("11 {name}: semitones a voice moves at a change, 3"), mean <= 3.0, mean));
    out.push(check(&format!("11 {name}: bass off its chord or its range, 0"), bass_wrong + bass_out == 0, format!("{bass_wrong} {bass_out}")));
}

fn events(out: &mut Vec<Check>) {
    let hell = Mood { harmony: 0.05, stage: 2, fire: 0.8, ..Mood::default() };
    for (place, mood, most) in [("calm", Mood::default(), 0.30), ("hell", hell, 0.18)] {
        let mut slow = 0.0_f32;
        let mut silent = Vec::new();
        for sting in [Sting::Good, Sting::Ill, Sting::Boom, Sting::Gold, Sting::Hell, Sting::Born, Sting::Evolve, Sting::Wonder, Sting::Loss] {
            let mut music = Music::new(4);
            music.set(mood);
            let mut score = Score::default();
            score.go_on(&mut music, 21.0);
            let now = 21 * u64::from(RATE);
            score.notes.clear();
            music.sting(sting);
            score.go_on(&mut music, 1.0);
            match score.notes.iter().filter(|n| n.flags & STING != 0).map(|n| n.at).min() {
                Some(at) => slow = slow.max((at - now) as f32 / RATE as f32),
                None => silent.push(sting),
            }
        }
        out.push(check(&format!("12 {place}: the slowest answer to a sting, {most} s"), silent.is_empty() && slow <= most, format!("{slow} {silent:?}")));
    }
    for sting in [Sting::Evolve, Sting::Wonder] {
        let mut music = Music::new(4);
        let mut score = Score::default();
        score.go_on(&mut music, 21.0);
        score.notes.clear();
        music.sting(sting);
        score.go_on(&mut music, 4.0);
        score.notes.retain(|n| n.flags & STING != 0);
        score.notes.sort_by_key(|n| n.at);
        let of = |voice: u8| -> Vec<&Note> { score.notes.iter().filter(|n| n.voice == voice).collect() };
        let (bells, reed) = (of(10), of(1));
        let climbs = |line: &[&Note]| line.len() > 2 && line.windows(2).all(|w| w[1].midi > w[0].midi);
        if sting == Sting::Evolve {
            let gap = match (bells.last(), reed.first()) {
                (Some(a), Some(b)) => (b.bar * 48 + u32::from(b.tick)).wrapping_sub(a.bar * 48 + u32::from(a.tick) + u32::from(a.ticks)),
                _ => u32::MAX,
            };
            let ninth = reed.last().and_then(|n| score.chord_at(n.bar, n.tick).map(|c| has(c.scale, n.midi) && has(c.allowed, n.midi)));
            out.push(check("12 what has changed is answered within a beat by what it has become", climbs(&bells) && climbs(&reed) && gap <= 12 && ninth == Some(true), format!("{gap} {ninth:?}")));
        } else {
            let raised = bells.first().and_then(|n| score.chord_at(n.bar, n.tick)).is_some_and(|c| bells.iter().any(|n| n.midi % 12 == (c.tonic + 6) % 12));
            out.push(check("12 what was never seen climbs five notes past the raised fourth", climbs(&bells) && bells.len() == 5 && raised, format!("{} {raised}", bells.len())));
        }
    }
    let mut tunes: Vec<Vec<(u8, u16)>> = Vec::new();
    for id in 0..48 {
        let mut music = Music::new(4);
        let mut score = Score::default();
        score.go_on(&mut music, 1.0);
        score.notes.clear();
        music.motif(id);
        score.go_on(&mut music, 1.0);
        let tune = score.notes.iter().filter(|n| n.voice == 17).map(|n| (n.midi, n.ticks)).collect();
        if !tunes.contains(&tune) {
            tunes.push(tune);
        }
    }
    out.push(check("12 creatures of 48 with a tune of their own, 40", tunes.len() >= 40, tunes.len()));
}

fn ways(out: &mut Vec<Check>) {
    // Out of hell.
    let mut music = Music::new(20_261_225);
    music.set(Mood { harmony: 0.05, stage: 2, fire: 0.8, ..Mood::default() });
    let mut score = Score::default();
    score.go_on(&mut music, 40.0);
    music.set(Mood { harmony: 0.5, ..Mood::default() });
    let left = music.beat().0;
    score.go_on(&mut music, 110.0);
    let begins = score.chords.iter().find(|c| c.section == 23).map_or(0, |c| c.bar);
    out.push(check("12 rescue: begins at the next bar", begins == left + 1, format!("{left} {begins}")));
    let drums = score.notes.iter().filter(|n| n.voice == 14 && (begins..begins + 20).contains(&n.bar) && !(n.bar == begins && n.tick == 0)).count();
    out.push(check("12 rescue: drums after its first beat, 0", drums == 0, drums));
    let major = score.chords.iter().any(|c| (begins..begins + 4).contains(&c.bar) && c.flags & 4 != 0 && has(c.tones, c.tonic + 4) && has(c.tones, c.tonic));
    out.push(check("12 rescue: the major chord within four bars", major, major));
    let lead: Vec<&Note> = score.lead().filter(|n| (begins..begins + 4).contains(&n.bar)).collect();
    let leap = lead.windows(2).any(|w| w[1].midi == w[0].midi + 9);
    out.push(check("12 rescue: the lead leaps a sixth onto its third", leap, leap));
    let bright = score.chords.iter().filter(|c| (begins..begins + 20).contains(&c.bar)).all(|c| c.rung == 1);
    out.push(check("12 rescue: twenty bars of the major scale", bright, bright));
    // Into hell, and into gold.
    for (name, stage, harmony, section, rung) in [("hell", 2, 0.05, 19, 5), ("gold", 1, 0.95, 15, 0)] {
        let mut music = Music::new(20_261_225);
        let mut score = Score::default();
        score.go_on(&mut music, 50.0);
        let (bar, now) = (music.beat().0, 50 * u64::from(RATE));
        score.notes.clear();
        music.set(Mood { harmony, stage, ..Mood::default() });
        score.go_on(&mut music, 16.0);
        let starts = score.chords.iter().find(|c| c.section == section && c.rung == rung).map_or(u32::MAX, |c| c.bar);
        out.push(check(&format!("12 to {name}: its music starts within 3 bars"), starts <= bar + 3, format!("{} bars", starts.wrapping_sub(bar))));
        if stage == 2 {
            let hit = score.notes.iter().filter(|n| n.flags & STING != 0).map(|n| n.at.saturating_sub(now)).min().unwrap_or(u64::MAX) as f32 / RATE as f32;
            out.push(check("12 to hell: the blow, 0.30 s", hit <= 0.30, hit));
        }
    }
}

/// Every rule, with what was measured.
pub fn checks() -> Vec<Check> {
    let mut out = Vec::new();
    let calm = Score::of(20_261_225, 1800.0, Mood::default());
    let gold = Score::of(20_261_225, 300.0, Mood { harmony: 0.95, stage: 1, ..Mood::default() });
    let rain = Score::of(20_261_225, 300.0, Mood { harmony: 0.6, night: 1.0, rain: 0.8, season: 2, ..Mood::default() });
    let hell = Score::of(20_261_225, 180.0, Mood { harmony: 0.08, stage: 2, fire: 0.8, night: 0.6, ..Mood::default() });
    let sad = Score::of(7, 600.0, Mood { harmony: 0.35, season: 3, snow: 0.5, ..Mood::default() });
    for (name, score) in [("long calm", &calm), ("golden", &gold), ("night rain", &rain), ("sad winter", &sad)] {
        melody_fits(name, score, &mut out);
        melody_moves(name, score, &mut out);
        voices_lead(name, score, name != "golden", &mut out);
    }
    form(&calm, &mut out);
    let median = |s: &Score| {
        let mut t: Vec<f32> = s.chords.iter().map(|c| c.tempo).collect();
        t.sort_by(f32::total_cmp);
        t[t.len() / 2]
    };
    let (slow, fast, golden) = (median(&calm), median(&hell), median(&gold));
    out.push(check("6 hell runs 1.3 times as fast as calm, gold at 62 to 68", fast >= slow * 1.3 && (62.0..=68.0).contains(&golden), format!("{slow} {fast} {golden}")));
    events(&mut out);
    ways(&mut out);
    out
}
