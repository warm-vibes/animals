//! Chance that is the same everywhere: `SplitMix64`, and hashes of places.

use serde::{Deserialize, Serialize};

const GAMMA: u64 = 0x9E37_79B9_7F4A_7C15;

const fn finish(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// A number mixed past recognition.
#[must_use]
pub const fn mix(z: u64) -> u64 {
    finish(z.wrapping_add(GAMMA))
}

/// The hash of a lattice point under a seed.
#[must_use]
pub const fn at(seed: u64, x: i32, y: i32) -> u64 {
    mix(seed ^ mix(((x as u32 as u64) << 32) | y as u32 as u64))
}

/// A hash as a number in [0, 1).
#[must_use]
pub fn unit(hash: u64) -> f32 {
    (hash >> 40) as f32 / 16_777_216.0
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rng(u64);

impl Rng {
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self(mix(seed))
    }

    pub const fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(GAMMA);
        finish(self.0)
    }

    /// In [0, 1).
    pub fn unit(&mut self) -> f32 {
        unit(self.next())
    }

    pub fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }

    /// In `0..n`; 0 for none.
    pub fn below(&mut self, n: usize) -> usize {
        if n == 0 { 0 } else { (self.next() % n as u64) as usize }
    }

    pub fn chance(&mut self, p: f32) -> bool {
        self.unit() < p
    }

    /// About `mean`, within a fifth of it mostly: the sum of three throws.
    pub fn about(&mut self, mean: f32, spread: f32) -> f32 {
        mean + (self.unit() + self.unit() + self.unit() - 1.5) * spread
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_seed_throws_the_same_and_fairly() {
        let (mut a, mut b) = (Rng::new(7), Rng::new(7));
        let throws: Vec<f32> = (0..2000).map(|_| a.unit()).collect();
        assert!(throws.iter().all(|t| (0.0..1.0).contains(t)));
        assert_eq!(throws[..5], (0..5).map(|_| b.unit()).collect::<Vec<_>>()[..]);
        let mean = throws.iter().sum::<f32>() / 2000.0;
        assert!((mean - 0.5).abs() < 0.03, "{mean}");
        assert_ne!(at(1, 2, 3), at(1, 3, 2));
        assert_ne!(at(1, -1, 0), at(1, 0, -1));
    }
}
