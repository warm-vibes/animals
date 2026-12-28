//! What a creature with nobody at the helm does. It has a few senses and a few wants, and between them a small net of
//! weights that is in its genes: how much each thing it senses, and what its own body is like, moves each want. So
//! instincts are bred as bodies are, and fit them: what is armed learns not to flee, what is slow to lie in wait.

use crate::rise;
use crate::sea::{Creature, Crumb, Grid, Seen};
use crate::silt::Silt;
use crate::space::{Bay, Luck, V, v};

/// What it senses, each about from 0 to 1: always 1, hunger, pain, a threat's nearness, prey's, kin's, its parent or
/// young strayed, how much faster it is than whom it minds, its armour, the light.
pub const SENSES: usize = 10;
/// What it wants: the crumb, the prey, away from the threat, its kin, the light above, and how much it hurries.
pub const WANTS: usize = 6;
pub const NET: usize = SENSES * WANTS;

/// What instincts begin as, before chance: what most of the living would have come to.
const FIRST: [(usize, usize, f32); 13] = [
    (0, 0, 0.3), (0, 1, 1.4), (0, 3, -1.2), (1, 0, -0.4), (1, 1, 0.8), (1, 4, 1.6), (2, 0, 0.2), (2, 3, 2.2), (2, 8, -1.6),
    (3, 6, 1.0), (5, 1, 0.8), (5, 3, 2.0), (5, 4, 1.2),
];

#[must_use]
pub fn any(luck: &mut Luck) -> Vec<f32> {
    let mut net: Vec<f32> = (0..NET).map(|_| luck.between(-0.55, 0.55)).collect();
    for (want, sense, much) in FIRST {
        net[want * SENSES + sense] += much * luck.between(0.3, 1.4);
    }
    net
}

/// Instincts of one that lives by hunting.
#[must_use]
pub fn hunter(luck: &mut Luck) -> Vec<f32> {
    let mut net = any(luck);
    net[SENSES + 1] += 0.8;
    net[SENSES + 4] += 1.6;
    net[5 * SENSES + 4] += 1.0;
    net
}

/// What has been decided: which way and how fast, and whom it is about.
#[derive(Debug, Clone, Copy, Default)]
pub struct Will {
    pub want: V,
    pub prey: u16,
    pub foe: u16,
    pub kin: u8,
}

/// Whether `a` would eat `b` if it could.
#[must_use]
pub fn eats(a: &Seen, b: &Seen, wild: bool) -> bool {
    let (big, small) = (f32::from(a.cells) * a.big, f32::from(b.cells) * b.big);
    // What would hurt more than it feeds is let be.
    let sharp = b.thorn * 5.0 > a.life && !wild;
    // The lord of the reef is let be by whoever is smaller.
    let lord = b.rung >= rise::LORD && big < small * 1.2;
    a.bite > 0.0 && !sharp && (wild || !lord) && !b.safe && (wild && b.cells > 1 && a.id != b.id || !a.kin(b)) && b.cells > 0 && (wild || small <= big * 1.3 && small * 3.0 >= big)
}

/// The nearest crumb in sight.
#[must_use]
pub fn crumb(at: V, sight: f32, crumbs: &[Option<Crumb>], larder: &Grid) -> Option<V> {
    let mut best = (sight, None);
    larder.near(at, sight, |n| {
        if let Some(c) = &crumbs[n as usize] {
            let far = c.at.far(at) / c.worth.sqrt();
            if far < best.0 {
                best = (far, Some(c.at));
            }
        }
    });
    best.1
}

/// The water about it: who and what is there. `wild` is a time when everyone hunts everyone.
pub struct Around<'a> {
    pub all: &'a [Seen],
    pub grid: &'a Grid,
    pub crumbs: &'a [Option<Crumb>],
    pub larder: &'a Grid,
    pub bay: &'a Bay,
    pub silt: &'a Silt,
    pub light: f32,
    pub wild: bool,
}

