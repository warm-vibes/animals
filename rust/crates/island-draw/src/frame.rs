//! Pixels: RGBA, 8 bits a channel, scaled without smoothing as pixel art is.

/// A picture to draw from, with the span of each row that has anything in it.
#[derive(Debug, Clone)]
pub struct Picture {
    pub w: usize,
    pub h: usize,
    pub px: Vec<[u8; 4]>,
    spans: Vec<(usize, usize)>,
}

impl Picture {
    /// From RGBA bytes; None when they are not `w * h` pixels.
    pub fn new(w: usize, h: usize, rgba: &[u8]) -> Option<Self> {
        let (px, rest) = rgba.as_chunks::<4>();
        if !rest.is_empty() || px.len() != w * h || w == 0 {
            return None;
        }
        Some(Self::of(w, px.to_vec()))
    }

    /// From pixels, in rows of `w`.
    #[must_use]
    pub fn of(w: usize, px: Vec<[u8; 4]>) -> Self {
        let w = w.max(1);
        let spans = px
            .chunks_exact(w)
            .map(|row| {
                let first = row.iter().position(|p| p[3] > 0).unwrap_or(w);
                let last = row.iter().rposition(|p| p[3] > 0).map_or(0, |i| i + 1);
                (first, last)
            })
            .collect();
        Self { w, h: px.len() / w, px, spans }
    }
}

/// Part of a picture: left, top, width, height.
pub type Part = [usize; 4];

#[derive(Debug, Clone)]
pub struct Frame {
    pub w: usize,
    pub h: usize,
    pub px: Vec<[u8; 4]>,
}

fn over(under: &mut [u8; 4], p: [u8; 4], alpha: u32) {
    let a = u32::from(p[3]) * alpha / 255;
    if a >= 255 {
        *under = p;
        return;
    }
    for c in 0..3 {
        under[c] = ((u32::from(p[c]) * a + u32::from(under[c]) * (255 - a) + 127) / 255) as u8;
    }
}

impl Frame {
    pub fn new(w: usize, h: usize) -> Self {
        Self { w, h, px: vec![[0, 0, 0, 255]; w * h] }
    }

    pub fn fill(&mut self, color: [u8; 4]) {
        self.px.fill(color);
    }

    pub fn bytes(&self) -> &[u8] {
        self.px.as_flattened()
    }

    /// `part` of `picture` stretched over the box from (x, y) to (x + w, y + h), nearest pixel, clipped.
    /// `alpha` 255 as it is. A row that repeats the one above, as a stretched one does, is not read again.
    pub fn draw(&mut self, picture: &Picture, part: Part, at: [f32; 4], alpha: u32) {
        self.draw_tinted(picture, part, at, alpha, [256; 3]);
    }

    /// As `draw`, each colour of the picture multiplied by `tint` over 256: an animal's own coat.
    pub fn draw_tinted(&mut self, picture: &Picture, part: Part, at: [f32; 4], alpha: u32, tint: [u32; 3]) {
        let [x, y, w, h] = at;
        let [px, py, pw, ph] = part;
        if w < 0.5 || h < 0.5 || pw == 0 || ph == 0 || px + pw > picture.w || py + ph > picture.h {
            return;
        }
        let clip = |from: f32, size: f32, end: usize| {
            ((from.round().max(0.0) as usize).min(end), ((from + size).round().max(0.0) as usize).min(end))
        };
        let (x0, x1) = clip(x, w, self.w);
        let (y0, y1) = clip(y, h, self.h);
        if x0 >= x1 {
            return;
        }
        let (step_x, step_y) = (pw as f32 / w, ph as f32 / h);
        let columns: Vec<usize> =
            (x0..x1).map(|i| px + (((i as f32 + 0.5 - x) * step_x).max(0.0) as usize).min(pw - 1)).collect();
        for row in y0..y1 {
            let from = py + (((row as f32 + 0.5 - y) * step_y).max(0.0) as usize).min(ph - 1);
            let (first, last) = picture.spans[from];
            if first >= last {
                continue;
            }
            let source = &picture.px[from * picture.w..(from + 1) * picture.w];
            let line = &mut self.px[row * self.w + x0..row * self.w + x1];
            for (under, &column) in line.iter_mut().zip(&columns) {
                let mut p = source[column];
                if p[3] > 0 {
                    if tint != [256; 3] {
                        for c in 0..3 {
                            p[c] = (u32::from(p[c]) * tint[c] / 256).min(255) as u8;
                        }
                    }
                    over(under, p, alpha);
                }
            }
        }
    }

    /// A square of ground `side` pixels a side, which has no holes: whole rows at once, stretched by `scale`.
    pub fn lay(&mut self, px: &[[u8; 4]], side: usize, at: [f32; 3]) {
        let [x, y, scale] = at;
        let long = side as f32 * scale;
        self.lay_part(px, side, [0.0, 0.0, side as f32], [x, y, x + long, y + long]);
    }

