//! The world as video, for platforms that carry it to any number of viewers and for a player on our own page:
//! drawn here twenty-five times a second and handed to ffmpeg, with the world's own music under it. It runs only
//! while someone wants it, and is meant to run for months.
//!
//! One ffmpeg, the encoder, makes the video once and writes it as short pieces with a list of them (HLS) into
//! `DATA_DIR/hls`, where the page's player reads them. Each platform an admin has named gets a second, small
//! ffmpeg of its own, a sender, that copies those same pieces to the platform as they are written, encoding
//! nothing. So a platform that drops, stalls or refuses is its own sender's trouble alone: that sender is
//! started again, at first at once and then less and less often, while the encoder, the page's player and the
//! other platforms never notice; and a change to the list of platforms starts and stops senders without a
//! break in the video. The price is that a platform shows the world some six seconds later than the page does.
//!
//! The feed may go away for a while, as it does each time the world's own server is started again (`follow`).
//! The video does not stop for it: the last of the world stays on the screen, the music goes on, a line says
//! the world is being renewed, and the picture moves again when the feed is back.
//!
//! What may hang is watched: the encoder is stopped and started again when it has taken no frame for ten
//! seconds, a sender when it has sent nothing for thirty, has not begun to in forty-five, or its connection has
//! been still for fifteen.
//!
//! A stream's address ends in its key, and whoever has the key can broadcast in the admin's name. The encoder
//! is never told the addresses. A sender is told on its command line only where the platform is; the name of
//! the platform's service and the key it is handed through its standard input, as a file of options of the
//! kind ffmpeg reads with `-fpre`, so that the key is not to be read in the machine's list of processes. This
//! needs an ffmpeg that passes such options on to the connection: 7.1, the one in the image, does, and 8.1
//! does not, so ffmpeg is asked once at the start. With one that does not, or for an address of a shape not
//! taken apart here, the address goes on the sender's command line whole, and the log says so. Nothing of a
//! key goes to our log either way, and no ffmpeg is given the server's own secrets.

use crate::art;
use crate::hub::Hub;
use crate::lagoon::Word;
use island_core::feed::{Said, HEARD};
use island_core::Vec2;
use island_draw::ground::Paint;
use island_draw::hear::Listener;
use island_draw::hud::{self, Words};
use island_draw::opening;
use island_draw::kit::Kit;
use island_draw::scene::Art;
use island_draw::text::Pen;
use island_draw::{Frame, Scene, Timeline, View};
use island_sound::Sting;
use sea_draw::film::Film;
use sea_draw::stage::Stage;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

const SIZE: (usize, usize) = (1280, 720);
/// Frames a second: enough for a world of walking animals, and a sixth cheaper to make than thirty.
const RATE: u32 = 25;
/// The ground's tiles painted in a frame, while the camera goes about.
const TILES: usize = 3;
/// And of the ground it is about to leap to.
const AHEAD: usize = 2;
/// How far behind the newest of the feed the picture runs, in seconds.
const BEHIND: f64 = 3.0;
/// The stretches of the feed a new video begins from: the newest six seconds, enough to stand `BEHIND` the
/// newest. The two minutes kept before them are the past, and are not played.
const BEGIN: u64 = 3;
/// A picture that has fallen this many seconds behind the newest (the feed was away and came back whole, or no
/// frame was taken for a time) goes straight to where it should be, and does not hurry through what it missed.
const LOST: f64 = 9.0;
/// The feed is away when a stretch is this late, and viewers are told so in these words.
const AWAY: Duration = Duration::from_secs(4);
const AWAY_SAID: &str = "Мир обновляется…";
/// Samples of sound to a frame of picture, a side.
const SAMPLES: usize = (island_sound::RATE / RATE) as usize;

/// Frames' worth of sound sent before the first frame: ffmpeg's first packet of sound is 4096 samples.
const LEAD: usize = 4;

/// A frame later than this is not owed: the time lost is let go, and the video goes on from now.
const LATE: Duration = Duration::from_millis(500);
/// An encoder that has taken no frame for this long is hung.
const STALL: Duration = Duration::from_secs(10);
/// A sender that had been sending and has sent nothing for this long is hung.
const SILENT: Duration = Duration::from_secs(30);
/// One that has sent nothing at all this long after it was started never will: a platform may take the
/// connection, keep it alive and never let the stream begin.
const UNBEGUN: Duration = Duration::from_secs(45);
/// How long a sender's connection may neither take nor give a byte before ffmpeg itself gives it up, in
/// microseconds, as ffmpeg counts.
const STILL: &str = "15000000";
/// The shortest and the longest wait before what has stopped is started again; and how long it must have run
/// for its stopping to count as a new trouble and not the old one again.
const AGAIN: (Duration, Duration) = (Duration::from_secs(2), Duration::from_secs(60));
const STEADY: Duration = Duration::from_secs(60);
/// A sender is started afresh after this long. The stream it sends counts its time in 31 bits of milliseconds,
/// which run out after 24.8 days; a platform shown time going backwards may do anything.
const RENEW: Duration = Duration::from_secs(20 * 24 * 3600);
/// The lines of one ffmpeg's that go to our log; past them it is only counted how many more there were.
const SAID: usize = 40;
/// A platform that will not take the video is tried for as long as it is named, which may be months. Its first
/// failures in a row are told in the log, each with what ffmpeg said; after these, only every so many.
const TOLD: (u32, u32) = (5, 30);

/// From our pixels to the colours a platform expects of 720 lines (BT.709, the narrow range), and the picture
/// marked as such: unmarked and with the old matrix, greens and reds come out shifted. The marks are set on
/// the frames here and again as options, for versions of ffmpeg heed one or the other.
const COLOUR: &str = "scale=out_color_matrix=bt709:out_range=tv,setparams=color_primaries=bt709:color_trc=bt709";

fn pcm(samples: &[f32]) -> Vec<u8> {
    samples.iter().flat_map(|s| ((s * 32_000.0) as i16).to_le_bytes()).collect()
}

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

/// Any address in a line, cut down to where it goes: all that follows the host is left out, and a name and
/// password before it. A stream's key is in what follows.
fn bare(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(at) = rest.find("://") {
        let (before, after) = rest.split_at(at + 3);
        out.push_str(before);
        let end = after.find(|c: char| c.is_whitespace() || "'\")".contains(c)).unwrap_or(after.len());
        let address = &after[..end];
        let place = address.split(['/', '?']).next().unwrap_or_default();
        out.push_str(place.rsplit('@').next().unwrap_or_default());
        if place.len() < address.len() {
            out.push_str("/…");
        }
        rest = &after[end..];
    }
    out + rest
}

/// The pieces of a stream address that must not be printed even apart from it: the name and password before
/// the host, and every part of what follows the host but the first, which names the platform's service and is
/// the same for everyone. Pieces under four letters are let be, for they would be struck out of every word.
fn secrets(target: &str) -> Vec<String> {
    let rest = target.split_once("://").map_or(target, |(_, rest)| rest);
    let (place, path) = rest.split_at(rest.find(['/', '?']).unwrap_or(rest.len()));
    let mut pieces: Vec<String> = place.rsplit_once('@').map_or("", |(who, _)| who).split(':').map(str::to_owned).collect();
    let path = path.trim_start_matches('/');
    let key = path.split_once('/').map_or(path, |(_, key)| key);
    // Of `name=value` only the value is hidden: the name is the platform's word, the same for everyone.
    pieces.extend(key.split(['/', '?', '&']).map(|piece| piece.split_once('=').map_or(piece, |(_, value)| value).to_owned()));
    pieces.push(key.to_owned());
    pieces.retain(|piece| piece.len() >= 4);
    // The longest first, so that a piece inside another does not leave the other's ends behind.
    pieces.sort_by_key(|piece| std::cmp::Reverse(piece.len()));
    pieces.dedup();
    pieces
}

/// A line of ffmpeg's as it may go to our log: no address in it says more than where it goes, and no piece of
/// one of `targets` stands in it anywhere.
fn hush(line: &str, targets: &[String]) -> String {
    let mut out = bare(line);
    for secret in targets.iter().flat_map(|target| secrets(target)) {
        out = out.replace(&secret, "…");
    }
    out
}

/// What an ffmpeg says, to our log under `name`, a line at a time and hushed; read to its end, for ffmpeg would
/// wait for ever on words nobody takes. One that says the same thing all month must not fill the disk: after
/// `most` lines the rest are counted, or with `most` 0 not told at all. Fails when the system has no thread to
/// give, which over months it once may not; so do the others here that begin one.
fn relate(from: impl Read + Send + 'static, name: String, targets: Vec<String>, most: usize) -> std::io::Result<()> {
    let thread = std::thread::Builder::new().spawn(move || {
        let (mut from, mut line, mut lines) = (BufReader::new(from), Vec::new(), 0_usize);
        while from.read_until(b'\n', &mut line).is_ok_and(|read| read > 0) {
            lines += 1;
            if lines <= most {
                eprintln!("{name}: {}", hush(String::from_utf8_lossy(&line).trim_end(), &targets));
            }
            line.clear();
        }
        if lines > most && most > 0 {
            eprintln!("{name}: and {} lines more", lines - most);
        }
    });
    thread.map(drop)
}

