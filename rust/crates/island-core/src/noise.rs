//! Smooth noise from hashes, with nothing in it but sums and products: the same on a server and in a browser.

use crate::rng::{at, unit};

/// Value noise in [0, 1], its lattice on the whole numbers.
#[must_use]
pub fn value(seed: u64, x: f32, y: f32) -> f32 {
    let (x0, y0) = (x.floor(), y.floor());
    let (ix, iy) = (x0 as i32, y0 as i32);
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let (u, v) = (ease(x - x0), ease(y - y0));
    let corner = |dx: i32, dy: i32| unit(at(seed, ix.wrapping_add(dx), iy.wrapping_add(dy)));
    let top = corner(0, 0) + (corner(1, 0) - corner(0, 0)) * u;
    let bottom = corner(0, 1) + (corner(1, 1) - corner(0, 1)) * u;
    top + (bottom - top) * v
}

/// `octaves` of it, each twice as fine and half as strong, in [0, 1].
#[must_use]
pub fn fbm(seed: u64, x: f32, y: f32, octaves: u32) -> f32 {
    let (mut sum, mut total, mut strength, mut scale) = (0.0, 0.0, 0.5, 1.0);
    for octave in 0..octaves {
        sum += strength * value(seed.wrapping_add(u64::from(octave) * 1013), x * scale, y * scale);
        total += strength;
        strength *= 0.5;
        scale *= 2.0;
    }
    sum / total
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_is_smooth_and_goes_on_past_zero() {
        let mut before = value(3, -2.0, 0.5);
        for step in 1..400 {
            let now = value(3, -2.0 + step as f32 * 0.01, 0.5);
            assert!((now - before).abs() < 0.05, "a jump at {step}");
            assert!((0.0..=1.0).contains(&now));
            before = now;
        }
        assert!((0.0..=1.0).contains(&fbm(9, -1234.5, 987.25, 4)));
    }
}
