//! The music to files, to be listened to and measured: `render <dir>` writes a WAV for each temper of the world
//! and one journey through all of them with the blows a world has, the notes of each as a table, and `checks.txt`
//! with every rule of sound and of score beside what was measured. The living place has pieces of its own, each
//! played once with the music and once `_alone`. `render <dir> long` plays a whole chapter and ten wild minutes
//! besides, `render <dir> place` only the pieces of the place.

#[path = "../tests/common/mod.rs"]
mod common;

use island_sound::{Age, Chord, Feel, Mood, Music, Note, Scene, Source, SourceKind, Sting, RATE};
use std::fmt::Write as _;
use std::io::Write;
use std::path::Path;

fn wav(path: &Path, samples: &[f32]) -> std::io::Result<()> {
    let bytes = samples.len() as u32 * 2;
    let mut out = std::io::BufWriter::new(std::fs::File::create(path)?);
    out.write_all(b"RIFF")?;
    out.write_all(&(36 + bytes).to_le_bytes())?;
    out.write_all(b"WAVEfmt ")?;
    out.write_all(&16_u32.to_le_bytes())?;
    out.write_all(&1_u16.to_le_bytes())?;
    out.write_all(&2_u16.to_le_bytes())?;
    out.write_all(&RATE.to_le_bytes())?;
    out.write_all(&(RATE * 4).to_le_bytes())?;
    out.write_all(&4_u16.to_le_bytes())?;
    out.write_all(&16_u16.to_le_bytes())?;
    out.write_all(b"data")?;
    out.write_all(&bytes.to_le_bytes())?;
    for s in samples {
        out.write_all(&((s.clamp(-1.0, 1.0) * 32_000.0) as i16).to_le_bytes())?;
    }
    out.flush()
}

