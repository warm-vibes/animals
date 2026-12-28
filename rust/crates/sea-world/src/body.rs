//! Bodies. A genome is a small program of growth: parts, each a chain of cells that is set on another part at an
//! angle, and is there once, twice as in a mirror, or as many times around as the genome says. So one mistake in
//! copying doubles a body, makes two sides five rays, or sprouts arms on arms. `build` carries the program out; what
//! the body can then do follows from its cells alone: see `swim`.

use crate::skins;
use crate::mind;
use crate::space::{Luck, V, v};
use serde::{Deserialize, Serialize};
use std::f32::consts::{PI, TAU};

/// The most cells a body has, whatever its genome says.
pub const MOST: usize = 40;
/// The most parts of a genome.
pub const PARTS: usize = 14;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    /// Plain flesh: the trunk is of it.
    #[default]
    Flesh,
    Eye,
    /// Muscle: pushes the water along its own axis, in a rhythm.
    Tail,
    Jaw,
    Spike,
    Shell,
    Light,
    Gland,
    Belly,
    Bud,
    /// A blade: hard to push sideways, so it steers and glides.
    Fin,
    /// A bubble: lifts what it is on.
    Gas,
    /// A sucker: holds on to the bottom, and crawls there.
    Grip,
}

impl Kind {
    pub const GROWN: [Self; 12] = [Self::Eye, Self::Tail, Self::Jaw, Self::Spike, Self::Shell, Self::Light, Self::Gland, Self::Belly, Self::Bud, Self::Fin, Self::Gas, Self::Grip];

    #[must_use]
    pub const fn id(self) -> &'static str {
        ["flesh", "eye", "tail", "jaw", "spike", "shell", "light", "gland", "belly", "bud", "fin", "gas", "grip"][self as usize]
    }

    /// Where it does the most for whoever does not say.
    #[must_use]
    pub const fn best(self) -> Place {
        match self {
            Self::Eye | Self::Jaw | Self::Light => Place::Front,
            Self::Tail | Self::Bud => Place::Back,
            Self::Grip => Place::Around,
            _ => Place::Sides,
        }
    }

    const fn size(self) -> f32 {
        match self {
            Self::Belly => 1.05,
            Self::Shell | Self::Flesh => 0.9,
            Self::Gland | Self::Bud | Self::Gas => 0.8,
            _ => 0.68,
        }
    }
}

/// Where a player has a new part grow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Place {
    Front,
    Sides,
    Back,
    Around,
}

impl Place {
    pub const ALL: [Self; 4] = [Self::Front, Self::Sides, Self::Back, Self::Around];
    #[must_use]
    pub const fn id(self) -> &'static str {
        ["front", "sides", "back", "around"][self as usize]
    }
}

/// A part of the growth program: a chain of cells of one kind.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Part {
    pub kind: Kind,
    /// The part it grows on, of those before it, and how far along that one's chain, from 0 to 1.
    pub on: u8,
    pub along: f32,
    /// Its angle from the way that part runs, and around it.
    pub lean: f32,
    pub round: f32,
    /// How many there are of it around: 1, 2 as in a mirror, or more in rays; and how many cells each is long.
    pub times: u8,
    pub long: u8,
    /// The size of its cells, how that changes from one to the next, and how the chain curls.
    pub size: f32,
    pub taper: f32,
    pub curl: f32,
    /// How far it sways with the body's rhythm, and how much later each cell is than the last.
    pub sway: f32,
    pub lag: f32,
}

/// What passes from parent to child.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Genes {
    /// The first is the trunk, which runs from the front back.
    pub parts: Vec<Part>,
    /// The size of all of it, and how fast its rhythm is, in radians a second.
    pub scale: f32,
    pub rate: f32,
    pub hue: u8,
    pub other: u8,
    pub skin: u8,
    /// Its instincts: see `mind`. And what it lives on: see `chem`.
    pub mind: Vec<f32>,
    pub ways: [f32; 5],
    /// How much it is of the bottom, from 0 to 1: drawn to where that is rich, and at home among what grows there.
    pub bed: f32,
}

/// A cell where it sits in a body at rest: `x` to the right, `y` up, `z` ahead.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Cell {
    pub kind: Kind,
    /// The cell it grew from; the first is its own.
    pub parent: u8,
    /// Its number in its chain.
    pub step: u8,
    pub at: V,
    pub r: f32,
    /// The way its chain runs here, and the way it sways: how far, for how much later than the body.
    pub axis: V,
    pub flex: V,
    pub late: f32,
    /// How much of its skin the water touches, from 0 to 1.
    pub bare: f32,
}