/// A program to be started knowing nothing of the server's own secrets, the bot's token among them: of the
/// environment it is given only where programs are found.
fn clean(program: &str) -> Command {
    let mut command = Command::new(program);
    command.env_clear().env("PATH", std::env::var_os("PATH").unwrap_or_else(|| "/usr/local/bin:/usr/bin:/bin".into()));
    command
}

/// The encoder: our sound and our frames in, the video out as pieces of two seconds and a list of the newest
/// six. A piece's number begins at the clock's seconds, so no two runs ever give two pieces one name, and a
/// player's or a sender's count of them never goes back.
fn encoder(hls: &Path, sound: u16) -> Command {
    let size = format!("{}x{}", SIZE.0, SIZE.1);
    let rate = RATE.to_string();
    let gop = (RATE * 2).to_string();
    // The server is shared and has no graphics card: the cheapest encoding unless told otherwise (`X264_PRESET`).
    let preset = std::env::var("X264_PRESET").unwrap_or_else(|_| "ultrafast".to_owned());
    let mut command = clean("ffmpeg");
    command
        // The sound is the first input: ffmpeg opens its inputs in turn, and it would wait at the picture's pipe
        // for a frame that is not written before it has come for the sound.
        .args(["-loglevel", "error", "-probesize", "32", "-analyzeduration", "0", "-thread_queue_size", "512"])
        .args(["-f", "s16le", "-ar", "44100", "-ac", "2", "-i", &format!("tcp://127.0.0.1:{sound}")])
        // No more than eight frames wait inside ffmpeg: each is 3.7 MB, and what it cannot take we do not owe it.
        .args(["-thread_queue_size", "8", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &size, "-r", &rate, "-i", "-"])
        .args(["-map", "1:v", "-map", "0:a", "-vf", COLOUR, "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709"])
        .args(["-c:v", "libx264", "-preset", &preset, "-tune", "zerolatency", "-pix_fmt", "yuv420p"])
        .args(["-b:v", "3000k", "-maxrate", "3000k", "-bufsize", "6000k", "-g", &gop, "-keyint_min", &gop, "-sc_threshold", "0", "-threads", "2"])
        .args(["-c:a", "aac", "-b:a", "128k", "-f", "hls", "-hls_time", "2", "-hls_list_size", "6"])
        .args(["-hls_flags", "delete_segments+independent_segments", "-hls_start_number_source", "epoch", "-hls_segment_filename"])
        .arg(hls.join("s%06d.ts"))
        .arg(hls.join("live.m3u8"))
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    command
}

/// A stream address in the three parts ffmpeg itself makes of one (`rtmp_open` in its `rtmpproto.c`, followed
/// here step for step): where the platform is, the name of its service, and the stream's name there, which is
/// the key. None for the shapes not taken apart here, which go to ffmpeg whole: one with a name and password
/// before the host, one with no key after the service, and two old kinds ffmpeg has rules of their own for.
fn apart(target: &str) -> Option<(String, String, String)> {
    let (scheme, rest) = target.split_once("://")?;
    let (place, path) = rest.split_at(rest.find(['/', '?']).unwrap_or(rest.len()));
    let odd = path.starts_with("/ondemand/") || path.split_once('?').is_some_and(|(_, asked)| asked.contains("slist="));
    // A line of the file of options ends at a line's end and holds under a thousand letters.
    if odd || place.contains('@') || target.len() > 900 || target.chars().any(char::is_control) {
        return None;
    }
    let path = path.strip_prefix('/')?;
    let first = path.find('/')?;
    let after = &path[first + 1..];
    // The service's name is the first part of the path; or the first two, when a third follows and no colon
    // stands before it.
    let (service, key) = match (after.find('/'), after.find(':')) {
        (Some(slash), colon) if colon.is_none_or(|colon| colon > slash) => (&path[..first + 1 + slash], &after[slash + 1..]),
        _ => (&path[..first], after),
    };
    // What ffmpeg does to a stream's name that ends as a file's would.
    let key = if !key.contains(':') && (key.ends_with(".f4v") || key.ends_with(".mp4")) { format!("mp4:{key}") } else { key.strip_suffix(".flv").unwrap_or(key).to_owned() };
    (!service.is_empty() && !key.is_empty()).then(|| (format!("{scheme}://{place}"), service.to_owned(), key))
}

