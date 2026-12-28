//! Places and directions, chance, and the size of the sea.

use serde::{Deserialize, Serialize};
use std::ops::{Add, Mul, Sub};

/// Seconds in a step.
pub const DT: f32 = 0.125;
/// The water as it is open now. It begins as a small bay and opens as life in it reaches what `sea` asks for.
#[derive(Debug, Clone, Copy)]
pub struct Bay {
    pub name: &'static str,
    /// It is round, of this radius, and this deep: `y` is 0 at the sand.
    pub wide: f32,
    pub deep: f32,
    /// The most creatures at once, how few wild ones there ever are, the crumbs it holds, and the most cells a body
    /// has here.
    pub crowd: usize,
    pub wild: usize,
    pub crumbs: usize,
    pub cells: usize,
}

const fn bay(name: &'static str, wide: f32, deep: f32, crowd: usize, wild: usize, crumbs: usize, cells: usize) -> Bay {
    Bay { name, wide, deep, crowd, wild, crumbs, cells }
}

pub const BAYS: [Bay; 5] = [
    bay("Тёплая бухта", 80.0, 34.0, 150, 70, 800, 30),
    bay("Отмель", 98.0, 40.0, 190, 80, 950, 32),
    bay("Риф", 116.0, 46.0, 230, 90, 1100, 34),
    bay("Открытая вода", 133.0, 54.0, 265, 100, 1200, 37),
    bay("Сумерки", 150.0, 68.0, 300, 110, 1300, 40),
];

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct V {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

#[must_use]
pub const fn v(x: f32, y: f32, z: f32) -> V {
    V { x, y, z }
}

impl Add for V {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        v(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}
impl Sub for V {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        v(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}
impl Mul<f32> for V {
    type Output = Self;
    fn mul(self, k: f32) -> Self {
        v(self.x * k, self.y * k, self.z * k)
    }
}

impl V {
    #[must_use]
    pub fn dot(self, o: Self) -> f32 {
        self.x.mul_add(o.x, self.y.mul_add(o.y, self.z * o.z))
    }
    #[must_use]
    pub fn cross(self, o: Self) -> Self {
        v(self.y * o.z - self.z * o.y, self.z * o.x - self.x * o.z, self.x * o.y - self.y * o.x)
    }
    #[must_use]
    pub fn len(self) -> f32 {
        self.dot(self).sqrt()
    }
    #[must_use]
    pub fn far(self, o: Self) -> f32 {
        (self - o).len()
    }
    /// The same way, one long; nothing stays nothing.
    #[must_use]
    pub fn unit(self) -> Self {
        let len = self.len();
        if len > 1e-5 && len.is_finite() { self * (1.0 / len) } else { Self::default() }
    }
    /// No longer than one.
    #[must_use]
    pub fn at_most_one(self) -> Self {
        if self.len() > 1.0 { self.unit() } else { self }
    }
}

/// Chance, repeatable from its seed.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Luck(pub u64);

impl Luck {
    pub fn draw(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    /// From 0 up to 1.
    pub fn part(&mut self) -> f32 {
        (self.draw() >> 40) as f32 / 16_777_216.0
    }
    pub fn between(&mut self, from: f32, to: f32) -> f32 {
        self.part().mul_add(to - from, from)
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.draw() % n.max(1) as u64) as usize
    }
    pub fn way(&mut self) -> V {
        v(self.between(-1.0, 1.0), self.between(-0.5, 0.5), self.between(-1.0, 1.0)).unit()
    }
    /// Somewhere in the open water.
    pub fn place(&mut self, bay: &Bay) -> V {
        let (turn, out) = (self.between(0.0, std::f32::consts::TAU), self.part().sqrt() * (bay.wide - 8.0));
        v(turn.cos() * out, self.between(4.0, bay.deep - 5.0), turn.sin() * out)
    }
}