/// `way`, given as if `z` were ahead, for one whose ahead is `axis`; what leans to `x` there leans to the body's back,
/// so that what hangs on each ray of a ring hangs the same way.
fn along(axis: V, way: V) -> V {
    let side = if axis.z.abs() > 0.95 { v(1.0, 0.0, 0.0) } else { v(0.0, 0.0, -1.0) };
    let x = (side - axis * side.dot(axis)).unit();
    let y = axis.cross(x);
    x * way.x + y * way.y + axis * way.z
}

/// Carries out the program until the body has `most` cells.
#[must_use]
pub fn build(genes: &Genes, most: usize) -> Vec<Cell> {
    owned(genes, most).0
}

/// The same, and for each cell the part of the genome it is of.
#[must_use]
pub fn owned(genes: &Genes, most: usize) -> (Vec<Cell>, Vec<u8>) {
    let most = most.min(MOST);
    let mut cells: Vec<Cell> = Vec::with_capacity(most);
    let mut of: Vec<u8> = Vec::with_capacity(most);
    // Where each part's copies are among the cells.
    let mut chains: Vec<Vec<Vec<u8>>> = Vec::new();
    for (n, part) in genes.parts.iter().enumerate().take(PARTS) {
        let mut copies = Vec::new();
        let hosts = if n == 0 { vec![Vec::new()] } else { chains[usize::from(part.on).min(n - 1)].clone() };
        for host in &hosts {
            let times = if n == 0 { 1 } else { part.times.clamp(1, 8) };
            if n > 0 && host.is_empty() {
                continue;
            }
            // A ring of rays grows whole or not at all, so that the young are as even as the old.
            if cells.len() + usize::from(times) > most && !cells.is_empty() {
                continue;
            }
            for k in 0..times {
                let mut chain: Vec<u8> = Vec::new();
                let (mut on, mut way, mut r) = (0, v(0.0, 0.0, -1.0), part.size * genes.scale);
                // However small it is bred, there is one cell of it.
                if n == 0 {
                    r = r.max(0.17);
                }
                if n > 0 {
                    on = host[((host.len() - 1) as f32 * part.along).round() as usize];
                    let turn = if times == 2 && k == 1 { PI - part.round } else { TAU.mul_add(f32::from(k) / f32::from(times), part.round) };
                    let axis = if part.on == 0 { v(0.0, 0.0, 1.0) } else { cells[usize::from(on)].axis };
                    way = v(part.lean.sin() * turn.cos(), part.lean.sin() * turn.sin(), part.lean.cos());
                    if part.on != 0 {
                        way = along(axis, way).unit();
                    }
                }
                for step in 0..part.long.max(1) {
                    let reach = |on: u8| cells.get(usize::from(on)).map_or(0.0, |c| (c.r + r) * 0.84);
                    let at = if cells.is_empty() { V::default() } else { cells[usize::from(on)].at + way * reach(on) };
                    // Nothing grows for ever: not too thin, too thick, or too far from the middle.
                    if cells.len() >= most || r < 0.16 || at.len() > 24.0 {
                        break;
                    }
                    // Rays beat together towards the axis of the body, as a bell does or oars; a lone chain sways aside.
                    let ahead = v(0.0, 0.0, 1.0);
                    let flex = if part.kind == Kind::Fin {
                        // A blade beats up and down, as a wing.
                        let up = v(0.0, 1.0, 0.0);
                        let beat = up - way * up.dot(way);
                        if beat.len() > 0.3 { beat.unit() } else { v(1.0, 0.0, 0.0) }
                    } else if times == 1 && part.on == 0 {
                        let x = v(1.0, 0.0, 0.0);
                        (x - way * x.dot(way)).unit()
                    } else {
                        let oar = ahead - way * ahead.dot(way);
                        if oar.len() > 0.35 { oar.unit() } else { v(way.x, way.y, 0.0).unit() }
                    };
                    let flex = if n == 0 && step == 0 { V::default() } else { flex * (part.sway * r) };
                    let late = part.lag.mul_add(f32::from(step), n as f32 * 0.7);
                    cells.push(Cell { kind: part.kind, parent: on, step, at, r, axis: way, flex, late, bare: 1.0 });
                    of.push(n as u8);
                    on = (cells.len() - 1) as u8;
                    chain.push(on);
                    way = (way + v(0.0, 0.0, -part.curl)).unit();
                    r = (r * part.taper).min(1.8);
                }
                copies.push(chain);
            }
        }
        chains.push(copies);
    }
    for n in 0..cells.len() {
        let hid: f32 = cells.iter().enumerate().filter(|(k, _)| *k != n).map(|(_, o)| {
            let (gap, both) = (o.at.far(cells[n].at), o.r + cells[n].r);
            if gap < both * 1.05 { (o.r / cells[n].r).min(1.6).powi(2) * 0.16 } else { 0.0 }
        }).sum();
        cells[n].bare = (1.0 - hid).max(0.12);
    }
    (cells, of)
}

