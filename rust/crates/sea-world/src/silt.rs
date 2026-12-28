//! The bottom, as fields and not as agents: how rich the mud is, how loose and full of holes, and how many anemones
//! stand on it, by squares. The dead enrich it. Long toothless bodies feed from it and dig it loose; loose rich mud
//! lets anemones settle; they catch crumbs, sting the bare, hide whoever lives among them, and are eaten by the rest,
//! until the mud is hard and poor and has to rest. Creatures sense what is rich about them by one gene, `bed`, and so
//! come together, follow and leave: nowhere is a herd written down.

use crate::body::Kind;
use crate::sea::{Creature, SECOND, Sea};
use crate::space::{Luck, V, v};
use serde::{Deserialize, Serialize};

/// Squares a side, and how wide each is.
pub const SIDE: usize = 32;
const WIDE: f32 = 10.0;
/// So near the sand one touches it.
const LOW: f32 = 7.0;
/// The poorest mud there is left to itself.
const PLAIN: f32 = 0.25;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Silt {
    /// Each from 0 to 1.
    pub mud: Vec<f32>,
    pub dug: Vec<f32>,
    pub grown: Vec<f32>,
}

impl Default for Silt {
    fn default() -> Self {
        // Rich in patches from the first, or nothing would ever come together.
        let mut luck = Luck(77);
        let hills: Vec<(f32, f32)> = (0..26).map(|_| (luck.between(0.0, SIDE as f32), luck.between(0.0, SIDE as f32))).collect();
        let mud = (0..SIDE * SIDE).map(|n| {
            let (x, z) = ((n % SIDE) as f32, (n / SIDE) as f32);
            let near = hills.iter().map(|(a, b)| (x - a).hypot(z - b)).fold(9.0, f32::min);
            (0.95 - near * 0.24).max(PLAIN * 0.5)
        }).collect();
        Self { mud, dug: vec![0.0; SIDE * SIDE], grown: vec![0.0; SIDE * SIDE] }
    }
}

fn square(at: V) -> usize {
    let one = |x: f32| (x / WIDE + SIDE as f32 * 0.5).clamp(0.0, SIDE as f32 - 1.0) as usize;
    one(at.z) * SIDE + one(at.x)
}

impl Silt {
    /// What there is to live on in a square.
    fn rich(&self, n: usize) -> f32 {
        self.mud[n] + self.grown[n]
    }

    /// How rich it is under a place.
    #[must_use]
    pub fn under(&self, at: V) -> f32 {
        self.rich(square(at))
    }

    /// Which way it is richer, and how much: the one sense of the bottom there is.
    #[must_use]
    pub fn richer(&self, at: V) -> V {
        let far = WIDE * 1.4;
        let of = |x: f32, z: f32| self.under(v(at.x + x, 0.0, at.z + z));
        v(of(far, 0.0) - of(-far, 0.0), 0.0, of(0.0, far) - of(0.0, -far))
    }

    /// Whether the small and those who live among anemones are hidden here.
    #[must_use]
    pub fn hides(&self, at: V, cells: usize, bed: f32) -> bool {
        let n = square(at);
        at.y < LOW && (cells <= 4 && self.dug[n] > 0.45 || bed > 0.5 && self.grown[n] > 0.35)
    }

    pub(crate) fn feed(&mut self, at: V, much: f32) {
        let mud = &mut self.mud[square(at)];
        *mud = (*mud + much).min(1.0);
    }

    /// A second of growing, seeding and settling.
    fn settle(&mut self, luck: &mut Luck) {
        for n in 0..SIDE * SIDE {
            let (mud, dug, grown) = (self.mud[n], self.dug[n], self.grown[n]);
            self.mud[n] += (PLAIN - mud) * 0.0002;
            // Holes fall in, slower where roots hold them.
            self.dug[n] *= 1.0 - 0.004 * (1.0 - 0.6 * grown);
            if grown > 0.0 {
                // It grows by what its mud has, uses it up, and dies back where that is hard or poor.
                let good = mud * (0.35 + dug) - 0.17;
                self.grown[n] = (grown + grown * (good * 0.02).clamp(-0.006, 0.012) * (1.0 - grown * 0.8)).clamp(0.0, 1.0);
                self.mud[n] = (self.mud[n] - 0.0006 * grown).max(0.0);
                if self.grown[n] < 0.02 {
                    self.grown[n] = 0.0;
                }
            }
        }
        // Seeds: from where it stands thick to a square near by, and now and then from nowhere.
        for _ in 0..6 {
            let from = luck.below(SIDE * SIDE);
            let to = if self.grown[from] > 0.4 { (from + [1, SIDE, SIDE * SIDE - 1, SIDE * SIDE - SIDE, SIDE + 1, 2][luck.below(6)]) % (SIDE * SIDE) } else if luck.part() < 0.2 { from } else { continue };
            if self.grown[to] < 0.05 && self.mud[to] * (0.35 + self.dug[to]) > 0.22 {
                self.grown[to] = 0.08;
            }
        }
    }

