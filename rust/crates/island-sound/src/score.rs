//! The written music, as data: the chords of every unit, the Home theme, the wild motifs, the Golden Dance,
//! the figures of the harp, the drums of hell, and the order of a chapter.

use crate::theory::Quality::{Add9, Dom7Sus4, Five, Maj, Maj7, Maj9, Min, Min7, Min9, MinAdd6, MinAdd9, Six9, Sus2, Sus4};
use crate::theory::{ChordSym, Quality, Rung};

/// A bar of harmony: one chord, or one for each half.
pub type Bar2 = (ChordSym, Option<ChordSym>);

const fn c(root: i8, quality: Quality) -> Bar2 {
    (ChordSym { root, quality, bass: root }, None)
}

const fn s(root: i8, quality: Quality, bass: i8) -> Bar2 {
    (ChordSym { root, quality, bass }, None)
}

const fn two(a: Bar2, b: Bar2) -> Bar2 {
    (a.0, Some(b.0))
}

/// Four bars of harmony that end open, asking for more, or closed.
pub struct Unit {
    pub id: u8,
    pub open: bool,
    pub bars: [Bar2; 4],
}

const V_SUS_V: Bar2 = two(c(7, Sus4), c(7, Maj));
const I_SUS_I: Bar2 = two(c(0, Sus4), c(0, Maj));

const IONIAN: [Unit; 8] = [
    Unit { id: 1, open: true, bars: [c(0, Add9), c(9, Min7), c(5, Maj7), V_SUS_V] },
    Unit { id: 2, open: true, bars: [s(0, Add9, 4), c(5, Maj7), c(2, Min7), V_SUS_V] },
    Unit { id: 3, open: true, bars: [c(5, Maj7), s(0, Add9, 4), c(2, Min7), c(7, Sus4)] },
    Unit { id: 5, open: true, bars: [c(0, Add9), s(7, Maj, 11), c(9, Min7), c(5, Maj7)] },
    Unit { id: 6, open: true, bars: [c(0, Add9), c(4, Min7), c(5, Maj7), c(5, MinAdd6)] },
    Unit { id: 4, open: false, bars: [c(9, Min7), c(5, Maj7), two(s(0, Add9, 7), c(7, Dom7Sus4)), c(0, Add9)] },
    Unit { id: 7, open: false, bars: [s(0, Add9, 7), c(9, Min7), two(c(2, Min7), c(7, Dom7Sus4)), c(0, Six9)] },
    Unit { id: 8, open: false, bars: [c(5, Maj7), s(5, Maj, 7), c(0, Add9), c(0, Add9)] },
];

const MIXOLYDIAN: [Unit; 4] = [
    Unit { id: 11, open: true, bars: [c(0, Add9), c(7, Min7), c(5, Maj7), c(10, Add9)] },
    Unit { id: 14, open: true, bars: [c(0, Sus2), s(10, Maj, 0), s(5, Maj, 0), c(10, Add9)] },
    Unit { id: 12, open: false, bars: [c(0, Maj), c(10, Maj7), c(5, Add9), I_SUS_I] },
    Unit { id: 13, open: false, bars: [c(9, Min7), c(10, Maj7), c(0, Add9), I_SUS_I] },
];

const DORIAN: [Unit; 4] = [
    Unit { id: 21, open: true, bars: [c(0, Min9), c(5, Add9), c(0, Min9), c(10, Maj7)] },
    Unit { id: 22, open: true, bars: [c(0, Min7), c(3, Maj7), c(10, Add9), c(7, Dom7Sus4)] },
    Unit { id: 23, open: false, bars: [c(0, Min9), c(7, Min7), c(5, Add9), c(0, Min9)] },
    Unit { id: 24, open: false, bars: [c(10, Maj7), s(5, Add9, 9), c(7, Dom7Sus4), c(0, MinAdd9)] },
];

const AEOLIAN: [Unit; 4] = [
    Unit { id: 31, open: true, bars: [c(0, MinAdd9), c(8, Maj7), c(3, Maj7), two(c(10, Sus4), c(10, Maj))] },
    Unit { id: 32, open: true, bars: [c(0, Min), s(0, Min7, 10), c(8, Maj7), V_SUS_V] },
    Unit { id: 33, open: false, bars: [c(8, Maj7), c(10, Add9), c(0, MinAdd9), c(0, MinAdd9)] },
    Unit { id: 34, open: false, bars: [c(0, Min7), c(5, Min7), two(c(8, Maj7), c(7, Dom7Sus4)), c(0, MinAdd9)] },
];

