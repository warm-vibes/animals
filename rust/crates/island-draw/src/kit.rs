//! The page's own look, for video: its wood and its buttons, the rope and its gem, its cards. The icons, the scenes and
//! the frames of the cards are the page's drawings, put once into `art/hud.png` (by `rust/web/hudsheet.js`); the
//! materials are made here by the same few colours as in the page's style. All of it is drawn at a whole number of
//! pixels a dot, and whatever is made is kept: a frame of video only lays it down.

use crate::frame::{Frame, Picture};
use crate::text::Pen;
use std::collections::HashMap;

/// The icons as they stand in the sheet, each in a square of `ICON`; and the scenes behind a card's window.
const ICONS: [&str; 24] = [
    "rain", "grass", "heal", "brood", "ark", "lands", "dry", "frost", "plague", "wolves", "fire", "meteor", "snd", "mute", "map", "sun", "rainc", "snow", "leaf", "flame", "eye", "crown",
    "mast", "back",
];
/// Those of the moves, in a row of their own.
const MOVES: [&str; 9] = ["wave", "tree", "herd", "hole", "zig", "ring", "chase", "eyes", "horn"];
const MOVES_AT: (usize, usize) = (126, 94);
const ICON: usize = 18;
const SCENES: [&str; 14] = ["rain", "grass", "heal", "brood", "ark", "lands", "dry", "frost", "plague", "wolves", "fire", "meteor", "leaf", "flame"];
/// A card is so many dots across and down.
pub const CARD: (usize, usize) = (40, 54);
const GRAIN: (usize, usize) = (0, 180);
const LINE: [u8; 4] = [20, 14, 10, 255];

type Rgb = [f32; 3];

/// What a panel or a button is made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Cloth {
    Wood,
    /// Wood with a rim of gold: what tells of a bout.
    Told,
    /// The same, burning: its last seconds.
    Hot,
    Dark,
    Good,
    Ill,
    Paper,
    Fair,
    Gold,
    Bad,
    /// The lagoon's: dark water behind glass, a thin bright rim.
    Glass,
}

impl Cloth {
    /// The face from its top to its middle to its foot, what is under it, its rim, and how deep it is.
    const fn look(self) -> ([Rgb; 3], Rgb, [u8; 4], i32) {
        match self {
            Self::Wood => ([[107.0, 84.0, 64.0], [70.0, 52.0, 38.0], [45.0, 32.0, 23.0]], [26.0, 18.0, 11.0], [255, 236, 200, 66], 5),
            Self::Told => ([[74.0, 53.0, 36.0], [54.0, 38.0, 26.0], [33.0, 22.0, 14.0]], [26.0, 18.0, 11.0], [255, 210, 94, 150], 3),
            Self::Hot => ([[143.0, 31.0, 22.0], [100.0, 20.0, 14.0], [44.0, 10.0, 8.0]], [30.0, 6.0, 5.0], [255, 210, 94, 190], 3),
            Self::Dark => ([[58.0, 42.0, 30.0], [40.0, 28.0, 20.0], [24.0, 16.0, 11.0]], [20.0, 14.0, 10.0], [255, 236, 200, 56], 3),
            Self::Good => ([[127.0, 232.0, 156.0], [47.0, 184.0, 95.0], [20.0, 128.0, 63.0]], [11.0, 85.0, 41.0], [225, 255, 230, 140], 7),
            Self::Ill => ([[255.0, 154.0, 92.0], [236.0, 66.0, 38.0], [161.0, 21.0, 30.0]], [86.0, 10.0, 17.0], [255, 205, 165, 128], 7),
            Self::Paper => ([[255.0, 251.0, 233.0], [244.0, 235.0, 206.0], [234.0, 220.0, 180.0]], [90.0, 68.0, 32.0], [120, 80, 20, 90], 5),
            Self::Fair => ([[234.0, 255.0, 217.0], [198.0, 242.0, 180.0], [163.0, 229.0, 142.0]], [90.0, 68.0, 32.0], [120, 80, 20, 90], 5),
            Self::Gold => ([[255.0, 251.0, 230.0], [255.0, 215.0, 94.0], [232.0, 160.0, 28.0]], [106.0, 63.0, 5.0], [255, 255, 255, 110], 5),
            // Not drawn so: `glass` makes it.
            Self::Glass => ([[5.0, 30.0, 46.0]; 3], [2.0, 16.0, 27.0], [150, 250, 236, 120], 0),
            Self::Bad => ([[255.0, 138.0, 76.0], [221.0, 56.0, 32.0], [143.0, 20.0, 24.0]], [58.0, 6.0, 11.0], [255, 176, 138, 120], 5),
        }
    }
}

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [0, 1, 2].map(|c| a[c] + (b[c] - a[c]) * t)
}

