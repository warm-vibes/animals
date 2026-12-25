//! Pitch, scales, chords and the leading of voices: pure functions, nothing kept but a voicing.

/// The ladder of modes, bright to dark: every rung bends one more note of the tune.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rung {
    Lydian,
    Ionian,
    Mixolydian,
    Dorian,
    Aeolian,
    Phrygian,
}

impl Rung {
    pub const fn scale(self) -> [i8; 7] {
        match self {
            Self::Lydian => [0, 2, 4, 6, 7, 9, 11],
            Self::Ionian => [0, 2, 4, 5, 7, 9, 11],
            Self::Mixolydian => [0, 2, 4, 5, 7, 9, 10],
            Self::Dorian => [0, 2, 3, 5, 7, 9, 10],
            Self::Aeolian => [0, 2, 3, 5, 7, 8, 10],
            Self::Phrygian => [0, 1, 3, 5, 7, 8, 10],
        }
    }

    pub const fn index(self) -> u8 {
        self as u8
    }

    pub const fn from_index(i: u8) -> Self {
        match i {
            0 => Self::Lydian,
            1 => Self::Ionian,
            2 => Self::Mixolydian,
            3 => Self::Dorian,
            4 => Self::Aeolian,
            _ => Self::Phrygian,
        }
    }

    pub const fn darker(self) -> Self {
        Self::from_index(self.index() + 1)
    }

    pub const fn brighter(self) -> Self {
        Self::from_index(self.index().saturating_sub(1))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quality {
    Maj,
    Min,
    Add9,
    MinAdd9,
    Maj7,
    Maj9,
    Six9,
    Min7,
    Min9,
    MinAdd6,
    Sus4,
    Sus2,
    Dom7Sus4,
    Five,
    Cluster,
}

impl Quality {
    /// The four upper voices in semitones above the root; `ninth` says whether the ninth is in the scale.
    pub const fn tones(self, ninth: bool) -> [i8; 4] {
        let n = if ninth { 2 } else { 0 };
        match self {
            Self::Maj => [4, 7, 0, 7],
            Self::Min => [3, 7, 0, 7],
            Self::Add9 => [4, 7, 2, 0],
            Self::MinAdd9 => [3, 7, 2, 0],
            Self::Maj7 => [4, 7, 11, n],
            Self::Maj9 => [4, 11, 2, 7],
            Self::Six9 => [4, 9, 2, 7],
            Self::Min7 => [3, 7, 10, n],
            Self::Min9 => [3, 10, 2, 7],
            Self::MinAdd6 => [3, 7, 9, 0],
            Self::Sus4 => [0, 5, 7, n],
            Self::Sus2 => [0, 2, 7, 7],
            Self::Dom7Sus4 => [0, 5, 10, n],
            Self::Five => [0, 7, 0, 7],
            Self::Cluster => [0, 1, 7, 8],
        }
    }

    /// 4 for a major third, 3 for a minor one, 0 where the chord has none.
    pub const fn third(self) -> i8 {
        match self {
            Self::Maj | Self::Add9 | Self::Maj7 | Self::Maj9 | Self::Six9 => 4,
            Self::Min | Self::MinAdd9 | Self::Min7 | Self::Min9 | Self::MinAdd6 => 3,
            _ => 0,
        }
    }
}

/// A chord as written: its root and its bass in semitones above the tonic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChordSym {
    pub root: i8,
    pub quality: Quality,
    pub bass: i8,
}

const fn bit(pc: i32) -> u16 {
    1 << pc.rem_euclid(12)
}

pub const fn rotate(mask: u16, by: u8) -> u16 {
    let by = by % 12;
    ((mask << by) | (mask >> (12 - by))) & 0xFFF
}

fn mask_of(scale: &[i8; 7]) -> u16 {
    scale.iter().fold(0, |m, s| m | bit(i32::from(*s)))
}

fn clustered(scale: &[i8; 7]) -> bool {
    let m = mask_of(scale);
    (0..12).any(|p| m & bit(p) != 0 && m & bit(p + 1) != 0 && m & bit(p + 2) != 0)
}

impl ChordSym {
    pub fn tones(self, rung: Rung) -> [i8; 4] {
        let ninth = mask_of(&rung.scale()) & bit(i32::from(self.root) + 2) != 0;
        self.quality.tones(ninth)
    }