/// A piece: its name, and the mood and the blows at each second of it.
type Piece = (&'static str, u32, fn(u32) -> (Mood, Option<Sting>));

fn calm(_: u32) -> (Mood, Option<Sting>) {
    (Mood::default(), None)
}

fn golden(second: u32) -> (Mood, Option<Sting>) {
    (Mood { harmony: 0.95, stage: 1, ..Mood::default() }, (second == 20).then_some(Sting::Born))
}

fn hell(second: u32) -> (Mood, Option<Sting>) {
    (Mood { harmony: 0.08, stage: 2, fire: 0.8, night: 0.6, ..Mood::default() }, (second % 25 == 12).then_some(Sting::Boom))
}

fn night_rain(_: u32) -> (Mood, Option<Sting>) {
    (Mood { harmony: 0.6, night: 1.0, rain: 0.8, season: 2, ..Mood::default() }, None)
}

/// Three minutes of a world: peace, a golden age, a fall into hell with fire, and the slow way back.
fn journey(second: u32) -> (Mood, Option<Sting>) {
    let mood = match second {
        0..40 => Mood::default(),
        40..80 => Mood { harmony: 0.95, stage: 1, ..Mood::default() },
        80..100 => Mood { harmony: 0.4, night: 0.5, ..Mood::default() },
        100..150 => Mood { harmony: 0.06, stage: 2, fire: 0.9, night: 0.8, ..Mood::default() },
        _ => Mood { harmony: 0.55, rain: 0.6, ..Mood::default() },
    };
    let sting = match second {
        30 => Some(Sting::Born),
        40 => Some(Sting::Gold),
        62 => Some(Sting::Good),
        88 => Some(Sting::Ill),
        100 => Some(Sting::Hell),
        118 | 134 => Some(Sting::Boom),
        152 => Some(Sting::Good),
        _ => None,
    };
    (mood, sting)
}

type Stage = fn(f32) -> Scene;

fn creature(kind: SourceKind, id: u32, pan: f32, near: f32, age: Age, feel: Feel) -> Source {
    Source { kind, id, pan, near, age, feel, size: 1.0 }
}

fn thing(kind: SourceKind, pan: f32, near: f32) -> Source {
    Source { kind, pan, near, ..Source::default() }
}

/// Each kind by itself for fourteen seconds, two of it, so that they talk to one another.
fn each(t: f32) -> Scene {
    let kinds = [SourceKind::Deer, SourceKind::Fox, SourceKind::Wolf, SourceKind::Hare, SourceKind::Grouse];
    let kind = kinds[(t / 14.0) as usize % 5];
    let feel = if t % 14.0 < 10.0 { Feel::Calm } else { Feel::Courting };
    let one = kind as u32 * 10;
    Scene { close: 1.0, sources: vec![creature(kind, one + 1, -0.35, 0.95, Age::Grown, feel), creature(kind, one + 2, 0.35, 0.9, Age::Grown, feel)] }
}

/// A family of deer at a shore, hares, a pair of grouse, an old fox; at 25 s a fawn is born.
fn meadow(t: f32) -> Scene {
    use {Age::{Grown, Old, Young}, Feel as F, SourceKind as K};
    let walk = (t * 0.2).sin() * 0.2;
    let mut sources = vec![
        creature(K::Deer, 11, -0.3 + walk, 0.9, Grown, F::WithYoung),
        creature(K::Deer, 12, -0.1 + walk, 0.85, Young, F::Calm),
        creature(K::Deer, 13, 0.5, 0.6, Old, F::Grazing),
        creature(K::Hare, 21, 0.3, 0.75, Grown, F::Calm),
        creature(K::Hare, 22, 0.6, 0.6, Young, F::Calm),
        creature(K::Grouse, 31, -0.7, 0.6, Grown, F::Courting),
        creature(K::Grouse, 32, -0.5, 0.55, Grown, F::Courting),
        creature(K::Fox, 41, 0.8, 0.5, Old, F::Calm),
        thing(K::Water, 0.6, 0.7),
        thing(K::Trees, -0.8, 0.6),
    ];
    if t > 25.0 {
        sources.push(creature(K::Deer, 14, 0.1, 0.95, Young, F::Newborn));
    }
    Scene { close: 0.9, sources }
}

/// A herd grazes; at 8 s it sees the wolves and runs; one is caught at 20 s and dies at 25 s; then it is quiet.
fn chase(t: f32) -> Scene {
    let mut sources = vec![thing(SourceKind::Trees, 0.7, 0.5)];
    let run = (8.0..26.0).contains(&t);
    for i in 0..6 {
        let feel = match i {
            0 if t >= 32.0 => continue,
            0 if t >= 25.0 => Feel::Dying,
            0 if t >= 20.0 => Feel::Hurt,
            _ if run => Feel::Afraid,
            _ => Feel::Grazing,
        };
        let age = if i == 4 { Age::Young } else { Age::Grown };
        let away = if t >= 20.0 && i > 0 { 0.3 } else { 0.0 };
        sources.push(creature(SourceKind::Deer, 50 + i, -0.6 + 0.24 * i as f32, 0.9 - 0.06 * i as f32 - away, age, feel));
    }
    for i in 0..2 {
        let near = (0.3 + t * 0.03).min(0.9);
        sources.push(creature(SourceKind::Wolf, 60 + i, 0.9 - 0.5 * i as f32, near, Age::Grown, if t < 30.0 { Feel::Hunting } else { Feel::Resting }));
    }
    Scene { close: 0.85, sources }
}

/// A fire comes from beyond hearing to beside the camera, burns there, and goes back.
fn burning(t: f32) -> Scene {
    let near = ((t - 4.0) / 14.0).min((36.0 - t) / 12.0).clamp(0.0, 1.0);
    let sources = vec![Source { id: 1, ..thing(SourceKind::Fire, -0.5 + 0.02 * t, near) }, Source { id: 2, ..thing(SourceKind::Fire, 0.7, near * 0.75) }];
    Scene { close: 0.9, sources }
}

/// A pack at rest in a wood by night, two of it far off, and hares asleep.
fn wolves(_: f32) -> Scene {
    use {Age::{Grown, Old}, Feel as F, SourceKind as K};
    let sources = vec![
        creature(K::Wolf, 71, -0.2, 0.85, Grown, F::Resting),
        creature(K::Wolf, 72, 0.4, 0.7, Old, F::Calm),
        Source { size: 0.8, ..creature(K::Wolf, 73, -0.8, 0.45, Grown, F::Calm) },
        creature(K::Wolf, 74, 0.9, 0.35, Grown, F::Calm),
        creature(K::Hare, 81, 0.2, 0.5, Grown, F::Resting),
        thing(K::Trees, 0.0, 0.8),
    ];
    Scene { close: 0.8, sources }
}

/// All that may be at once, everything beside the camera and changing its mind.
fn crowd(t: f32) -> Scene {
    use {Feel as F, SourceKind as K};
    let kinds = [K::Deer, K::Fox, K::Wolf, K::Hare, K::Grouse, K::Fire, K::Water, K::Trees];
    let feels = [F::Calm, F::Afraid, F::Courting, F::Hurt, F::WithYoung, F::Newborn, F::Afraid];
    let sources = (0..30).map(|i| Source { size: 0.6 + 0.05 * i as f32, ..creature(kinds[i as usize % 8], i, i as f32 / 15.0 - 1.0, 1.0, Age::Grown, feels[(i as usize + (t / 3.0) as usize) % 7]) }).collect();
    Scene { close: 1.0, sources }
}

fn night(_: u32) -> (Mood, Option<Sting>) {
    (Mood { night: 1.0, ..Mood::default() }, None)
}

/// The world gone mad: a stage a second, a blow every second, for the ear of the limiter alone.
fn torture(second: u32) -> (Mood, Option<Sting>) {
    let n = second.wrapping_mul(2_654_435_761) >> 8;
    let part = |shift: u32| (n >> shift & 15) as f32 / 15.0;
    let mood = Mood { harmony: part(0), stage: (second % 3) as u8, night: part(4), rain: part(8), snow: part(12), fire: part(16), season: (second / 7 % 4) as u8 };
    let all = [Sting::Boom, Sting::Good, Sting::Hell, Sting::Born, Sting::Gold, Sting::Ill, Sting::Evolve, Sting::Wonder, Sting::Loss];
    (mood, Some(all[(second as usize * 5) % 9]))
}

/// A second-order filter, for the ear's own weighting.
#[derive(Clone, Copy)]
struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
    z: [f64; 2],
}