/// A colour of three on the way down, its middle a little under the half.
fn down(stops: [Rgb; 3], t: f32) -> Rgb {
    if t < 0.55 { mix(stops[0], stops[1], t / 0.55) } else { mix(stops[1], stops[2], (t - 0.55) / 0.45) }
}

fn solid(colour: Rgb) -> [u8; 4] {
    [colour[0] as u8, colour[1] as u8, colour[2] as u8, 255]
}

/// How far a dot is inside a box of `w` by `h`, negative outside it: with round corners, or two of them cut off.
fn inside(x: f32, y: f32, w: f32, h: f32, corner: f32, cut: bool) -> f32 {
    let edge = x.min(y).min(w - x).min(h - y);
    if cut {
        let slant = |a: f32, b: f32| (a + b - corner) / std::f32::consts::SQRT_2;
        return edge.min(slant(x, y)).min(slant(w - x, h - y));
    }
    let (dx, dy) = (corner - x.min(w - x), corner - y.min(h - y));
    if dx > 0.0 && dy > 0.0 { corner - dx.hypot(dy) } else { edge }
}

/// How round the lagoon's panels are.
pub const ROUND: f32 = 16.0;

/// Whether a dot is within the round corners of a box of this size.
#[must_use]
pub fn within(x: usize, y: usize, w: usize, h: usize, corner: f32) -> bool {
    inside(x as f32 + 0.5, y as f32 + 0.5, w as f32, h as f32, corner, false) > 0.0
}

fn glass(w: usize, h: usize) -> Picture {
    made(w, h, |x, y| {
        let far = inside(x, y, w as f32, h as f32, ROUND, false);
        if far <= 0.0 {
            return [0; 4];
        }
        let edge = far.min(1.0);
        // The rim is brightest above, where the light comes from.
        let rim = (2.0 - far).clamp(0.0, 1.0) * (0.75 - 0.5 * y / h as f32);
        let mix = |own: f32, bright: f32| (own + (bright - own) * rim) as u8;
        [mix(5.0, 150.0), mix(30.0, 250.0), mix(46.0, 236.0), (edge * (168.0 + 60.0 * rim)) as u8]
    })
}

fn made(w: usize, h: usize, dot: impl Fn(f32, f32) -> [u8; 4]) -> Picture {
    let px: Vec<[u8; 4]> = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| dot(x as f32 + 0.5, y as f32 + 0.5)).collect();
    Picture::of(w, px)
}

/// What a card shows.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Face {
    pub name: String,
    /// A power's name, or that of the power most like it.
    pub icon: String,
    pub good: bool,
    /// 0 common to 3 legendary.
    pub rank: u8,
    pub price: u32,
    /// The kind it is for, when no icon is like it.
    pub kind: Option<u8>,
}

/// The name of a power's picture on the page.
fn look(icon: &str) -> &str {
    match icon {
        "bloom" => "grass",
        "litter" => "brood",
        "land" => "lands",
        "drought" => "dry",
        "breath" => "heal",
        "fog" => "frost",
        "bone" => "brood",
        "trap" => "plague",
        "aid" => "wolves",
        icon => icon,
    }
}

pub struct Kit {
    sheet: Picture,
    slabs: HashMap<(usize, usize, Cloth), Picture>,
    ropes: HashMap<(usize, usize, u8), Picture>,
    cards: HashMap<(Face, usize), Picture>,
    small: HashMap<u8, Picture>,
}

impl Kit {
    /// From the sheet of the page's drawings.
    #[must_use]
    pub fn new(sheet: Picture) -> Self {
        Self { sheet, slabs: HashMap::new(), ropes: HashMap::new(), cards: HashMap::new(), small: HashMap::new() }
    }