    /// As `lay`, but of the square only the smaller one of `part` (its left, top and side), over the box from
    /// `at`'s first corner to its second.
    pub fn lay_part(&mut self, px: &[[u8; 4]], side: usize, part: [f32; 3], at: [f32; 4]) {
        let [left, top, long] = part;
        let [x, y, right, bottom] = at;
        let bound = |v: f32, end: usize| (v.round().max(0.0) as usize).min(end);
        let (x0, x1) = (bound(x, self.w), bound(right, self.w));
        let (y0, y1) = (bound(y, self.h), bound(bottom, self.h));
        if x0 >= x1 || px.len() != side * side {
            return;
        }
        let near = |i: usize, start: f32, end: f32, from: f32| ((from + (i as f32 + 0.5 - start).max(0.0) * long / (end - start)) as usize).min(side - 1);
        let columns: Vec<usize> = (x0..x1).map(|i| near(i, x, right, left)).collect();
        let mut before = usize::MAX;
        for row in y0..y1 {
            let from = near(row, y, bottom, top);
            let start = row * self.w;
            if from == before {
                self.px.copy_within(start - self.w + x0..start - self.w + x1, start + x0);
                continue;
            }
            before = from;
            let source = &px[from * side..(from + 1) * side];
            for (under, &column) in self.px[start + x0..start + x1].iter_mut().zip(&columns) {
                *under = source[column];
            }
        }
    }

    /// The light of the hour over everything.
    pub fn tint(&mut self, light: [f32; 3]) {
        let by = light.map(|c| (c.clamp(0.0, 1.0) * 256.0) as u32);
        if by == [256; 3] {
            return;
        }
        for p in &mut self.px {
            *p = [((u32::from(p[0]) * by[0]) >> 8) as u8, ((u32::from(p[1]) * by[1]) >> 8) as u8, ((u32::from(p[2]) * by[2]) >> 8) as u8, p[3]];
        }
    }

    /// A box of one colour, its alpha counted.
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: [u8; 4]) {
        let bound = |v: i32, end: usize| (v.max(0) as usize).min(end);
        let (x0, x1) = (bound(x, self.w), bound(x + w, self.w));
        if x0 >= x1 || color[3] == 0 {
            return;
        }
        // The same as `over`, with all that is the same for every pixel worked out once: whole bands of the frame are
        // shaded so, and the plain sums are done many at a time.
        let (own, under) = (u32::from(color[3]), 255 - u32::from(color[3]));
        let add = [0, 1, 2].map(|c| u32::from(color[c]) * own + 127);
        for row in bound(y, self.h)..bound(y + h, self.h) {
            let line = &mut self.px[row * self.w + x0..row * self.w + x1];
            if own == 255 {
                line.fill(color);
                continue;
            }
            for p in line {
                // A division by 255 of what is under 65536.
                let mixed = |c: usize| {
                    let sum = u32::from(p[c]) * under + add[c] + 1;
                    ((sum + (sum >> 8)) >> 8) as u8
                };
                *p = [mixed(0), mixed(1), mixed(2), p[3]];
            }
        }
    }

    /// One pixel under a mask's share of a colour.
    pub fn dot(&mut self, x: i32, y: i32, color: [u8; 4], share: u8) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            over(&mut self.px[y as usize * self.w + x as usize], color, u32::from(share));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_is_stretched_clipped_and_its_holes_show_what_is_under() {
        let art = Picture::new(2, 1, &[255, 0, 0, 255, 0, 0, 0, 0]).expect("two pixels");
        let mut frame = Frame::new(4, 2);
        frame.draw(&art, [0, 0, 2, 1], [-2.0, 0.0, 4.0, 2.0], 255);
        assert_eq!(frame.px[0], [0, 0, 0, 255], "the hole, and the red clipped away");
        frame.draw(&art, [0, 0, 2, 1], [0.0, 0.0, 4.0, 2.0], 255);
        assert_eq!(frame.px[..4], [[255, 0, 0, 255], [255, 0, 0, 255], [0, 0, 0, 255], [0, 0, 0, 255]]);
        assert_eq!(frame.px[4], [255, 0, 0, 255]);
        assert!(Picture::new(2, 2, &[0; 4]).is_none());
    }

    #[test]
    fn a_box_is_laid_as_a_picture_of_its_colour_would_be() {
        for alpha in [1, 60, 128, 200, 254, 255] {
            let color = [200, 30, 90, alpha];
            let mut frame = Frame::new(256, 1);
            for (n, p) in frame.px.iter_mut().enumerate() {
                *p = [n as u8, 255 - n as u8, 7, 255];
            }
            let mut other = frame.clone();
            frame.rect(0, 0, 256, 1, color);
            other.px.iter_mut().for_each(|p| over(p, color, 255));
            assert_eq!(frame.px, other.px, "{alpha}");
        }
    }

    #[test]
    fn ground_fills_rows_alike_and_a_coat_tints() {
        let tile = [[1, 1, 1, 255], [2, 2, 2, 255], [3, 3, 3, 255], [4, 4, 4, 255]];
        let mut frame = Frame::new(4, 5);
        frame.lay(&tile, 2, [0.0, 0.0, 2.0]);
        assert_eq!(frame.px[0..4], frame.px[4..8]);
        assert_eq!(frame.px[3], [2, 2, 2, 255]);
        assert_eq!(frame.px[8], [3, 3, 3, 255]);
        assert_eq!(frame.px[16], [0, 0, 0, 255], "nothing past its end");
        frame.lay_part(&tile, 2, [1.0, 0.0, 1.0], [0.0, 0.0, 4.0, 3.0]);
        assert!(frame.px[..12].iter().all(|p| *p == tile[1]) && frame.px[12] == tile[2], "a quarter of it alone, stretched");
        let red = Picture::new(1, 1, &[200, 100, 50, 255]).expect("a pixel");
        frame.draw_tinted(&red, [0, 0, 1, 1], [0.0, 4.0, 1.0, 1.0], 255, [128, 256, 512]);
        assert_eq!(frame.px[16], [100, 100, 100, 255]);
    }
}
