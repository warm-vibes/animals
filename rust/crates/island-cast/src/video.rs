//! The world as video, for platforms that carry it to any number of viewers and for a player on our own page:
//! drawn here thirty times a second and handed to ffmpeg, which sends it wherever the admins said. It runs only
//! while someone wants it, with the world's own music under it.

use crate::art;
use crate::hub::Hub;
use island_core::feed::Said;
use island_draw::hud::{self, Words};
use island_draw::{Frame, Scene, Timeline, View};
use island_sound::{Mood, Music, Sting};
use std::io::Write;
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

const SIZE: (usize, usize) = (1280, 720);
const RATE: u32 = 30;
/// How far behind the newest of the feed the picture runs, in seconds.
const BEHIND: f32 = 3.0;
/// Samples of sound to a frame of picture, a side.
const SAMPLES: usize = (island_sound::RATE / RATE) as usize;

/// The door ffmpeg comes to for the sound: opened here, and the caller it lets in within ten seconds.
fn sound_door() -> std::io::Result<(TcpListener, u16)> {
    let door = TcpListener::bind(("127.0.0.1", 0))?;
    door.set_nonblocking(true)?;
    let port = door.local_addr()?.port();
    Ok((door, port))
}

fn let_in(door: &TcpListener) -> Option<TcpStream> {
    for _ in 0..100 {
        if let Ok((caller, _)) = door.accept() {
            caller.set_nonblocking(false).ok()?;
            return Some(caller);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    None
}

/// What the music should know of the world just now.
fn mood_of(line: &Timeline) -> Mood {
    let sky = &line.sky;
    let burning: usize = line.fields.values().map(|field| field.fire.len()).sum();
    Mood {
        harmony: line.mood / 100.0,
        stage: line.stage,
        night: ((1.0 - sky.light[0]) / 0.66).clamp(0.0, 1.0),
        rain: sky.rain,
        snow: sky.snow,
        fire: (burning as f32 / 50.0).min(1.0),
        season: sky.season,
    }
}

fn ffmpeg(hls: &Path, targets: &[String], sound: u16) -> std::io::Result<Child> {
    let _ = std::fs::remove_dir_all(hls);
    std::fs::create_dir_all(hls)?;
    let mut outs = vec![format!(
        "[f=hls:hls_time=2:hls_list_size=6:hls_flags=delete_segments+independent_segments:hls_segment_filename={0}/s%06d.ts]{0}/live.m3u8",
        hls.display()
    )];
    outs.extend(targets.iter().map(|target| format!("[f=flv:onfail=ignore]{target}")));
    let size = format!("{}x{}", SIZE.0, SIZE.1);
    let rate = RATE.to_string();
    let gop = (RATE * 2).to_string();
    Command::new("ffmpeg")
        .args(["-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &size, "-r", &rate, "-i", "-"])
        .args(["-f", "s16le", "-ar", "44100", "-ac", "2", "-i", &format!("tcp://127.0.0.1:{sound}")])
        .args(["-map", "0:v", "-map", "1:a", "-c:v", "libx264", "-preset", "veryfast", "-tune", "zerolatency", "-pix_fmt", "yuv420p"])
        .args(["-b:v", "3000k", "-maxrate", "3000k", "-bufsize", "6000k", "-g", &gop, "-keyint_min", &gop, "-sc_threshold", "0", "-threads", "2"])
        .args(["-c:a", "aac", "-b:a", "128k", "-flags", "+global_header", "-f", "tee", &outs.join("|")])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
}

/// Makes video for as long as the server runs, whenever it is wanted. Never returns.
pub fn run(hub: &Arc<Hub>, data: &Path, game: &Path, invite: &str) {
    let hls: PathBuf = data.join("hls");
    let (art, mut pen) = match (art::load(game), art::pen()) {
        (Ok(art), Ok(pen)) => (art, pen),
        (Err(e), _) | (_, Err(e)) => {
            eprintln!("video: {e}");
            return;
        }
    };
    let address = invite.trim_start_matches("https://").to_owned();
    loop {
        if !hub.tv_wanted() {
            hub.tv_on.store(0, Ordering::Relaxed);
            std::thread::sleep(Duration::from_secs(1));
            continue;
        }
        let targets = hub.targets.read().map(|t| t.clone()).unwrap_or_default();
        let started = sound_door().and_then(|(door, port)| Ok((ffmpeg(&hls, &targets, port)?, door)));
        let (mut child, door) = match started {
            Ok(started) => started,
            Err(e) => {
                eprintln!("video: ffmpeg: {e}");
                std::thread::sleep(Duration::from_secs(10));
                continue;
            }
        };
        let (Some(mut pipe), Some(sound)) = (child.stdin.take(), let_in(&door)) else {
            eprintln!("video: ffmpeg did not come for the sound");
            let _ = child.kill();
            let _ = child.wait();
            std::thread::sleep(Duration::from_secs(10));
            continue;
        };
        // The sound goes out on a thread of its own, so that a full pipe of one never holds up the other.
        let (to_sound, from_music) = std::sync::mpsc::channel::<Vec<u8>>();
        let ear = sound.try_clone();
        let singer = std::thread::spawn(move || {
            let mut sound = sound;
            while let Ok(block) = from_music.recv() {
                if sound.write_all(&block).is_err() {
                    break;
                }
            }
        });
        let mut music = Music::new(crate::hub::unix());
        let mut samples = vec![0.0_f32; SAMPLES * 2];
        println!("video: on, {} platforms", targets.len());
        hub.tv_on.store(1, Ordering::Relaxed);
        let mut line = Timeline::default();
        let mut scene = Scene::new(0);
        let mut frame = Frame::new(SIZE.0, SIZE.1);
        let mut words = Words { invite: address.clone(), code: art::code(invite), ..Words::default() };
        let (mut seen, mut head, mut frames) = (0, 0.0_f32, 0_u64);
        let begun = Instant::now();
        let step = 1.0 / RATE as f32;
        loop {
            for stretch in hub.after(seen) {
                seen = stretch.n;
                let patches: Vec<_> = stretch.patches.iter().map(|(sector, patch)| (*sector, patch)).collect();
                if line.lay(&stretch.beat, &patches) || head == 0.0 {
                    head = (line.laid - BEHIND).max(0.0);
                }
            }
            // The world's own pace, nudged to stay the same way behind it.
            let ahead = line.laid - head;
            head = (head + step * (1.0 + (ahead - BEHIND) * 0.15).clamp(0.2, 1.3)).min((line.laid - 0.01).max(0.0));
            let (said, blows) = line.advance(head);
            for one in said {
                match one {
                    Said::Caption { text, seconds, .. } => {
                        if text.starts_with("Пополнение") {
                            music.sting(Sting::Born);
                        }
                        words.caption = Some((text, seconds));
                    }
                    Said::News { text, tone, .. } => {
                        music.sting(match tone.as_str() {
                            "good" => Sting::Good,
                            "gold" => Sting::Gold,
                            "hell" => Sting::Hell,
                            "bad" => Sting::Ill,
                            _ => Sting::Born,
                        });
                        words.news = Some((text, tone, 6.0));
                    }
                }
            }
            if !blows.is_empty() {
                scene.strike();
                music.sting(Sting::Boom);
            }
            music.set(mood_of(&line));
            music.render(&mut samples);
            let block = samples.iter().flat_map(|s| ((s * 32_000.0) as i16).to_le_bytes()).collect();
            if to_sound.send(block).is_err() {
                eprintln!("video: the sound stopped");
                break;
            }
            words.pass(step);
            if let Some((at, zoom)) = line.camera(head) {
                let view = View::of(at, zoom, SIZE.0, SIZE.1);
                let drawn = scene.draw(&mut frame, &line, head, step, view, &art, 3);
                hud::draw(&mut frame, &line, &art, &words, &drawn.labels, &mut pen);
            }
            if pipe.write_all(frame.bytes()).is_err() {
                eprintln!("video: ffmpeg stopped");
                break;
            }
            frames += 1;
            let due = begun + Duration::from_secs_f64(frames as f64 / f64::from(RATE));
            let now = Instant::now();
            if due > now {
                std::thread::sleep(due - now);
            }
            if frames.is_multiple_of(u64::from(RATE) * 2) {
                let now_targets = hub.targets.read().map(|t| t.clone()).unwrap_or_default();
                if now_targets != targets || !hub.tv_wanted() {
                    break;
                }
            }
        }
        drop(pipe);
        drop(to_sound);
        if let Ok(ear) = ear {
            let _ = ear.shutdown(Shutdown::Both);
        }
        let _ = child.kill();
        let _ = child.wait();
        let _ = singer.join();
        hub.tv_on.store(0, Ordering::Relaxed);
        println!("video: off");
        std::thread::sleep(Duration::from_secs(2));
    }
}