    /// The pitch classes of the chord, counted from the tonic: its voices, its root and its fifth.
    pub fn tone_mask(self, rung: Rung) -> u16 {
        let r = i32::from(self.root);
        let mut m = bit(r);
        if self.quality != Quality::Cluster {
            m |= bit(r + 7);
        }
        for t in self.tones(rung) {
            m |= bit(r + i32::from(t));
        }
        m
    }

    /// The scale that sounds over the chord: the rung, with any degree that lies a semitone from a chord tone
    /// outside it giving way to that tone.
    pub fn scale(self, rung: Rung) -> [i8; 7] {
        let mut s = rung.scale();
        let tones = self.tone_mask(rung);
        for pc in 0..12_i8 {
            if tones & bit(i32::from(pc)) == 0 || s.contains(&pc) {
                continue;
            }
            let mut best = 7;
            let mut least = i32::MAX;
            for d in 1..7 {
                let diff = (s[d] - pc).rem_euclid(12);
                if (diff != 1 && diff != 11) || tones & bit(i32::from(s[d])) != 0 {
                    continue;
                }
                let mut trial = s;
                trial[d] = pc;
                let cost = if s[d] == 7 { 3 } else { 0 } + if diff == 11 { 1 } else { 0 } + if clustered(&trial) { 2 } else { 0 };
                if cost < least {
                    least = cost;
                    best = d;
                }
            }
            if best < 7 {
                s[best] = pc;
            }
        }
        s
    }

    pub fn scale_mask(self, rung: Rung) -> u16 {
        mask_of(&self.scale(rung))
    }

