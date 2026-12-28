//! Silhouettes. The founders: growth programs so unlike each other that nobody could take one for another, a tiny
//! swimmer to a hunter ten times its length. And how a body is told by its measures alone, so that the sea can see
//! to it that no one form ever fills it. Nothing a creature does depends on this: it moves and lives by its cells.

use crate::body::{Cell, Genes, Kind, Part, part};
use crate::mind::{self, SENSES};
use crate::space::Luck;
use serde::{Deserialize, Serialize};
use std::f32::consts::PI;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub enum Form {
    /// Long and in segments.
    Worm,
    /// Arms all round, held out.
    Star,
    /// Arms all round, trailing behind.
    Bell,
    /// Wide and flat.
    Ray,
    Spiny,
    /// Mostly mouth.
    Jaws,
    /// Two cells or three, and small.
    Fry,
    /// None of these.
    #[default]
    Lump,
}

impl Form {
    pub const ALL: [Self; 8] = [Self::Worm, Self::Star, Self::Bell, Self::Ray, Self::Spiny, Self::Jaws, Self::Fry, Self::Lump];
    pub const FOUNDERS: [Self; 7] = [Self::Worm, Self::Star, Self::Bell, Self::Ray, Self::Spiny, Self::Jaws, Self::Fry];
}

/// The measures of a body: cells, how much longer than wide, how much wider than high, rays, reach.
#[derive(Debug, Clone, Copy, Default)]
pub struct Shape {
    pub cells: f32,
    pub long: f32,
    pub flat: f32,
    pub rays: f32,
    pub reach: f32,
}

#[must_use]
pub fn measure(genes: &Genes, cells: &[Cell]) -> Shape {
    let span = |of: fn(&Cell) -> f32| {
        let (low, high) = cells.iter().fold((0.0f32, 0.0f32), |(low, high), c| (low.min(of(c) - c.r), high.max(of(c) + c.r)));
        (high - low).max(0.1)
    };
    let (x, y, z) = (span(|c| c.at.x), span(|c| c.at.y), span(|c| c.at.z));
    let rays = genes.parts.iter().skip(1).filter(|p| p.long > 1 || p.kind == Kind::Tail).map(|p| p.times).max().unwrap_or(1);
    Shape { cells: cells.len() as f32, long: z / x.max(y), flat: x / y, rays: f32::from(rays), reach: cells.iter().map(|c| c.at.len() + c.r).fold(0.0, f32::max) }
}

/// Which silhouette a body has.
#[must_use]
pub fn form(genes: &Genes, cells: &[Cell]) -> Form {
    told(genes, cells).0
}

/// The same, and how much longer than wide it is.
#[must_use]
pub fn told(genes: &Genes, cells: &[Cell]) -> (Form, f32) {
    let shape = measure(genes, cells);
    let share = |kind: Kind| cells.iter().filter(|c| c.kind == kind).map(|c| c.r * c.r).sum::<f32>() / cells.iter().map(|c| c.r * c.r).sum::<f32>().max(0.01);
    let ring = genes.parts.iter().skip(1).filter(|p| p.on == 0 && p.times >= 4 && matches!(p.kind, Kind::Tail | Kind::Grip | Kind::Flesh)).max_by_key(|p| u32::from(p.times) * u32::from(p.long));
    let of = if cells.len() <= 3 {
        Form::Fry
    } else if share(Kind::Spike) > 0.3 {
        Form::Spiny
    } else if share(Kind::Jaw) > 0.2 {
        Form::Jaws
    } else if shape.long > 2.6 {
        Form::Worm
    } else if shape.flat > 2.4 {
        Form::Ray
    } else if let Some(ring) = ring {
        // Whether its arms trail behind or are held out.
        let arms: Vec<f32> = cells.iter().filter(|c| c.kind == Kind::Tail).map(|c| c.axis.z).collect();
        let trail = arms.iter().sum::<f32>() / arms.len().max(1) as f32;
        if ring.lean > 2.05 || trail < -0.35 { Form::Bell } else { Form::Star }
    } else {
        Form::Lump
    };
    (of, shape.long)
}