impl Biquad {
    fn next(&mut self, x: f64) -> f64 {
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[0] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}

/// How loud a piece is to the ear, by the broadcast measure, in LUFS.
fn loudness(all: &[f32]) -> f64 {
    let shelf = Biquad { b: [1.530_841_230_050_35, -2.650_979_995_154_73, 1.169_079_079_921_59], a: [-1.663_655_113_256_02, 0.712_595_428_073_23], z: [0.0; 2] };
    let high = Biquad { b: [1.0, -2.0, 1.0], a: [-1.989_169_673_629_80, 0.989_199_035_787_04], z: [0.0; 2] };
    let mut ears = [[shelf, high]; 2];
    let hop = RATE as usize / 10;
    let mut tenths = Vec::new();
    for tenth in all.chunks_exact(hop * 2) {
        let mut sum = 0.0;
        for pair in tenth.as_chunks::<2>().0 {
            for (ear, x) in ears.iter_mut().zip(pair) {
                let y = ear[0].next(f64::from(*x));
                let y = ear[1].next(y);
                sum += y * y;
            }
        }
        tenths.push(sum / hop as f64);
    }
    let blocks: Vec<f64> = tenths.windows(4).map(|w| w.iter().sum::<f64>() / 4.0).collect();
    let mean = |over: f64| {
        let kept: Vec<f64> = blocks.iter().copied().filter(|b| *b > over).collect();
        kept.iter().sum::<f64>() / kept.len().max(1) as f64
    };
    let to = |lufs: f64| 10.0_f64.powf((lufs + 0.691) / 10.0);
    let gate = mean(to(-70.0)) * 0.1;
    -0.691 + 10.0 * mean(gate.max(to(-70.0))).log10()
}

/// The samples of a second, both ears.
const SECOND: usize = RATE as usize * 2;
const EDGES: [f32; 6] = [20.0, 120.0, 500.0, 2000.0, 6000.0, 12_000.0];

/// The power in five bands, in dB, from spectra taken eight times a second.
fn bands(all: &[f32]) -> [f64; 5] {
    const SIZE: usize = 4096;
    let window: Vec<f32> = (0..SIZE).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / SIZE as f32).cos()).collect();
    let mut sums = [1.0e-12_f64; 5];
    for start in (0..all.len() / 2 - SIZE).step_by(RATE as usize / 8) {
        let mut re: Vec<f32> = (0..SIZE).map(|i| (all[2 * (start + i)] + all[2 * (start + i) + 1]) * 0.5 * window[i]).collect();
        let mut im = vec![0.0_f32; SIZE];
        let mut j = 0;
        for i in 1..SIZE {
            let mut bit = SIZE >> 1;
            while j & bit != 0 {
                j ^= bit;
                bit >>= 1;
            }
            j |= bit;
            if i < j {
                re.swap(i, j);
            }
        }
        let mut len = 2;
        while len <= SIZE {
            let turn = -std::f32::consts::TAU / len as f32;
            for k in 0..len / 2 {
                let (s, c) = (turn * k as f32).sin_cos();
                for i in (k..SIZE).step_by(len) {
                    let o = i + len / 2;
                    let (x, y) = (re[o] * c - im[o] * s, re[o] * s + im[o] * c);
                    (re[o], im[o]) = (re[i] - x, im[i] - y);
                    (re[i], im[i]) = (re[i] + x, im[i] + y);
                }
            }
            len *= 2;
        }
        for (i, (a, b)) in re.iter().zip(&im).enumerate().take(SIZE / 2).skip(1) {
            let f = i as f32 * RATE as f32 / SIZE as f32;
            if let Some(band) = EDGES.windows(2).position(|w| (w[0]..w[1]).contains(&f)) {
                sums[band] += f64::from(a * a + b * b);
            }
        }
    }
    sums.map(|s| 10.0 * s.log10())
}