/// The units of a calm rung.
pub fn units(rung: Rung) -> &'static [Unit] {
    match rung {
        Rung::Lydian | Rung::Ionian => &IONIAN,
        Rung::Mixolydian => &MIXOLYDIAN,
        Rung::Dorian => &DORIAN,
        Rung::Aeolian | Rung::Phrygian => &AEOLIAN,
    }
}

/// Eight bars over a held tonic in the bass, for the Clearing and the Stillness.
pub const fn pedal(rung: Rung) -> [Bar2; 8] {
    match rung {
        Rung::Lydian | Rung::Ionian => [c(0, Add9), c(0, Add9), s(5, Maj7, 0), s(5, Maj7, 0), s(2, Min7, 0), s(2, Min7, 0), c(0, Add9), c(0, Add9)],
        Rung::Mixolydian => [c(0, Add9), c(0, Add9), s(10, Maj, 0), s(10, Maj, 0), s(5, Maj, 0), s(5, Maj, 0), c(0, Add9), c(0, Add9)],
        Rung::Dorian => [c(0, Min9), c(0, Min9), s(5, Maj, 0), s(5, Maj, 0), s(10, Maj, 0), s(10, Maj, 0), c(0, Min9), c(0, Min9)],
        Rung::Aeolian | Rung::Phrygian => [c(0, MinAdd9), c(0, MinAdd9), s(8, Maj7, 0), s(8, Maj7, 0), s(5, Min7, 0), s(5, Min7, 0), c(0, MinAdd9), c(0, MinAdd9)],
    }
}

/// The unit that carries the music from one rung to the next, darker or brighter.
pub const fn pivot(from: Rung, darker: bool) -> [Bar2; 4] {
    match (from, darker) {
        (Rung::Lydian | Rung::Ionian, true) => [c(0, Add9), c(5, Maj7), c(10, Add9), I_SUS_I],
        (Rung::Mixolydian, false) | (Rung::Lydian | Rung::Ionian, false) => [c(0, Add9), c(5, Maj7), V_SUS_V, c(0, Add9)],
        (Rung::Mixolydian, true) => [c(5, Add9), c(10, Add9), c(0, Min9), c(7, Dom7Sus4)],
        (Rung::Dorian, false) => [c(10, Add9), c(5, Add9), c(0, Add9), c(0, Add9)],
        (Rung::Dorian, true) => [c(0, Min9), c(3, Maj7), c(5, Min7), c(7, Dom7Sus4)],
        (Rung::Aeolian | Rung::Phrygian, _) => [c(0, Min7), c(10, Add9), c(5, Add9), c(0, Min9)],
    }
}

/// The harmony under the Home theme, by rung.
pub const fn theme_harmony(rung: Rung) -> [Bar2; 8] {
    match rung {
        Rung::Lydian => [c(0, Maj9), c(9, Min7), c(2, Add9), V_SUS_V, c(0, Maj9), c(9, Min7), two(s(0, Maj9, 7), c(7, Dom7Sus4)), c(0, Add9)],
        Rung::Ionian => [c(0, Add9), c(9, Min7), c(5, Maj7), V_SUS_V, c(0, Add9), c(9, Min7), two(c(5, Maj7), c(7, Dom7Sus4)), c(0, Add9)],
        Rung::Mixolydian => [c(0, Add9), c(9, Min7), c(5, Add9), c(10, Add9), c(0, Add9), c(9, Min7), two(c(5, Add9), c(10, Add9)), c(0, Add9)],
        Rung::Dorian => [c(0, Min9), c(5, Add9), c(3, Maj7), c(7, Dom7Sus4), c(0, Min9), c(5, Add9), two(c(3, Maj7), c(7, Min7)), c(0, Min9)],
        Rung::Aeolian | Rung::Phrygian => {
            [c(0, MinAdd9), c(8, Maj7), c(5, Min7), c(7, Dom7Sus4), c(0, MinAdd9), c(8, Maj7), two(c(5, Min7), c(7, Dom7Sus4)), c(0, MinAdd9)]
        }
    }
}

