//! The game's pictures read from its folder, and the picture of the world as it is now for a link's preview.

use crate::hub::Hub;
use image::ImageReader;
use island_draw::text::Pen;
use island_draw::{Art, Frame, Picture, Timeline};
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
    let mut line = Timeline::default();
    for stretch in hub.after(0) {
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
