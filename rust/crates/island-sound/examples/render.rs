//! The music to files, to be listened to and measured: `render <dir>` writes a WAV for each temper of the world
//! and one journey through all of them with the blows a world has.

use island_sound::{Mood, Music, Sting, RATE};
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

fn main() -> std::io::Result<()> {
    let dir = std::env::args().nth(1).unwrap_or_else(|| ".".to_owned());
    let pieces: [Piece; 5] =
        [("calm", 75, calm), ("golden", 75, golden), ("hell", 75, hell), ("night_rain", 60, night_rain), ("journey", 180, journey)];
    for (name, seconds, at) in pieces {
        let mut music = Music::new(20_261_225);
        let mut all = Vec::with_capacity((seconds * RATE * 2) as usize);
        let mut block = vec![0.0_f32; (RATE / 50) as usize * 2];
        let started = std::time::Instant::now();
        for second in 0..seconds {
            let (mood, sting) = at(second);
            music.set(mood);
            if let Some(sting) = sting {
                music.sting(sting);
            }
            for _ in 0..50 {
                music.render(&mut block);
                all.extend_from_slice(&block);
            }
        }
        let over = all.iter().filter(|s| s.abs() > 1.0).count();
        println!("{name}: {seconds} s rendered in {:.2} s, {over} samples over full scale", started.elapsed().as_secs_f32());
        wav(&Path::new(&dir).join(format!("{name}.wav")), &all)?;
    }
    Ok(())
}
