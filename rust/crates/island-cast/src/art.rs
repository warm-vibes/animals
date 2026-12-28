//! The game's pictures read from its folder, and the picture of the world as it is now for a link's preview.

use crate::hub::{Hub, Stretch};
use image::ImageReader;
use island_draw::kit::Kit;
use island_draw::text::Pen;
use island_draw::{Art, Frame, Picture, Scene, Timeline, View};
use island_core::{Kind, Vec2, CELL, SECTOR_CELLS};
use std::error::Error;
use std::io::Cursor;
use std::path::Path;
use std::sync::Arc;

fn picture(path: &Path) -> Result<Picture, Box<dyn Error>> {
    let art = ImageReader::open(path)?.decode()?.to_rgba8();
    Picture::new(art.width() as usize, art.height() as usize, art.as_raw()).ok_or_else(|| format!("{}: empty", path.display()).into())
}

/// The sprites of `<game>/assets/sprites` and the scenery of `<game>/assets/tiles`.
pub fn load(game: &Path) -> Result<Art, Box<dyn Error>> {
    let sprites = game.join("assets/sprites");
    let each = |tail: &str| Kind::ALL.iter().map(|k| picture(&sprites.join(format!("{}{tail}.png", k.life().art)))).collect::<Result<Vec<_>, _>>();
    Ok(Art { animals: each("_atlas")?, bodies: each("_carcass_atlas")?, shadow: picture(&sprites.join("shadow.png"))?, props: picture(&game.join("assets/tiles/props_atlas.png"))? })
}

pub fn pen() -> Result<Pen, Box<dyn Error>> {
    let font = std::env::var("FONT").unwrap_or_else(|_| "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf".to_owned());
    Ok(Pen::new(&std::fs::read(font)?)?)
}

/// The pen the video writes with: the page's own font, and the plain one for the letters it lacks.
pub fn page_pen() -> Result<Pen, Box<dyn Error>> {
    let font = std::env::var("FONT").unwrap_or_else(|_| "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf".to_owned());
    Ok(Pen::new(include_bytes!("../../island-draw/art/ostrov.ttf"))?.or(&std::fs::read(font)?)?)
}

/// What the video's panels, buttons and cards are made of.
pub fn kit() -> Result<Kit, Box<dyn Error>> {
    let sheet = image::load_from_memory(include_bytes!("../../island-draw/art/hud.png"))?.to_rgba8();
    let picture = Picture::new(sheet.width() as usize, sheet.height() as usize, sheet.as_raw()).ok_or("the sheet of the page's drawings is empty")?;
    Ok(Kit::new(picture))
}

/// An address as a square code, a pixel a module with a quiet edge.
#[must_use]
pub fn code(address: &str) -> Option<Picture> {
    let code = qrcode::QrCode::new(address.as_bytes()).ok()?;
    let (side, quiet) = (code.width(), 2);
    let full = side + quiet * 2;
    let mut rgba = vec![255_u8; full * full * 4];
    for (index, colour) in code.to_colors().into_iter().enumerate() {
        if colour == qrcode::Color::Dark {
            let at = ((index / side + quiet) * full + index % side + quiet) * 4;
            rgba[at..at + 3].fill(0);
        }
    }
    Picture::new(full, full, &rgba)
}

/// A picture with each pixel `times` as wide and as tall, for whoever will not enlarge it without a blur.
#[must_use]
pub fn enlarged(picture: &Picture, times: usize) -> Frame {
    let mut frame = Frame::new(picture.w * times, picture.h * times);
    frame.draw(picture, [0, 0, picture.w, picture.h], [0.0, 0.0, (picture.w * times) as f32, (picture.h * times) as f32], 255);
    frame
}

/// The timeline of what the hub has just now.
#[must_use]
pub fn timeline(hub: &Hub) -> Timeline {
    laid(&hub.after(0))
}

/// The stretches a card is drawn from: enough for a telling of the herds, and a small share of what is kept.
const CARD_FROM: usize = 5;

