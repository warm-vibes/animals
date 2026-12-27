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
fn what_piled_up_unheard_does_not_go_off_at_once() {
    let mut music = Music::new(5);
    play(&mut music, 4.0);
    let mut notes = [Note::default(); 512];
    music.trace(&mut notes);
    for i in 0..200 {
        music.sting([Sting::Good, Sting::Boom, Sting::Ill, Sting::Born, Sting::Wonder, Sting::Hell][i % 6]);
    }
    let heard = play(&mut music, 3.0);
    let n = music.trace(&mut notes);
    let stung = notes[..n].iter().filter(|n| n.flags & 2 != 0).count();
    assert!((1..70).contains(&stung), "{stung} notes on one instant");
    assert_eq!(music.probe()[11], 0.0, "notes were lost");
    assert!(heard.iter().all(|s| s.is_finite() && s.abs() <= 0.9));
}

#[test]
fn what_is_no_number_is_never_heard() {
    let mut music = Music::new(9);
    music.set(Mood { harmony: f32::NAN, stage: 9, night: f32::INFINITY, rain: -3.0, snow: 7.0, fire: f32::NAN, season: 200 });
    assert!(play(&mut music, 1.0).iter().all(|s| s.is_finite()));
    assert_eq!(music.probe()[12], 0.0);
}

fn beside(kind: SourceKind, id: u32, near: f32, feel: Feel) -> Source {
    Source { kind, id, near, feel, pan: id as f32 * 0.3 - 0.6, ..Source::default() }
}

/// The place without the band, told of the scene ten times a second, and when its creatures spoke, in seconds.
fn place(mood: Mood, seconds: u32, scene: impl Fn(f32) -> Scene) -> (Vec<f32>, Vec<f32>) {
    let mut music = Music::new(12);
    music.leave_alone(true);
    music.set(mood);
    let (mut out, mut spoken) = (Vec::new(), Vec::new());
    let mut notes = [Note::default(); 512];
    let mut block = vec![0.0; RATE as usize / 10 * 2];
    for tenth in 0..seconds * 10 {
        music.hear(&scene(tenth as f32 / 10.0));
        music.render(&mut block);
        out.extend_from_slice(&block);
        let n = music.trace(&mut notes);
        spoken.extend(notes[..n].iter().filter(|n| n.voice == 18).map(|n| n.at as f32 / RATE as f32));
    }
    (out, spoken)
}

#[test]
fn what_is_far_is_silent_and_what_is_near_is_heard() {
    let with = |sources: Vec<Source>, close: f32| place(Mood::default(), 8, |_| Scene { close, sources: sources.clone() });
    let (empty, _) = with(vec![], 1.0);
    for kind in [SourceKind::Deer, SourceKind::Hare, SourceKind::Fire, SourceKind::Water, SourceKind::Trees] {
        let at = |near: f32| vec![beside(kind, 1, near, Feel::Calm), beside(kind, 2, near, Feel::Calm)];
        assert!(with(at(0.05), 1.0).0 == empty, "{kind:?} is heard from far away");
        let (from_above, _) = with(at(1.0), 0.0);
        assert!(from_above == with(vec![], 0.0).0, "{kind:?} is heard from high above");
        let own: Vec<f32> = with(at(0.95), 1.0).0.iter().zip(&empty).map(|(a, b)| a - b).collect();
        assert!(loudness(&own) > 0.004, "{kind:?} is not heard: {}", loudness(&own));
        assert!(loudness(&own) < 0.12, "{kind:?} shouts: {}", loudness(&own));
    }
}

#[test]
fn a_full_land_stays_within_bounds_and_sounds_the_same_twice() {
    let kinds = [SourceKind::Deer, SourceKind::Fox, SourceKind::Wolf, SourceKind::Hare, SourceKind::Grouse, SourceKind::Fire, SourceKind::Water, SourceKind::Trees];
    let run = |size: usize| {
        let mut music = Music::new(8);
        music.set(HELL);
        let mut out = Vec::new();
        for n in 0..60_usize {
            let feel = if n > 20 { Feel::Afraid } else { Feel::Courting };
            let sources = (0..24).map(|i| beside(kinds[i % 8], i as u32, 1.0, feel)).collect();
            music.hear(&Scene { close: 1.0, sources });
            if n % 12 == 5 {
                music.sting(Sting::Boom);
            }
            let mut part = vec![0.0; 8820];
            for block in part.chunks_mut(size) {
                music.render(block);
            }
            out.extend(part);
        }
        assert_eq!(music.probe()[12], 0.0);
        out
    };
    let once = run(8820);
    assert!(once.iter().all(|s| s.is_finite() && s.abs() <= 0.9));
    assert!(once == run(1764), "it depends on the blocks");
}

