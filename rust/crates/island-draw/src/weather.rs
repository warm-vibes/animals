//! The sky over the picture: the hour's light, rain, snow, fog and heat, the gold of a good age, the red of hell,
//! and the flash of a blow from above.

use crate::frame::Frame;
use island_core::feed::Sky;
use island_core::rng::{mix, unit};

/// `clock` is seconds that never stop, for what falls and drifts; `flash` is 1 at a blow and fades to 0.
pub fn over(frame: &mut Frame, sky: &Sky, stage: u8, clock: f64, flash: f32) {
    let mut light = if sky.light == [0.0; 3] { [1.0; 3] } else { sky.light };
    match stage {
        1 => light = [light[0] * 1.06, light[1] * 1.02, light[2] * 0.9],
        2 => light = [light[0] * 1.05, light[1] * 0.62, light[2] * 0.55],
        _ => {}
    }
    if sky.heat > 0.02 {
        light = [light[0] * (1.0 + 0.05 * sky.heat), light[1], light[2] * (1.0 - 0.1 * sky.heat)];
    }
    frame.tint(light);
    let (w, h) = (frame.w as f32, frame.h as f32);
    let scale = (w.min(h) / 720.0).max(0.5);
    // How far something has gone that moves `speed` a second, turned over within `size`: worked out on the long
    // clock and only then made small, so that it goes as evenly in the stream's third month as in its first.
    let gone = |speed: f32, size: f32| (clock * f64::from(speed)).rem_euclid(f64::from(size)) as f32;
    let wrap = |v: f32, size: f32| v.rem_euclid(size);
    if sky.fog > 0.02 {
        frame.rect(0, 0, frame.w as i32, frame.h as i32, [232, 236, 240, (sky.fog.min(1.0) * 70.0) as u8]);
    }
    let falling = |n: usize, amount: f32| (n as f32 * amount.min(1.0)) as u64;
    for i in 0..falling(170, sky.rain) {
        let (a, b, c) = (unit(mix(i)), unit(mix(i ^ 0xAB)), 0.6 + unit(mix(i ^ 0xCD)) * 0.8);
        let (x, y) = (wrap(a * w - gone(170.0 * scale, w), w), wrap(b * h + gone(900.0 * c * scale, h + 40.0), h + 40.0) - 20.0);
        for step in 0..(14.0 * c * scale) as i32 {
            frame.dot((x - step as f32 * 0.2) as i32, y as i32 + step, [206, 226, 255, 255], 120);
        }
    }
    for i in 0..falling(190, sky.snow) {
        let (a, b, c) = (unit(mix(i ^ 0x11)), unit(mix(i ^ 0x22)), 0.6 + unit(mix(i ^ 0x33)) * 0.8);
        let drift = (wrap(gone(c, 4.0) + i as f32, 4.0) - 2.0).abs() - 1.0;
        let side = (2.5 * c * scale).max(1.0) as i32;
        frame.rect(wrap(a * w + drift * 22.0 * scale, w) as i32, wrap(b * h + gone(70.0 * c * scale, h), h) as i32, side, side, [255, 255, 255, 215]);
    }
    if stage == 1 {
        // A golden age glints.
        for i in 0..40_u64 {
            let lit = wrap(gone(0.7, 5.0) + unit(mix(i ^ 0x77)) * 5.0, 5.0);
            if lit < 0.5 {
                let side = (3.0 * scale) as i32;
                frame.rect((unit(mix(i ^ 0x55)) * w) as i32, (unit(mix(i ^ 0x66)) * h) as i32, side, side, [255, 236, 150, (255.0 * (1.0 - lit * 2.0)) as u8]);
            }
        }
    }
    if stage == 2 {
        // Embers rise in hell.
        for i in 0..50_u64 {
            let (a, c) = (unit(mix(i ^ 0x91)), 0.5 + unit(mix(i ^ 0x92)));
            let side = (2.5 * scale).max(1.0) as i32;
            frame.rect((a * w) as i32, (h - wrap(unit(mix(i ^ 0x93)) * h + gone(60.0 * c * scale, h), h)) as i32, side, side, [255, 140, 40, 200]);
        }
    }
    if flash > 0.01 {
        frame.rect(0, 0, frame.w as i32, frame.h as i32, [255, 250, 235, (flash.min(1.0) * 235.0) as u8]);
    }
}
