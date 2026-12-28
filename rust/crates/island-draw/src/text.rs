//! Words over the picture, light with a dark edge so they read on anything.

use crate::frame::Frame;
use fontdue::{Font, FontSettings, Metrics};
use std::collections::HashMap;

/// The dark of a border, and how much of what is under it one laying of a letter lets through at its fullest.
const DARK: [u8; 4] = [20, 14, 6, 255];
const DARKNESS: f32 = 230.0 / 255.0;
/// A border is its letter laid about itself these eight ways, each its width away.
const AROUND: [(isize, isize); 8] = [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, 1), (-1, 1), (1, -1)];

pub struct Pen {
    /// The font, and those a letter is taken from when it has none.
    fonts: Vec<Font>,
    glyphs: HashMap<(char, u32), (Metrics, Vec<u8>)>,
    /// Each letter's border, by its size and the border's width: how wide the mask is, and the mask.
    borders: HashMap<(char, u32, i32), (usize, Vec<u8>)>,
}

/// The border of a letter whose own mask is `mask`, `w` wide: one mask, `edge` wider on every side, that darkens
/// what is under it just as the letter laid eight times about itself in the border's dark would. Worked out once
/// a letter, so that words with a border cost two passes over their pixels each frame and not nine.
fn border(mask: &[u8], w: usize, edge: usize) -> (usize, Vec<u8>) {
    if w == 0 || mask.is_empty() {
        return (0, Vec::new());
    }
    let (wide, tall) = (w + edge * 2, mask.len() / w + edge * 2);
    // How much of what is under still shows at each pixel: every laying takes its share away.
    let mut shows = vec![1.0_f32; wide * tall];
    for (dx, dy) in AROUND {
        for (row, line) in mask.chunks_exact(w).enumerate() {
            for (column, &share) in line.iter().enumerate().filter(|(_, share)| **share > 0) {
                // Never below nothing: a laying goes at most the border's width up or left, and the mask is that
                // much wider.
                let (x, y) = ((column + edge).wrapping_add_signed(dx * edge as isize), (row + edge).wrapping_add_signed(dy * edge as isize));
                shows[y * wide + x] *= 1.0 - DARKNESS * f32::from(share) / 255.0;
            }
        }
    }
    (wide, shows.iter().map(|left| ((1.0 - left) * 255.0).round() as u8).collect())
}

/// A letter's mask. One the font has no shape for is drawn as nothing and takes no room: the font's own stand-in
/// for it is an empty box, and a name is not to end in boxes.
fn shape(fonts: &[Font], c: char, size: u32) -> (Metrics, Vec<u8>) {
    let Some(at) = fonts.iter().position(|font| font.lookup_glyph_index(c) != 0) else { return (Metrics::default(), Vec::new()) };
    // Letters of a plain font beside those drawn in dots: a little smaller, to stand as high.
    fonts[at].rasterize(c, size as f32 * if at == 0 { 1.0 } else { 0.86 })
}