    /// The bottom as a page is told it: a sign a square, of 64, anemones the high three bits, holes two, richness one.
    #[must_use]
    pub fn picture(&self) -> String {
        const SIGNS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
        (0..SIDE * SIDE).map(|n| {
            let part = |x: f32, of: f32| (x * of).min(of - 1.0) as usize;
            char::from(SIGNS[part(self.grown[n], 8.0) << 3 | part(self.dug[n], 4.0) << 1 | usize::from(self.mud[n] > 0.5)])
        }).collect()
    }
}

/// A body that digs: long for its width, and without teeth.
#[must_use]
pub fn digs(c: &Creature) -> bool {
    c.long > 2.2 && c.able.bite <= 0.0
}

impl Sea {
    /// The bottom, and who is at it: each has its turn once a second.
    pub(crate) fn bottom(&mut self) {
        let mut luck = self.luck;
        if self.tick.is_multiple_of(SECOND) {
            self.silt.settle(&mut luck);
            // Anemones catch what hangs low over them.
            for n in 0..self.crumbs.len() {
                if let Some(crumb) = self.crumbs[n].filter(|k| k.at.y < LOW) {
                    let to = square(crumb.at);
                    if luck.part() < self.silt.grown[to] * 0.05 {
                        self.crumbs[n] = None;
                        self.gone.push((n as u16, 0));
                        self.silt.mud[to] = (self.silt.mud[to] + 0.012 * crumb.worth).min(1.0);
                    }
                }
            }
        }
        let turn = self.tick % SECOND;
        let mut up = Vec::new();
        for c in self.all.iter_mut().filter(|c| u32::from(c.id) % SECOND == turn && !c.guest && !c.cells.is_empty() && c.go.at.y < LOW + c.able.reach * 0.4) {
            let (n, own, led) = (square(c.go.at), c.genes.bed, c.rung > 0);
            // The wild gather as much here as from crumbs: what is laid by is what their young are made of.
            let hungry = c.food < c.need() * if led { 1.2 } else { crate::sea::ENOUGH };
            if digs(c) && !led {
                // Loose mud gives more than hard, and digging makes it loose.
                let had = self.silt.mud[n];
                self.silt.dug[n] = (self.silt.dug[n] + 0.05).min(1.0);
                if hungry && had > 0.08 {
                    let much = 0.55 * had * (0.5 + 0.5 * self.silt.dug[n]) * (0.5 + own);
                    self.silt.mud[n] = had - much * 0.007;
                    c.earned[0] += much;
                    c.food += much;
                }
                if luck.part() < 0.12 * had {
                    up.push(c.go.at + v(luck.between(-3.0, 3.0), 3.0 + luck.part() * 4.0, luck.between(-3.0, 3.0)));
                }
            } else if c.able.bite > 0.0 && c.owner == 0 && c.food < c.need() * 0.5 && self.silt.mud[n] > 0.08 {
                // A hunter that finds nobody lives thinly on what lies on the bottom, and has no young on it.
                let much = 0.2 * self.silt.mud[n];
                self.silt.mud[n] -= much * 0.007;
                c.food += much;
            } else if self.silt.grown[n] > 0.06 {
                let much = self.silt.grown[n];
                if own > 0.5 {
                    // Those who live among them are fed by what they drop, and tend them.
                    if hungry {
                        c.food += 0.25 * much;
                    }
                } else if !led {
                    let bare = c.able.thorn <= 0.0 && !c.cells.iter().any(|cell| cell.kind == Kind::Shell);
                    if bare && c.tender == 0 && c.owner == 0 {
                        c.hp -= 0.5 * much;
                    }
                    if hungry && c.able.bite <= 0.0 {
                        // Eaten bare it leaves the mud harder and poorer.
                        self.silt.grown[n] = (much - 0.022).max(0.0);
                        self.silt.dug[n] *= 0.985;
                        self.silt.mud[n] = (self.silt.mud[n] - 0.003).max(0.0);
                        c.food += 0.7 * much.min(0.6);
                        c.earned[0] += 0.7 * much.min(0.6);
                    }
                }
            }
        }
        self.luck = luck;
        up.into_iter().for_each(|at| self.crumb(at, 1.0));
    }
}
