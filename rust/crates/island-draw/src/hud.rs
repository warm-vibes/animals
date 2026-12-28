//! The words on video, for viewers who watch on a platform and cannot tap: each kind's number, the world's mood,
//! the season, the news, what the camera shows, and where to take part.

use crate::frame::{Frame, Picture};
use crate::scene::{Art, Label};
use crate::text::Pen;
use crate::timeline::Timeline;
use island_core::feed::{Bout, OMEN, OUTCOME, STRUGGLE};
use island_core::Kind;

const SEASONS: [&str; 4] = ["Весна", "Лето", "Осень", "Зима"];

/// What stands over the picture just now.
#[derive(Debug, Default)]
pub struct Words {
    /// The news, its tone, and the seconds it has left.
    pub news: Option<(String, String, f32)>,
    pub caption: Option<(String, f32)>,
    /// Where viewers go to take part, and that address as a square code.
    pub invite: String,
    pub code: Option<Picture>,
    /// What to do there, and how to take part from a platform's chat: the server's `/call`.
    pub call: Vec<String>,
}

impl Words {
    pub fn pass(&mut self, seconds: f32) {
        self.news = self.news.take().map(|(text, tone, left)| (text, tone, left - seconds)).filter(|n| n.2 > 0.0);
        self.caption = self.caption.take().map(|(text, left)| (text, left - seconds)).filter(|c| c.1 > 0.0);
    }
}

/// Words broken into lines that are no wider than this.
fn lines(pen: &mut Pen, text: &str, tall: u32, wide: f32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split(' ') {
        match lines.last_mut() {
            Some(line) if pen.width(&format!("{line} {word}"), tall) <= wide => *line = format!("{line} {word}"),
            _ => lines.push(word.to_owned()),
        }
    }
    lines
}

/// The end of a world: all goes dark, and it is said who did it.
fn mourning(frame: &mut Frame, title: &str, pen: &mut Pen, s: f32) {
    let (w, h) = (frame.w as i32, frame.h as i32);
    frame.rect(0, 0, w, h, [10, 6, 10, 175]);
    let (first, rest) = title.split_once(". ").unwrap_or((title, ""));
    let size = |v: f32| (v * s) as u32;
    pen.middle(frame, &first.to_uppercase(), w as f32 / 2.0, h as f32 * 0.42, size(76.0), [255, 120, 90, 255], 4);
    let told = lines(pen, rest, size(36.0), w as f32 * 0.86);
    for (n, line) in told.iter().enumerate() {
        pen.middle(frame, line, w as f32 / 2.0, h as f32 * 0.42 + (64.0 + 46.0 * n as f32) * s, size(36.0), [255, 236, 200, 255], 3);
    }
}

/// Words in the middle, as large as they may be and still inside the frame.
fn fitted(frame: &mut Frame, text: &str, y: f32, tall: f32, ink: [u8; 4], pen: &mut Pen, s: f32) {
    let mut size = (tall * s) as u32;
    while size > (18.0 * s) as u32 && pen.width(text, size) > frame.w as f32 - 48.0 * s {
        size -= 2;
    }
    let (wide, w) = (pen.width(text, size), frame.w as f32);
    frame.rect(((w - wide) / 2.0 - 14.0 * s) as i32, (y - size as f32) as i32, (wide + 28.0 * s) as i32, (size as f32 * 1.35) as i32, [20, 14, 10, 185]);
    pen.middle(frame, text, w / 2.0, y, size, ink, 2);
}

fn clock(seconds: f32) -> String {
    let left = seconds.ceil().max(0.0) as u32;
    format!("{}:{:02}", left / 60, left % 60)
}

