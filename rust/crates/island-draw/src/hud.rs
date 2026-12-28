//! What stands over the picture on video, for viewers who watch on a platform and cannot tap: the page as a player sees
//! it on a wide screen, drawn with the page's own materials (`kit`). The rope of good and ill, the animals by number, the two
//! sides, a bout, the cards as they are played, and where to take part.

use crate::frame::{Frame, Picture};
use crate::kit::{Cloth, Face, Kit, CARD};
use crate::opening;
use crate::scene::{Art, Label, View};
use crate::text::Pen;
use crate::timeline::{Timeline, PLAYED};
use island_core::feed::{Bout, Play, OMEN, OUTCOME, STRUGGLE};
use island_core::Kind;

const SEASONS: [&str; 4] = ["Весна", "Лето", "Осень", "Зима"];

type Ink = [[u8; 4]; 2];
/// The page's inks: a letter's upper half, and its lower.
const INK: Ink = [[255, 253, 242, 255], [241, 215, 158, 255]];
const GOLD: Ink = [[255, 246, 176, 255], [255, 184, 31, 255]];
const JADE: Ink = [[226, 255, 230, 255], [107, 232, 154, 255]];
const EMBER: Ink = [[255, 217, 176, 255], [255, 106, 60, 255]];
const RED: Ink = [[255, 208, 192, 255], [255, 75, 46, 255]];
const DARK: Ink = [[59, 42, 16, 255]; 2];
const PALE: Ink = [[255, 241, 230, 255]; 2];
/// The font's sizes: its letters are seven tenths of these high, and only tens fall on whole pixels.
const SMALL: u32 = 30;
const LARGE: u32 = 40;
/// The size this is laid out for; a frame of another keeps the same sizes and the same distances from its edges.
const FACE: (usize, usize) = (252, 88);
const fn gcd(a: usize, b: usize) -> usize {
    if b == 0 { a } else { gcd(b, a % b) }
}

/// Now and then, when nothing else is on, the cards that may be played are fanned out for so many seconds.
const FAN_EVERY: f32 = 50.0;
const FAN: f32 = 8.0;
const FANNED: usize = 4;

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
    /// The cards that may be played now, the living ones first, with what they cost.
    pub table: Vec<Face>,
    /// Seconds since the cards were last fanned out.
    fanned: f32,
    /// How many times: each fan is of other cards, and stops at another.
    fans: u32,
}

impl Words {
    pub fn pass(&mut self, seconds: f32) {
        self.news = self.news.take().map(|(text, tone, left)| (text, tone, left - seconds)).filter(|n| n.2 > 0.0);
        self.caption = self.caption.take().map(|(text, left)| (text, left - seconds)).filter(|c| c.1 > 0.0);
        if self.fanned + seconds >= FAN_EVERY {
            self.fans = self.fans.wrapping_add(1);
        }
        self.fanned = (self.fanned + seconds) % FAN_EVERY;
    }

    /// Fans the cards out now, whenever they last were.
    pub const fn fan(&mut self) {
        self.fanned = FAN_EVERY - FAN * 0.6;
    }

    fn price(&self, icon: &str) -> Option<u32> {
        self.table.iter().rfind(|face| face.icon == icon).map(|face| face.price)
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

/// A line cut where it no longer fits.
fn cut(pen: &mut Pen, text: &str, tall: u32, wide: f32) -> String {
    if pen.width(text, tall) <= wide {
        return text.to_owned();
    }
    let mut short: String = text.to_owned();
    while !short.is_empty() && pen.width(&short, tall) + pen.width("…", tall) > wide {
        short.pop();
    }
    format!("{}…", short.trim_end())
}

fn clock(seconds: f32) -> String {
    let left = seconds.ceil().max(0.0) as u32;
    format!("{}:{:02}", left / 60, left % 60)
}

/// All that is drawn with.
struct Desk<'a> {
    frame: &'a mut Frame,
    pen: &'a mut Pen,
    kit: &'a mut Kit,
    art: &'a Art,
    w: i32,
    h: i32,
}

impl Desk<'_> {
    fn middle(&mut self, text: &str, x: i32, y: i32, tall: u32, ink: Ink, edge: i32) {
        let from = x as f32 - (self.pen.width(text, tall) / 2.0).round();
        self.pen.inked(self.frame, text, from, y as f32, tall, ink, edge);
    }