    /// A panel or a button, border and depth and all, from its left upper corner.
    pub fn slab(&mut self, frame: &mut Frame, x: i32, y: i32, (w, h): (usize, usize), cloth: Cloth) {
        let sheet = &self.sheet;
        if self.slabs.len() > 200 {
            self.slabs.clear();
        }
        let slab = self.slabs.entry((w, h, cloth)).or_insert_with(|| {
            if matches!(cloth, Cloth::Glass) {
                return glass(w, h);
            }
            let (stops, under, rim, deep) = cloth.look();
            let (cut, corner) = (matches!(cloth, Cloth::Ill | Cloth::Bad), if matches!(cloth, Cloth::Good) { 20.0 } else { 14.0 });
            let grained = matches!(cloth, Cloth::Wood | Cloth::Told);
            let (fw, fh) = (w as f32 - 4.0, h as f32 - 4.0 - deep as f32);
            made(w, h, |x, y| {
                if inside(x, y, w as f32, h as f32, corner + 2.0, cut) <= 0.0 {
                    return [0; 4];
                }
                let far = inside(x - 2.0, y - 2.0, fw, fh, corner, cut);
                if far <= 0.0 {
                    // The border all round, and under the face its thickness.
                    let thick = inside(x - 2.0, y - 2.0, fw, h as f32 - 4.0, corner, cut) > 0.0 && y > h as f32 / 2.0;
                    return if thick { solid(under) } else { LINE };
                }
                let t = (y - 2.0) / fh;
                let mut colour = down(stops, t);
                if t < 0.45 && !matches!(cloth, Cloth::Paper | Cloth::Fair) {
                    colour = mix(colour, [255.0; 3], if matches!(cloth, Cloth::Told | Cloth::Hot | Cloth::Dark) { 0.03 } else { 0.24 - 0.4 * t });
                }
                if grained {
                    // The grain is laid two pixels a dot, as on the page.
                    let p = sheet.px[(GRAIN.1 + (y as usize / 2) % 48) * sheet.w + GRAIN.0 + (x as usize / 2) % 48];
                    colour = mix(colour, [f32::from(p[0]), f32::from(p[1]), f32::from(p[2])], f32::from(p[3]) / 255.0);
                }
                if far <= 1.0 {
                    colour = mix(colour, [0.0; 3], 0.5);
                } else if far <= 3.0 {
                    colour = mix(colour, [f32::from(rim[0]), f32::from(rim[1]), f32::from(rim[2])], f32::from(rim[3]) / 255.0);
                } else if fh - (y - 2.0) < 7.0 {
                    colour = mix(colour, [0.0; 3], 0.18);
                }
                solid(colour)
            })
        });
        let (w, h) = (slab.w, slab.h);
        frame.draw(slab, [0, 0, w, h], [x as f32, y as f32, w as f32, h as f32], 255);
    }

    /// The rope that two sides pull: `share` of it, of 1, is the good one's. `ends` marks where hell and a golden age are.
    pub fn rope(&mut self, frame: &mut Frame, x: i32, y: i32, (w, h): (usize, usize), share: f32, ends: bool) {
        let rope = |good: bool| {
            let stops = if good { [[201.0, 255.0, 212.0], [63.0, 203.0, 116.0], [23.0, 143.0, 73.0]] } else { [[255.0, 154.0, 92.0], [226.0, 58.0, 34.0], [143.0, 20.0, 24.0]] };
            made(w, h, |x, y| {
                if inside(x, y, w as f32, h as f32, 6.0, false) <= 0.0 {
                    return [0; 4];
                }
                let mut colour = down(stops, y / h as f32);
                let strand = (x + (h as f32 - y) * 0.47).rem_euclid(14.0);
                if strand < 3.5 {
                    colour = mix(colour, [0.0; 3], 0.2);
                } else if strand > 11.5 {
                    colour = mix(colour, [255.0; 3], 0.12);
                }
                if y < h as f32 * 0.42 {
                    colour = mix(colour, [255.0; 3], 0.28);
                }
                let along = x / w as f32;
                if ends && ((along - 0.268).abs() < 0.004 || (along - 0.86).abs() < 0.004) {
                    return LINE;
                }
                if ends && along < 0.264 {
                    colour = mix(colour, [40.0, 0.0, 0.0], 0.45);
                } else if ends && along > 0.864 {
                    colour = mix(colour, [255.0, 226.0, 110.0], 0.6);
                }
                solid(colour)
            })
        };
        frame.rect(x - 2, y - 2, w as i32 + 4, h as i32 + 4, LINE);
        let pulled = ((w as f32 * share.clamp(0.0, 1.0)) as usize).min(w);
        for good in [true, false] {
            let picture = self.ropes.entry((w, h, u8::from(good) + 2 * u8::from(ends))).or_insert_with(|| rope(good));
            let (from, wide) = if good { (0, pulled) } else { (pulled, w - pulled) };
            if wide > 0 {
                frame.draw(picture, [from, 0, wide, h], [(x + from as i32) as f32, y as f32, wide as f32, h as f32], 255);
            }
        }
    }