/// The timeline of the last few seconds the hub has.
#[must_use]
pub fn latest(hub: &Hub) -> Timeline {
    let all = hub.after(0);
    laid(&all[all.len().saturating_sub(CARD_FROM)..])
}

fn laid(stretches: &[Arc<Stretch>]) -> Timeline {
    let mut line = Timeline::default();
    for stretch in stretches {
        let patches: Vec<_> = stretch.patches.iter().map(|(sector, patch)| (*sector, patch)).collect();
        line.lay(&stretch.beat, &patches);
    }
    line
}

/// The island's two fates side by side, with a title over them: a deer in a golden meadow, a wolf in the fire.
/// For a link's preview, with a `note` of how the world is just now, or square for a bot's face.
pub fn emblem(art: &Art, pen: &mut Pen, w: usize, h: usize, titles: [&str; 2], note: &str) -> Frame {
    use island_core::noise::fbm;
    let mut frame = Frame::new(w, h);
    let (wf, hf) = (w as f32, h as f32);
    let band = hf * 0.66;
    let mix = |a: [f32; 3], b: [f32; 3], t: f32| [0, 1, 2].map(|c| a[c] + (b[c] - a[c]) * t.clamp(0.0, 1.0));
    for y in 0..h {
        for x in 0..w {
            let (xf, yf) = (x as f32, y as f32);
            // The seam leans, and wavers as a flame's edge does.
            let seam = wf * 0.5 + (band * 0.5 - yf) * 0.3 + (fbm(5, xf / hf * 9.0, yf / hf * 9.0, 3) - 0.5) * hf * 0.08;
            let down = yf / band;
            let grain = fbm(7, xf / hf * 40.0, yf / hf * 40.0, 2) - 0.5;
            let color = if xf < seam {
                let sky = mix([255.0, 232.0, 150.0], [150.0, 214.0, 96.0], down * 1.6);
                let meadow = mix(sky, [58.0, 142.0, 60.0], (down - 0.45) * 2.4);
                meadow.map(|c| c + grain * 26.0)
            } else {
                let rise = fbm(11, xf / hf * 7.0, yf / hf * 3.5, 4);
                let heat = (down * 1.15 + rise * 0.9 - 0.75).clamp(0.0, 1.0);
                let ember = mix([26.0, 6.0, 10.0], [196.0, 44.0, 14.0], heat * 1.8);
                mix(ember, [255.0, 206.0, 70.0], (heat - 0.55) * 2.6).map(|c| c + grain * 18.0)
            };
            let glow = (1.0 - (xf - seam).abs() / (hf * 0.016)).clamp(0.0, 1.0);
            let lit = mix(color, [255.0, 250.0, 220.0], glow);
            frame.px[y * w + x] = [lit[0].clamp(0.0, 255.0) as u8, lit[1].clamp(0.0, 255.0) as u8, lit[2].clamp(0.0, 255.0) as u8, 255];
        }
    }
    // Rows of an atlas: standing, by the way an animal faces; 2 looks left and 3 right.
    let side = band * 0.74;
    let foot = band * 0.9;
    for (kind, row, x, tint) in [(Kind::Deer, 3, wf * 0.25, [256; 3]), (Kind::Wolf, 2, wf * 0.76, [300, 190, 170])] {
        let shadow = [x - side * 0.36, foot - side * 0.24, side * 0.72, side * 0.2];
        frame.draw(&art.shadow, [0, 0, art.shadow.w, art.shadow.h], shadow, 150);
        frame.draw_tinted(&art.animals[kind.index()], [0, row * 32, 32, 32], [x - side / 2.0, foot - side * 0.86, side, side], 255, tint);
    }
    frame.rect(0, band as i32, w as i32, h as i32, [14, 9, 6, 236]);
    frame.rect(0, band as i32, w as i32, (hf * 0.012).max(3.0) as i32, [255, 214, 110, 255]);
    let noted = !note.is_empty();
    let foot = if noted { 0.84 } else { 0.87 };
    pen.middle(&mut frame, titles[0], wf / 2.0, hf * foot, (hf * 0.185) as u32, [255, 214, 110, 255], (hf * 0.008) as i32);
    pen.middle(&mut frame, titles[1], wf / 2.0, hf * (foot + 0.085), (hf * 0.062) as u32, [255; 4], 2);
    if noted {
        pen.middle(&mut frame, note, wf / 2.0, hf * 0.975, (hf * 0.04) as u32, [255, 190, 120, 255], 1);
    }
    frame
}