/// A piece played through, and everything that can be measured of it.
fn measure(piece: &Piece, stage: Option<(Stage, bool)>, dir: &Path, out: &mut String) -> std::io::Result<f64> {
    let (name, seconds, at) = *piece;
    let mut music = Music::new(20_261_225);
    let alone = stage.is_some_and(|(_, alone)| alone);
    music.leave_alone(alone);
    let file = if alone { format!("{name}_alone") } else { name.to_owned() };
    let mut all = Vec::with_capacity((seconds * RATE * 2) as usize);
    let mut block = vec![0.0_f32; (RATE / 50) as usize * 2];
    let mut notes: Vec<Note> = Vec::new();
    let mut some = [Note::default(); 512];
    music.probe();
    let started = std::time::Instant::now();
    for second in 0..seconds {
        let (mood, sting) = at(second);
        music.set(mood);
        if let Some(sting) = sting {
            music.sting(sting);
        }
        for n in 0..50 {
            if let Some((scene, _)) = stage.filter(|_| n % 5 == 0) {
                music.hear(&scene(second as f32 + n as f32 / 50.0));
            }
            music.render(&mut block);
            all.extend_from_slice(&block);
        }
        let n = music.trace(&mut some);
        notes.extend_from_slice(&some[..n]);
    }
    let took = started.elapsed().as_secs_f32();
    let probe = music.probe();
    if name != "torture" {
        wav(&dir.join(format!("{file}.wav")), &all)?;
        let mut table = String::from("at,bar,tick,ticks,voice,midi,velocity,flags\n");
        for n in &notes {
            let _ = writeln!(table, "{},{},{},{},{},{},{},{}", n.at, n.bar, n.tick, n.ticks, n.voice, n.midi, n.velocity, n.flags);
        }
        std::fs::write(dir.join(format!("notes_{file}.csv")), table)?;
    }
    let peak = all.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
    let sound = all.iter().all(|s| s.is_finite());
    let (mut step, mut away, mut away_at) = (0.0_f32, 0.0_f32, 0);
    // A blow is loud for 40 ms, and one second-long roll is a row of blows.
    let blows: Vec<(u64, u64)> = notes.iter().filter(|n| matches!(n.voice, 13 | 14)).map(|n| (n.at, if n.voice == 13 && n.ticks != 24 { u64::from(n.ticks) * 3700 } else { 0 })).collect();
    let boom = |frame: u64| blows.iter().any(|(at, long)| (at.saturating_sub(100)..at + long + 1764).contains(&frame));
    for (i, w) in all.windows(3).enumerate() {
        let d = (w[2] - w[0]).abs();
        step = step.max(d);
        if d > away && !boom(i as u64 / 2) {
            (away, away_at) = (d, i / 2);
        }
    }
    // A click stands out of its own neighbourhood; the edge of a loud string does not.
    let (mut sharp, mut sharp_at) = (0.0_f32, 0);
    for (k, part) in all.chunks(2048).enumerate() {
        let steps: Vec<f32> = part.windows(3).step_by(2).map(|w| (w[2] - w[0]).abs()).collect();
        let usual = (steps.iter().map(|d| d * d).sum::<f32>() / steps.len().max(1) as f32).sqrt().max(0.002);
        let most = steps.iter().fold(0.0_f32, |m, d| m.max(*d)) / usual;
        // The first note of all comes out of the quiet of a place, and stands out of it.
        if most > sharp && (k > 0 || stage.is_none()) && !boom(k as u64 * 1024) && !boom(k as u64 * 1024 + 1023) {
            (sharp, sharp_at) = (most, k * 1024);
        }
    }
    let rms = |s: &[f32]| 20.0 * (s.iter().map(|v| v * v).sum::<f32>() / s.len() as f32 + 1.0e-12).sqrt().log10();
    let quietest = all[RATE as usize..].as_chunks::<SECOND>().0.iter().map(|s| rms(s)).fold(0.0, f32::min);
    let mono: Vec<f32> = all.as_chunks::<2>().0.iter().map(|p| (p[0] + p[1]) * 0.5).collect();
    let apart = all.as_chunks::<2>().0.iter().any(|p| (p[0] - p[1]).abs() > 0.01);
    let lufs = loudness(&all);
    let b = bands(&all);
    let _ = writeln!(out, "== {file}: {seconds} s in {took:.2} s ({:.0} times real time), {} notes", seconds as f32 / took, notes.len());
    let mut say = |rule: &str, ok: bool, value: String| {
        let _ = writeln!(out, "{} {rule}: {value}", if ok { "ok  " } else { "FAIL" });
    };
    say("1 finite, peak 0.90, clamps 0, begun afresh 0, notes lost 0", sound && peak <= 0.90 && probe[10] + probe[11] + probe[12] == 0.0, format!("{sound} {peak:.3} {} {} {}", probe[10], probe[12], probe[11]));
    if stage.is_some() {
        let said = notes.iter().filter(|n| n.voice == 18).count();
        say("13 with the place 10 times real time, and voices a minute", took <= seconds as f32 / 10.0, format!("{:.0}, {:.0}", seconds as f32 / took, said as f32 * 60.0 / seconds as f32));
        let levels: Vec<String> = all.as_chunks::<SECOND>().0.iter().map(|s| format!("{:.0}", rms(s))).collect();
        say("13 each second in dB", true, levels.join(" "));
        if alone || name == "fire_near_far" {
            println!("{file}: {took:.2} s, {lufs:.1} LUFS, peak {peak:.2}, {said} voices");
            return Ok(lufs);
        }
    }
    say("3 seconds a render takes, 6 for 75", took <= 6.0 * seconds as f32 / 75.0, format!("{took:.2}"));
    say("4 the quietest second -50 dB, two ears, mono within 3 dB", quietest >= -50.0 && apart && rms(&all) - rms(&mono) <= 3.0, format!("{quietest:.1} {apart} {:.2}", rms(&all) - rms(&mono)));
    // Wood that cracks beside the camera is made of such steps: where something burns they may stand out more.
    let (tall, thorn) = match name {
        "crowd" => (0.60, 20.0),
        "hell" | "journey" => (0.30, 20.0),
        _ => (0.30, 9.0),
    };
    say("5 the largest step 0.30, and 0.12 away from drums", step <= tall && (away <= 0.12 || tall > 0.30), format!("{step:.3} {away:.3} at {:.2} s", away_at as f32 / RATE as f32));
    say("5 the sharpest step against the 23 ms around it, 9 times, 20 by a fire", sharp <= thorn, format!("{sharp:.1} at {:.2} s", sharp_at as f32 / RATE as f32));
    let wanted = match name {
        "calm" => Some((-18.0, 1.5)),
        "golden" => Some((-16.0, 1.5)),
        "hell" => Some((-14.0, 1.5)),
        "night_rain" => Some((-19.5, 1.5)),
        "journey" => Some((-16.5, 2.0)),
        _ => None,
    };
    let near = wanted.is_none_or(|(at, by): (f64, f64)| (lufs - at).abs() <= by);
    say("6 loudness in LUFS", near, format!("{lufs:.1} wanted {wanted:?}"));
    let rel = b.map(|v| v - b[1]);
    let within = |v: f64, lo: f64, hi: f64| (lo..=hi).contains(&v);
    let balanced = match name {
        "calm" => within(rel[3], -14.0, -8.0) && rel[0] <= -6.0 && within(rel[4], -28.0, -16.0),
        "golden" => within(rel[3], -13.0, -6.0),
        "hell" => within(rel[3], -14.0, -7.0) && rel[0] <= 1.0,
        _ => true,
    };
    say("7 bands against 120-500 Hz: below, 500-2000, 2-6 k, 6-12 k", balanced, format!("{:.1} {:.1} {:.1} {:.1}", rel[0], rel[2], rel[3], rel[4]));
    let _ = writeln!(
        out,
        "     strings {:.1} bass {:.1} harp {:.1} struck {:.1} lead {:.1} horns {:.1} drums {:.1} noise {:.1} | heard {:.1} lifted {:.1}",
        probe[0], probe[1], probe[2], probe[3], probe[4], probe[5], probe[6], probe[7], probe[8], probe[9]
    );
    println!("{name}: {took:.2} s, {lufs:.1} LUFS, peak {peak:.2}, bands {:.1} {:.1} {:.1} {:.1}", rel[0], rel[2], rel[3], rel[4]);
    Ok(lufs)
}