/// Decides for the creature `me`, which is `all[n]`.
#[must_use]
pub fn will(me: &Creature, n: usize, sea: &Around, luck: &mut Luck) -> Will {
    let (own, at, head) = (&sea.all[n], me.go.at, me.go.turn.z);
    let sight = me.able.sight * if me.blind > 0 { 0.2 } else { 1.0 };
    let (mut prey, mut foe, mut child) = ((f32::MAX, None), (f32::MAX, None), None);
    let (mut middle, mut along, mut kin) = (V::default(), V::default(), 0.0f32);
    sea.grid.near(at, sight, |k| {
        let k = k as usize;
        let it = &sea.all[k];
        let far = it.at.far(at);
        if k == n || far > sight {
            return;
        }
        if own.kin(it) && !sea.wild {
            if far < 26.0 {
                middle = middle + it.at;
                along = along + it.head;
                kin += 1.0;
            }
            if it.parent == own.id || own.parent == it.id {
                child = Some(it);
            }
            return;
        }
        let far = (far - it.reach).max(0.1);
        // Whoever hunts me is feared more than whoever only could.
        if eats(it, own, sea.wild) {
            let near = if it.prey == own.id { far * 0.5 } else { far };
            if near < foe.0 {
                foe = (near, Some(it));
            }
        }
        // One that is blinded has nobody to hunt, and while all hunt nobody rests.
        // A hunter looks for the shapes it knows: what it seldom meets it finds only from near.
        if me.blind == 0 && far < sight * it.image && (me.rest == 0 || sea.wild) && (sea.wild || !it.spared && (it.hunter == 0 || it.hunter == own.id)) && eats(own, it, sea.wild) {
            let worth = far * (1.3 - 0.6 * it.hurt);
            if worth < prey.0 {
                prey = (worth, Some(it));
            }
        }
    });
    let near = |far: f32| (1.0 - far / sight).max(0.0);
    let minded = foe.1.filter(|_| foe.0 < prey.0).or(prey.1);
    let astray = child.map_or(0.0, |c| ((c.at.far(at) - 8.0 - c.reach) / 14.0).clamp(0.0, 1.0));
    let senses = [
        1.0,
        (1.0 - me.food / me.need()).clamp(0.0, 1.0),
        own.hurt.clamp(0.0, 1.0),
        near(foe.0),
        near(prey.0),
        (kin / 4.0).min(1.0),
        astray,
        minded.map_or(0.0, |m| ((me.able.speed - m.speed) / 5.0).tanh()),
        ((me.able.thorn + (me.able.life - 3.0) * 0.1) / 6.0).min(1.0),
        sea.light,
    ];
    let mut wants = [0.0f32; WANTS];
    for (want, row) in wants.iter_mut().zip(me.genes.mind.as_chunks::<SENSES>().0) {
        *want = row.iter().zip(&senses).map(|(w, s)| w * s).sum::<f32>().tanh();
    }
    let crumb = if wants[0] > 0.0 { crumb(at, sight, sea.crumbs, sea.larder) } else { None };
    let mut go = (head * 1.4 + luck.way() * 0.8).unit() * 0.25;
    if let Some(to) = crumb {
        go = go + (to - at).unit() * wants[0];
    }
    if let Some(it) = prey.1 {
        // It aims at where its prey will be.
        go = go + (it.at + it.vel * (it.at.far(at) / 14.0).min(1.0) - at).unit() * (wants[1].max(0.0) * 1.6);
    }
    if let Some(it) = foe.1 {
        go = go + ((at - it.at).unit() + luck.way() * 0.3) * (wants[2] * 2.0);
    }
    if kin > 0.0 {
        let to = middle * (1.0 / kin) - at;
        go = go + (to.unit() * if to.len() < 5.0 + own.reach { -0.4 } else { 1.0 } + along.unit() * 0.6) * (wants[3] * 0.7);
    }
    if let Some(c) = child {
        go = go + (c.at - at).unit() * (astray * wants[3].max(0.0));
    }
    go = go + v(0.0, wants[4] * 0.5 - if at.y > sea.bay.deep * 0.9 { 0.5 } else { 0.0 }, 0.0);
    // One of the bottom goes where that is rich, the more the hungrier it is, and stays low over it.
    let (bed, mut haste) = (me.genes.bed, 1.0);
    if bed > 0.15 && me.rung == 0 {
        let (to, under) = (sea.silt.richer(at), sea.silt.under(at));
        let drawn = bed * (0.5 + senses[1]);
        go = go + to.unit() * (drawn * (to.len() * 3.0).min(1.0)) + v(0.0, if at.y > 5.0 { -0.9 } else { 0.1 } * bed, 0.0);
        // Where it is good it takes its time.
        if under > 0.6 && at.y < 8.0 {
            haste = 1.0 - 0.6 * bed;
        }
    }
    if at.x.hypot(at.z) > sea.bay.wide - 10.0 {
        go = go + v(-at.x, 0.0, -at.z).unit() * 1.5;
    }
    let hunts = prey.1.filter(|_| wants[1] > 0.25 || sea.wild);
    let flees = foe.1.filter(|_| wants[2] > 0.2 && foe.0 < 24.0);
    // One that would stand its ground bites back.
    let fights = foe.1.filter(|it| wants[2] < -0.1 && own.bite > 0.0 && it.at.far(at) < own.reach + it.reach + 6.0);
    let effort = if hunts.is_some() || flees.is_some() || sea.wild { 1.0 } else { 0.55f32.mul_add(wants[5], 0.5).clamp(0.0, 1.0) };
    Will { want: go.unit() * if prey.1.is_some() || flees.is_some() { effort } else { effort * haste }, prey: hunts.or(fights).map_or(0, |it| it.id), foe: flees.map_or(0, |it| it.id), kin: kin.min(20.0) as u8 }
}

/// What a creature is seen to do most, once it has lived long enough for it to show.
#[derive(Debug, Clone, Copy, Default, serde::Serialize, serde::Deserialize)]
pub struct Habit {
    hunting: f32,
    fleeing: f32,
    still: f32,
    kin: f32,
}

impl Habit {
    pub fn seen(&mut self, will: &Will, fast: f32) {
        let near = |x: &mut f32, is: bool| *x += (f32::from(u8::from(is)) - *x) * 0.012;
        near(&mut self.hunting, will.prey > 0);
        near(&mut self.fleeing, will.foe > 0);
        near(&mut self.still, fast < 1.2);
        near(&mut self.kin, will.kin >= 2);
    }

    #[must_use]
    pub fn words(&self, armed: bool) -> &'static str {
        if self.hunting > 0.3 && self.still > 0.35 {
            "засадник"
        } else if self.hunting > 0.3 {
            "охотник"
        } else if self.kin > 0.5 {
            "стайный"
        } else if self.fleeing > 0.35 {
            "пугливый"
        } else if self.still > 0.5 {
            "сидень"
        } else if armed && self.fleeing < 0.05 {
            "бесстрашный"
        } else {
            "собиратель"
        }
    }
}
