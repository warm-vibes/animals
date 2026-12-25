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

const HELL: Mood = Mood { harmony: 0.05, stage: 2, night: 0.3, rain: 0.3, snow: 0.0, fire: 0.8, season: 0 };

/// Four seconds of peace, a fall into hell and three blows, in blocks of `size` samples.
fn eventful(size: usize) -> (Vec<f32>, Vec<Note>) {
    let mut music = Music::new(3);
    let mut out = Vec::new();
    for (mood, sting) in [(Mood { rain: 0.5, ..Mood::default() }, Sting::Good), (HELL, Sting::Boom), (HELL, Sting::Born)] {
        music.set(mood);
        music.sting(sting);
        let mut part = vec![0.0; 79_380 * 2];
        for block in part.chunks_mut(size) {
            music.render(block);
        }
        out.extend(part);
    }
    let mut notes = vec![Note::default(); 512];
    let n = music.trace(&mut notes);
    notes.truncate(n);
    (out, notes)
}

#[test]
fn the_sound_is_the_same_however_it_is_cut_and_never_leaves_its_bounds() {
    let (whole, notes) = eventful(usize::MAX >> 1);
    assert!(notes.len() > 60);
    for size in [2, 1764, 5880] {
        let (cut, same) = eventful(size);
        assert!(cut == whole, "blocks of {size} differ");
        assert_eq!(same, notes);
    }
    assert!(whole.iter().all(|s| s.is_finite() && s.abs() <= 0.9));
    let level = loudness(&whole);
    assert!((0.02..0.5).contains(&level), "{level}");
    assert!(whole.chunks(2).any(|p| (p[0] - p[1]).abs() > 0.01), "the two ears differ");
}

#[test]
fn trouble_is_faster_and_louder_than_peace_and_a_blow_is_heard() {
    let mut calm = Music::new(5);
    calm.set(Mood { harmony: 0.95, ..Mood::default() });
    let mut hell = Music::new(5);
    hell.set(HELL);
    play(&mut calm, 8.0);
    play(&mut hell, 8.0);
    assert!(hell.tempo() > calm.tempo() * 1.3);
    let (quiet, loud) = (loudness(&play(&mut calm, 6.0)), loudness(&play(&mut hell, 6.0)));
    assert!(loud > quiet * 1.15, "{quiet} {loud}");
    let before = loudness(&play(&mut calm, 0.6));
    calm.sting(Sting::Boom);
    assert!(loudness(&play(&mut calm, 0.6)) > before * 1.5);
}

#[test]
fn what_is_no_number_is_never_heard() {
    let mut music = Music::new(9);
    music.set(Mood { harmony: f32::NAN, stage: 9, night: f32::INFINITY, rain: -3.0, snow: 7.0, fire: f32::NAN, season: 200 });
    assert!(play(&mut music, 1.0).iter().all(|s| s.is_finite()));
    assert_eq!(music.probe()[12], 0.0);
}