impl Pen {
    pub fn new(font: &[u8]) -> Result<Self, &'static str> {
        Ok(Self { fonts: vec![Font::from_bytes(font, FontSettings::default())?], glyphs: HashMap::new(), borders: HashMap::new() })
    }

    /// The same pen with another font for the letters its own lacks.
    ///
    /// # Errors
    /// When that is no font.
    pub fn or(mut self, font: &[u8]) -> Result<Self, &'static str> {
        self.fonts.push(Font::from_bytes(font, FontSettings::default())?);
        Ok(self)
    }

    /// `text` from `x` on with its foot at `y`, in the page's two inks: the upper part of a letter in the first, the
    /// lower in the second; with a dark border `edge` wide.
    #[allow(clippy::too_many_arguments)]
    pub fn inked(&mut self, frame: &mut Frame, text: &str, x: f32, y: f32, size: u32, ink: [[u8; 4]; 2], edge: i32) {
        if edge > 0 {
            self.edge(frame, text, x, y, size, edge);
        }
        let turn = y.round() as i32 - (size * 3 / 10) as i32;
        self.lay(frame, text, x, y, size, |row| if row < turn { ink[0] } else { ink[1] });
    }

    pub fn width(&mut self, text: &str, size: u32) -> f32 {
        text.chars().map(|c| self.glyph(c, size).0.advance_width).sum()
    }

    fn glyph(&mut self, c: char, size: u32) -> &(Metrics, Vec<u8>) {
        self.glyphs.entry((c, size)).or_insert_with(|| shape(&self.fonts, c, size))
    }

    /// `text` with its middle at `x` and its foot at `y`; `edge` is the dark border's width, 0 for none.
    #[allow(clippy::too_many_arguments)]
    pub fn middle(&mut self, frame: &mut Frame, text: &str, x: f32, y: f32, size: u32, color: [u8; 4], edge: i32) {
        let from = x - self.width(text, size) / 2.0;
        if edge > 0 {
            self.edge(frame, text, from, y, size, edge);
        }
        self.write(frame, text, from, y, size, color);
    }

    /// The dark border of `text` as `write` would place it.
    fn edge(&mut self, frame: &mut Frame, text: &str, x: f32, y: f32, size: u32, edge: i32) {
        let mut pen = x;
        for c in text.chars() {
            let (metrics, mask) = self.glyphs.entry((c, size)).or_insert_with(|| shape(&self.fonts, c, size));
            let (wide, dark) = self.borders.entry((c, size, edge)).or_insert_with(|| border(mask, metrics.width, edge as usize));
            let left = pen.round() as i32 + metrics.xmin - edge;
            let top = y.round() as i32 - metrics.height as i32 - metrics.ymin - edge;
            if *wide > 0 {
                for (row, line) in dark.chunks_exact(*wide).enumerate() {
                    for (column, &share) in line.iter().enumerate().filter(|(_, share)| **share > 0) {
                        frame.dot(left + column as i32, top + row as i32, DARK, share);
                    }
                }
            }
            pen += metrics.advance_width;
        }
    }

    pub fn write(&mut self, frame: &mut Frame, text: &str, x: f32, y: f32, size: u32, color: [u8; 4]) {
        self.lay(frame, text, x, y, size, |_| color);
    }

    /// The letters, each row of the frame in a colour of its own.
    fn lay(&mut self, frame: &mut Frame, text: &str, x: f32, y: f32, size: u32, color: impl Fn(i32) -> [u8; 4]) {
        let mut pen = x;
        for c in text.chars() {
            let (metrics, mask) = self.glyph(c, size);
            let left = pen.round() as i32 + metrics.xmin;
            let top = y.round() as i32 - metrics.height as i32 - metrics.ymin;
            if metrics.width > 0 {
                for (row, line) in mask.chunks_exact(metrics.width).enumerate() {
                    let ink = color(top + row as i32);
                    for (column, &share) in line.iter().enumerate().filter(|(_, share)| **share > 0) {
                        frame.dot(left + column as i32, top + row as i32, ink, share);
                    }
                }
            }
            pen += metrics.advance_width;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_border_in_one_pass_is_the_letter_laid_eight_times() {
        // A letter of sorts: a slanted bar, soft at its ends.
        let (w, h, edge) = (5_usize, 6_usize, 2_usize);
        let letter: Vec<u8> = (0..w * h).map(|i| if (i % w + i / w) % 3 == 0 { 255 } else if i % 7 == 0 { 90 } else { 0 }).collect();
        let ground = |x: usize, y: usize| [(x * 23 % 256) as u8, (y * 41 % 256) as u8, 200, 255];
        let fresh = || {
            let mut frame = Frame::new(16, 16);
            for (i, p) in frame.px.iter_mut().enumerate() {
                *p = ground(i % 16, i / 16);
            }
            frame
        };
        let (at_x, at_y) = (4_i32, 4_i32);
        let mut nine = fresh();
        for (dx, dy) in AROUND {
            for (i, &share) in letter.iter().enumerate().filter(|(_, share)| **share > 0) {
                let (x, y) = (at_x + (i % w) as i32 + (dx * edge as isize) as i32, at_y + (i / w) as i32 + (dy * edge as isize) as i32);
                nine.dot(x, y, [20, 14, 6, 230], share);
            }
        }
        let mut once = fresh();
        let (wide, mask) = border(&letter, w, edge);
        assert_eq!((wide, mask.len()), (w + 4, (w + 4) * (h + 4)));
        for (i, &share) in mask.iter().enumerate().filter(|(_, share)| **share > 0) {
            once.dot(at_x - edge as i32 + (i % wide) as i32, at_y - edge as i32 + (i / wide) as i32, DARK, share);
        }
        assert_ne!(once.px, fresh().px, "something was drawn");
        for (a, b) in nine.px.iter().zip(&once.px) {
            for c in 0..3 {
                assert!(a[c].abs_diff(b[c]) <= 4, "{a:?} and {b:?}");
            }
        }
        assert_eq!(border(&[], 0, 2), (0, Vec::new()), "a space has no border");
    }
}