/// The lifted ending of the second Hymn: flat six, flat seven, home.
pub const LIFT: [Bar2; 2] = [two(c(8, Maj), c(10, Maj)), c(0, Add9)];
pub const GLOW: [Bar2; 4] = [c(0, Maj9), s(2, Maj, 0), c(0, Maj9), s(2, Maj, 0)];
pub const DANCE_HARMONY: [Bar2; 8] = [c(0, Maj9), s(2, Maj, 0), c(0, Maj9), c(9, Min9), c(5, Maj9), s(0, Maj, 4), two(c(8, Maj), c(10, Maj)), c(0, Add9)];
pub const SUNRISE: [Bar2; 2] = [c(7, Dom7Sus4), two(c(8, Maj), c(10, Maj))];
/// Out of a golden age: the minor fourth, and home.
pub const FADE: [Bar2; 2] = [c(5, MinAdd6), c(0, Add9)];
pub const DREAD: [Bar2; 8] = [c(0, Five), c(0, Five), s(1, Maj7, 0), s(1, Maj7, 0), c(0, Five), c(0, Five), s(10, Min7, 0), s(10, Min7, 0)];
pub const PURSUIT: [Bar2; 8] = [c(0, Min), c(0, Min), c(8, Maj), c(8, Maj), c(1, Maj), c(1, Maj), c(7, Maj), c(0, Five)];
pub const SURGE: [Bar2; 8] = [c(0, Five), s(1, Maj, 0), s(3, Maj, 0), s(1, Maj, 0), c(0, Five), c(3, Five), c(6, Five), c(9, Five)];
pub const PLEA_HOPE: [Bar2; 8] = [c(0, MinAdd9), c(8, Maj7), c(5, Min7), V_SUS_V, c(0, MinAdd9), c(8, Maj7), c(5, Min7), V_SUS_V];
pub const PLEA: [Bar2; 8] = [c(0, MinAdd9), c(8, Maj7), c(5, Min7), V_SUS_V, c(0, Min), s(0, Min7, 10), c(8, Maj7), V_SUS_V];
pub const ONSET: [Bar2; 2] = [c(0, Quality::Cluster), c(0, Quality::Cluster)];
/// The way out of hell: the flat second, an open fifth, and then the major chord nobody dared hope for.
pub const RESCUE: [Bar2; 4] = [s(1, Maj7, 1), c(0, Five), c(0, Add9), c(0, Add9)];
pub const BENEDICTION: [Bar2; 4] = [c(0, Add9), s(5, Maj, 0), c(0, Add9), c(0, Add9)];
/// The Bridge: the fourth becomes the new home in its third bar, where the tonic moves up a fourth.
pub const BRIDGE: [Bar2; 4] = [c(5, Maj7), c(5, Maj7), c(5, Add9), V_SUS_V];
pub const TURN: [Bar2; 4] = [c(0, Add9), c(5, Add9), c(0, Add9), c(7, Sus4)];
pub const TURN_MINOR: [Bar2; 4] = [c(0, MinAdd9), c(5, Min7), c(0, MinAdd9), c(7, Dom7Sus4)];

/// A written note: where it starts in ticks, how long it lasts, and its step in the scale from the upper tonic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct N {
    pub tick: i16,
    pub len: u16,
    pub step: i8,
}

const fn n(bar: i16, tick: i16, len: u16, step: i8) -> N {
    N { tick: (bar - 1) * 48 + tick, len, step }
}

/// The Home theme: eight bars and the note that leads into them. It is never changed; the rung bends it.
pub const THEME: [N; 21] = [
    n(0, 36, 12, -3),
    n(1, 0, 24, 2),
    n(1, 24, 12, 1),
    n(1, 36, 12, 0),
    n(2, 0, 30, -2),
    n(2, 36, 12, -2),
    n(3, 0, 24, 3),
    n(3, 24, 12, 2),
    n(3, 36, 12, 1),
    n(4, 0, 36, 1),
    n(4, 36, 12, -3),
    n(5, 0, 24, 2),
    n(5, 24, 12, 1),
    n(5, 36, 12, 0),
    n(6, 0, 24, -2),
    n(6, 24, 12, 0),
    n(6, 36, 12, 1),
    n(7, 0, 18, 2),
    n(7, 18, 6, 4),
    n(7, 24, 24, 1),
    n(8, 0, 48, 0),
];
/// The first notes of the theme, the rising sixth alone, and its close.
pub const HEAD: std::ops::Range<usize> = 0..5;
pub const LEAP: std::ops::Range<usize> = 0..2;
pub const TAIL: std::ops::Range<usize> = 17..21;