/// A bout, over all else that is told: who it is about, the rope with its two sides, the clock, and how it came out.
/// It keeps to the upper third: its hero is in the middle of the picture.
fn bout(frame: &mut Frame, bout: &Bout, art: &Art, pen: &mut Pen, s: f32) {
    const GOOD: [u8; 4] = [120, 240, 150, 255];
    const ILL: [u8; 4] = [255, 140, 100, 255];
    let w = frame.w as f32;
    let (wide, px) = ((860.0 * s).min(w - 32.0 * s), |v: f32| (v * s) as i32);
    let left = (w - wide) / 2.0;
    let size = |v: f32| (v * s) as u32;
    let last = bout.phase == STRUGGLE && bout.left <= 10.0;
    let ground = if last { [92, 14, 8, 225] } else { [20, 14, 10, 215] };
    frame.rect(left as i32, px(10.0), wide as i32, px(146.0), ground);
    if let Some(picture) = art.animals.get(usize::from(bout.kind)) {
        frame.draw(picture, [0, 0, 32, 32], [left + 10.0 * s, 4.0 * s, 72.0 * s, 72.0 * s], 255);
    }
    pen.write(frame, &bout.name, left + 90.0 * s, 56.0 * s, size(38.0), [255, 236, 170, 255]);
    let time = if bout.phase == OUTCOME { String::new() } else { clock(bout.left) };
    let long = pen.width(&time, size(44.0));
    pen.write(frame, &time, left + wide - long - 18.0 * s, 58.0 * s, size(44.0), if last { [255, 214, 96, 255] } else { [255; 4] });
    // The rope.
    let (from, span, top, tall) = (left + 16.0 * s, wide - 32.0 * s, px(74.0), px(32.0));
    let knot = match (bout.phase, bout.lives) {
        (OUTCOME, true) => 1.0,
        (OUTCOME, false) => 0.0,
        _ => f32::from(bout.odds) / 100.0,
    };
    frame.rect(from as i32 - 3, top - 3, span as i32 + 6, tall + 6, [12, 8, 6, 255]);
    frame.rect(from as i32, top, span as i32, tall, [226, 66, 36, 255]);
    frame.rect(from as i32, top, (span * knot) as i32, tall, [62, 196, 106, 255]);
    let strand = px(18.0).max(4);
    for n in 0..(span as i32 / strand) {
        frame.rect(from as i32 + n * strand, top, px(4.0).max(1), tall, [0, 0, 0, 40]);
    }
    let at = (from + span * knot) as i32;
    frame.rect(at - px(8.0), top - px(8.0), px(16.0), tall + px(16.0), [12, 8, 6, 255]);
    frame.rect(at - px(5.0), top - px(5.0), px(10.0), tall + px(10.0), [255, 244, 214, 255]);
    let odds = bout.odds;
    let (good, ill) = if bout.phase == OMEN { (format!("ВЫЖИВЕТ {odds}%"), format!("{}% ПОГИБНЕТ", 100 - odds)) } else { (format!("СПАСИ {odds}%"), format!("{}% СОЖГИ", 100 - odds)) };
    pen.write(frame, &good, from, 144.0 * s, size(30.0), GOOD);
    let long = pen.width(&ill, size(30.0));
    pen.write(frame, &ill, from + span - long, 144.0 * s, size(30.0), ILL);
    match bout.phase {
        OUTCOME => {
            fitted(frame, &bout.title.to_uppercase(), 206.0 * s, 42.0, if bout.lives { GOOD } else { ILL }, pen, s);
            fitted(frame, &format!("Решающая рука: {}", bout.decided), 240.0 * s, 26.0, [255, 226, 150, 255], pen, s);
            if !bout.right.is_empty() {
                fitted(frame, &format!("Угадали: {}", bout.right), 272.0 * s, 22.0, [255; 4], pen, s);
            }
        }
        STRUGGLE => match &bout.push {
            Some((who, true)) => fitted(frame, &format!("{who} спасает"), 194.0 * s, 28.0, GOOD, pen, s),
            Some((who, false)) => fitted(frame, &format!("{who} жжёт"), 194.0 * s, 28.0, ILL, pen, s),
            None => fitted(frame, &format!("{} против: {}", bout.threat, bout.name), 194.0 * s, 28.0, [255; 4], pen, s),
        },
        _ => fitted(frame, &bout.line, 194.0 * s, 30.0, [255; 4], pen, s),
    }
}

/// The kinds and their numbers, how the world fares, when the next bout is, and the news when there are any.
fn numbers(frame: &mut Frame, line: &Timeline, art: &Art, words: &Words, pen: &mut Pen, s: f32) {
    let w = frame.w as i32;
    let px = |v: f32| (v * s) as i32;
    let size = |v: f32| (v * s) as u32;
    // The kinds and their numbers, a row at the top.
    let slot = px(118.0);
    let row = slot * 5;
    let left = (w - row) / 2;
    frame.rect(left - px(10.0), px(12.0), row + px(20.0), px(56.0), [20, 16, 10, 190]);
    for kind in Kind::ALL {
        let x = left + slot * kind.index() as i32;
        let side = 44.0 * s;
        frame.draw(&art.animals[kind.index()], [0, 0, 32, 32], [x as f32, 18.0 * s, side, side], 255);
        let few = line.counts[kind.index()] < 6;
        let ink = if few { [255, 150, 130, 255] } else { [255; 4] };
        pen.write(frame, &line.counts[kind.index()].to_string(), x as f32 + 50.0 * s, 52.0 * s, size(28.0), ink);
    }
    // Harmony: a bar from hell's red to gold.
    let (bar, top) = (px(420.0), px(78.0));
    let from = (w - bar) / 2;
    frame.rect(from - 2, top - 2, bar + 4, px(14.0) + 4, [20, 16, 10, 200]);
    let share = (line.mood / 100.0).clamp(0.0, 1.0);
    let colour = if share > 0.8 {
        [250, 200, 70, 255]
    } else if share < 0.3 {
        [214, 60, 44, 255]
    } else {
        [110, 180, 80, 255]
    };
    frame.rect(from, top, (bar as f32 * share) as i32, px(14.0), colour);
    let state = match line.stage {
        1 => "ЗОЛОТОЙ ВЕК",
        2 => "АД",
        _ if line.mood <= 40.0 => "НА КРАЮ",
        _ => "гармония",
    };
    let season = SEASONS[usize::from(line.sky.season.min(3))];
    let mut about = format!("{state} {:.0}%  ·  {season}, год {}  ·  мир №{}", line.mood, line.sky.year, line.number);
    if let Some(breed) = line.breeds.first() {
        // The largest breed stands beside the counts where there is room for it.
        let longer = format!("{about}  ·  {breed}");
        if (pen.width(&longer, size(20.0)) as i32) < w - px(24.0) {
            about = longer;
        }
    }
    pen.middle(frame, &about, w as f32 / 2.0, top as f32 + 40.0 * s, size(20.0), [255; 4], 2);
    if let Some((text, tone, _)) = words.news.as_ref().filter(|_| line.title.is_empty()) {
        let (back, ink) = match tone.as_str() {
            "good" => ([226, 244, 200, 240], [28, 60, 20, 255]),
            "bad" | "loss" => ([70, 16, 12, 240], [255, 220, 200, 255]),
            "gold" | "evolve" | "wonder" => ([250, 206, 90, 245], [60, 36, 4, 255]),
            "hell" => ([120, 10, 6, 245], [255, 236, 190, 255]),
            _ => ([233, 216, 166, 240], [51, 33, 15, 255]),
        };
        // A line with a long name in it is written smaller until all of it is inside the frame.
        let mut tall = size(34.0);
        while tall > size(20.0) && pen.width(text, tall) as i32 + px(48.0) > w - px(24.0) {
            tall -= 2;
        }
        let wide = pen.width(text, tall) as i32 + px(48.0);
        frame.rect((w - wide) / 2, px(150.0), wide, px(58.0), back);
        pen.middle(frame, text, w as f32 / 2.0, 190.0 * s, tall, ink, 0);
    } else if line.title.is_empty() && line.next_bout > 0.0 {
        pen.middle(frame, &format!("Схватка через {}", clock(line.next_bout)), w as f32 / 2.0, 152.0 * s, size(26.0), [255, 214, 96, 255], 2);
    }
}

