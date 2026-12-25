//! The game's pictures read from its folder, and the picture of the world as it is now for a link's preview.

use crate::hub::Hub;
use image::ImageReader;
use island_draw::hud::{self, Words};
use island_draw::text::Pen;
use island_draw::{Art, Frame, Picture, Scene, Timeline, View};
use island_core::Kind;
use std::error::Error;
use std::io::Cursor;
use std::path::Path;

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

/// The timeline of what the hub has just now.
#[must_use]
pub fn timeline(hub: &Hub) -> Timeline {
    let mut line = Timeline::default();
    for stretch in hub.after(0) {
        let patches: Vec<_> = stretch.patches.iter().map(|(sector, patch)| (*sector, patch)).collect();
        line.lay(&stretch.beat, &patches);
    }
    line
}

/// The world as it is, with a title over it: for a link's preview, or square and close for a bot's face.
pub fn poster(line: &Timeline, art: &Art, pen: &mut Pen, w: usize, h: usize, titles: [&str; 2]) -> Frame {
    let mut frame = Frame::new(w, h);
    let head = (line.laid - 0.3).max(0.0);
    let (at, _) = line.camera(head).unwrap_or_default();
    let mut scene = Scene::new(line.seed);
    let view = View::of(at, if w == h { 1.9 } else { 1.15 }, w, h);
    let drawn = scene.draw(&mut frame, line, head, 0.0, view, art, usize::MAX);
    let s = h as f32 / 630.0;
    if w == h {
        frame.rect(0, (h as f32 * 0.64) as i32, w as i32, (h as f32 * 0.36) as i32, [16, 12, 8, 200]);
        pen.middle(&mut frame, titles[0], w as f32 / 2.0, h as f32 * 0.8, (h as f32 * 0.17) as u32, [255, 226, 150, 255], 3);
        pen.middle(&mut frame, titles[1], w as f32 / 2.0, h as f32 * 0.93, (h as f32 * 0.075) as u32, [255; 4], 2);
    } else {
        hud::draw(&mut frame, line, art, &Words::default(), &drawn.labels, pen);
        frame.rect(0, (h as f32 * 0.58) as i32, w as i32, (h as f32 * 0.42) as i32, [16, 12, 8, 190]);
        pen.middle(&mut frame, titles[0], w as f32 / 2.0, h as f32 * 0.76, (96.0 * s) as u32, [255, 226, 150, 255], 3);
        pen.middle(&mut frame, titles[1], w as f32 / 2.0, h as f32 * 0.9, (44.0 * s) as u32, [255; 4], 2);
    }
    frame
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
