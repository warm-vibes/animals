//! Words over the picture, light with a dark edge so they read on anything.

use crate::frame::Frame;
use fontdue::{Font, FontSettings, Metrics};
use std::collections::HashMap;

pub struct Pen {
    font: Font,
    glyphs: HashMap<(char, u32), (Metrics, Vec<u8>)>,
}

impl Pen {
    pub fn new(font: &[u8]) -> Result<Self, &'static str> {
        Ok(Self { font: Font::from_bytes(font, FontSettings::default())?, glyphs: HashMap::new() })
    }

    pub fn width(&mut self, text: &str, size: u32) -> f32 {
        text.chars().map(|c| self.glyph(c, size).0.advance_width).sum()
    }

    fn glyph(&mut self, c: char, size: u32) -> &(Metrics, Vec<u8>) {
        // A letter the font has no shape for is drawn as nothing and takes no room: the font's own stand-in for
        // it is an empty box, and a name is not to end in boxes.
        self.glyphs.entry((c, size)).or_insert_with(|| if self.font.lookup_glyph_index(c) == 0 { (Metrics::default(), Vec::new()) } else { self.font.rasterize(c, size as f32) })
    }

    /// `text` with its middle at `x` and its foot at `y`; `edge` is the dark border's width, 0 for none.
    #[allow(clippy::too_many_arguments)]
    pub fn middle(&mut self, frame: &mut Frame, text: &str, x: f32, y: f32, size: u32, color: [u8; 4], edge: i32) {
        let from = x - self.width(text, size) / 2.0;
        let around = [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, 1), (-1, 1), (1, -1)];
        if edge > 0 {
            for (dx, dy) in around {
                self.write(frame, text, from + (dx * edge) as f32, y + (dy * edge) as f32, size, [20, 14, 6, 230]);
            }
        }
        self.write(frame, text, from, y, size, color);
    }

    pub fn write(&mut self, frame: &mut Frame, text: &str, x: f32, y: f32, size: u32, color: [u8; 4]) {
        let mut pen = x;
        for c in text.chars() {
            let (metrics, mask) = self.glyph(c, size);
            let left = pen.round() as i32 + metrics.xmin;
            let top = y.round() as i32 - metrics.height as i32 - metrics.ymin;
            if metrics.width > 0 {
                for (row, line) in mask.chunks_exact(metrics.width).enumerate() {
                    for (column, &share) in line.iter().enumerate().filter(|(_, share)| **share > 0) {
                        frame.dot(left + column as i32, top + row as i32, color, share);
                    }
                }
            }
            pen += metrics.advance_width;
        }
    }
}