    /// The gem on the rope, about its middle: 0 of a calm world, 1 of a golden age, 2 of a hell; 3 is the knob of a bout.
    pub fn gem(&mut self, frame: &mut Frame, x: i32, y: i32, sort: u8) {
        let gem = self.small.entry(sort).or_insert_with(|| {
            let stops = match sort {
                1 => [[255.0, 247.0, 192.0], [255.0, 197.0, 49.0], [196.0, 127.0, 18.0]],
                2 => [[255.0, 192.0, 160.0], [238.0, 68.0, 40.0], [143.0, 20.0, 20.0]],
                _ => [[255.0; 3], [234.0, 220.0, 189.0], [160.0, 138.0, 98.0]],
            };
            if sort == 3 {
                return made(20, 48, |x, y| match inside(x, y, 20.0, 48.0, 7.0, false) {
                    ..=0.0 => [0; 4],
                    ..=2.0 => LINE,
                    _ => solid(down(stops, y / 48.0)),
                });
            }
            made(56, 58, |x, y| {
                // Six sides: the middle of the top and of the foot, and a quarter down each flank.
                let (across, half) = ((x - 28.0).abs(), 28.0_f32);
                let far = ((y.min(58.0 - y) - across * 14.5 / half) * 0.89).min(half - across);
                if far <= 0.0 {
                    [0; 4]
                } else if far <= 2.5 {
                    LINE
                } else {
                    let colour = down(stops, ((x + y) / 114.0).clamp(0.0, 1.0));
                    solid(if x - 28.0 > (y - 29.0) * 0.58 { mix(colour, [255.0; 3], 0.3) } else { colour })
                }
            })
        });
        let (w, h) = (gem.w as i32, gem.h as i32);
        frame.draw(gem, [0, 0, gem.w, gem.h], [(x - w / 2) as f32, (y - h / 2) as f32, w as f32, h as f32], 255);
    }

    /// An icon at `dots` pixels a dot, from its left upper corner; and how wide it is.
    pub fn icon(&self, frame: &mut Frame, name: &str, x: i32, y: i32, dots: usize) -> i32 {
        let first = ICONS.iter().position(|one| *one == look(name)).map(|n| (n * ICON, 0, n < 12));
        let of_move = || MOVES.iter().position(|one| *one == name).map(|n| (MOVES_AT.0 + n * ICON, MOVES_AT.1, false));
        let Some((left, top, large)) = first.or_else(of_move) else { return 0 };
        // Those of twelve dots leave a part of their square empty.
        let side = if large { 18 } else { 14 };
        let long = (side * dots) as f32;
        frame.draw(&self.sheet, [left, top, side, side], [x as f32, y as f32, long, long], 255);
        long as i32
    }

    /// The ring an animal looks out of, `side` across.
    pub fn porthole(&mut self, frame: &mut Frame, x: i32, y: i32, side: usize) {
        let ring = self.small.entry(100 + (side / 2) as u8).or_insert_with(|| {
            let half = side as f32 / 2.0;
            made(side, side, |x, y| match half - (x - half).hypot(y - half) {
                ..=0.0 => [0; 4],
                ..=2.0 => LINE,
                ..=5.0 => [255, 210, 94, 255],
                ..=6.5 => LINE,
                _ => solid(mix([201.0, 238.0, 255.0], [127.0, 195.0, 160.0], y / side as f32)),
            })
        });
        frame.draw(ring, [0, 0, side, side], [x as f32, y as f32, side as f32, side as f32], 255);
    }