/// Whether this ffmpeg passes what a file given to `-fpre` sets on to where a stream is sent, the file being
/// its standard input. It is asked to write one frame as MP4 into a pipe, which that format refuses unless told
/// to write in fragments; and it is told so only in the file.
fn takes_presets() -> bool {
    let asked = || -> std::io::Result<bool> {
        let mut child = clean("ffmpeg")
            .args(["-nostdin", "-loglevel", "quiet", "-f", "lavfi", "-i", "color=size=16x16:rate=1", "-frames:v", "1", "-c:v", "mpeg4"])
            .args(["-f", "mp4", "-fpre", "/dev/stdin", "pipe:1"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        if let Some(mut file) = child.stdin.take() {
            file.write_all(b"movflags=frag_keyframe+empty_moov\n")?;
        }
        let out = child.wait_with_output()?;
        Ok(out.status.success() && out.stdout.windows(4).any(|four| four == b"moof"))
    };
    asked().unwrap_or(false)
}

/// A sender: the video's pieces, read at the pace they were made, copied as they are to one platform. It tells
/// of its progress every five seconds on its standard output. With `private`, and an address that comes
/// apart, the command holds only where the platform is, and what is given back is to be written to the
/// sender's standard input: the service and the key, as the file of options `-fpre` reads.
fn sender(hls: &Path, target: &str, private: bool) -> (Command, Option<String>) {
    let mut command = clean("ffmpeg");
    command
        .args(["-nostdin", "-loglevel", "error", "-progress", "pipe:1", "-stats_period", "5", "-re", "-i"])
        .arg(hls.join("live.m3u8"))
        .args(["-c", "copy", "-f", "flv", "-flvflags", "no_duration_filesize", "-rw_timeout", STILL])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let file = if let Some((place, service, key)) = apart(target).filter(|_| private) {
        command.args(["-fpre", "/dev/stdin"]).arg(place).stdin(Stdio::piped());
        Some(format!("rtmp_app={service}\nrtmp_playpath={key}\n"))
    } else {
        command.arg(target).stdin(Stdio::null());
        None
    };
    (command, file)
}

/// The bytes a sender has sent so far, from a line of its progress that tells it.
fn sent(line: &str) -> Option<u64> {
    line.strip_prefix("total_size=")?.trim().parse().ok()
}

/// Notes, in milliseconds on `clock`, each moment a sender's count of bytes sent grows. Never 0, which stands
/// for "not yet".
fn follow(progress: ChildStdout, clock: Instant, moved: Arc<AtomicU64>) -> std::io::Result<()> {
    let thread = std::thread::Builder::new().spawn(move || {
        let mut most = 0;
        for bytes in BufReader::new(progress).lines().map_while(Result::ok).filter_map(|line| sent(&line)) {
            if bytes > most {
                most = bytes;
                moved.store(clock.elapsed().as_millis() as u64 + 1, Ordering::Relaxed);
            }
        }
    });
    thread.map(drop)
}

/// One platform and the ffmpeg that sends to it.
struct Platform {
    target: String,
    /// The sender while it runs: when it began, and the moment its count of bytes sent last grew.
    running: Option<(Child, Instant, Arc<AtomicU64>)>,
    /// When to start it next, and how long was waited the last time.
    again: Instant,
    wait: Duration,
    /// How many times in a row it has stopped before it had run `STEADY`.
    failed: u32,
}

/// However the video ends, a panic too, no sender is left behind it: a child does not end with what held it, and
/// the next run's sender would find the platform taken.
impl Drop for Platform {
    fn drop(&mut self) {
        self.stop();
    }
}

impl Platform {
    fn new(target: &str) -> Self {
        Self { target: target.to_owned(), running: None, again: Instant::now(), wait: AGAIN.0 / 2, failed: 0 }
    }

    fn stop(&mut self) {
        if let Some((mut child, ..)) = self.running.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    /// Whether this start of the sender and its end are told in the log: the first failures in a row, then
    /// one in many.
    fn told(&self) -> bool {
        self.failed <= TOLD.0 || self.failed.is_multiple_of(TOLD.1)
    }

    /// Stopped for `why` after running `ran`: to be started again, the sooner the longer it had run.
    fn retry(&mut self, why: &str, ran: Duration) {
        self.stop();
        (self.wait, self.failed) = if ran > STEADY { (AGAIN.0, 0) } else { ((self.wait * 2).min(AGAIN.1), self.failed + 1) };
        self.again = Instant::now() + self.wait;
        if self.told() {
            let tried = if self.failed > 1 { format!(", {} times in a row", self.failed) } else { String::new() };
            eprintln!("video: {}: {why}{tried}; again in {} s", bare(&self.target), self.wait.as_secs());
        }
    }

    /// Looks to the sender: one that stopped, hung or grew old is put down to be started again, and one whose
    /// time has come is started. `clock` is the one its progress is noted on; `private` is whether ffmpeg can
    /// be told a key otherwise than on its command line.
    fn tend(&mut self, hls: &Path, clock: Instant, private: bool) {
        if let Some((child, since, moved)) = &mut self.running {
            let (ran, moved) = (since.elapsed(), moved.load(Ordering::Relaxed));
            let begun = moved > 0;
            let silent = begun && clock.elapsed().saturating_sub(Duration::from_millis(moved)) > SILENT;
            let why = match child.try_wait() {
                Ok(Some(status)) => format!("stopped ({status})"),
                Err(e) => format!("lost ({e})"),
                Ok(None) if silent => format!("sent nothing for {} s", SILENT.as_secs()),
                Ok(None) if !begun && ran > UNBEGUN => format!("never began to send in {} s", UNBEGUN.as_secs()),
                Ok(None) if ran > RENEW => "begun afresh before its clock runs out".to_owned(),
                Ok(None) => {
                    // Its failures may have gone untold for a while; that it holds again is worth a line.
                    if begun && self.failed > 0 && ran > STEADY {
                        println!("video: {}: sending steadily again, after stopping {} times in a row", bare(&self.target), self.failed);
                        self.failed = 0;
                    }
                    return;
                }
            };
            self.retry(&why, ran);
        } else if Instant::now() >= self.again
            && let Err(e) = self.start(hls, clock, private)
        {
            self.retry(&format!("not started: {e}"), Duration::ZERO);
        }
    }

    /// Starts the sender and what reads its words and its progress. After an error it may be running without
    /// them, and is `retry`'s to stop.
    fn start(&mut self, hls: &Path, clock: Instant, private: bool) -> std::io::Result<()> {
        let (mut command, file) = sender(hls, &self.target, private);
        let mut child = command.spawn()?;
        // The few lines fit the pipe whole, so this never waits; ffmpeg reads them when it comes to its output,
        // and finds the file ended, for our end is shut here.
        if let (Some(mut input), Some(file)) = (child.stdin.take(), &file) {
            let _ = input.write_all(file.as_bytes());
        }
        let (words, progress, moved) = (child.stderr.take(), child.stdout.take(), Arc::new(AtomicU64::new(0)));
        self.running = Some((child, Instant::now(), moved.clone()));
        if let Some(words) = words {
            relate(words, format!("video: {}", bare(&self.target)), vec![self.target.clone()], if self.told() { SAID } else { 0 })?;
        }
        if let Some(progress) = progress {
            follow(progress, clock, moved)?;
        }
        if self.told() {
            let open = if file.is_some() { "" } else { ", its key on the sender's command line" };
            println!("video: {}: sending{open}", bare(&self.target));
        }
        Ok(())
    }
}

/// The platforms being sent to, kept the same as the list the admins set.
struct Platforms {
    hls: PathBuf,
    clock: Instant,
    private: bool,
    all: Vec<Platform>,
}

impl Platforms {
    fn tend(&mut self, targets: &[String]) {
        for gone in self.all.iter_mut().filter(|platform| !targets.contains(&platform.target)) {
            gone.stop();
            println!("video: {}: no longer sent to", bare(&gone.target));
        }
        self.all.retain(|platform| targets.contains(&platform.target));
        for target in targets {
            if !self.all.iter().any(|platform| platform.target == *target) {
                self.all.push(Platform::new(target));
            }
        }
        // Nothing to send before the encoder has written its first list of pieces.
        if self.hls.join("live.m3u8").exists() {
            for platform in &mut self.all {
                platform.tend(&self.hls, self.clock, self.private);
            }
        }
    }

    fn stop(&mut self) {
        self.all.clear();
    }
}

/// The encoder, and the word to its watcher that it is over. However the video ends, a panic too, it is stopped.
struct Encoder {
    child: Arc<Mutex<Child>>,
    over: Arc<AtomicBool>,
}

impl Drop for Encoder {
    fn drop(&mut self) {
        self.over.store(true, Ordering::Relaxed);
        let mut child = self.child.lock().unwrap_or_else(PoisonError::into_inner);
        let _ = child.kill();
        let _ = child.wait();
    }
}

/// Stops an encoder that has taken no frame for `stall`, so that the write the video hangs on fails and it can
/// begin again. `taken` is the moment of the last frame taken, in milliseconds since `since`; `over` is set
/// when the video ends of itself.
fn watch(child: Arc<Mutex<Child>>, since: Instant, taken: Arc<AtomicU64>, over: Arc<AtomicBool>, stall: Duration) -> std::io::Result<std::thread::JoinHandle<()>> {
    std::thread::Builder::new().spawn(move || {
        while !over.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(100).min(stall));
            let idle = since.elapsed().saturating_sub(Duration::from_millis(taken.load(Ordering::Relaxed)));
            if idle > stall && !over.load(Ordering::Relaxed) {
                eprintln!("video: ffmpeg took no frame for {:.0} s: stopped, to begin again", stall.as_secs_f64());
                if let Ok(mut child) = child.lock() {
                    let _ = child.kill();
                }
                return;
            }
        }
    })
}

/// How long to wait before the next frame, the `frames`th by a clock begun at `begun`; and, of a frame more than
/// `LATE` late, the time let go: the beginning is moved on by it, so that the frames not made in that time are
/// never owed. Made up flat out, they would take the processor from the world just when it is short.
fn wait_for(begun: &mut Instant, frames: u64, now: Instant) -> (Duration, Duration) {
    let due = *begun + Duration::from_secs_f64(frames as f64 / f64::from(RATE));
    let late = now.saturating_duration_since(due);
    if late > LATE {
        *begun += late;
        return (Duration::ZERO, late);
    }
    (due.saturating_duration_since(now), Duration::ZERO)
}

/// The feed as the video plays it: the timeline, the last stretch laid on it, and the moment of it now shown.
struct Reel {
    line: Timeline,
    seen: u64,
    head: f64,
    placed: bool,
    /// When the next stretch should be here: the last one's length after it came.
    due: Instant,
}

impl Reel {
    /// Begins at the newest of what the hub keeps: the two minutes before are the past.
    fn new(hub: &Hub) -> Self {
        let seen = hub.after(0).last().map_or(0, |newest| newest.n.saturating_sub(BEGIN));
        Self { line: Timeline::default(), seen, head: 0.0, placed: false, due: Instant::now() }
    }

    /// Lays what the world has made since the last time. The first time anything is laid, and again should the
    /// picture be `LOST` behind, it is put `BEHIND` the newest, and what the camera was then on is given back to
    /// be said; the news and blows from before that moment are old, and are dropped.
    fn take(&mut self, hub: &Hub) -> Option<(String, f32)> {
        for stretch in hub.after(self.seen) {
            self.seen = stretch.n;
            self.due = Instant::now() + Duration::from_secs_f32(stretch.beat.long.clamp(0.0, 60.0));
            let patches: Vec<_> = stretch.patches.iter().map(|(sector, patch)| (*sector, patch)).collect();
            if self.line.lay(&stretch.beat, &patches) {
                // Another world: its timeline has begun again from nothing.
                self.head = (self.line.laid - BEHIND).max(0.0);
            }
        }
        if self.line.looks.is_empty() || (self.placed && self.line.laid - self.head < LOST) {
            return None;
        }
        self.placed = true;
        self.head = (self.line.laid - BEHIND).max(0.0);
        let (said, _) = self.line.advance(self.head);
        said.into_iter().rev().find_map(|one| match one {
            Said::Caption { text, seconds, .. } => Some((text, seconds)),
            Said::News { .. } => None,
        })
    }

    /// Whether nothing has come of the feed for so long that it must be away. The picture has by then come to the
    /// end of what is laid and stands there.
    fn away(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.due) > AWAY
    }

    /// One frame on: the world's own pace, nudged to stay the same way behind it.
    fn roll(&mut self, step: f64) {
        let ahead = self.line.laid - self.head;
        self.head = (self.head + step * (1.0 + (ahead - BEHIND) * 0.15).clamp(0.2, 1.3)).min((self.line.laid - 0.01).max(0.0));
    }
}

/// Frames after which the video asks again where to send its viewers. Not each second: the answer is in the book,
/// and a book that another process holds would hold the picture up.
const GUIDED: u64 = RATE as u64 * 30;