/// How many cells the whole program makes.
#[must_use]
pub fn whole(genes: &Genes) -> usize {
    build(genes, MOST).len()
}

/// One change a player may choose for the body they are.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Edit {
    /// A new part of this kind.
    Add(Kind, Place),
    /// One more cell to every chain of a part.
    Longer(u8),
    /// One more of it around.
    More(u8),
    /// A way to live, by its number in `chem::Way`.
    Way(u8),
}

pub(crate) fn part(kind: Kind) -> Part {
    let (sway, lag, taper) = match kind {
        Kind::Tail => (0.42, 0.8, 0.86),
        Kind::Fin => (0.25, 0.5, 0.8),
        Kind::Flesh => (0.16, 0.7, 0.94),
        _ => (0.06, 0.4, 0.85),
    };
    Part { kind, on: 0, along: 0.0, lean: 0.0, round: 0.0, times: 1, long: 1, size: kind.size(), taper, curl: 0.0, sway, lag }
}

impl Genes {
    /// A body of one cell.
    #[must_use]
    pub fn first(luck: &mut Luck) -> Self {
        let hue = luck.draw() as u8;
        let trunk = Part { size: 1.0, ..part(Kind::Flesh) };
        Self { parts: vec![trunk], scale: 1.0, rate: luck.between(4.5, 6.5), hue, other: hue.wrapping_add(60 + luck.below(90) as u8), skin: luck.below(4) as u8, mind: mind::any(luck), ways: [1.0, 0.0, 0.0, 0.0, 0.0], bed: 0.0 }
    }

    /// Sets a part where it runs into the rest of the body least, of a few places tried.
    fn settle(&mut self, mut one: Part, luck: &mut Luck, tries: usize, mut place: impl FnMut(&mut Part, &mut Luck)) {
        let mut best = (f32::MAX, one);
        let had = whole(self);
        self.parts.push(one);
        let last = self.parts.len() - 1;
        for _ in 0..tries {
            place(&mut one, luck);
            self.parts[last] = one;
            let cells = build(self, MOST);
            let mut deep = 0.0;
            for (n, c) in cells.iter().enumerate().skip(had) {
                for (k, o) in cells[..n].iter().enumerate() {
                    if usize::from(c.parent) != k {
                        deep += ((c.r + o.r) * 0.8 - c.at.far(o.at)).max(0.0);
                    }
                }
            }
            if deep < best.0 {
                best = (deep, one);
            }
        }
        self.parts[last] = best.1;
    }

    fn add(&mut self, kind: Kind, place: Place, luck: &mut Luck) {
        let half = PI * 0.5;
        self.settle(part(kind), luck, 14, |p, luck| {
            p.times = 1;
            match place {
                Place::Front => (p.along, p.lean, p.round) = (0.0, luck.between(0.0, 1.0), if luck.part() < 0.5 { half } else { -half }),
                Place::Back => (p.along, p.lean, p.round) = (1.0, PI - luck.between(0.0, 0.9), if luck.part() < 0.6 { half } else { -half }),
                Place::Sides => (p.times, p.along, p.lean, p.round) = (2, luck.part(), luck.between(0.9, 2.3), luck.between(-0.7, 0.9)),
                Place::Around => (p.times, p.along, p.lean, p.round) = (5, luck.part(), luck.between(1.0, 2.4), luck.between(0.0, 1.2)),
            }
        });
    }

    /// Carries out a player's choice.
    pub fn edit(&mut self, edit: Edit, luck: &mut Luck) {
        match edit {
            Edit::Add(kind, place) if self.parts.len() < PARTS => self.add(kind, place, luck),
            Edit::Add(..) => {
                if let Some(last) = self.parts.last_mut() {
                    last.long += 1;
                }
            }
            Edit::Longer(n) => {
                if let Some(p) = self.parts.get_mut(usize::from(n)) {
                    p.long += 1;
                }
            }
            Edit::Way(n) => {
                if let Some(way) = self.ways.get_mut(usize::from(n)) {
                    *way = (*way + 0.4).min(1.0);
                }
            }
            Edit::More(n) => {
                if let Some(p) = self.parts.get_mut(usize::from(n)) {
                    p.times = if p.times < 2 { 3 } else { (p.times + 1).min(8) };
                    p.lean = p.lean.clamp(0.5, 2.6);
                }
            }
        }
    }