    /// A card at `dots` pixels a dot, whole; `animals` are the game's sheets of animals by kind.
    fn card(&mut self, face: &Face, dots: usize, animals: &[Picture], pen: &mut Pen) -> &Picture {
        if self.cards.len() > 60 {
            self.cards.clear();
        }
        let sheet = &self.sheet;
        self.cards.entry((face.clone(), dots)).or_insert_with(|| {
            let d = dots as f32;
            let mut frame = Frame::new(CARD.0 * dots, CARD.1 * dots);
            frame.fill([0; 4]);
            let window = [5.0 * d, 5.0 * d, 30.0 * d, 24.0 * d];
            let kind = face.kind.and_then(|kind| animals.get(usize::from(kind)));
            match (SCENES.iter().position(|one| *one == look(&face.icon)), kind) {
                (Some(n), _) => frame.draw(sheet, [n * 30, 20, 30, 24], window, 255),
                (None, Some(animal)) => {
                    frame.draw(sheet, [30, 92, 30, 24], window, 255);
                    // From its side, all of it, as much as the window shows.
                    frame.draw(animal, [1, 100, 30, 24], window, 255);
                }
                (None, None) => frame.draw(sheet, [if face.good { 12 } else { 13 } * 30, 20, 30, 24], window, 255),
            }
            let rank = usize::from(face.rank.min(3)) + if face.good { 0 } else { 4 };
            frame.draw(sheet, [rank * CARD.0, 120, CARD.0, CARD.1], [0.0, 0.0, CARD.0 as f32 * d, CARD.1 as f32 * d], 255);
            // The price in its gem: as large as three figures may be.
            let price = face.price.to_string();
            let tall = (if price.len() > 2 { d * 0.85 } else { d }).floor().max(1.0) as u32 * 10;
            pen.middle(&mut frame, &price, 8.5 * d, 9.5 * d + tall as f32 * 0.35, tall, [255, 253, 242, 255], 1);
            // The name is as large as it can be on its plate of 28 by 10 dots, a word a line.
            let name = face.name.to_uppercase().replace('Ё', "Е");
            let words: Vec<&str> = name.split(' ').collect();
            let widest = words.iter().map(|word| pen.width(word, 10)).fold(1.0, f32::max);
            let size = (28.0 * d / widest).min(10.0 * d / (8.0 * words.len() as f32)).floor().max(1.0);
            let ink = if face.good { [59, 42, 16, 255] } else { [255, 208, 184, 255] };
            let top = 36.5 * d - (8.0 * size * words.len() as f32 - size) / 2.0;
            for (n, word) in words.iter().enumerate() {
                pen.middle(&mut frame, word, 20.0 * d, top + size * (7.0 + 8.0 * n as f32), size as u32 * 10, ink, 0);
            }
            Picture::of(frame.w, frame.px)
        })
    }

    /// Lays a card about its middle, `size` of its whole.
    #[allow(clippy::too_many_arguments)]
    pub fn lay_card(&mut self, frame: &mut Frame, face: &Face, dots: usize, (x, y): (f32, f32), size: f32, animals: &[Picture], pen: &mut Pen) {
        let card = self.card(face, dots, animals, pen);
        let (w, h) = (card.w as f32 * size, card.h as f32 * size);
        frame.draw(card, [0, 0, card.w, card.h], [(x - w / 2.0).round(), (y - h / 2.0).round(), w, h], 255);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panel_has_a_border_a_face_and_its_corners_are_open() {
        let sheet = Picture::of(432, vec![[0; 4]; 432 * 232]);
        let mut kit = Kit::new(sheet);
        let mut frame = Frame::new(200, 100);
        frame.fill([9, 9, 9, 255]);
        for (cloth, second) in [(Cloth::Good, false), (Cloth::Ill, true)] {
            frame.fill([9, 9, 9, 255]);
            kit.slab(&mut frame, 0, 0, (200, 100), cloth);
            assert_eq!((frame.px[0], frame.px[100]), ([9, 9, 9, 255], LINE));
            assert_eq!(frame.px[199] == LINE, second, "an ill one has two corners cut and two whole");
            assert!(frame.px[50 * 200 + 100][3] == 255 && frame.px[50 * 200 + 100] != LINE);
        }
        kit.rope(&mut frame, 10, 10, (100, 20), 0.5, false);
        let (good, ill) = (frame.px[15 * 200 + 20], frame.px[15 * 200 + 100]);
        assert!(good[1] > good[0] && ill[0] > ill[1], "{good:?} {ill:?}");
    }
}
