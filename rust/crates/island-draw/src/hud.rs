//! The words on video, for viewers who watch on a platform and cannot tap: each kind's number, the world's mood,
//! the season, the news, what the camera shows, and where to take part.

use crate::frame::{Frame, Picture};
use crate::scene::{Art, Label};
use crate::text::Pen;
use crate::timeline::Timeline;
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

pub fn draw(frame: &mut Frame, line: &Timeline, art: &Art, words: &Words, labels: &[Label], pen: &mut Pen) {
    let (w, h) = (frame.w as i32, frame.h as i32);
    let s = (frame.w.min(frame.h) as f32 / 720.0).max(0.6);
    let px = |v: f32| (v * s) as i32;
    let size = |v: f32| (v * s) as u32;
    for label in labels {
        let colour = if label.ward.is_empty() { [255; 4] } else { [255, 214, 96, 255] };
        pen.middle(frame, &label.name, label.at.x, label.at.y - 4.0 * s, size(22.0), colour, 2);
        if !label.ward.is_empty() {
            pen.middle(frame, &label.ward, label.at.x, label.at.y - 30.0 * s, size(17.0), [255; 4], 2);
        }
    }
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
    }
    if !line.title.is_empty() {
        mourning(frame, &line.title, pen, s);
    }
    // The lines at the foot, from the lowest: the address, the chat's words when a chat is read, the call to act.
    let chat = words.call.get(1).filter(|line| !line.is_empty());
    let rise = if chat.is_some() { 28.0 * s } else { 0.0 };
    if let Some((text, _)) = &words.caption {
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