    fn left(&mut self, text: &str, x: i32, y: i32, tall: u32, ink: Ink, edge: i32) {
        self.pen.inked(self.frame, text, x as f32, y as f32, tall, ink, edge);
    }

    /// The same, cut where the room for it ends.
    fn within(&mut self, text: &str, x: i32, y: i32, tall: u32, ink: Ink, room: f32) {
        let told = cut(self.pen, text, tall, room);
        self.left(&told, x, y, tall, ink, 2);
    }

    fn right(&mut self, text: &str, x: i32, y: i32, tall: u32, ink: Ink, edge: i32) {
        let from = x as f32 - self.pen.width(text, tall).round();
        self.pen.inked(self.frame, text, from, y as f32, tall, ink, edge);
    }

    /// The kinds and their numbers; harmony, the rope of good and ill; and how the world fares.
    fn top(&mut self, line: &Timeline) {
        for kind in Kind::ALL {
            let x = 16 + 68 * kind.index() as i32;
            self.kit.slab(self.frame, x, 10, (64, 82), Cloth::Dark);
            self.frame.draw(&self.art.animals[kind.index()], [2, 100, 28, 24], [(x + 4) as f32, 12.0, 56.0, 48.0], 255);
            let count = line.counts[kind.index()];
            self.middle(&count.to_string(), x + 33, 83, SMALL, if count < 6 { RED } else { INK }, 2);
        }
        let (wide, x) = (500, (self.w - 500) / 2);
        self.kit.slab(self.frame, x, 10, (wide as usize, 64), Cloth::Wood);
        self.kit.icon(self.frame, "leaf", x + 16, 25, 2);
        self.kit.icon(self.frame, "flame", x + wide - 44, 25, 2);
        let share = (line.mood / 100.0).clamp(0.0, 1.0);
        let (from, span) = (x + 62, wide - 124);
        self.kit.rope(self.frame, from, 25, (span as usize, 28), share, true);
        let gem = from + (span as f32 * share) as i32;
        self.kit.gem(self.frame, gem, 39, line.stage.min(2));
        self.middle(&format!("{:.0}", line.mood), gem + 1, 50, SMALL, if line.stage == 2 { INK } else { DARK }, 0);
        let (state, ink) = match line.stage {
            1 => ("ЗОЛОТОЙ ВЕК", GOLD),
            2 => ("АД", RED),
            _ if line.mood <= 40.0 => ("НА КРАЮ", EMBER),
            _ if line.mood >= 62.0 => ("ВСЁ ЦВЕТЁТ", JADE),
            _ => ("РАВНОВЕСИЕ", INK),
        };
        self.right(state, self.w - 18, 40, SMALL, ink, 2);
        let season = SEASONS[usize::from(line.sky.season.min(3))];
        self.right(&format!("{season}, год {}", line.sky.year), self.w - 18, 74, SMALL, INK, 2);
    }

    /// The two sides in the corners, each with what its first card costs.
    fn faces(&mut self, words: &Words) {
        let y = self.h - FACE.1 as i32 - 12;
        for (x, cloth, icon, word, first) in [(16, Cloth::Good, "leaf", "СПАСИ", "rain"), (self.w - 16 - FACE.0 as i32, Cloth::Ill, "flame", "СОЖГИ", "fire")] {
            self.kit.slab(self.frame, x, y, FACE, cloth);
            self.kit.icon(self.frame, icon, x + 30, y + 18, 3);
            let price = words.price(first);
            let foot = if price.is_some() { y + 44 } else { y + 54 };
            self.middle(word, x + 160, foot, LARGE, INK, 2);
            if let Some(price) = price {
                self.middle(&format!("{price}★"), x + 160, foot + 28, SMALL, GOLD, 2);
            }
        }
    }