    /// Anybody at all: what chance makes of the same rules.
    #[must_use]
    pub fn any(luck: &mut Luck) -> Self {
        let mut to = Self::first(luck);
        to.scale = luck.between(0.5, 1.5);
        to.ways[0] = luck.between(0.4, 1.0);
        to.bed = luck.part();
        to.parts[0].long = 1 + (luck.part().powi(2) * 9.0) as u8;
        to.parts[0].taper = luck.between(0.84, 1.06);
        to.parts[0].sway = luck.between(0.05, 0.4);
        for _ in 0..1 + luck.below(4) {
            to.sprout(luck);
        }
        to
    }

    /// Grows a part nobody chose: anywhere, on anything, of any number.
    fn sprout(&mut self, luck: &mut Luck) {
        if self.parts.len() >= PARTS {
            return;
        }
        let kind = if luck.part() < 0.3 { Kind::Tail } else if luck.part() < 0.12 { Kind::Flesh } else { Kind::GROWN[luck.below(12)] };
        let mut one = part(kind);
        one.on = if luck.part() < 0.3 { luck.below(self.parts.len()) as u8 } else { 0 };
        one.times = [1, 1, 2, 2, 2, 3, 4, 5, 5, 6, 8][luck.below(11)];
        one.long = if matches!(kind, Kind::Tail | Kind::Flesh | Kind::Spike | Kind::Grip) { 1 + (luck.part().powi(2) * 7.0) as u8 } else { 1 };
        one.size *= luck.between(0.75, 1.3);
        one.curl = luck.between(-0.1, 0.35);
        one.sway *= luck.between(0.5, 1.7);
        self.settle(one, luck, 6, |p, luck| {
            (p.along, p.lean, p.round) = (luck.part(), luck.between(0.2, 2.9), if p.times == 1 && luck.part() < 0.85 { [PI * 0.5, -PI * 0.5][luck.below(2)] } else { luck.between(-PI, PI) });
        });
    }

    /// The same genes, copied with a few small mistakes, and once in a while a great one. The word says which.
    #[must_use]
    pub fn copied(&self, luck: &mut Luck) -> (Self, Option<&'static str>) {
        let mut to = self.clone();
        let near = |luck: &mut Luck, x: &mut f32, by: f32, from: f32, till: f32| *x = (*x + luck.between(-by, by)).clamp(from, till);
        to.hue = to.hue.wrapping_add(luck.below(19) as u8).wrapping_sub(9);
        to.other = to.other.wrapping_add(luck.below(25) as u8).wrapping_sub(12);
        // Once in many births a pattern comes, and a little oftener one goes.
        if to.skin > skins::FIRST {
            if luck.part() < 0.06 {
                to.skin = 0;
            }
        } else if luck.part() < 0.02 {
            to.skin = skins::FIRST + 4 + luck.below(5) as u8;
        }
        near(luck, &mut to.scale, 0.05, 0.3, 1.8);
        near(luck, &mut to.rate, 0.4, 1.5, 9.0);
        for m in &mut to.mind {
            if luck.part() < 0.15 {
                near(luck, m, 0.35, -3.0, 3.0);
            }
        }
        for way in &mut to.ways {
            if *way > 0.0 {
                near(luck, way, 0.06, 0.0, 1.0);
            }
        }
        if luck.part() < 0.3 {
            near(luck, &mut to.bed, 0.2, 0.0, 1.0);
        }
        // Once in a long while a way to live nobody before it had, and as often one is forgotten. Mistakes have no
        // direction: what is long, large or many comes and goes alike, and only life says which stays.
        match luck.below(90) {
            0 | 1 => {
                let way = &mut to.ways[1 + luck.below(4)];
                *way = way.max(0.3);
            }
            2 | 3 => to.ways[1 + luck.below(4)] = 0.0,
            _ => {}
        }
        let n = luck.below(to.parts.len());
        let p = &mut to.parts[n];
        near(luck, &mut p.size, 0.08, 0.35, 1.5);
        near(luck, &mut p.taper, 0.05, 0.7, 1.06);
        near(luck, &mut p.lean, 0.15, 0.0, PI);
        near(luck, &mut p.curl, 0.08, -0.4, 0.6);
        near(luck, &mut p.sway, 0.06, 0.0, 0.9);
        near(luck, &mut p.lag, 0.12, 0.0, 1.8);
        match luck.below(14) {
            0 => p.long = (p.long + 1).min(16),
            1 => p.long = p.long.saturating_sub(1).max(1),
            3 if n > 0 => p.kind = Kind::GROWN[luck.below(12)],
            4 => to.sprout(luck),
            // The last of what nothing else grows on: there always is one, so that parts go as often as they come.
            6 if to.parts.len() > 1 => {
                let bare: Vec<usize> = (1..to.parts.len()).filter(|n| !to.parts.iter().any(|q| usize::from(q.on) == *n)).collect();
                if let Some(n) = bare.get(luck.below(bare.len())).copied() {
                    to.parts.remove(n);
                    for q in &mut to.parts {
                        q.on -= u8::from(usize::from(q.on) > n);
                    }
                }
            }
            _ => {}
        }
        // One in thirty is a leap.
        let mut leap = None;
        if luck.below(30) == 0 {
            let n = luck.below(to.parts.len());
            let p = &mut to.parts[n];
            leap = Some(match luck.below(4) {
                0 if luck.part() < 0.5 => {
                    p.long = (p.long / 2).max(1);
                    "тело вдвое короче"
                }
                0 => {
                    p.long = (p.long * 2).min(16);
                    "тело вдвое длиннее"
                }
                1 if n > 0 => {
                    p.times = [3, 4, 5, 6, 8][luck.below(5)];
                    p.lean = p.lean.clamp(0.6, 2.5);
                    "тело лучами"
                }
                2 if luck.part() < 0.5 => {
                    to.scale = (to.scale / 1.45).max(0.35);
                    "порода карликов"
                }
                2 => {
                    to.scale = (to.scale * 1.45).min(1.7);
                    "порода великанов"
                }
                _ => {
                    let on = luck.below(to.parts.len()) as u8;
                    let arm = Part { on, along: 1.0, lean: 0.9, times: 3, long: 3, size: 0.4, ..part(Kind::Tail) };
                    if to.parts.len() < PARTS {
                        to.parts.push(arm);
                    }
                    "щупальца на щупальцах"
                }
            });
        }
        (to, leap)
    }
}

