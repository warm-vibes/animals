//! How a body moves: by its cells and nothing else. Each cell pushes, drags, lifts or weighs where it is, and sways
//! with the body's rhythm; what comes of all of them moves and turns the whole. Long chains slide along themselves
//! and stand against the water aside, so what undulates gets on; blades glide; rays that beat together pulse; what
//! is uneven turns about itself. Nothing here knows what sort of creature it is.

use crate::body::{Cell, Kind};
use crate::space::{V, v};
use serde::{Deserialize, Serialize};

/// How a body is held: which way its right, its top and its front are.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Turn {
    pub x: V,
    pub y: V,
    pub z: V,
}

impl Default for Turn {
    fn default() -> Self {
        Self { x: v(1.0, 0.0, 0.0), y: v(0.0, 1.0, 0.0), z: v(0.0, 0.0, 1.0) }
    }
}

impl Turn {
    /// Held upright, with its front to `z`.
    #[must_use]
    pub fn to(z: V) -> Self {
        let z = if z.len() > 0.1 { z.unit() } else { v(0.0, 0.0, 1.0) };
        let x = v(z.z, 0.0, -z.x);
        let x = if x.len() > 0.05 { x.unit() } else { v(1.0, 0.0, 0.0) };
        Self { x, y: z.cross(x), z }
    }
    /// What the body calls `p`, as the sea has it; and back.
    #[must_use]
    pub fn out(&self, p: V) -> V {
        self.x * p.x + self.y * p.y + self.z * p.z
    }
    #[must_use]
    pub fn own(&self, p: V) -> V {
        v(self.x.dot(p), self.y.dot(p), self.z.dot(p))
    }
    /// Turned by `spin`, in the sea's directions.
    fn turned(&self, spin: V) -> Self {
        let z = (self.z + spin.cross(self.z)).unit();
        let x = self.x + spin.cross(self.x);
        let x = (x - z * x.dot(z)).unit();
        Self { x, y: z.cross(x), z }
    }
}

/// What moves of a body.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Motion {
    pub at: V,
    pub vel: V,
    pub turn: Turn,
    pub spin: V,
    /// Where in its rhythm it is, in turns of 1, and how hard its muscles work, from 0 to 1.
    pub phase: f32,
    pub drive: f32,
}

/// What the water is where the body is, and what the body wants.
#[derive(Debug, Clone, Copy, Default)]
pub struct Water {
    pub flow: V,
    /// Above 1 it is thicker.
    pub thick: f32,
    /// The bottom is within reach.
    pub ground: bool,
    /// The way it wants to go, no longer than 1, and how many times its strength it has.
    pub want: V,
    pub force: f32,
}

const PUSH: f32 = 11.5;
const WHIP: f32 = 36.0;