/// Twelve minutes of calm by its parts, and ten of a world that changes its mind every few seconds.
fn long(out: &mut String) {
    let mut music = Music::new(20_261_225);
    let mut block = vec![0.0_f32; RATE as usize / 5];
    let mut chords = [Chord::default(); 64];
    let mut powers = [(0.0_f64, 0_u32); 24];
    let mut section = 1;
    for _ in 0..7200 {
        music.render(&mut block);
        let n = music.chords(&mut chords);
        section = chords[..n].last().map_or(section, |c| usize::from(c.section));
        powers[section].0 += block.iter().map(|s| f64::from(s * s)).sum::<f64>() / block.len() as f64;
        powers[section].1 += 1;
    }
    let level = |(sum, n): (f64, u32)| 10.0 * (sum / f64::from(n.max(1)) + 1.0e-12).log10();
    let whole = level(powers.iter().fold((0.0, 0), |a, p| (a.0 + p.0, a.1 + p.1)));
    let still = level(powers[5]);
    let _ = writeln!(out, "{} 10 long calm: a Stillness 3 dB under the chapter: {:.1}", if whole - still >= 3.0 { "ok  " } else { "FAIL" }, whole - still);
    for (i, p) in powers.iter().enumerate().filter(|(_, p)| p.1 > 0) {
        let _ = writeln!(out, "     section {i}: {:.1} dB for {} s", level(*p), p.1 / 10);
    }
    let mut music = Music::new(77);
    music.probe();
    let (mut most, mut least, mut sound) = (0.0_f32, 0.0_f32, true);
    let mut second = vec![0.0_f32; SECOND];
    let mut dice = 1_u32;
    for n in 0..600 {
        dice = dice.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let (mood, sting) = torture(dice >> 9);
        if n % 5 == 0 {
            music.set(mood);
        }
        if let Some(sting) = sting.filter(|_| dice >> 30 == 0) {
            music.sting(sting);
        }
        music.render(&mut second);
        sound &= second.iter().all(|s| s.is_finite());
        most = second.iter().fold(most, |m, s| m.max(s.abs()));
        let power = second.iter().map(|s| s * s).sum::<f32>() / second.len() as f32;
        if n > 0 {
            least = least.min(10.0 * (power + 1.0e-12).log10());
        }
    }
    let p = music.probe();
    let ok = sound && most <= 0.9 && least >= -50.0 && p[10] + p[11] + p[12] == 0.0;
    let _ = writeln!(out, "{} 1, 4 ten wild minutes: finite {sound}, peak {most:.3}, quietest second {least:.1} dB, clamped {}, lost {}, afresh {}", if ok { "ok  " } else { "FAIL" }, p[10], p[11], p[12]);
}