/// Where the video sends its viewers, as it is just now: the bot's name may come, and the way in may change, while
/// the video runs.
fn guide(words: &mut Words, thing: &str, invite: &dyn Fn(&str) -> String) {
    let address = invite(thing);
    let line = address.trim_start_matches("https://");
    if line != words.invite {
        words.invite = line.to_owned();
        words.code = Some(address.as_str()).filter(|address| !address.is_empty()).and_then(art::code);
    }
}

/// The least time the code leads to one place.
const HELD: Duration = Duration::from_secs(12);

/// The place of the page that is what the video shows just now, as `link` writes it: a chase, new land, a card played
/// or held up, the animal the camera goes along with, and with none of them the hand of cards.
fn shown(line: &Timeline, words: &Words) -> String {
    let card = |icon: &str| island_world::Power::of(icon).map(|power| format!("p_{}", power.id()));
    if line.bout.is_some() {
        return "bout".to_owned();
    }
    if line.land.is_some() {
        return "land".to_owned();
    }
    line.play().and_then(|(play, _)| card(&play.icon)).or_else(|| words.held().and_then(|face| card(&face.icon))).or_else(|| line.follow.filter(|id| *id > 0).map(|id| format!("a_{}_{id}", line.number))).unwrap_or_else(|| "shop".to_owned())
}

/// How long the video stays with each world when nothing calls it away, in seconds; the least it stays with the island
/// though something happens to a player's creature in the lagoon, and with the lagoon though the island calls; and
/// the most it stays below while things go on happening there.
const ISLE: f32 = 70.0;
const DEEP: f32 = 55.0;
const LEAST: (f32, f32) = (40.0, 6.0);
const LONGEST: f32 = 80.0;
/// A change of worlds comes out of the dark in so many seconds.
const VEIL: f32 = 0.4;
/// The lagoon is drawn at half the size of the video, and stretched.
const DEEP_SIZE: (usize, usize) = (SIZE.0 / 2, SIZE.1 / 2);

/// Which of the two worlds has the screen; the other one goes on in a window.
#[derive(Debug, Default)]
struct Turn {
    deep: bool,
    held: f32,
}

impl Turn {
    /// `calls`: something happens on the island that all must see; `away`: its feed is not there. `ready` and `hot`
    /// are the lagoon's. Gives back whether the worlds have changed places.
    fn pass(&mut self, seconds: f32, (calls, away): (bool, bool), (ready, hot): (bool, bool)) -> bool {
        self.held += seconds;
        let deep = if !ready {
            false
        } else if away {
            true
        } else if self.deep {
            if calls { self.held < LEAST.1 } else { self.held < if hot { LONGEST } else { DEEP } }
        } else {
            !calls && self.held >= if hot { LEAST.0 } else { ISLE }
        };
        let turned = deep != self.deep;
        if turned {
            *self = Self { deep, held: 0.0 };
        }
        turned
    }
}

/// The lagoon as the video shows it.
struct Below {
    film: Film,
    panels: hud::Deep,
    words: Words,
}

impl Below {
    fn new() -> Self {
        Self { film: Film::new(DEEP_SIZE.0, DEEP_SIZE.1), panels: hud::Deep::default(), words: Words::default() }
    }

    fn take(&mut self, hub: &Hub) {
        for word in hub.lagoon.take() {
            match word {
                Word::Frame(frame) => self.film.take(&frame),
                Word::Text(text) => self.film.hear(&text),
                Word::Door(door) => guide(&mut self.words, "", &|_| format!("{door}tv")),
            }
        }
    }

    /// The size it is drawn at from now on; what it knows stays.
    fn size(&mut self, (w, h): (usize, usize)) {
        if (self.film.stage.w, self.film.stage.h) != (w, h) {
            let (air, deep) = (self.film.stage.air, self.film.stage.deep);
            self.film.stage = Stage::new(w, h);
            (self.film.stage.air, self.film.stage.deep) = (air, deep);
        }
    }

    /// The whole picture of it, with its panels.
    fn whole(&mut self, frame: &mut Frame, art: &Art, pen: &mut Pen, kit: &mut Kit, seconds: f32) {
        self.size(DEEP_SIZE);
        self.film.draw(seconds);
        self.film.stage.enlarge(&mut frame.px, SIZE.0, (0, 0, SIZE.0, SIZE.1));
        let panels = &mut self.panels;
        panels.news = self.film.news().map(|text| (text, 6.0)).or_else(|| panels.news.take().map(|(text, left)| (text, left - seconds)).filter(|news| news.1 > 0.0));
        panels.tags = self.film.tags().into_iter().map(|tag| (tag.name, tag.x, tag.y, tag.owned)).collect();
        let world = &self.film.world;
        panels.creatures = world["creatures"].as_u64().unwrap_or(0);
        panels.place = world["bay"].as_str().unwrap_or("Тёплая бухта").to_owned();
        panels.top = world["top"].as_array().map(|all| all.iter().take(3).filter_map(|one| Some((one["name"].as_str()?.to_owned(), one["kills"].as_u64().filter(|beaten| *beaten > 0)?))).collect()).unwrap_or_default();
        hud::deep(frame, panels, &self.words, art, pen, kit);
    }
}

