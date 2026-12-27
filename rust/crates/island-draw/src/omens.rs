//! What of the world's omens stands in the sky over the picture: a full moon, a rainbow, a comet on its way, stars
//! that fall. All of it in blocks, as the art is, and thin enough for the land to be seen through.

use crate::frame::Frame;
use island_core::feed::Sky;
use island_core::rng::{mix, unit};
use island_core::Vec2;

const BOW: [[u8; 3]; 6] = [[236, 84, 84], [246, 156, 66], [250, 222, 92], [112, 204, 112], [86, 156, 236], [156, 104, 220]];

/// `clock` is seconds that never stop.
pub fn over(frame: &mut Frame, sky: &Sky, clock: f64) {
    let size = Vec2::new(frame.w as f32, frame.h as f32);
    let block = (size.min_element() / 180.0).round().max(2.0);
    if sky.moon > 0.01 {
        moon(frame, size, block, sky.moon.min(1.0));
    }
    if sky.rainbow > 0.01 {
        rainbow(frame, size, block, sky.rainbow.min(1.0));
    }
    if sky.stars > 0.01 {
        stars(frame, size, block, sky.stars.min(1.0), clock);
    }
    if sky.comet > 0.001 {
        comet(frame, size, block, sky.comet.min(1.0), clock);
    }
}

fn dab(frame: &mut Frame, at: Vec2, side: f32, colour: [u8; 3], alpha: f32) {
    let [red, green, blue] = colour;
    frame.rect(at.x as i32, at.y as i32, side as i32, side as i32, [red, green, blue, (alpha.clamp(0.0, 1.0) * 255.0) as u8]);
}

fn moon(frame: &mut Frame, size: Vec2, block: f32, share: f32) {
    // It rises as the night deepens.
    let middle = Vec2::new(size.x * 0.78, size.y * (0.30 - 0.08 * share));
    let wide = 11.0;
    for row in -20..=20_i32 {
        for column in -20..=20_i32 {
            let far = Vec2::new(column as f32, row as f32).length();
            let at = middle + Vec2::new(column as f32, row as f32) * block;
            if far <= wide {
                let seas = [(-4.0, -3.0, 3.2), (3.0, 2.0, 2.6), (-2.0, 5.0, 2.2), (5.0, -5.0, 1.7)];
                let dark = seas.iter().any(|(x, y, r)| Vec2::new(column as f32 - x, row as f32 - y).length() < *r);
                dab(frame, at, block, if dark { [214, 210, 188] } else { [250, 246, 222] }, 0.92 * share);
            } else if far < 20.0 {
                dab(frame, at, block, [226, 232, 255], 0.16 * share * (1.0 - (far - wide) / 9.0));
            }
        }
    }
}

fn rainbow(frame: &mut Frame, size: Vec2, block: f32, share: f32) {
    let (foot, wide) = (Vec2::new(size.x * 0.5, size.y * 0.62), size.x * 0.62);
    let tall = (size.y * 0.42).min(wide);
    let band = (tall * 0.045).max(block);
    for column in 0..(size.x / block).ceil() as i32 {
        let x = (column as f32 + 0.5) * block;
        for (index, colour) in BOW.into_iter().enumerate() {
            let out = (wide - index as f32 * band, tall - index as f32 * band);
            let across = (x - foot.x) / out.0;
            if across.abs() >= 1.0 {
                continue;
            }
            let height = out.1 * (1.0 - across * across).sqrt();
            // It fades towards the land.
            let alpha = 0.55 * share * (height / out.1).powf(0.7);
            let top = ((foot.y - height) / block).round() * block;
            frame.rect((column as f32 * block) as i32, top as i32, block as i32, band.round() as i32, [colour[0], colour[1], colour[2], (alpha * 255.0) as u8]);
        }
    }
}

fn stars(frame: &mut Frame, size: Vec2, block: f32, share: f32, clock: f64) {
    for star in 0..(18.0 * share) as u64 {
        let turn = clock * 0.55 + f64::from(unit(mix(star ^ 0x57A2)));
        let seed = mix(star ^ ((turn as u64) << 24));
        let gone = turn.fract() as f32;
        let from = Vec2::new(unit(seed) * size.x * 1.2, unit(seed.rotate_left(17)) * size.y * 0.55 - size.y * 0.1);
        let head = from + Vec2::new(-0.55, 0.5) * gone * size.min_element();
        let bright = (gone * std::f32::consts::PI).sin();
        for step in 0..12 {
            let side = if step < 2 { 2.0 * block } else { 1.5 * block };
            dab(frame, head + Vec2::new(0.74, -0.67) * step as f32 * 1.4 * block, side, if step < 2 { [255, 255, 240] } else { [186, 220, 255] }, bright * (1.0 - step as f32 / 12.0));
        }
    }
}

fn comet(frame: &mut Frame, size: Vec2, block: f32, share: f32, clock: f64) {
    // It crosses the sky from its corner and grows as it comes.
    let head = Vec2::new(size.x * (0.94 - 0.55 * share), size.y * (0.12 + 0.2 * share));
    let grown = 1.6 + 2.2 * share;
    let back = Vec2::new(0.9, -0.42);
    for step in (0..34).rev() {
        let along = step as f32 / 34.0;
        let flutter = ((clock * 9.0).rem_euclid(std::f64::consts::TAU) as f32 + step as f32 * 0.8).sin() * along * 2.0 * block;
        let side = (block * grown * (2.7 - 2.1 * along)).max(1.0);
        let at = head + back * step as f32 * block * 1.7 * grown + back.perp() * flutter - Vec2::splat(side / 2.0);
        dab(frame, at, side, if along < 0.2 { [255, 236, 170] } else if along < 0.5 { [255, 170, 70] } else { [240, 96, 60] }, 0.95 * (1.0 - along).powf(1.1));
    }
    for (wide, alpha) in [(6.5, 0.22), (4.4, 0.45), (2.6, 1.0)] {
        let side = block * wide * grown * 0.75;
        dab(frame, head - Vec2::splat(side / 2.0), side, [255, 248, 220], alpha);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_sign_is_seen_and_an_empty_sky_is_left_alone() {
        let changed = |sky: Sky, w: usize, h: usize| {
            let mut frame = Frame::new(w, h);
            frame.fill([60, 110, 60, 255]);
            let before = frame.px.clone();
            over(&mut frame, &sky, 3.7);
            frame.px.iter().zip(&before).filter(|(a, b)| a != b).count()
        };
        for (w, h) in [(390, 844), (1280, 720)] {
            assert_eq!(changed(Sky::default(), w, h), 0);
            let all = w * h;
            for sky in [Sky { moon: 1.0, ..Sky::default() }, Sky { rainbow: 1.0, ..Sky::default() }, Sky { comet: 0.5, ..Sky::default() }, Sky { stars: 1.0, ..Sky::default() }] {
                let seen = changed(sky.clone(), w, h);
                assert!(seen > all / 400 && seen < all / 3, "{seen} of {all}: {sky:?}");
            }
        }
    }
}