pub fn draw(frame: &mut Frame, line: &Timeline, art: &Art, words: &Words, labels: &[Label], pen: &mut Pen) {
    let (w, h) = (frame.w as i32, frame.h as i32);
    let s = (frame.w.min(frame.h) as f32 / 720.0).max(0.6);
    let px = |v: f32| (v * s) as i32;
    let size = |v: f32| (v * s) as u32;
    for label in labels {
        let colour = if label.ward.is_empty() { [255; 4] } else { [255, 214, 96, 255] };
        pen.middle(frame, &label.name, label.at.x, label.at.y - 4.0 * s, size(22.0), colour, 2);
        if !label.sign.is_empty() && label.ward.is_empty() {
            pen.middle(frame, label.sign, label.at.x, label.at.y - 28.0 * s, size(16.0), [255, 200, 170, 255], 2);
        }
        if !label.ward.is_empty() {
            pen.middle(frame, &label.ward, label.at.x, label.at.y - 30.0 * s, size(17.0), [255; 4], 2);
        }
    }
    if let Some(told) = line.bout.as_ref().filter(|_| line.title.is_empty()) {
        bout(frame, told, art, pen, s);
    } else {
        numbers(frame, line, art, words, pen, s);
    }
    if !line.title.is_empty() {
        mourning(frame, &line.title, pen, s);
    }
    // The lines at the foot, from the lowest: the address, the chat's words when a chat is read, the call to act.
    let chat = words.call.get(1).filter(|line| !line.is_empty());
    let rise = if chat.is_some() { 28.0 * s } else { 0.0 };
    if let Some((text, _)) = words.caption.as_ref().filter(|_| line.bout.is_none()) {
        pen.middle(frame, text, w as f32 / 2.0, h as f32 - 84.0 * s - rise, size(26.0), [255; 4], 2);
    }
    // Where to take part: the address, and its code for a phone's camera.
    if let Some(picture) = &words.code {
        let code = (picture.w as f32 * 4.0 * s) as i32;
        frame.rect(w - code - px(22.0), h - code - px(22.0), code + px(12.0), code + px(12.0), [255; 4]);
        frame.draw(picture, [0, 0, picture.w, picture.h], [(w - code - px(16.0)) as f32, (h - code - px(16.0)) as f32, code as f32, code as f32], 255);
        pen.middle(frame, "Наведи камеру", w as f32 - px(16.0) as f32 - code as f32 / 2.0, (h - code) as f32 - 30.0 * s, size(17.0), [255, 226, 150, 255], 2);
    }
    if let Some(line) = chat {
        pen.middle(frame, line, w as f32 / 2.0, h as f32 - 44.0 * s, size(19.0), [214, 196, 255, 255], 2);
    }
    if !words.invite.is_empty() {
        // The font has no shape for the emoji a page writes a price with; it has this star.
        let act = words.call.first().map_or_else(|| "Сканируй: спаси остров".to_owned(), |act| act.replace('⭐', "★"));
        pen.middle(frame, &act, w as f32 / 2.0, h as f32 - 44.0 * s - rise, size(22.0), [255, 226, 150, 255], 2);
        pen.middle(frame, &words.invite, w as f32 / 2.0, h as f32 - 16.0 * s, size(24.0), [255; 4], 2);
    }
}