/// One run of the encoder: from its start until video is no longer wanted, or it stops or hangs. `private` is
/// whether a sender can be told its key otherwise than on its command line.
fn show(hub: &Hub, hls: &Path, art: &Art, (pen, kit): (&mut Pen, &mut Kit), invite: &dyn Fn(&str) -> String, private: bool) {
    let started = std::fs::create_dir_all(hls).and_then(|()| sound_door()).and_then(|(door, port)| Ok((encoder(hls, port).spawn()?, door)));
    let (mut child, door) = match started {
        Ok(started) => started,
        Err(e) => {
            eprintln!("video: ffmpeg: {e}");
            return;
        }
    };
    let (words, pipe) = (child.stderr.take(), child.stdin.take());
    let encoder = Encoder { child: Arc::new(Mutex::new(child)), over: Arc::new(AtomicBool::new(false)) };
    if let Some(words) = words
        && let Err(e) = relate(words, "video: ffmpeg".to_owned(), Vec::new(), SAID)
    {
        eprintln!("video: no thread for ffmpeg's words: {e}");
        return;
    }
    let (Some(mut pipe), Some(sound)) = (pipe, let_in(&door)) else {
        eprintln!("video: ffmpeg did not come for the sound");
        return;
    };
    // The sound goes out on a thread of its own, so that a full pipe of one never holds up the other.
    let (to_sound, from_music) = std::sync::mpsc::channel::<Vec<u8>>();
    let ear = sound.try_clone();
    let singer = std::thread::Builder::new().spawn(move || {
        let mut sound = sound;
        while let Ok(block) = from_music.recv() {
            if sound.write_all(&block).is_err() {
                break;
            }
        }
    });
    let (since, taken) = (Instant::now(), Arc::new(AtomicU64::new(0)));
    let watcher = watch(encoder.child.clone(), since, taken.clone(), encoder.over.clone(), STALL);
    let (singer, watcher) = match (singer, watcher) {
        (Ok(singer), Ok(watcher)) => (singer, watcher),
        (Err(e), _) | (_, Err(e)) => {
            // Whichever of the two did begin ends by itself: the sound's channel is shut, and the encoder over.
            eprintln!("video: no thread for the sound or the watch: {e}");
            return;
        }
    };
    let mut listener = Listener::new(crate::hub::unix());
    let mut samples = vec![0.0_f32; SAMPLES * 2];
    // ffmpeg reads a tenth of a second of sound before it turns to the picture at all, so the sound runs that
    // far ahead of the frames from the start; a sting is heard a few hundredths of a second late for it. It is
    // silence: the music begins with the first frame, when it is known how the world is.
    for _ in 0..LEAD {
        let _ = to_sound.send(pcm(&samples));
    }
    println!("video: on");
    hub.tv_on.store(1, Ordering::Relaxed);
    let mut platforms = Platforms { hls: hls.to_owned(), clock: since, private, all: Vec::new() };
    let mut reel = Reel::new(hub);
    let mut scene = Scene::new(0);
    scene.crisp = true;
    let mut frame = Frame::new(SIZE.0, SIZE.1);
    let mut before: Option<View> = None;
    let mut words = Words::default();
    let (mut thing, mut turned) = ("shop".to_owned(), Instant::now());
    guide(&mut words, &thing, invite);
    let (mut begun, mut frames, mut let_go) = (Instant::now(), 0_u64, Duration::ZERO);
    let step = 1.0 / f64::from(RATE);
    // The other world, and the island as it goes on in the window while the lagoon has the screen.
    let (mut below, mut turn) = (Below::new(), Turn::default());
    let mut small = Scene::new(0);
    small.crisp = true;
    let mut pane = Frame::new(hud::WINDOW.2, hud::WINDOW.3);
    loop {
        below.take(hub);
        below.film.pass(step as f32);
        reel.take(hub);
        reel.roll(step);
        let (said, blows) = reel.line.advance(reel.head);
        for one in said {
            match one {
                // Whoever has paid is seen with their card.
                Said::Caption { .. } | Said::News { log: true, .. } => {}
                Said::News { text, tone, ring, .. } => {
                    if ring >= HEARD {
                        listener.news(&tone);
                    }
                    words.news = Some((text, tone, 6.0));
                }
            }
        }
        if !blows.is_empty() {
            scene.strike();
            listener.sting(Sting::Boom);
        }
        let away = reel.away(Instant::now());
        if away {
            // Said anew every frame, so that it goes within half a second of the feed's return.
            words.caption = Some((AWAY_SAID.to_owned(), 0.5));
        }
        let camera = reel.line.camera(reel.head).map(|own| opening::camera(&reel.line, own, SIZE.0, SIZE.1));
        let view = camera.map_or(View { left: 0.0, top: 0.0, k: 1.0 }, |(at, zoom)| View::of(at, zoom, SIZE.0, SIZE.1));
        let line = &reel.line;
        let calls = line.bout.is_some() || line.land.is_some() || line.play().is_some() || !line.title.is_empty();
        if turn.pass(step as f32, (calls, away || camera.is_none()), (below.film.ready(), below.film.hot())) {
            before = None;
        }
        // From below the island is not heard, only the music.
        let ear = if turn.deep { View { left: -1e7, top: -1e7, k: 1.0 } } else { view };
        listener.pass(&reel.line, reel.head, ear, SIZE, step as f32);
        listener.play(&reel.line, reel.head, ear, SIZE, &mut samples);
        let volume = opening::volume(&reel.line);
        samples.iter_mut().for_each(|sample| *sample *= volume);
        if to_sound.send(pcm(&samples)).is_err() {
            eprintln!("video: the sound stopped");
            break;
        }
        words.pass(step as f32);
        if turn.deep {
            below.whole(&mut frame, art, pen, kit, step as f32);
            // The island goes on in the window, at half the pace of the picture.
            if let Some(own) = reel.line.camera(reel.head).filter(|_| !away) {
                if frames.is_multiple_of(2) {
                    let (at, zoom) = opening::camera(&reel.line, own, pane.w, pane.h);
                    let view = View::of(at, zoom * 0.85, pane.w, pane.h);
                    small.draw(&mut pane, &reel.line, reel.head, step as f32 * 2.0, view, art, 1);
                }
                hud::window(&mut frame, "ОСТРОВ", art, pen, kit);
                paste(&mut frame, &pane);
            }
        } else if camera.is_some() {
            // A cut shows a new place whole: all its ground is painted in that one frame.
            let tiles = if before.is_some_and(|before| near(before, view)) { TILES } else { usize::MAX };
            before = Some(view);
            // Where the camera will leap to is known seconds before: its ground is painted a little a frame till then.
            if let Some(next) = reel.line.looks.iter().find(|look| look.at > reel.head && look.shot.cut) {
                let there = View::of(Vec2::new(next.shot.x, next.shot.y), next.shot.zoom, SIZE.0, SIZE.1);
                let paint = Paint::new(&reel.line.fields, &reel.line.hexes, &reel.line.sky, reel.head);
                if scene.ground.seed() == reel.line.seed {
                    scene.ground.prepare(SIZE, there, &paint, AHEAD);
                }
            }
            let drawn = scene.draw(&mut frame, &reel.line, reel.head, step as f32, view, art, tiles);
            hud::draw(&mut frame, view, &reel.line, art, &words, &drawn.labels, pen, kit);
            if !calls && below.film.ready() {
                below.size((pane.w, pane.h));
                if frames.is_multiple_of(2) {
                    below.film.draw(step as f32 * 2.0);
                }
                hud::window(&mut frame, "ЛАГУНА", art, pen, kit);
                below.film.stage.enlarge(&mut frame.px, SIZE.0, hud::WINDOW);
            }
        } else if away {
            // Nothing of the world has come since the video began: there is only the word to show.
            frame.rect(0, 0, SIZE.0 as i32, SIZE.1 as i32, [18, 24, 32, 255]);
            pen.middle(&mut frame, AWAY_SAID, SIZE.0 as f32 / 2.0, SIZE.1 as f32 / 2.0, 34, [255; 4], 2);
        }
        if turn.held < VEIL && below.film.ready() {
            frame.tint([turn.held / VEIL; 3]);
        }
        // Where the video hangs if ffmpeg does: the watcher then stops ffmpeg, and this fails.
        if pipe.write_all(frame.bytes()).is_err() {
            eprintln!("video: ffmpeg stopped");
            break;
        }
        taken.store(since.elapsed().as_millis() as u64, Ordering::Relaxed);
        hub.tv_at.store(crate::hub::unix(), Ordering::Relaxed);
        frames += 1;
        let (wait, late) = wait_for(&mut begun, frames, Instant::now());
        let_go += late;
        std::thread::sleep(wait);
        if frames.is_multiple_of(u64::from(RATE)) {
            words.call = hub.call();
            words.table = hub.table.read().map(|table| table.clone()).unwrap_or_default();
            // The code leads to what is on the screen, and stays long enough to be caught by a camera.
            let shown = shown(&reel.line, &words);
            let new = shown != thing && turned.elapsed() >= HELD;
            if new {
                (thing, turned) = (shown, Instant::now());
            }
            if new || frames.is_multiple_of(GUIDED) {
                guide(&mut words, &thing, invite);
            }
            if !hub.tv_wanted() {
                break;
            }
            platforms.tend(&hub.targets.read().map(|targets| targets.clone()).unwrap_or_default());
        }
        if frames.is_multiple_of(u64::from(RATE) * 60) && !let_go.is_zero() {
            eprintln!("video: {:.1} s too slow in the last minute, let go", let_go.as_secs_f64());
            let_go = Duration::ZERO;
        }
    }
    // Said before the pipe is shut, or the watcher might take the end for a stall.
    encoder.over.store(true, Ordering::Relaxed);
    platforms.stop();
    drop(pipe);
    drop(to_sound);
    if let Ok(ear) = ear {
        let _ = ear.shutdown(Shutdown::Both);
    }
    drop(encoder);
    let _ = singer.join();
    let _ = watcher.join();
}

/// The other world's picture, into its window.
fn paste(frame: &mut Frame, pane: &Frame) {
    let (left, top, w, h) = hud::WINDOW;
    for y in 0..h {
        frame.px[(top + y) * SIZE.0 + left..(top + y) * SIZE.0 + left + w].copy_from_slice(&pane.px[y * w..(y + 1) * w]);
    }
}

/// Whether a view is much the one before it: the camera went, and did not leap.
fn near(before: View, now: View) -> bool {
    let (went, nearer) = ((now.left - before.left).abs().max((now.top - before.top).abs()) * now.k, now.k / before.k);
    went < SIZE.0 as f32 / 4.0 && (0.8..1.25).contains(&nearer)
}