    /// Where to take part: the code for a phone's camera, and the address for whoever types it.
    fn gate(&mut self, words: &Words) {
        let Some(code) = &words.code else { return };
        let side = (code.w * 4) as i32;
        let (wide, tall) = (side + 24, side + 62);
        let (x, y) = (self.w - 16 - wide, self.h - FACE.1 as i32 - 24 - tall);
        self.kit.slab(self.frame, x, y, (wide as usize, tall as usize), Cloth::Wood);
        self.frame.rect(x + 10, y + 10, side + 4, side + 4, [255; 4]);
        self.frame.draw(code, [0, 0, code.w, code.h], [(x + 12) as f32, (y + 12) as f32, side as f32, side as f32], 255);
        self.middle("Играй", x + wide / 2, y + tall - 16, SMALL, GOLD, 2);
    }

    /// At the foot between the two sides: when the next bout is, what to do, and where.
    fn foot(&mut self, line: &Timeline, words: &Words) {
        let (middle, room) = (self.w / 2, (self.w - 2 * FACE.0 as i32 - 80) as f32);
        let mut y = self.h - 16;
        if !words.invite.is_empty() {
            self.middle(&words.invite, middle, y, SMALL, INK, 2);
            y -= 34;
        }
        for (n, told) in words.call.iter().enumerate().rev().filter(|(_, told)| !told.is_empty()) {
            let told = told.replace('⭐', "★");
            for one in lines(self.pen, &told, SMALL, room).iter().rev() {
                self.middle(one, middle, y, SMALL, if n == 0 { GOLD } else { JADE }, 2);
                y -= 34;
            }
        }
        if line.next_bout > 0.0 {
            let told = format!("Схватка через {}", clock(line.next_bout));
            let wide = self.pen.width(&told, SMALL) as i32 + 32;
            self.kit.slab(self.frame, middle - wide / 2, y - 36, (wide as usize, 44), Cloth::Dark);
            self.middle(&told, middle, y - 6, SMALL, GOLD, 2);
        }
    }

    fn news(&mut self, text: &str, tone: &str) {
        let (cloth, ink) = match tone {
            "good" => (Cloth::Fair, DARK),
            "bad" | "loss" | "hell" => (Cloth::Bad, PALE),
            "gold" | "evolve" | "wonder" => (Cloth::Gold, DARK),
            _ => (Cloth::Paper, DARK),
        };
        let told = lines(self.pen, text, SMALL, 620.0);
        let wide = told.iter().map(|one| self.pen.width(one, SMALL)).fold(0.0, f32::max) as i32 + 56;
        self.kit.slab(self.frame, (self.w - wide) / 2, 104, (wide as usize, 34 * told.len() + 30), cloth);
        for (n, one) in told.iter().enumerate() {
            self.middle(one, self.w / 2, 104 + 40 + 34 * n as i32, SMALL, ink, i32::from(cloth == Cloth::Bad));
        }
    }