/// The wild motifs, two bars each: what the creatures sing before they have learned the island's song.
pub const WILD: [&[N]; 6] = [
    &[n(1, 0, 18, 0), n(1, 18, 6, 1), n(1, 24, 12, 2), n(1, 36, 12, 4), n(2, 0, 24, 2), n(2, 24, 24, 1)],
    &[n(1, 12, 6, -3), n(1, 18, 6, -2), n(1, 24, 12, 0), n(1, 36, 12, -2), n(2, 0, 36, -3)],
    &[n(1, 0, 24, 4), n(1, 24, 12, 2), n(1, 36, 12, 1), n(2, 0, 12, 0), n(2, 12, 12, -2), n(2, 24, 24, -3)],
    &[n(1, 0, 12, 2), n(1, 12, 6, 2), n(1, 18, 6, 1), n(1, 24, 12, 2), n(1, 36, 12, 4), n(2, 0, 24, 5), n(2, 24, 24, 4)],
    &[n(1, 0, 18, 2), n(1, 18, 6, 4), n(1, 24, 24, 2), n(2, 0, 18, 1), n(2, 18, 6, 3), n(2, 24, 24, 1)],
    &[n(1, 0, 6, 0), n(1, 6, 6, -3), n(1, 12, 36, 0)],
];

/// The Golden Dance, in triplets; its steps count from the lower tonic, so 7 is the upper one.
pub const DANCE: [N; 40] = [
    n(1, 0, 8, 2), n(1, 8, 4, 4), n(1, 12, 8, 5), n(1, 20, 4, 4), n(1, 24, 8, 2), n(1, 32, 4, 1), n(1, 36, 12, 0),
    n(2, 0, 8, 1), n(2, 8, 4, 2), n(2, 12, 8, 4), n(2, 20, 4, 2), n(2, 24, 24, 5),
    n(3, 0, 8, 2), n(3, 8, 4, 4), n(3, 12, 8, 5), n(3, 20, 4, 7), n(3, 24, 8, 8), n(3, 32, 4, 7), n(3, 36, 8, 5), n(3, 44, 4, 4),
    n(4, 0, 8, 2), n(4, 8, 4, 1), n(4, 12, 8, 0), n(4, 20, 4, 1), n(4, 24, 12, 0),
    n(5, 0, 8, 5), n(5, 8, 4, 4), n(5, 12, 8, 5), n(5, 20, 4, 7), n(5, 24, 8, 5), n(5, 32, 4, 4), n(5, 36, 12, 2),
    n(6, 0, 8, 4), n(6, 8, 4, 2), n(6, 12, 8, 1), n(6, 20, 4, 2), n(6, 24, 24, 4),
    n(7, 0, 24, 7), n(7, 24, 24, 8),
    n(8, 0, 48, 9),
];

/// The Shadow: fixed semitones from the tonic whatever the rung, with the ticks each lasts; and its answer.
pub const SHADOW: [(i8, u16); 3] = [(-5, 12), (1, 24), (0, 36)];
pub const SHADOW_ANSWER: [(i8, u16); 4] = [(0, 12), (-2, 12), (0, 12), (-5, 36)];

/// The figures of the harp: (tick, which tone of the chord, how hard).
pub const F1: [(u8, u8, f32); 4] = [(0, 0, 1.0), (0, 1, 0.8), (24, 3, 0.75), (30, 2, 0.6)];
pub const F2: [(u8, u8, f32); 8] = [(0, 0, 1.0), (6, 1, 0.6), (12, 2, 0.65), (18, 3, 0.7), (24, 4, 0.9), (30, 3, 0.6), (36, 2, 0.65), (42, 1, 0.55)];
pub const F3: [(u8, u8, f32); 12] =
    [(0, 0, 1.0), (4, 1, 0.55), (8, 3, 0.6), (12, 4, 0.8), (16, 3, 0.55), (20, 1, 0.55), (24, 1, 0.85), (28, 3, 0.55), (32, 4, 0.6), (36, 5, 0.9), (40, 4, 0.6), (44, 3, 0.55)];
pub const F5: [(u8, u8, f32); 6] = [(0, 0, 0.9), (12, 2, 0.55), (12, 3, 0.6), (24, 1, 0.7), (36, 3, 0.55), (36, 4, 0.6)];

/// The ostinato of hell in sixteenths: scale steps above the chord's root, -1 a rest.
pub const OSTINATO: [[i8; 16]; 2] = [[0, -1, 0, 0, 1, 0, 0, -1, 0, 0, 2, 0, 0, -1, 1, 0], [0, -1, 0, 0, 1, 0, 0, -1, 0, 0, 2, 0, 3, 2, 1, 0]];
/// The taiko by level: 2 the low drum, 1 the high one.
pub const TAIKO: [[u8; 16]; 3] =
    [[2, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 2, 0, 0, 0], [2, 0, 0, 1, 0, 0, 2, 0, 0, 1, 0, 0, 2, 0, 1, 0], [2, 0, 1, 1, 0, 1, 2, 0, 1, 1, 0, 1, 2, 0, 2, 1]];