    /// What a melody may rest on: the chord, its ninth, the sixth of a major chord, the eleventh of a minor
    /// one, the major seventh over I and IV.
    pub fn allowed_mask(self, rung: Rung) -> u16 {
        let scale = self.scale_mask(rung);
        let r = i32::from(self.root);
        let mut m = self.tone_mask(rung);
        m |= bit(r + 2) & scale;
        match self.quality.third() {
            4 => {
                m |= bit(r + 9) & scale;
                if self.root == 0 || self.root == 5 {
                    m |= bit(r + 11) & scale;
                }
            }
            3 => m |= bit(r + 5) & scale,
            _ => {}
        }
        m
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Key {
    pub tonic: u8,
    pub rung: Rung,
}

/// The four string voices from the top, and the bass instrument under them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Voicing {
    pub notes: [u8; 4],
    pub bass: u8,
    pub guide: u8,
}

pub const RANGES: [(i32, i32); 4] = [(62, 84), (57, 74), (52, 69), (43, 62)];

/// The note of pitch class `pc` nearest `near` inside a range of an octave or more.
pub fn nearest(pc: i32, near: i32, lo: i32, hi: i32) -> i32 {
    let mut n = near - (near - pc).rem_euclid(12);
    if near - n > 6 {
        n += 12;
    }
    while n < lo {
        n += 12;
    }
    while n > hi {
        n -= 12;
    }
    n
}

/// Lead the four voices to a chord: all twenty-four ways of giving them its notes are tried, and the one
/// that moves least, crosses nothing and keeps clear of fifths in step with another voice is taken.
pub fn lead_voices(prev: &Voicing, chord: ChordSym, key: Key, bass: u8, trend: f32, lead: Option<u8>, open: bool) -> Voicing {
    let tones = chord.tones(key.rung);
    let root = i32::from(key.tonic) + i32::from(chord.root);
    let old: [i32; 5] = [i32::from(prev.notes[0]), i32::from(prev.notes[1]), i32::from(prev.notes[2]), i32::from(prev.notes[3]), i32::from(prev.bass)];
    // The guide: the chord's third, seventh or ninth nearest where the top voice was led last.
    let mut guide = i32::from(prev.guide);
    let mut least = i32::MAX;
    for t in tones {
        if !matches!(t, 2 | 3 | 4 | 10 | 11) {
            continue;
        }
        let n = nearest(root + i32::from(t), i32::from(prev.guide), RANGES[0].0, RANGES[0].1);
        let step = n - i32::from(prev.guide);
        let lean = if (trend > 0.03 && step > 0) || (trend < -0.03 && step < 0) { -2 } else { 0 };
        if step.abs() * 2 + lean < least {
            least = step.abs() * 2 + lean;
            guide = n;
        }
    }
    let mut best = [old[0], old[1], old[2], old[3]];
    let mut least = i32::MAX;
    for a in 0..4 {
        for b in 0..4 {
            for c in 0..4 {
                if a == b || a == c || b == c {
                    continue;
                }
                let perm = [a, b, c, 6 - a - b - c];
                let mut new = [0_i32; 5];
                for v in 0..4 {
                    let mut t = i32::from(tones[perm[v]]);
                    if open && v >= 2 && (t == 3 || t == 4) {
                        t = 2;
                    }
                    new[v] = nearest(root + t, old[v], RANGES[v].0, RANGES[v].1);
                }
                new[4] = i32::from(bass);
                let mut cost = 0;
                for v in 0..4 {
                    cost += (new[v] - old[v]).abs();
                }
                for v in 0..3 {
                    let gap = new[v] - new[v + 1];
                    if gap < 0 {
                        cost += 100;
                    }
                    if gap == 0 {
                        cost += 8;
                    }
                    if gap == 1 {
                        cost += 6;
                    }
                    if gap < 5 && new[v + 1] < 52 {
                        cost += 20;
                    }
                    if gap > if v == 2 { 19 } else { 12 } {
                        cost += 4;
                    }
                }
                for v in 0..5 {
                    for u in (v + 1)..5 {
                        let (dv, du) = (new[v] - old[v], new[u] - old[u]);
                        let between = (new[v] - new[u]).rem_euclid(12);
                        if dv != 0 && du != 0 && (dv > 0) == (du > 0) && (between == 7 || between == 0) && (old[v] - old[u]).rem_euclid(12) == between {
                            cost += 12;
                        }
                    }
                }
                cost += 5 * ((new[0] - old[0]).abs() - 4).max(0);
                cost += 2 * (new[0] - guide).abs();
                if let Some(l) = lead {
                    let over = new[0] - i32::from(l);
                    if (0..=2).contains(&over) {
                        cost += 30;
                    }
                }
                if cost < least {
                    least = cost;
                    best = [new[0], new[1], new[2], new[3]];
                }
            }
        }
    }
    if least >= 100 {
        // No way without a crossing from where the voices stood: they are set afresh, in order, from the top.
        let mut top = RANGES[0].1;
        for v in 0..4 {
            let pc = root + i32::from(tones[[2, 0, 1, 3][v]]);
            let near = (top - 5).min((RANGES[v].0 + RANGES[v].1) / 2 + 3);
            let mut n = nearest(pc, near, RANGES[v].0, RANGES[v].1);
            while n > top && n - 12 >= RANGES[v].0 {
                n -= 12;
            }
            best[v] = n.min(top);
            top = best[v];
        }
    }
    Voicing { notes: [best[0] as u8, best[1] as u8, best[2] as u8, best[3] as u8], bass, guide: guide as u8 }
}

/// The bass takes the chord's bass note in the octave nearest where it was.
pub fn bass_note(prev: u8, chord: ChordSym, key: Key, floor: u8) -> u8 {
    nearest(i32::from(key.tonic) + i32::from(chord.bass), i32::from(prev), i32::from(floor), 50.max(i32::from(floor) + 11)) as u8
}

/// The pitch `step` scale steps above `base`, which stands on the tonic.
pub fn pitch(base: i32, scale: &[i8; 7], step: i32) -> i32 {
    base + 12 * step.div_euclid(7) + i32::from(scale[step.rem_euclid(7) as usize])
}

/// Move a pitch to the nearest one whose class is in `mask`, trying the way the line was going first.
pub fn snap(midi: i32, mask: u16, tonic: u8, direction: i32) -> i32 {
    let rel = |m: i32| bit(m - i32::from(tonic));
    let first = if direction > 0 { 1 } else { -1 };
    for d in 0..7 {
        if mask & rel(midi + first * d) != 0 {
            return midi + first * d;
        }
        if mask & rel(midi - first * d) != 0 {
            return midi - first * d;
        }
    }
    midi
}

pub fn in_mask(midi: i32, mask: u16, tonic: u8) -> bool {
    mask & bit(midi - i32::from(tonic)) != 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::score;

    #[test]
    fn a_borrowed_chord_bends_the_scale_under_it() {
        let v = ChordSym { root: 7, quality: Quality::Maj, bass: 7 };
        assert_eq!(v.scale(Rung::Aeolian), [0, 2, 3, 5, 7, 8, 11]);
        assert_eq!(v.scale(Rung::Phrygian), [0, 2, 3, 5, 7, 8, 11]);
        let flat_six = ChordSym { root: 8, quality: Quality::Maj, bass: 8 };
        assert_eq!(flat_six.scale(Rung::Lydian), [0, 2, 3, 6, 7, 8, 11]);
        let four_minor = ChordSym { root: 5, quality: Quality::MinAdd6, bass: 5 };
        assert_eq!(four_minor.scale(Rung::Ionian), [0, 2, 4, 5, 7, 8, 11]);
    }

    #[test]
    fn snapping_lands_on_what_is_allowed() {
        for rung in 1..5 {
            let rung = Rung::from_index(rung);
            for unit in score::units(rung) {
                for (first, second) in unit.bars {
                    for chord in [Some(first), second].into_iter().flatten() {
                        let mask = chord.allowed_mask(rung);
                        for midi in 55..80 {
                            let to = snap(midi, mask, 50, 1);
                            assert!(in_mask(to, mask, 50) && (to - midi).abs() <= 6);
                            assert!(chord.tone_mask(rung) & !chord.scale_mask(rung) == 0);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_voices_never_cross_and_stay_home_through_every_unit_in_every_key() {
        let mut moved = 0;
        let mut changes = 0;
        let mut parallels = 0;
        for tonic in 48..60_u8 {
            for rung in 1..5 {
                let key = Key { tonic, rung: Rung::from_index(rung) };
                let mut v = Voicing { notes: [74, 66, 59, 50], bass: 38, guide: 74 };
                for round in 0..3 {
                    for unit in score::units(key.rung) {
                        for (first, second) in unit.bars {
                            for chord in [Some(first), second].into_iter().flatten() {
                                let bass = bass_note(v.bass, chord, key, 36);
                                let next = lead_voices(&v, chord, key, bass, 0.0, None, round == 2);
                                for i in 0..4 {
                                    let n = i32::from(next.notes[i]);
                                    assert!((RANGES[i].0..=RANGES[i].1).contains(&n), "{chord:?} {next:?}");
                                    if i < 3 {
                                        assert!(next.notes[i] >= next.notes[i + 1], "{key:?} {chord:?} {v:?} {next:?}");
                                    }
                                    moved += (n - i32::from(v.notes[i])).abs();
                                    let (dv, db) = (n - i32::from(v.notes[i]), i32::from(bass) - i32::from(v.bass));
                                    let between = (n - i32::from(bass)).rem_euclid(12);
                                    if dv != 0 && db != 0 && (dv > 0) == (db > 0) && (between == 0 || between == 7) && (i32::from(v.notes[i]) - i32::from(v.bass)).rem_euclid(12) == between {
                                        parallels += 1;
                                    }
                                }
                                assert!((36..=50).contains(&bass));
                                assert_eq!((i32::from(bass) - i32::from(tonic) - i32::from(chord.bass)).rem_euclid(12), 0);
                                changes += 1;
                                v = next;
                            }
                        }
                    }
                }
            }
        }
        assert!(moved <= changes * 12, "the voices move {moved} semitones in {changes} changes");
        assert!(parallels * 20 <= changes, "{parallels} parallel fifths or octaves with the bass in {changes} changes");
    }
}