    /// A bout, where the page has it: who it is about, the clock, the rope, and how it came out.
    fn bout(&mut self, bout: &Bout, words: &Words) {
        const SIZE: (usize, usize) = (716, 204);
        let last = bout.phase == STRUGGLE && bout.left <= 10.0;
        let (x, y) = ((self.w - SIZE.0 as i32) / 2, self.h - SIZE.1 as i32 - 12);
        let (right, room) = (x + SIZE.0 as i32 - 20, SIZE.0 as f32 - 130.0);
        self.kit.slab(self.frame, x, y, SIZE, if last { Cloth::Hot } else { Cloth::Told });
        self.kit.porthole(self.frame, x + 14, y + 12, 76);
        if let Some(animal) = self.art.animals.get(usize::from(bout.kind)) {
            self.frame.draw(animal, [2, 4, 28, 28], [(x + 24) as f32, (y + 20) as f32, 56.0, 56.0], 255);
        }
        let over = bout.phase == OUTCOME;
        if over {
            self.within(&bout.title, x + 104, y + 46, LARGE, if bout.lives { JADE } else { EMBER }, room);
            if !bout.after.is_empty() {
                let from = self.pen.width(&bout.title, LARGE) as i32 + 18;
                self.within(&bout.after, x + 104 + from, y + 46, SMALL, GOLD, room - from as f32);
            }
            self.within(&bout.decided, x + 104, y + 82, SMALL, GOLD, room);
        } else {
            self.right(&clock(bout.left), right, y + 46, LARGE, if last { RED } else { GOLD }, 2);
            self.within(&bout.name, x + 104, y + 46, LARGE, GOLD, room - 90.0);
            let (told, ink) = match (&bout.push, bout.phase) {
                (Some((who, true)), STRUGGLE) => (format!("{who} спасает"), JADE),
                (Some((who, false)), STRUGGLE) => (format!("{who} жжёт"), EMBER),
                (None, STRUGGLE) => (format!("{} против: {}", bout.threat, bout.name), INK),
                _ => (bout.line.clone(), INK),
            };
            let told = if bout.phase == OMEN { told.split(". ").last().unwrap_or_default().to_owned() } else { told };
            self.within(&told, x + 104, y + 82, SMALL, ink, room);
        }
        let share = match (over, bout.lives) {
            (true, true) => 1.0,
            (true, false) => 0.0,
            _ => f32::from(bout.odds) / 100.0,
        };
        let (from, span) = (x + 24, SIZE.0 as i32 - 48);
        self.kit.rope(self.frame, from, y + 104, (span as usize, 34), share, false);
        self.kit.gem(self.frame, from + (span as f32 * share) as i32, y + 121, 3);
        if over {
            let told = if bout.right.is_empty() { "Исход никто не угадал".to_owned() } else { format!("Угадали: {}", bout.right) };
            let told = cut(self.pen, &told, SMALL, SIZE.0 as f32 - 48.0);
            self.middle(&told, self.w / 2, y + 180, SMALL, INK, 2);
        } else {
            let (good, ill) = if bout.phase == OMEN { ("Выживет", "Погибнет") } else { ("Спаси", "Сожги") };
            self.left(&format!("{good} {}%", bout.odds), from, y + 180, SMALL, JADE, 2);
            self.right(&format!("{}% {ill}", 100 - bout.odds), from + span, y + 180, SMALL, EMBER, 2);
            self.middle(&bout.word, self.w / 2, y + 180, SMALL, GOLD, 2);
        }
        // How to take part, over it: from the chat while one is read, and else with a phone.
        if !over && let Some(how) = words.call.last() {
            let how = if bout.phase == OMEN { bout.line.split(". ").next().unwrap_or(how) } else { how };
            self.middle(how, self.w / 2, y - 14, SMALL, GOLD, 2);
        }
        if bout.phase == OMEN && let Some(how) = words.call.first() {
            self.middle(how, self.w / 2, y - 48, SMALL, INK, 2);
        }
    }