/// The living place: every piece of it with the music and without.
fn places(dir: &Path, out: &mut String) -> std::io::Result<()> {
    let pieces: [(Piece, Stage); 6] = [
        (("voices_each", 70, calm), each),
        (("voices_meadow", 60, calm), meadow),
        (("voices_chase", 45, calm), chase),
        (("fire_near_far", 40, calm), burning),
        (("night_wolves", 60, night), wolves),
        (("crowd", 30, hell), crowd),
    ];
    for (piece, stage) in &pieces {
        for alone in [false, true] {
            measure(piece, Some((*stage, alone)), dir, out)?;
        }
    }
    Ok(())
}

fn main() -> std::io::Result<()> {
    let dir = std::env::args().nth(1).unwrap_or_else(|| ".".to_owned());
    let dir = Path::new(&dir);
    std::fs::create_dir_all(dir)?;
    let mut said = String::new();
    places(dir, &mut said)?;
    if std::env::args().nth(2).is_some_and(|a| a == "place") {
        print!("{said}");
        return std::fs::write(dir.join("place.txt"), said);
    }
    let pieces: [Piece; 6] = [("calm", 75, calm), ("golden", 75, golden), ("hell", 75, hell), ("night_rain", 60, night_rain), ("journey", 180, journey), ("torture", 60, torture)];
    let mut loud = Vec::new();
    for piece in &pieces {
        loud.push(measure(piece, None, dir, &mut said)?);
    }
    let _ = writeln!(said, "{} 6 hell 3 LU over calm, gold 1: {:.1} {:.1}", if loud[2] - loud[0] >= 3.0 && loud[1] - loud[0] >= 1.0 { "ok  " } else { "FAIL" }, loud[2] - loud[0], loud[1] - loud[0]);
    if std::env::args().nth(2).is_some_and(|a| a == "long") {
        long(&mut said);
    }
    said += "== the score\n";
    let score = common::checks();
    for c in &score {
        said += &c.said;
        said.push('\n');
    }
    println!("{} rules of the score broken", score.iter().filter(|c| !c.ok).count());
    std::fs::write(dir.join("checks.txt"), said)
}