/// Makes video for as long as the server runs, whenever it is wanted. Returns only when the pictures or the font
/// for it cannot be read.
pub fn run(hub: &Arc<Hub>, data: &Path, game: &Path, invite: &dyn Fn(&str) -> String) {
    let hls: PathBuf = data.join("hls");
    // Pieces left by an earlier run of the server are not this one's video.
    let _ = std::fs::remove_dir_all(&hls);
    let (art, mut pen, mut kit) = match (art::load(game), art::page_pen(), art::kit()) {
        (Ok(art), Ok(pen), Ok(kit)) => (art, pen, kit),
        (Err(e), ..) | (_, Err(e), _) | (.., Err(e)) => {
            eprintln!("video: {e}");
            return;
        }
    };
    let private = takes_presets();
    if !private {
        eprintln!("video: the ffmpeg here takes a stream's key only on its command line, where other programs on this machine can read it");
    }
    let mut wait = AGAIN.0 / 2;
    loop {
        if !hub.tv_wanted() {
            hub.tv_on.store(0, Ordering::Relaxed);
            std::thread::sleep(Duration::from_secs(1));
            continue;
        }
        let began = Instant::now();
        show(hub, &hls, &art, (&mut pen, &mut kit), invite, private);
        hub.tv_on.store(0, Ordering::Relaxed);
        // A player that comes now must be told to wait, not handed the list of a video that has ended.
        let _ = std::fs::remove_dir_all(&hls);
        println!("video: off");
        // An encoder that will not stay up is started less and less often, up to once a minute.
        wait = if began.elapsed() > STEADY { AGAIN.0 } else { (wait * 2).min(AGAIN.1) };
        std::thread::sleep(wait);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hub::Stretch;
    use island_core::feed::{Beat, Shot};
    use std::collections::HashMap;

    /// Goes on second by second for so long, and tells at which seconds the worlds changed places.
    fn turns(turn: &mut Turn, seconds: u32, island: (bool, bool), lagoon: (bool, bool)) -> Vec<u32> {
        (1..=seconds).filter(|_| turn.pass(1.0, island, lagoon)).collect()
    }

    #[test]
    fn the_worlds_take_turns_and_the_island_calls_when_it_must() {
        let (calm, calls, away) = ((false, false), (true, false), (false, true));
        let mut turn = Turn::default();
        assert!(turns(&mut turn, 600, calm, (false, true)).is_empty(), "with no lagoon there is the island alone");
        turn = Turn::default();
        assert_eq!(turns(&mut turn, 200, calm, (true, false)), [70, 125, 195]);
        turn = Turn::default();
        assert_eq!(turns(&mut turn, 160, calm, (true, true)), [40, 120, 160], "sooner and longer while things happen below");
        turn = Turn::default();
        assert!(turns(&mut turn, 300, calls, (true, true)).is_empty(), "a chase is seen to its end");
        turn = Turn { deep: true, held: 2.0 };
        assert_eq!(turns(&mut turn, 10, calls, (true, true)), [4], "and is gone to from below, after a breath");
        turn = Turn::default();
        assert_eq!(turns(&mut turn, 5, away, (true, false)), [1], "while the island is renewed the lagoon has the screen");
        turn = Turn { deep: true, held: 9.0 };
        assert_eq!(turns(&mut turn, 5, calm, (false, false)), [1], "and the island when the lagoon is");
    }

    /// The code on the video leads to what is on it, by words a link is read by; never to the bare front page.
    #[test]
    fn the_code_leads_to_what_is_shown() {
        let (mut line, mut words) = (Timeline::default(), Words::default());
        let leads = |line: &Timeline, words: &Words| {
            let thing = shown(line, words);
            assert_eq!(crate::link::read(&format!("tv-{thing}")).unwrap().thing, Some(thing.clone()));
            thing
        };
        assert_eq!(leads(&line, &words), "shop");
        (line.number, line.follow) = (3, Some(41));
        assert_eq!(leads(&line, &words), "a_3_41");
        words.table = vec![island_draw::kit::Face { name: "Дождь".to_owned(), icon: "rain".to_owned(), good: true, rank: 0, price: 25, kind: None }];
        words.fan();
        assert_eq!(leads(&line, &words), "p_rain");
        line.bout = Some(island_core::feed::Bout::default());
        assert_eq!(leads(&line, &words), "bout");
    }

    #[test]
    fn a_camera_that_goes_is_near_and_one_that_leaps_is_not() {
        let view = |x: f32, zoom: f32| View::of(island_core::Vec2::new(x, 0.0), zoom, SIZE.0, SIZE.1);
        assert!(near(view(0.0, 1.0), view(20.0, 1.02)));
        assert!(!near(view(0.0, 1.0), view(1500.0, 1.0)), "to another place");
        assert!(!near(view(0.0, 1.0), view(0.0, 0.34)), "far back over the same one");
    }

    #[test]
    fn what_ffmpeg_says_goes_to_the_log_without_a_stream_key() {
        // As ffmpeg 8.1 said it of a platform that did not answer.
        let target = "rtmp://127.0.0.1:19361/live2/SECRETKEY-abcd".to_owned();
        let said = hush("[out#0/flv @ 0x74b0c14480] Error opening output rtmp://127.0.0.1:19361/live2/SECRETKEY-abcd: Operation timed out", std::slice::from_ref(&target));
        assert_eq!(said, "[out#0/flv @ 0x74b0c14480] Error opening output rtmp://127.0.0.1:19361/… Operation timed out");
        assert_eq!(hush("Error opening output file rtmp://127.0.0.1:19361/live2/SECRETKEY-abcd.", std::slice::from_ref(&target)), "Error opening output file rtmp://127.0.0.1:19361/…");
        // The key apart from its address, and the service's name, which is no secret, left alone.
        assert_eq!(hush("[rtmp @ 0x1] live2: SECRETKEY-abcd refused", std::slice::from_ref(&target)), "[rtmp @ 0x1] live2: … refused");
        // A name and password, a key with a question after it, and an address that is not ours at all.
        let guarded = "rtmps://name:passw0rd@live.example:443/app/live_123_secretKEY?token=abcdef".to_owned();
        let line = format!("'{guarded}' sent us on to \"rtmp://other.example/app/THEIRKEY\" (passw0rd, token abcdef, live_123_secretKEY)");
        let said = hush(&line, std::slice::from_ref(&guarded));
        assert_eq!(said, "'rtmps://live.example:443/…' sent us on to \"rtmp://other.example/…\" (…, token …, …)");
        assert_eq!(bare(&target), "rtmp://127.0.0.1:19361/…");
        assert_eq!(hush("tcp://127.0.0.1:4000 refused", &[]), "tcp://127.0.0.1:4000 refused", "nothing to hide in a bare place");
    }

    #[test]
    fn the_encoder_is_told_no_address_and_no_ffmpeg_the_servers_secrets() {
        let args = |command: &Command| command.get_args().map(|arg| arg.to_string_lossy().into_owned()).collect::<Vec<_>>();
        let made = args(&encoder(Path::new("/data/hls"), 4000));
        assert!(!made.iter().any(|arg| arg.contains("rtmp")), "the encoder knows no platform: {made:?}");
        // The sound is its first input, and the pieces are numbered from the clock.
        let first = made.iter().position(|arg| arg == "-i").expect("an input");
        assert_eq!(made[first + 1], "tcp://127.0.0.1:4000");
        assert!(made.windows(2).any(|pair| pair == ["-hls_start_number_source", "epoch"]));
        assert_eq!(made.last().map(String::as_str), Some("/data/hls/live.m3u8"));
        // A sender's command says where its platform is and no more; the service and the key go in the file.
        let target = "rtmp://a.example/live2/SECRETKEY-abcd";
        let (command, file) = sender(Path::new("/data/hls"), target, true);
        let made = args(&command);
        assert!(!made.iter().any(|arg| arg.contains("SECRETKEY") || arg.contains("live2")), "{made:?}");
        assert_eq!(made[made.len() - 3..], ["-fpre", "/dev/stdin", "rtmp://a.example"]);
        assert_eq!(file.as_deref(), Some("rtmp_app=live2\nrtmp_playpath=SECRETKEY-abcd\n"));
        // With an ffmpeg that cannot read it so, or an address that does not come apart, it is told whole.
        for (target, private) in [(target, false), ("rtmp://name:word@a.example/live2/SECRETKEY-abcd", true)] {
            let (command, file) = sender(Path::new("/data/hls"), target, private);
            assert_eq!((args(&command).last().map(String::as_str), file), (Some(target), None));
        }
        // What a child is given of the environment: where programs are, and nothing else, while the test
        // itself has more.
        let out = clean("env").output().expect("env");
        let given = String::from_utf8_lossy(&out.stdout);
        assert!(!given.is_empty() && given.lines().all(|line| line.starts_with("PATH=")), "{given}");
        assert!(std::env::vars_os().count() > 1);
    }

    #[test]
    fn an_address_comes_apart_as_ffmpeg_takes_it_apart() {
        let parts = |target: &str| apart(target).map(|(place, service, key)| format!("{place} {service} {key}"));
        assert_eq!(parts("rtmp://a.rtmp.youtube.com/live2/abcd-efgh-ijkl").as_deref(), Some("rtmp://a.rtmp.youtube.com live2 abcd-efgh-ijkl"));
        assert_eq!(parts("rtmps://live.twitch.tv:443/app/live_1_k?bandwidthtest=true&x=1").as_deref(), Some("rtmps://live.twitch.tv:443 app live_1_k?bandwidthtest=true&x=1"));
        // A third part makes the service's name two parts long, unless a colon stands before it.
        assert_eq!(parts("rtmp://h/app/instance/key").as_deref(), Some("rtmp://h app/instance key"));
        assert_eq!(parts("rtmp://h/app/mp4:dir/key").as_deref(), Some("rtmp://h app mp4:dir/key"));
        assert_eq!(parts("rtmp://h/app/key?sign=ab/cd").as_deref(), Some("rtmp://h app/key?sign=ab cd"));
        // A name that ends as a file's.
        assert_eq!(parts("rtmp://h/live/key.flv").as_deref(), Some("rtmp://h live key"));
        assert_eq!(parts("rtmp://h/live/clip.mp4").as_deref(), Some("rtmp://h live mp4:clip.mp4"));
        // Not taken apart: no key, a name and password, a line's end inside, ffmpeg's two old kinds.
        for whole in ["rtmp://h/app", "rtmp://h/app/", "rtmp://h", "rtmp://n:p@h/app/key", "rtmp://h/app/k\rey", "rtmp://h/ondemand/key", "rtmp://h/app?slist=key", "h/app/key"] {
            assert_eq!(apart(whole), None, "{whole}");
        }
    }

    #[test]
    fn a_senders_progress_is_read() {
        assert_eq!(sent("total_size=39278"), Some(39278));
        assert_eq!(sent("total_size=N/A"), None);
        assert_eq!(sent("out_time_us=2017044"), None);
    }

    #[test]
    fn an_encoder_that_takes_no_frame_is_stopped() {
        // Something that never reads what it is given, as a hung ffmpeg does not.
        let mut child = Command::new("sleep").arg("30").stdin(Stdio::piped()).spawn().expect("sleep");
        let mut pipe = child.stdin.take().expect("its input");
        let child = Arc::new(Mutex::new(child));
        let (taken, over, since) = (Arc::new(AtomicU64::new(0)), Arc::new(AtomicBool::new(false)), Instant::now());
        let watcher = watch(child.clone(), since, taken, over, Duration::from_millis(300)).expect("a thread");
        // The pipe fills, and the write waits; only the watcher can end it.
        let written = (0..10_000).try_for_each(|_| pipe.write_all(&[0; 65_536]));
        assert!(written.is_err(), "the write failed when the child was stopped");
        assert!(since.elapsed() < Duration::from_secs(10), "{:?}", since.elapsed());
        watcher.join().expect("the watcher");
        let status = child.lock().expect("the child").wait().expect("its end");
        assert!(!status.success());
    }

    #[test]
    fn a_frame_far_too_late_is_let_go_and_not_made_up() {
        let start = Instant::now();
        let mut begun = start;
        let second = u64::from(RATE);
        // On time: a second's worth of frames is due a second in.
        assert_eq!(wait_for(&mut begun, second, start + Duration::from_millis(900)), (Duration::from_millis(100), Duration::ZERO));
        // A little late is made up: no wait, nothing let go.
        assert_eq!(wait_for(&mut begun, second, start + Duration::from_millis(1300)), (Duration::ZERO, Duration::ZERO));
        assert_eq!(begun, start);
        // A minute's stall: the minute is let go.
        let after = start + Duration::from_secs(61);
        assert_eq!(wait_for(&mut begun, second, after), (Duration::ZERO, Duration::from_secs(60)));
        // And the next frame waits its own time, where before the minute of frames missed would have been drawn
        // and encoded without a pause.
        let (wait, late) = wait_for(&mut begun, second + 1, after + Duration::from_millis(3));
        let whole = Duration::from_secs_f64(1.0 / f64::from(RATE));
        assert!(wait > whole - Duration::from_millis(5) && wait < whole && late.is_zero(), "{wait:?}");
    }

    fn stretch(n: u64, number: u32) -> Stretch {
        let shot = |at: f32| Shot { at, x: n as f32 * 10.0 + at, y: 0.0, zoom: 1.0, cut: false };
        let beat = Beat {
            n,
            long: 2.0,
            seed: 5,
            number,
            shots: vec![shot(0.0), shot(1.0)],
            said: vec![Said::News { at: 0.5, text: format!("news {n}"), tone: "good".into(), ring: 2, log: false, place: None, who: 0, n: 0 }, Said::Caption { at: 0.6, text: format!("caption {n}"), seconds: 4.0 }],
            flashes: vec![(0.7, 0.0, 0.0)],
            ..Beat::default()
        };
        Stretch { n, beat, patches: Vec::new(), beat_json: Vec::new(), patch_json: HashMap::new() }
    }

    #[test]
    fn video_begins_at_the_newest_of_the_feed_and_not_two_minutes_back() {
        let hub = Hub::new(std::sync::mpsc::channel().0);
        for n in 1..=crate::hub::KEPT as u64 {
            hub.push(stretch(n, 1));
        }
        let mut reel = Reel::new(&hub);
        let caption = reel.take(&hub);
        // Six seconds are laid, and the picture stands three behind their end: no two minutes to hurry through.
        assert_eq!((reel.line.laid, reel.head, reel.seen), (6.0, 3.0, 60));
        assert_eq!(caption, Some(("caption 59".to_owned(), 4.0)), "what the camera was on, and none of the old news");
        let (said, blows) = reel.line.advance(reel.head);
        assert!(said.is_empty() && blows.is_empty(), "the past is not replayed");
        // From there it goes at the world's own pace, not hurrying, and the news comes in its time.
        let mut said = Vec::new();
        for _ in 0..30 {
            reel.roll(1.0 / 30.0);
            said.extend(reel.line.advance(reel.head).0);
        }
        assert!(reel.head > 3.9 && reel.head < 4.0 && said.is_empty(), "a second on: {}", reel.head);
        hub.push(stretch(61, 1));
        assert_eq!(reel.take(&hub), None);
        assert_eq!((reel.line.laid, reel.seen), (8.0, 61));
        for _ in 0..30 {
            reel.roll(1.0 / 30.0);
            said.extend(reel.line.advance(reel.head).0);
        }
        assert!(reel.head > 4.9 && reel.head < 5.2, "two seconds on: {}", reel.head);
        assert_eq!(said.len(), 2, "the news and the caption of the stretch now showing: {said:?}");
        // Another world begins its timeline again.
        hub.push(stretch(62, 2));
        reel.take(&hub);
        assert_eq!((reel.line.laid, reel.head), (2.0, 0.0));
        // With nothing made yet there is nothing to show, and the first stretch is shown from its start.
        let empty = Hub::new(std::sync::mpsc::channel().0);
        let mut reel = Reel::new(&empty);
        assert_eq!((reel.take(&empty), reel.line.looks.len()), (None, 0));
        empty.push(stretch(1, 1));
        reel.take(&empty);
        assert_eq!((reel.line.laid, reel.head), (2.0, 0.0));
    }

    #[test]
    fn while_the_feed_is_away_the_last_of_the_world_stays_and_viewers_are_told() {
        let hub = Hub::new(std::sync::mpsc::channel().0);
        for n in 1..=5 {
            hub.push(stretch(n, 1));
        }
        let mut reel = Reel::new(&hub);
        reel.take(&hub);
        let came = Instant::now();
        assert!(!reel.away(came + Duration::from_secs(5)), "a stretch a little late is no news");
        assert!(reel.away(came + Duration::from_secs(7)));
        // Nothing comes for twenty seconds: the picture comes to the end of what there is and stands there.
        for _ in 0..RATE * 20 {
            reel.take(&hub);
            reel.roll(1.0 / f64::from(RATE));
            reel.line.advance(reel.head);
        }
        assert_eq!(reel.head, reel.line.laid - 0.01);
        let held = reel.line.camera(reel.head).expect("the last of the world");
        // The world's server is back, its numbers further on: the picture goes on from where it stood, by a cut
        // and not a flight across the land.
        let head = reel.head;
        hub.push(stretch(20, 1));
        assert_eq!(reel.take(&hub), None);
        assert!(!reel.away(Instant::now()) && reel.head == head);
        reel.roll(1.0 / f64::from(RATE));
        assert!(reel.head > head);
        let (first, before) = (reel.line.looks.iter().find(|look| look.n == 20).expect("its first look"), reel.line.camera(reel.head).expect("a camera"));
        assert!(first.shot.cut && before != held, "{before:?}");
        assert!((before.0.x - first.shot.x).abs() < 1.0, "in the new place at once: {before:?}");
        // A feed that comes back with much to tell is not hurried through.
        for n in 21..=40 {
            hub.push(stretch(n, 1));
        }
        assert_eq!(reel.take(&hub), Some(("caption 39".to_owned(), 4.0)));
        assert_eq!(reel.head, reel.line.laid - BEHIND);
        // With no feed at all since the video began, viewers are told too.
        let empty = Hub::new(std::sync::mpsc::channel().0);
        let mut reel = Reel::new(&empty);
        reel.take(&empty);
        assert!(reel.away(Instant::now() + Duration::from_secs(5)) && reel.line.camera(reel.head).is_none());
    }

    #[test]
    fn a_platform_that_keeps_failing_is_tried_less_often_and_told_of_less() {
        let mut platform = Platform::new("rtmp://a.example/live2/SECRETKEY-abcd");
        assert!(platform.again <= Instant::now() && platform.told(), "the first start is at once");
        let waits: Vec<u64> = (0..7).map(|_| (platform.retry("stopped", Duration::from_secs(1)), platform.wait.as_secs()).1).collect();
        assert_eq!(waits, [2, 4, 8, 16, 32, 60, 60]);
        assert!(platform.again > Instant::now() + Duration::from_secs(50));
        assert!((platform.failed, platform.told()) == (7, false), "after the first five in a row it is not told each time");
        platform.failed = TOLD.1;
        assert!(platform.told(), "but now and again");
        // One that had run a good while and stopped is a new trouble: tried at once, and told.
        platform.retry("stopped", STEADY * 2);
        assert_eq!((platform.wait, platform.failed, platform.told()), (AGAIN.0, 0, true));
    }

    #[test]
    fn a_sender_that_never_begins_to_send_is_started_again() {
        // A stand-in that runs and says nothing of any progress, as ffmpeg does while a platform keeps it waiting
        // to begin; it was started `ran` seconds ago, and `moved` is when its count of bytes last grew.
        let clock = Instant::now().checked_sub(Duration::from_secs(100)).expect("a machine up for a while");
        let tended = |ran: u64, moved: u64| {
            let mut platform = Platform::new("rtmp://a.example/live2/SECRETKEY-abcd");
            let child = Command::new("sleep").arg("30").spawn().expect("sleep");
            platform.failed = 2;
            platform.running = Some((child, clock + Duration::from_secs(100 - ran), Arc::new(AtomicU64::new(moved))));
            platform.tend(Path::new("/nowhere"), clock, true);
            (platform.running.is_some(), platform.failed)
        };
        assert_eq!(tended(20, 0), (true, 2), "it is given time to come to the platform");
        assert_eq!(tended(46, 0), (false, 3), "and no longer than that");
        assert_eq!(tended(61, 99_000), (true, 0), "one that has sent for a minute holds again");
        assert!(!tended(61, 60_000).0, "one that fell silent does not");
    }

    /// What ffmpeg itself makes of an address: the service's name and the stream's, as it says them at its most
    /// talkative once a listener has shaken its hand. `more` goes before the address, `file` to its input.
    fn as_ffmpeg_takes_it(more: &[&str], address: impl Fn(u16) -> String, file: &str) -> Option<(String, String)> {
        let (door, port) = sound_door().expect("a door");
        let shaker = std::thread::spawn(move || {
            let Some(mut caller) = let_in(&door) else { return };
            let (mut hello, mut back) = ([0_u8; 1537], [0_u8; 1536]);
            if caller.read_exact(&mut hello).is_ok() {
                let _ = caller.write_all(&[3]).and_then(|()| caller.write_all(&[0; 1536])).and_then(|()| caller.write_all(&hello[1..]));
                let _ = caller.read_exact(&mut back);
                let _ = caller.read(&mut back);
            }
        });
        let mut child = clean("ffmpeg")
            .args(["-nostdin", "-loglevel", "debug", "-f", "lavfi", "-i", "anullsrc", "-t", "0.1", "-c:a", "aac", "-f", "flv", "-rw_timeout", "3000000"])
            .args(more)
            .arg(address(port))
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .expect("ffmpeg");
        let _ = child.stdin.take().expect("its input").write_all(file.as_bytes());
        let out = child.wait_with_output().expect("its end");
        shaker.join().expect("the listener");
        let said = String::from_utf8_lossy(&out.stderr);
        let (_, parts) = said.lines().find(|line| line.contains("Proto = "))?.split_once(", app = ")?;
        parts.split_once(", fname = ").map(|(service, key)| (service.to_owned(), key.trim_end().to_owned()))
    }

    /// The encoder and a sender as they are started here, against the ffmpeg of this machine: frames go in,
    /// pieces come out numbered from the clock, and a sender carries them to a listener standing for a
    /// platform, its progress read and the stream named by the right key; the platform then drops the stream,
    /// and is sent to again when it is back. And where this ffmpeg can be handed a key through its input, each
    /// shape of address is taken apart by it and by us alike. It starts some twenty ffmpegs, most for a moment,
    /// and encodes for half a minute, so it is run by hand:
    /// `cargo test --release -p island-cast -- --ignored --nocapture`.
    #[test]
    #[ignore = "needs ffmpeg and most of a minute"]
    fn the_encoder_and_a_sender_work_with_the_ffmpeg_here_and_a_platform_that_drops_is_sent_to_again() {
        let version = clean("ffmpeg").arg("-version").output().expect("ffmpeg");
        let private = takes_presets();
        println!("{}; a key through its input: {private}", String::from_utf8_lossy(&version.stdout).lines().next().unwrap_or_default());
        if private {
            for shape in ["live2/abcd-efgh-ijkl", "app/live_1_k?bandwidthtest=true&x=1", "app/instance/key", "app/mp4:dir/key", "app/key?sign=ab/cd", "live/key.flv", "live/clip.mp4"] {
                let whole = as_ffmpeg_takes_it(&[], |port| format!("rtmp://127.0.0.1:{port}/{shape}"), "");
                let (_, service, key) = apart(&format!("rtmp://127.0.0.1/{shape}")).expect("it comes apart");
                let handed = as_ffmpeg_takes_it(&["-fpre", "/dev/stdin"], |port| format!("rtmp://127.0.0.1:{port}"), &format!("rtmp_app={service}\nrtmp_playpath={key}\n"));
                assert_eq!(whole, Some((service, key)), "{shape}: ffmpeg takes it apart as we do");
                assert_eq!(handed, whole, "{shape}: and handed the parts, it sends to the same");
            }
        }
        let dir = std::env::temp_dir().join(format!("island-video-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let hls = dir.join("hls");
        std::fs::create_dir_all(&hls).expect("a folder");
        let (door, port) = sound_door().expect("a door");
        let mut making = encoder(&hls, port).spawn().expect("ffmpeg");
        relate(making.stderr.take().expect("its words"), "encoder".to_owned(), Vec::new(), SAID).expect("a thread");
        let (mut pipe, mut sound) = (making.stdin.take().expect("its input"), let_in(&door).expect("ffmpeg came for the sound"));
        let over = Arc::new(AtomicBool::new(false));
        let feeder = std::thread::spawn({
            let over = over.clone();
            move || {
                let (frame, quiet) = (vec![90_u8; SIZE.0 * SIZE.1 * 4], pcm(&vec![0.0; SAMPLES * 2]));
                for _ in 0..LEAD {
                    let _ = sound.write_all(&quiet);
                }
                let (mut begun, mut frames) = (Instant::now(), 0);
                while !over.load(Ordering::Relaxed) && sound.write_all(&quiet).is_ok() && pipe.write_all(&frame).is_ok() {
                    frames += 1;
                    std::thread::sleep(wait_for(&mut begun, frames, Instant::now()).0);
                }
            }
        });
        // A listener in the platform's place, on a port that was free a moment ago: it takes so many seconds of
        // the stream it `expects` into a file and hangs up, and says so when the stream is named otherwise.
        let free = TcpListener::bind(("127.0.0.1", 0)).and_then(|l| l.local_addr()).expect("a port").port();
        let target = format!("rtmp://127.0.0.1:{free}/live2/SECRETKEY-abcd");
        let mut platforms = Platforms { hls: hls.clone(), clock: Instant::now(), private, all: Vec::new() };
        let mut heard = |expects: &str, seconds: &str, into: &Path| {
            let mut listener = clean("ffmpeg")
                .args(["-loglevel", "warning", "-listen", "1", "-timeout", "60", "-i", expects, "-c", "copy", "-t", seconds, "-f", "flv"])
                .arg(into)
                .stderr(Stdio::piped())
                .spawn()
                .expect("a listener");
            let (began, mut ended) = (Instant::now(), None);
            while ended.is_none() && began.elapsed() < Duration::from_secs(90) {
                platforms.tend(std::slice::from_ref(&target));
                std::thread::sleep(Duration::from_millis(500));
                ended = listener.try_wait().expect("the listener");
            }
            let moved = platforms.all.first().and_then(|p| p.running.as_ref()).map_or(0, |(.., moved)| moved.load(Ordering::Relaxed));
            let _ = listener.kill();
            let said = listener.wait_with_output().map(|out| String::from_utf8_lossy(&out.stderr).into_owned()).unwrap_or_default();
            (ended.is_some_and(|status| status.success()), std::fs::metadata(into).map_or(0, |m| m.len()), moved, said)
        };
        let first = heard(&target, "8", &dir.join("first.flv"));
        let list = std::fs::read_to_string(hls.join("live.m3u8")).unwrap_or_default();
        let again = heard(&format!("rtmp://127.0.0.1:{free}/live2/ANOTHERKEY"), "4", &dir.join("again.flv"));
        over.store(true, Ordering::Relaxed);
        platforms.stop();
        let _ = making.kill();
        let _ = (making.wait(), feeder.join());
        let _ = std::fs::remove_dir_all(&dir);
        let numbered = list.lines().filter(|line| line.ends_with(".ts")).filter_map(|line| line.trim_start_matches('s').trim_end_matches(".ts").parse::<u64>().ok()).collect::<Vec<_>>();
        assert!(!numbered.is_empty() && numbered.iter().all(|n| *n > 1_700_000_000), "pieces numbered from the clock: {list}");
        assert!(first.0 && first.1 > 20_000, "the platform had its eight seconds and kept them: {first:?}");
        assert!(first.2 > 0, "the sender's progress was read");
        assert!(!first.3.contains("Unexpected stream") && !first.3.contains("match up"), "under the service and the key it expected: {}", first.3);
        assert!(again.0 && again.1 > 10_000, "and when it had dropped the stream and come back, it was sent to again: {again:?}");
        assert!(again.3.contains("Unexpected stream SECRETKEY-abcd"), "a listener that expects another key says which it was given: {}", again.3);
    }
}