/// Moves a body on by `dt`. Returns how much its muscles have worked.
pub fn swim(cells: &[Cell], rate: f32, m: &mut Motion, water: &Water, dt: f32) -> f32 {
    let will = water.want.len().min(1.0);
    m.drive += (will - m.drive) * (4.0 * dt).min(1.0);
    let beat = rate * 0.65f32.mul_add(m.drive, 0.35) * if water.force > 1.0 { 1.6 } else { 1.0 };
    m.phase = (m.phase + beat * dt / std::f32::consts::TAU).fract();
    let time = m.phase * std::f32::consts::TAU;
    let (vel, spin, want) = (m.turn.own(m.vel - water.flow), m.turn.own(m.spin), m.turn.own(water.want));
    let lift = m.turn.own(v(0.0, 1.0, 0.0));
    let (mut push, mut twist, mut mass, mut inert, mut drag, mut rub) = (V::default(), V::default(), 0.0f32, 0.0f32, 0.0f32, 0.0f32);
    let (mut worked, mut skin) = (0.0, 0.0);
    let mut moved = [(V::default(), V::default()); crate::body::MOST];
    for (n, c) in cells.iter().enumerate() {
        // Where the sway has brought it, and how fast it is being brought.
        let (sin, cos) = (time - c.late).sin_cos();
        let host = if n == 0 { (V::default(), V::default()) } else { moved[usize::from(c.parent)] };
        let hard = 0.75f32.mul_add(m.drive, 0.25);
        let sway = (host.0 + c.flex * (sin * hard), host.1 + c.flex * (cos * hard * beat));
        moved[n] = sway;
        let p = c.at + sway.0;
        let go = vel + spin.cross(p) + sway.1;
        let area = c.r * c.r * c.bare;
        // Along its chain it slides, across it the water stands; a blade is all across.
        let (fore, side) = match c.kind {
            Kind::Fin => (0.3, 2.2),
            Kind::Shell => (0.8, 0.9),
            _ if c.step > 0 => (0.45, 1.25),
            _ => (0.8, 1.0),
        };
        let slid = c.axis * go.dot(c.axis);
        let k = area * water.thick * go.len().mul_add(0.13, 1.0);
        let mut f = (slid * fore + (go - slid) * side) * -k;
        // The skin's hairs pull where it wants to go, a muscle along its axis when that helps.
        f = f + want * (PUSH * area * water.force * will.max(0.3));
        skin += area * (p.len() + 0.5);
        if c.kind == Kind::Tail {
            let way = c.axis * -1.0;
            let helps = way.dot(want).max(0.0);
            // One at the side also helps the body round.
            let round = (p.cross(way)).dot(v(0.0, 0.0, 1.0).cross(want)).clamp(0.0, 1.0) * 0.6;
            let work = (helps + round).min(1.0) * area.max(c.r * c.r * 0.5) * water.force;
            f = f + way * (WHIP * work * 0.45f32.mul_add(sin, 0.75));
            worked += work;
        }
        if c.kind == Kind::Grip && water.ground {
            f = f + want * (22.0 * area) - vel * (1.4 * area);
        }
        let weight = c.r.powi(3);
        let dense = match c.kind {
            Kind::Gas => 0.25,
            Kind::Shell => 1.6,
            Kind::Spike => 1.25,
            _ => 1.0,
        };
        f = f + lift * (weight * (1.0 - dense) * 6.0);
        push = push + f;
        twist = twist + p.cross(f);
        mass += weight * dense;
        inert += weight * p.dot(p).mul_add(1.0, 0.5 * c.r * c.r);
        drag += k * side;
        rub += k * p.dot(p).mul_add(side, 0.5 * c.r * c.r);
        worked += area * will * 0.3;
    }
    // The small answer at once: up to six cells there is next to nothing to get going, from sixteen on all of it.
    let nimble = (1.6 - cells.len() as f32 * 0.1).clamp(0.0, 1.0);
    // Hairs and blades bring its front round to where it wants to go, and slowly its top up.
    let blades: f32 = cells.iter().filter(|c| c.kind == Kind::Fin).map(|c| c.r * c.r).sum();
    let round = v(0.0, 0.0, 1.0).cross(want);
    let behind = if want.z < 0.0 && round.len() < 0.3 { v(0.0, 0.4, 0.0) } else { V::default() };
    twist = twist + (round + behind) * ((14.0 * skin + 90.0 * blades) * 2.2f32.mul_add(nimble, 1.0)) + v(0.0, 1.0, 0.0).cross(lift) * (1.1 * skin);
    let mass = mass.max(0.05) * 1.25f32.mul_add(-nimble, 1.5);
    let inert = inert.max(0.02) * 1.3f32.mul_add(-nimble, 1.5);
    // The part of the drag that would throw a light body back and forth is taken as it will be, not as it was.
    let push = push * (dt / mass / (1.0 + drag * dt / mass));
    let twist = twist * (dt / inert / (1.0 + rub * dt / inert));
    m.vel = m.vel + m.turn.out(push);
    m.spin = m.spin + m.turn.out(twist);
    let fast = m.vel.len();
    if fast > 40.0 {
        m.vel = m.vel * (40.0 / fast);
    }
    let whirl = m.spin.len();
    if whirl > 11.0 {
        m.spin = m.spin * (11.0 / whirl);
    }
    m.at = m.at + m.vel * dt;
    m.turn = m.turn.turned(m.spin * dt);
    worked
}

