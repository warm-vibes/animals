//! The lagoon drawn by the CPU alone, for video: what the page draws on a graphics card (`web-sea/assets/gl.js` and
//! `body.js`), made here from the same feed any page is sent. `feed` reads the feed, `body` makes a creature of
//! spheres, `stage` draws spheres, and `film` is the camera, which follows the loved ones as a series does.

pub mod body;
pub mod feed;
pub mod film;
pub mod stage;

pub type P = [f32; 3];

pub(crate) fn plus(a: P, b: P, k: f32) -> P {
    [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k]
}
pub(crate) fn sub(a: P, b: P) -> P {
    plus(a, b, -1.0)
}
pub(crate) fn dot(a: P, b: P) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub(crate) fn len(a: P) -> f32 {
    dot(a, a).sqrt()
}
pub(crate) fn unit(a: P) -> P {
    let l = len(a);
    if l > 1e-6 { a.map(|x| x / l) } else { [0.0, 0.0, 1.0] }
}
pub(crate) fn cross(a: P, b: P) -> P {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub(crate) fn mix(a: P, b: P, k: f32) -> P {
    [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k]
}
pub(crate) fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A colour by its hue of 256: `s` how strong, `l` how light.
#[must_use]
pub fn hue(h: f32, s: f32, l: f32) -> P {
    let a = s * l.min(1.0 - l);
    [0.0, 8.0, 4.0].map(|n| {
        let k = (n + h / 256.0 * 12.0).rem_euclid(12.0);
        l - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)
    })
}

/// Chance for what is only seen.
pub struct Dice(pub(crate) u32);

impl Dice {
    pub fn roll(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / 16_777_216.0
    }
}