#[test]
fn a_herd_gasps_together_a_newborn_is_greeted_and_a_howl_is_answered() {
    let herd = |feel: Feel| (0..5).map(|i| beside(SourceKind::Deer, i, 0.8, feel)).collect::<Vec<_>>();
    let (_, spoken) = place(Mood::default(), 5, |t| Scene { close: 1.0, sources: herd(if t < 3.0 { Feel::Calm } else { Feel::Afraid }) });
    assert!(spoken.iter().filter(|t| (3.0..3.6).contains(*t)).count() >= 4, "{spoken:?}");

    let (_, spoken) = place(Mood::default(), 7, |t| {
        let mut sources = herd(Feel::Grazing);
        if t >= 2.0 {
            sources.push(beside(SourceKind::Deer, 9, 0.9, Feel::Newborn));
        }
        Scene { close: 1.0, sources }
    });
    assert!(spoken.iter().filter(|t| (2.2..2.5).contains(*t)).count() >= 1 && spoken.iter().filter(|t| (3.8..5.8).contains(*t)).count() >= 2, "{spoken:?}");

    let night = Mood { night: 1.0, ..Mood::default() };
    let pack = (0..4).map(|i| beside(SourceKind::Wolf, i, 0.7, Feel::Hunting)).collect::<Vec<_>>();
    let (_, spoken) = place(night, 16, |_| Scene { close: 1.0, sources: pack.clone() });
    assert!(spoken.iter().filter(|t| (5.0..15.0).contains(*t)).count() >= 4, "{spoken:?}");
}

#[test]
fn of_a_herd_struck_down_a_few_whimper_one_after_another() {
    let herd = |feel: Feel| (0..12).map(|i| beside(SourceKind::Deer, i, 0.8, feel)).collect::<Vec<_>>();
    let (_, spoken) = place(Mood::default(), 5, |t| Scene { close: 1.0, sources: herd(if t < 3.0 { Feel::Calm } else { Feel::Hurt }) });
    let cries: Vec<f32> = spoken.iter().copied().filter(|t| (3.2..4.8).contains(t)).collect();
    // The three that whimper, and at most two remarks begun before.
    assert!((3..=5).contains(&cries.len()), "{spoken:?}");
    let at_once = |from: f32| spoken.iter().filter(|t| (from..from + 0.3).contains(*t)).count();
    assert!((30..48).all(|tenth| at_once(tenth as f32 / 10.0) <= 2), "{spoken:?}");
    // Come upon already hurt, nobody cries out on the instant.
    let (_, spoken) = place(Mood::default(), 5, |_| Scene { close: 1.0, sources: herd(Feel::Hurt) });
    assert!(spoken.iter().all(|t| *t > 1.0) && spoken.len() < 6, "{spoken:?}");
}

#[test]
fn a_last_breath_waits_for_the_listener() {
    let dying = |near: f32| Scene { close: 1.0, sources: vec![beside(SourceKind::Deer, 1, near, Feel::Dying)] };
    let (_, spoken) = place(Mood::default(), 6, |t| dying(if t < 2.0 { 0.1 } else { 0.9 }));
    assert!(spoken.len() == 1 && (2.2..3.5).contains(&spoken[0]), "{spoken:?}");
}

#[test]
fn the_small_talk_is_sparse_and_has_its_silences() {
    let (_, spoken) = place(Mood::default(), 150, |_| Scene { close: 1.0, sources: (0..4).map(|i| beside(SourceKind::Deer, i, 0.8, Feel::Calm)).collect() });
    assert!((12..60).contains(&spoken.len()), "{} remarks", spoken.len());
    let longest = spoken.windows(2).map(|w| w[1] - w[0]).fold(0.0, f32::max);
    assert!(longest > 6.0, "never quiet for more than {longest} s");
}