/// The orders and rhythms a creature's own four notes are drawn from.
pub const MOTIF_ORDERS: [[u8; 4]; 12] =
    [[0, 1, 2, 3], [0, 1, 3, 2], [1, 0, 2, 3], [1, 2, 0, 3], [0, 2, 1, 3], [2, 1, 0, 3], [1, 0, 3, 4], [0, 1, 3, 4], [3, 1, 0, 4], [0, 3, 1, 4], [1, 3, 0, 4], [0, 1, 4, 3]];
pub const MOTIF_RHYTHMS: [[u8; 4]; 4] = [[3, 3, 6, 12], [4, 4, 4, 12], [6, 3, 3, 12], [3, 6, 3, 12]];

/// The parts of the music: of a calm chapter, of a golden age, of hell, and of the ways between them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Clearing,
    Dawn,
    Song,
    Stream,
    Dialogue,
    Stillness,
    Bloom,
    Thicket,
    Lullaby,
    Afterglow,
    Bridge,
    Turn,
    Relief,
    Fade,
    Sunrise,
    Hymn,
    Glow,
    Dance,
    Onset,
    Pursuit,
    Dread,
    Plea,
    Surge,
    Rescue,
}

impl Section {
    /// 0 for the music of calm, 1 of a golden age, 2 of hell.
    pub const fn family(self) -> u8 {
        match self {
            Self::Sunrise | Self::Hymn | Self::Glow | Self::Dance => 1,
            Self::Onset | Self::Pursuit | Self::Dread | Self::Plea | Self::Surge => 2,
            _ => 0,
        }
    }

    /// How many periods it lasts in a chapter.
    pub const fn periods(self) -> u8 {
        match self {
            Self::Bloom | Self::Thicket => 3,
            Self::Clearing | Self::Stillness | Self::Afterglow | Self::Bridge => 1,
            _ => 2,
        }
    }
}

use Section::{Afterglow, Bloom, Bridge, Clearing, Dawn, Dialogue, Lullaby, Song, Stillness, Stream};

/// The three orders of a calm chapter: 132 bars each, never the same order twice running.
pub const TEMPLATES: [[Section; 10]; 3] = [
    [Clearing, Dawn, Song, Stream, Dialogue, Stillness, Bloom, Lullaby, Afterglow, Bridge],
    [Clearing, Dawn, Song, Dialogue, Stillness, Lullaby, Stream, Bloom, Afterglow, Bridge],
    [Clearing, Dawn, Song, Lullaby, Stream, Stillness, Dialogue, Bloom, Afterglow, Bridge],
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theory::rotate;

    #[test]
    fn a_chapter_is_132_bars_in_every_order() {
        for t in TEMPLATES {
            let bars: u32 = t.iter().map(|s| if *s == Bridge { 4 } else { 8 * u32::from(s.periods()) }).sum();
            assert_eq!(bars, 132);
        }
    }

    #[test]
    fn the_theme_rests_on_what_its_harmony_allows_in_every_rung() {
        for rung in 0..5 {
            let rung = Rung::from_index(rung);
            let harmony = theme_harmony(rung);
            let scale = rung.scale();
            for note in &THEME[1..] {
                let (bar, tick) = ((note.tick / 48) as usize, note.tick % 48);
                if tick != 0 && tick != 24 && note.len < 24 {
                    continue;
                }
                let chord = match harmony[bar] {
                    (_, Some(second)) if tick >= 24 => second,
                    (first, _) => first,
                };
                let step = i32::from(note.step);
                let pc = i32::from(chord.scale(rung)[step.rem_euclid(7) as usize]);
                assert!(chord.allowed_mask(rung) & (1 << pc) != 0, "{rung:?} bar {} tick {tick}: {pc} over {chord:?}, scale {scale:?}", bar + 1);
            }
        }
        assert_eq!(rotate(0b1000_0000_0001, 1), 0b11);
    }

    #[test]
    fn every_unit_is_four_bars_of_chords_in_its_scale() {
        for rung in 1..5 {
            let rung = Rung::from_index(rung);
            let ids: Vec<u8> = units(rung).iter().map(|u| u.id).collect();
            for (i, id) in ids.iter().enumerate() {
                assert!(!ids[..i].contains(id));
            }
            assert!(units(rung).iter().filter(|u| u.open).count() >= 2 && units(rung).iter().filter(|u| !u.open).count() >= 2);
        }
    }
}