    /// A card played: dealt from its side's corner, held up with the name of whoever played it, and thrown at the rope.
    fn play(&mut self, line: &Timeline, play: &Play, since: f32, words: &Words) {
        const DOTS: usize = 5;
        let price = words.table.iter().find(|face| face.name == play.name).map_or(play.price, |face| face.price);
        let face = Face { name: play.name.clone(), icon: play.icon.clone(), good: play.good, rank: play.rank, price, kind: play.kind };
        let (tall, side) = ((CARD.1 * DOTS) as f32, if play.good { 1.0 } else { -1.0 });
        let edge = if play.good { 0.0 } else { self.w as f32 };
        let corner = (edge + side * 142.0, self.h as f32 - 60.0);
        // An ill card is held beside the code, never over it.
        let held = (edge + side * if play.good { 140.0 } else { 320.0 }, self.h as f32 - if line.bout.is_some() { 380.0 } else { 330.0 });
        let share = (line.mood / 100.0).clamp(0.0, 1.0);
        let rope = match &line.bout {
            Some(bout) => (self.w as f32 / 2.0 + (f32::from(bout.odds) / 100.0 - 0.5) * 668.0, self.h as f32 - 95.0),
            None => (self.w as f32 / 2.0 + (share - 0.5) * 376.0, 39.0),
        };
        let toward = |from: (f32, f32), to: (f32, f32), t: f32| (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
        let (at, size) = if since < 0.35 {
            let t = 1.0 - (1.0 - since / 0.35).powi(3);
            (toward(corner, held, t), 0.3 + 0.7 * t)
        } else if since < PLAYED - 0.5 {
            (held, 1.0)
        } else {
            let t = ((since - PLAYED + 0.5) / 0.5).clamp(0.0, 1.0).powi(2);
            (toward(held, rope, t), 1.0 - 0.88 * t)
        };
        self.kit.lay_card(self.frame, &face, DOTS, at, size, &self.art.animals, self.pen);
        if since > 0.25 && since < PLAYED - 0.45 {
            let who = cut(self.pen, &play.by, LARGE, 330.0);
            let half = self.pen.width(&who, LARGE) as i32 / 2 + 12;
            let x = (held.0 as i32).clamp(half, (self.w - half).max(half));
            self.middle(&who, x, (held.1 - tall / 2.0) as i32 - 12, LARGE, if play.good { JADE } else { EMBER }, 2);
        }
    }

    /// The cards that may be played, in a quiet fan; each in turn stands up.
    fn fan(&mut self, words: &Words, since: f32) {
        const DOTS: usize = 4;
        if words.table.is_empty() {
            return;
        }
        // Other cards each time, in another order: begun at a throw and gone through by a step that meets each once.
        let throw = |n: u32| words.fans.wrapping_mul(0x9E37_79B9).wrapping_add(n.wrapping_mul(0x85EB_CA6B)).rotate_left(13).wrapping_mul(0xC2B2_AE35) >> 8;
        let many = words.table.len();
        let step = (1..=many).map(|n| (throw(2) as usize + n) % many + 1).find(|step| gcd(*step, many) == 1).unwrap_or(1);
        let cards: Vec<&Face> = (0..many.min(FANNED)).map(|n| &words.table[(throw(1) as usize + n * step) % many]).collect();
        // Up from under the edge, and down again.
        let up = (since / 0.5).min((FAN - since) / 0.5).clamp(0.0, 1.0);
        let up = up * up * (3.0 - 2.0 * up);
        // It runs along them, slower and slower, and stops at one: at which is a throw too.
        let ends = cards.len() * 3 + throw(3) as usize % cards.len();
        let run = (since / (FAN * 0.55)).min(1.0);
        let on = ((1.0 - (1.0 - run).powi(3)) * ends as f32).round() as usize % cards.len();
        let step = (CARD.0 * DOTS) as f32 + 6.0;
        let base = self.h as f32 - 112.0 + (1.0 - up) * 240.0;
        for (n, face) in cards.iter().enumerate() {
            let out = n as f32 - (cards.len() - 1) as f32 / 2.0;
            let y = base + out.abs().powi(2) * 5.0 - if n == on { 22.0 } else { 0.0 };
            self.kit.lay_card(self.frame, face, DOTS, (self.w as f32 / 2.0 + out * step, y), 1.0, &self.art.animals, self.pen);
        }
        if up >= 1.0 {
            let face = cards[on];
            self.middle(&format!("{}  {}★", face.name, face.price), self.w / 2, (base - 146.0) as i32, LARGE, if face.good { JADE } else { EMBER }, 2);
        }
    }

    /// The name of new land, written over it as large as it goes.
    fn land(&mut self, line: &Timeline, view: View) {
        let Some((text, at, seen)) = opening::title(line, view, (self.w as usize, self.h as usize)) else { return };
        let tall = [90, 80, 70, 60, 50, 40].into_iter().find(|tall| self.pen.width(text, *tall) < self.w as f32 * 0.8).unwrap_or(SMALL);
        let half = (self.pen.width(text, tall) / 2.0) as i32 + 24;
        let x = (at.x as i32).clamp(half.min(self.w / 2), (self.w - half).max(self.w / 2));
        let ink = GOLD.map(|[r, g, b, _]| [r, g, b, (255.0 * seen) as u8]);
        self.middle(text, x, at.y as i32, tall, ink, if seen >= 1.0 { 4 } else { 0 });
    }

    /// The end of a world: all goes dark, and it is said who did it.
    fn mourning(&mut self, title: &str) {
        self.frame.rect(0, 0, self.w, self.h, [10, 6, 10, 175]);
        let (first, rest) = title.split_once(". ").unwrap_or((title, ""));
        let (middle, y) = (self.w / 2, self.h * 42 / 100);
        self.middle(&first.to_uppercase(), middle, y, 70, EMBER, 4);
        for (n, one) in lines(self.pen, rest, LARGE, self.w as f32 * 0.86).iter().enumerate() {
            self.middle(one, middle, y + 60 + 46 * n as i32, LARGE, INK, 2);
        }
    }
}

/// A shade under the words at the top and at the foot, as the page has it.
fn shade(frame: &mut Frame) {
    let (w, h) = (frame.w as i32, frame.h as i32);
    for y in 0..88 {
        frame.rect(0, y, w, 1, [14, 9, 6, (130 - y * 130 / 88) as u8]);
    }
    for y in 0..150 {
        frame.rect(0, h - 1 - y, w, 1, [16, 11, 7, (180 - y * 180 / 150) as u8]);
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw(frame: &mut Frame, view: View, line: &Timeline, art: &Art, words: &Words, labels: &[Label], pen: &mut Pen, kit: &mut Kit) {
    let (w, h) = (frame.w as i32, frame.h as i32);
    shade(frame);
    let mut desk = Desk { frame, pen, kit, art, w, h };
    for label in labels.iter().filter(|_| line.land.is_none()) {
        let (x, y) = (label.at.x.round() as i32, label.at.y.round() as i32 - 4);
        desk.middle(&label.name, x, y, SMALL, if label.ward.is_empty() { INK } else { GOLD }, 2);
        let over = if label.ward.is_empty() { label.sign } else { &label.ward };
        if !over.is_empty() {
            desk.middle(over, x, y - 30, SMALL, if label.ward.is_empty() { EMBER } else { INK }, 2);
        }
    }
    if !line.title.is_empty() {
        desk.mourning(&line.title);
        desk.gate(words);
        return;
    }
    // While new land is shown all else steps aside, but the way in and whoever plays a card.
    if line.land.is_some() {
        desk.land(line, view);
        desk.gate(words);
        if let Some((play, since)) = line.play() {
            desk.play(line, play, since, words);
        }
        return;
    }
    if line.bout.is_none() {
        desk.top(line);
    }
    desk.faces(words);
    desk.gate(words);
    let play = line.play();
    let fan = words.fanned - (FAN_EVERY - FAN);
    if let Some(bout) = &line.bout {
        desk.bout(bout, words);
    } else if fan >= 0.0 && play.is_none() && !words.table.is_empty() {
        desk.fan(words, fan);
    } else {
        desk.foot(line, words);
    }
    if line.bout.is_none() && let Some((text, tone, _)) = &words.news {
        desk.news(text, tone);
    }
    if let Some((play, since)) = play {
        desk.play(line, play, since, words);
    }
    // What the video has to say of itself: that the feed is away.
    if let Some((text, _)) = &words.caption {
        let y = desk.h / 2;
        desk.middle(text, desk.w / 2, y, LARGE, INK, 2);
    }
}