impl Genes {
    /// One of the first of a form, each a little its own.
    #[must_use]
    pub fn founder(form: Form, luck: &mut Luck) -> Self {
        let mut to = Self::first(luck);
        let up = PI * 0.5;
        let with = |kind: Kind, along: f32, lean: f32, round: f32, times: u8, long: u8, size: f32| Part { along, lean, round, times, long, size, ..part(kind) };
        let trunk = to.parts[0];
        // What it lives on, how it is minded: a weight added from a sense to a want.
        let mut lean_on: Vec<(usize, usize, f32)> = Vec::new();
        match form {
            Form::Worm => {
                to.parts = vec![
                    Part { long: 13 + luck.below(4) as u8, size: 0.8, taper: 0.97, sway: 0.5, lag: 0.75, ..trunk },
                    with(Kind::Eye, 0.0, 0.7, 0.6, 2, 1, 0.5),
                    Part { taper: 0.6, ..with(Kind::Spike, 0.0, 0.5, -0.5, 2, 1, 0.3) },
                ];
                (to.scale, to.rate) = (luck.between(0.8, 1.3), 6.5);
                to.ways[0] = 1.0;
            }
            Form::Star => {
                to.parts = vec![Part { size: 1.25, ..trunk }, Part { taper: 0.86, sway: 0.3, lag: 0.5, curl: 0.05, ..with(Kind::Grip, 0.0, up, 0.3, 5, 4, 0.85) }, with(Kind::Shell, 0.0, 0.0, 0.0, 1, 1, 0.8)];
                (to.scale, to.rate) = (luck.between(0.75, 1.35), 2.6);
                (to.ways[0], to.ways[3]) = (0.6, 0.3);
                // Down to the sand.
                lean_on.extend([(4, 0, -1.6), (3, 5, -0.5)]);
            }
            Form::Bell => {
                to.parts = vec![
                    Part { size: 1.5, ..trunk },
                    Part { sway: 0.22, lag: 0.0, ..with(Kind::Flesh, 0.0, 1.75, 0.2, 6, 1, 0.85) },
                    Part { on: 1, taper: 0.8, sway: 0.5, lag: 0.55, curl: 0.25, ..with(Kind::Tail, 1.0, 1.1, 0.0, 1, 3, 0.42) },
                ];
                (to.scale, to.rate) = (luck.between(0.7, 1.5), 3.2);
                (to.ways[0], to.ways[4]) = (0.7, 0.4);
                lean_on.extend([(4, 0, 0.8), (3, 5, 0.6)]);
            }
            Form::Ray => {
                to.parts = vec![
                    Part { long: 3, size: 1.0, taper: 0.88, sway: 0.05, ..trunk },
                    Part { taper: 0.84, curl: 0.12, sway: 0.42, lag: 0.45, ..with(Kind::Fin, 0.4, up, 0.0, 2, 5, 1.05) },
                    Part { taper: 0.88, sway: 0.25, ..with(Kind::Tail, 1.0, PI, up, 1, 4, 0.4) },
                    with(Kind::Eye, 0.0, 0.8, 0.9, 2, 1, 0.42),
                ];
                (to.scale, to.rate) = (luck.between(0.8, 1.5), 3.6);
                (to.ways[0], to.ways[1]) = (0.4, 0.6);
                lean_on.push((4, 0, 1.4));
            }
            Form::Spiny => {
                let ring = |lean, times, round| Part { taper: 0.7, sway: 0.0, ..with(Kind::Spike, 0.0, lean, round, times, 1, 0.52) };
                to.parts = vec![Part { size: 1.5, ..trunk }, ring(up, 6, 0.0), ring(0.85, 4, 0.5), ring(2.3, 4, 0.2), ring(PI, 1, 0.0)];
                (to.scale, to.rate) = (luck.between(0.55, 1.1), 2.0);
                to.ways[0] = 0.8;
                // Nothing to flee from.
                lean_on.extend([(2, 0, -0.8), (2, 3, -1.8), (4, 0, -0.6)]);
            }
            Form::Jaws => {
                to.parts = vec![
                    Part { long: 5, size: 1.25, taper: 0.84, sway: 0.24, lag: 0.7, ..trunk },
                    with(Kind::Jaw, 0.0, 0.0, 0.0, 1, 1, 1.75),
                    Part { taper: 0.9, sway: 0.4, ..with(Kind::Tail, 1.0, PI, up, 1, 3, 0.62) },
                    with(Kind::Fin, 0.45, 0.6 * PI, up, 1, 2, 0.75),
                    with(Kind::Eye, 0.12, 1.1, 0.75, 2, 1, 0.5),
                    with(Kind::Fin, 0.4, 1.9, -0.5, 2, 2, 0.55),
                ];
                (to.scale, to.rate) = (luck.between(1.0, 1.7), 5.0);
                to.ways[0] = 0.5;
                to.mind = mind::hunter(luck);
            }
            Form::Fry | Form::Lump => {
                to.parts = vec![Part { size: 1.0, ..trunk }, with(Kind::Tail, 1.0, PI, up, 1, 1, 0.8)];
                (to.scale, to.rate) = (luck.between(0.32, 0.5), 8.5);
                to.ways[0] = 1.0;
                lean_on.extend([(3, 5, 1.8), (3, 0, 0.8)]);
            }
        }
        // Worms and stars are of the bottom, more or less; the rest hardly.
        to.bed = luck.part() * if matches!(form, Form::Worm | Form::Star | Form::Spiny) { 1.0 } else { 0.3 };
        for (want, sense, much) in lean_on {
            to.mind[want * SENSES + sense] += much;
        }
        to
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::body::{MOST, build};
    use crate::swim::able;

    #[test]
    fn founders_are_what_they_are_called_and_of_all_sizes() {
        let mut luck = Luck(5);
        let (mut small, mut large) = (f32::MAX, 0.0f32);
        for of in Form::FOUNDERS {
            for _ in 0..8 {
                let genes = Genes::founder(of, &mut luck);
                let cells = build(&genes, MOST);
                let (shape, can) = (measure(&genes, &cells), able(&cells, genes.rate));
                assert_eq!(form(&genes, &cells), of, "{shape:?}");
                assert!(cells.len() <= 30, "it has room in the first bay: {of:?} {}", cells.len());
                (small, large) = (small.min(shape.reach), large.max(shape.reach));
                if large == shape.reach || small == shape.reach {
                    println!("{of:?}: {shape:.1?} speed {:.1} agile {:.1}", can.speed, can.agile);
                }
            }
        }
        assert!(large > small * 9.0, "from {small} to {large}");
    }
}