/// Where on the island a card is taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spot {
    /// Where the camera is, which goes to whatever is going on.
    Camera,
    /// By one of this kind, the one with most of its own about it.
    Kind(Kind),
    /// Where it burns most.
    Fire,
}

/// The size of a card, as a post's picture is shown whole.
pub const CARD: (usize, usize) = (1200, 630);

/// The place of a card and how near it is seen: the spot itself, or the camera's place when there is none such.
fn place(line: &Timeline, head: f64, spot: Spot) -> Option<(Vec2, f32)> {
    let found = match spot {
        Spot::Camera => None,
        Spot::Kind(kind) => {
            let of_kind = |id: &u32| line.who.get(id).is_some_and(|card| usize::from(card.kind) == kind.index());
            let all: Vec<Vec2> = line.looks.back()?.animals.iter().filter(|(id, _)| of_kind(id)).map(|(_, spot)| spot.at).collect();
            let company = |at: &Vec2| all.iter().filter(|other| other.distance(*at) < 500.0).count();
            // A kind asked for is one with few left; were it not, the first hundred are looked at and no more.
            all.iter().take(100).copied().max_by_key(company).map(|at| (at, 1.15))
        }
        Spot::Fire => line.fields.iter().max_by_key(|(_, field)| field.fire.len()).filter(|(_, field)| !field.fire.is_empty()).map(|((sx, sy), field)| {
            let cells = field.fire.iter().map(|&(column, row)| Vec2::new((sx * SECTOR_CELLS + i32::from(column)) as f32 + 0.5, (sy * SECTOR_CELLS + i32::from(row)) as f32 + 0.5) * CELL);
            let middle = cells.clone().sum::<Vec2>() / field.fire.len() as f32;
            // A burning place, and not the middle of a ring of them, where nothing may be left.
            (cells.min_by(|a, b| a.distance(middle).total_cmp(&b.distance(middle))).unwrap_or(middle), 0.85)
        }),
    };
    found.or_else(|| line.camera(head))
}

/// Words in the middle at `y`, written smaller until they are inside the picture.
fn fitted(frame: &mut Frame, pen: &mut Pen, text: &str, y: f32, size: u32, colour: [u8; 4], edge: i32) {
    let mut size = size;
    while size > 16 && pen.width(text, size) > frame.w as f32 * 0.94 {
        size -= 2;
    }
    let middle = frame.w as f32 / 2.0;
    pen.middle(frame, text, middle, y, size, colour, edge);
}

/// A moment of the island for a post: the world as it is at a spot of it, over a band with its name and a line on
/// how the world is. None while the feed has too little to draw from.
pub fn card(art: &Art, pen: &mut Pen, mut line: Timeline, spot: Spot, title: &str, note: &str) -> Option<Frame> {
    let head = line.laid - 0.5;
    let (at, zoom) = place(&line, head, spot)?;
    // A post is seen small and by daylight: its night is half as dark, and its fog a haze.
    line.sky.light = line.sky.light.map(|c| c + (1.0 - c).max(0.0) * 0.55);
    line.sky.fog *= 0.35;
    let mut frame = Frame::new(CARD.0, CARD.1);
    let (w, h) = (CARD.0 as f32, CARD.1 as f32);
    let band = h * 0.76;
    let mut view = View::of(at, zoom, CARD.0, CARD.1);
    // The spot stands in the middle of what the band leaves free.
    view.top += h * 0.07 / view.k;
    let drawn = Scene::new(line.seed).draw(&mut frame, &line, head, 0.0, view, art, usize::MAX);
    for label in &drawn.labels {
        pen.middle(&mut frame, &label.name, label.at.x, label.at.y - 4.0, 20, [255, 236, 190, 255], 2);
    }
    frame.rect(0, band as i32, w as i32, h as i32, [14, 9, 6, 225]);
    frame.rect(0, band as i32, w as i32, 5, [255, 214, 110, 255]);
    fitted(&mut frame, pen, title, h * 0.88, 62, [255, 214, 110, 255], 3);
    fitted(&mut frame, pen, note, h * 0.955, 28, [255; 4], 2);
    Some(frame)
}