/// What a body turns out to do, tried in still water when it grows.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Able {
    /// Units a second going straight, radians a second turning, and muscle spent for it.
    pub speed: f32,
    pub agile: f32,
    pub cost: f32,
    /// How fast it takes up a new way: the part of what is left that it makes up in a second.
    pub quick: f32,
    /// From its middle to its farthest skin.
    pub reach: f32,
    pub life: f32,
    pub sight: f32,
    pub bite: f32,
    pub thorn: f32,
    pub light: f32,
    pub belly: f32,
    pub buds: f32,
    pub grip: f32,
    pub mass: f32,
    /// How much of it the light falls on.
    pub skin: f32,
}

#[must_use]
pub fn able(cells: &[Cell], rate: f32) -> Able {
    let mut a = Able { reach: 0.8, life: 3.0, sight: 26.0, ..Able::default() };
    for c in cells {
        let big = c.r / 0.7;
        a.reach = a.reach.max(c.at.len() + c.r);
        a.mass += c.r.powi(3);
        a.skin += c.r * c.r * c.bare;
        a.life += 2.0 * big;
        match c.kind {
            Kind::Eye => a.sight += 7.0 * big * if c.axis.z > 0.3 { 1.3 } else { 0.7 },
            Kind::Jaw => a.bite += 2.2 * big * big,
            Kind::Spike => a.thorn += big,
            Kind::Shell => a.life += 2.0 * big,
            Kind::Light => a.light += big,
            Kind::Belly => a.belly += big,
            Kind::Bud => a.buds += 1.0,
            Kind::Grip => a.grip += big,
            _ => {}
        }
    }
    a.sight = a.sight.min(62.0);
    // Many cells do not make one as hard to kill as they are many.
    a.life = 3.0 + 1.5 * (a.life - 3.0).powf(0.8);
    if cells.is_empty() {
        (a.speed, a.agile, a.mass, a.quick) = (7.0, 8.0, 0.2, 7.0);
        return a;
    }
    let mut m = Motion::default();
    let water = Water { thick: 1.0, want: v(0.0, 0.0, 1.0), force: 1.0, ..Water::default() };
    (0..36).for_each(|_| {
        swim(cells, rate, &mut m, &water, 0.0625);
    });
    let from = m.at;
    for _ in 0..32 {
        a.cost += swim(cells, rate, &mut m, &water, 0.0625) / 32.0;
    }
    a.speed = m.at.far(from) / 2.0;
    let front = m.turn.z;
    let aside = Water { want: m.turn.x, ..water };
    let steps = (1..=48).find(|_| {
        swim(cells, rate, &mut m, &aside, 0.0625);
        m.turn.z.dot(front) < 0.35
    });
    // From rest, how long until it goes at two thirds of its speed.
    let mut still = Motion { phase: m.phase, drive: 1.0, ..Motion::default() };
    let long = (1..=48).find(|_| {
        swim(cells, rate, &mut still, &water, 0.0625);
        still.vel.len() > a.speed * 0.63
    });
    a.quick = 1.0 / (long.unwrap_or(48) as f32 * 0.0625);
    a.agile = 1.2 / (steps.unwrap_or(64) as f32 * 0.0625);
    a
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::body::{Edit, Genes, MOST, Place, build};
    use crate::space::Luck;

    fn grown(edits: &[Edit]) -> Able {
        let mut luck = Luck(9);
        let mut genes = Genes::first(&mut luck);
        genes.rate = 5.5;
        edits.iter().for_each(|e| genes.edit(*e, &mut luck));
        able(&build(&genes, MOST), genes.rate)
    }

    #[test]
    fn what_a_body_does_follows_from_its_cells() {
        let bare = grown(&[]);
        let tailed = grown(&[Edit::Add(Kind::Tail, Place::Back)]);
        let backward = grown(&[Edit::Add(Kind::Tail, Place::Front)]);
        let finned = grown(&[Edit::Longer(0), Edit::Longer(0), Edit::Longer(0), Edit::Add(Kind::Fin, Place::Sides)]);
        let long = grown(&[Edit::Longer(0), Edit::Longer(0), Edit::Longer(0)]);
        let star = grown(&[Edit::Add(Kind::Tail, Place::Around), Edit::Longer(1), Edit::Longer(1)]);
        let armed = grown(&[Edit::Add(Kind::Shell, Place::Around), Edit::Add(Kind::Shell, Place::Sides)]);
        for (name, a) in [("bare", bare), ("tailed", tailed), ("tail ahead", backward), ("long", long), ("long, finned", finned), ("star", star), ("armed", armed)] {
            println!("{name:12} speed {:5.2} agile {:4.2} cost {:4.2} reach {:4.1} life {:4.1}", a.speed, a.agile, a.cost, a.reach, a.life);
        }
        assert!((3.0..9.0).contains(&bare.speed));
        assert!(tailed.speed > bare.speed * 1.15 && tailed.speed > backward.speed * 1.2);
        assert!(long.agile < bare.agile && finned.agile > long.agile);
        assert!(armed.life > bare.life + 8.0);
    }

    /// How long after the helm is put over a body goes the new way, and faces it. A page shows a player's own
    /// creature turning at once; what is slower here is felt as being pulled back.
    #[test]
    fn a_small_body_answers_the_helm_at_once() {
        let mut luck = Luck(11);
        for cells in [1usize, 2, 4, 6, 10, 16, 24] {
            let (mut goes, mut faces, many) = (0.0f32, 0.0f32, 12);
            for _ in 0..many {
                let mut genes = Genes::first(&mut luck);
                while build(&genes, MOST).len() < cells {
                    let edit = [Edit::Longer(0), Edit::Add(Kind::Tail, Place::Back), Edit::Add(Kind::Eye, Place::Front), Edit::Add(Kind::Fin, Place::Sides)][luck.below(4)];
                    genes.edit(edit, &mut luck);
                }
                let body = build(&genes, cells);
                let (mut m, ahead) = (Motion::default(), Water { thick: 1.0, want: v(0.0, 0.0, 1.0), force: 1.0, ..Water::default() });
                (0..48).for_each(|_| {
                    swim(&body, genes.rate, &mut m, &ahead, 0.0625);
                });
                let aside = Water { want: v(1.0, 0.0, 0.0), ..ahead };
                let (mut went, mut faced) = (None, None);
                for step in 1..=64 {
                    swim(&body, genes.rate, &mut m, &aside, 0.0625);
                    let now = step as f32 * 0.0625;
                    went = went.or((m.vel.unit().x > 0.7).then_some(now));
                    faced = faced.or((m.turn.z.x > 0.7).then_some(now));
                }
                goes += went.unwrap_or(4.0) / many as f32;
                faces += faced.unwrap_or(4.0) / many as f32;
            }
            println!("LAG {cells:>2} cells: goes the new way after {goes:.2} s, faces it after {faces:.2} s");
            assert!(cells > 6 || goes < 0.25 && faces < 0.45);
        }
    }

    #[test]
    fn no_body_flies_apart() {
        let mut luck = Luck(12);
        let (mut slow, mut fast) = (f32::MAX, 0.0f32);
        for _ in 0..300 {
            let genes = Genes::any(&mut luck);
            let cells = build(&genes, MOST);
            let a = able(&cells, genes.rate);
            assert!(a.speed.is_finite() && a.speed < 30.0 && a.agile.is_finite(), "{genes:?} {a:?}");
            (slow, fast) = (slow.min(a.speed), fast.max(a.speed));
        }
        println!("of 300 any bodies the slowest does {slow:.1}, the fastest {fast:.1}");
        assert!(fast > slow * 1.8);
    }
}