/// Crumbs from one growth to the next.
#[must_use]
pub fn need(cells: usize) -> f32 {
    if cells == 0 { 8.0 } else { 3.0 + cells as f32 }
}

/// What a creature is called by its size.
#[must_use]
pub const fn stage(cells: usize) -> &'static str {
    match cells {
        0 => "Нить",
        1 => "Клетка",
        2..=4 => "Комочек",
        5..=9 => "Личинка",
        10..=15 => "Пловец",
        16..=23 => "Зверь",
        24..=31 => "Чудище",
        32..=39 => "Левиафан",
        _ => "Владыка глубин",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn any_program_makes_a_body_and_so_do_all_its_mistakes() {
        let mut luck = Luck(3);
        for _ in 0..60 {
            let mut genes = Genes::any(&mut luck);
            for _ in 0..40 {
                genes = genes.copied(&mut luck).0;
                let cells = build(&genes, MOST);
                assert!(!cells.is_empty() && cells.len() <= MOST);
                assert!(cells.iter().enumerate().all(|(n, c)| c.at.len() < 24.1 && usize::from(c.parent) <= n && c.r > 0.1), "{genes:?}");
                assert!(genes.parts.iter().enumerate().all(|(n, p)| n == 0 || usize::from(p.on) < n));
            }
        }
    }

    #[test]
    fn a_ray_more_is_a_cell_more_for_each_link_and_a_mirror_is_even() {
        let mut luck = Luck(4);
        let mut genes = Genes::first(&mut luck);
        genes.edit(Edit::Add(Kind::Tail, Place::Around), &mut luck);
        assert_eq!(whole(&genes), 6);
        genes.edit(Edit::Longer(1), &mut luck);
        assert_eq!(whole(&genes), 11);
        genes.edit(Edit::More(1), &mut luck);
        assert_eq!(whole(&genes), 13);
        assert_eq!(build(&genes, 5).len(), 1, "the young have none of the rays or all of them");
        let mut genes = Genes::first(&mut luck);
        genes.edit(Edit::Add(Kind::Fin, Place::Sides), &mut luck);
        let cells = build(&genes, MOST);
        assert!((cells[1].at.x + cells[2].at.x).abs() < 1e-3 && (cells[1].at.y - cells[2].at.y).abs() < 1e-3);
    }
}