/// How the world of a timeline is just now, in a line for the preview.
#[must_use]
pub fn note(line: &Timeline) -> String {
    let alive: u32 = line.counts.iter().sum();
    let stage = match line.stage {
        1 => "золотой век",
        2 => "ад на земле",
        _ => "покой",
    };
    format!("сейчас: {stage} · живых {alive} · мир №{}", line.number)
}

/// A frame as a PNG, or as a JPEG.
pub fn encode(frame: &Frame, jpeg: bool) -> Vec<u8> {
    let Some(picture) = image::RgbaImage::from_raw(frame.w as u32, frame.h as u32, frame.bytes().to_vec()) else { return Vec::new() };
    let mut out = Cursor::new(Vec::new());
    let written = if jpeg {
        image::DynamicImage::ImageRgba8(picture).to_rgb8().write_to(&mut out, image::ImageFormat::Jpeg)
    } else {
        picture.write_to(&mut out, image::ImageFormat::Png)
    };
    written.map(|()| out.into_inner()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hub::Stretch;
    use island_core::feed::{Beat, Patch, Shot};
    use island_core::{Land, SECTOR};

    /// The home sector with a herd at one end and a lone wolf at the other, a fire between, the camera on none.
    fn line() -> (Timeline, Vec2) {
        let home = Land { seed: 5 }.home();
        let corner = Vec2::new(home.0 as f32, home.1 as f32) * SECTOR;
        let on = |x: f32, y: f32| [(corner.x + x) as i32, (corner.y + y) as i32];
        let animal = |id: i32, [x, y]: [i32; 2]| [id, x, y, 0];
        let look: Vec<i32> = [animal(1, on(100.0, 100.0)), animal(2, on(140.0, 100.0)), animal(3, on(1500.0, 100.0)), animal(4, on(120.0, 140.0))].concat();
        let card = |kind: u8| serde_json::from_value(serde_json::json!({"kind": kind, "size": 100, "name": "Шалун", "ward": "", "coat": [100, 100, 100], "sick": false})).expect("a card");
        let patch = Patch { looks: vec![look; 2], who: [(1, card(0)), (2, card(0)), (3, card(2)), (4, card(2))].into(), fire: vec![6, 6, 7, 6, 8, 6], ..Patch::default() };
        let shot = |at: f32| Shot { at, x: corner.x + 900.0, y: corner.y + 900.0, zoom: 1.0, cut: false };
        let beat = Beat { n: 1, long: 2.0, seed: 5, number: 1, shots: vec![shot(0.0), shot(1.0)], open: vec![home], alive: vec![home], ..Beat::default() };
        (laid(&[Arc::new(Stretch { n: 1, beat, patches: vec![(home, patch)], beat_json: Vec::new(), patch_json: std::collections::HashMap::new() })]), corner)
    }

    #[test]
    fn a_card_is_taken_where_its_moment_is() {
        let (line, corner) = line();
        let at = |spot: Spot| place(&line, 1.5, spot).map(|(at, _)| at - corner).expect("a place");
        assert!(at(Spot::Kind(Kind::Deer)).x < 200.0);
        assert!([120.0, 1500.0].iter().any(|x| (at(Spot::Kind(Kind::Wolf)).x - x).abs() < 2.0));
        assert!(at(Spot::Fire).distance(Vec2::new(7.5, 6.5) * CELL) < 1.0);
        assert!((at(Spot::Camera).x - 900.0).abs() < 2.0);
        assert_eq!(at(Spot::Kind(Kind::Fox)), at(Spot::Camera), "none of them left: what the camera sees");
        assert!(place(&Timeline::default(), 0.0, Spot::Camera).is_none(), "nothing told yet");
    }
}
