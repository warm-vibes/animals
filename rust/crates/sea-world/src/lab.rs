//! One's own body in one's own hands: a growth taken back, an old body worn again, and three bodies chance would make
//! of the same cells, to be looked at before one of them is taken. None of it is a way out of a bite: it cannot be
//! begun while somebody is after them, and for two seconds after it a body is still settling and slow.

use crate::body::{Edit, Genes, Kind, MOST, Part, build};
use crate::form::measure;
use crate::rise;
use crate::sea::{Flash, SECOND, Sea, What};
use crate::space::Luck;
use crate::swim::{Able, able};
use serde::{Deserialize, Serialize};

/// The least time from one step back to the next, and from one free look at what chance makes to another.
pub const BACK: u32 = 180 * SECOND;
pub const LOOK: u32 = 600 * SECOND;
/// Old bodies kept.
const KEPT: usize = 6;
const SETTLES: u16 = 2 * SECOND as u16;

/// A body as it was before it was changed, and what was offered then.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Past {
    pub genes: Genes,
    pub cells: u8,
    pub rung: u8,
    pub offer: Vec<Edit>,
}

/// Why it cannot be done now, in words for the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum No {
    Chased,
    Early(u32),
    Nothing,
}

impl Sea {
    /// Whether a player may change their body at all: they have one, and nobody is after it.
    pub(crate) fn at_ease(&self, who: i64) -> Result<u16, No> {
        let c = self.players.get(&who).and_then(|p| self.find(p.creature)).filter(|c| !c.cells.is_empty()).ok_or(No::Nothing)?;
        if c.sore > 0 || c.poison > 0 || self.danger(c).is_some_and(|(_, after)| after) { Err(No::Chased) } else { Ok(c.id) }
    }

    /// Keeps the body a player has, before it is changed.
    pub(crate) fn shelve(&mut self, who: i64, offer: Vec<Edit>) {
        let Some(player) = self.players.get(&who) else { return };
        let Some(c) = self.find(player.creature).filter(|c| !c.cells.is_empty()) else { return };
        let past = Past { genes: c.genes.clone(), cells: c.cells.len() as u8, rung: player.rung, offer };
        if let Some(player) = self.players.get_mut(&who) {
            player.past.push(past);
            if player.past.len() > KEPT {
                player.past.remove(0);
            }
        }
    }

    /// Puts genes on a player's creature, with every gift of the rungs their line has reached.
    pub(crate) fn wear(&mut self, who: i64, id: u16, genes: Genes) {
        let Some(rung) = self.players.get(&who).map(|p| p.rung) else { return };
        let mut luck = self.luck;
        if let Some(c) = self.all.iter_mut().find(|c| c.id == id) {
            c.genes = genes;
            for r in 1..=rung {
                // What is a number and not an organ is in the old genes already, or is of no harm twice; length is.
                if r != rise::LONG {
                    rise::adorn(&mut c.genes, r, &mut luck);
                }
            }
            // As many cells as there were, or four: another body is no free growth. The rest grows at half the food.
            let have = c.cells.len().max(4).min(rise::of(rung).cells.max(1));
            c.raised(have);
            c.glue = c.glue.max(SETTLES);
            let at = c.go.at;
            let now = c.cells.len() as u16;
            self.flashes.push(Flash { what: What::Growth, at, a: id, b: now });
            self.flashes.push(Flash { what: What::Light, at, a: id, b: 0 });
        }
        self.luck = luck;
        if let Some(player) = self.players.get_mut(&who) {
            player.offer.clear();
            player.mutants.clear();
        }
    }

    /// Takes back the last growth: the body before it, and its three choices again, for nothing.
    ///
    /// # Errors
    /// When somebody is after them, when it is too soon after the last time, or when there is nothing to go back to.
    pub fn undo(&mut self, who: i64) -> Result<(), No> {
        self.bring(who, None)
    }

    /// Gives an old body back, the `n`th of those kept; with none named, the last one and its choices.
    ///
    /// # Errors
    /// As `undo`.
    pub fn bring(&mut self, who: i64, n: Option<usize>) -> Result<(), No> {
        let id = self.at_ease(who)?;
        let tick = self.tick;
        let Some(player) = self.players.get_mut(&who) else { return Err(No::Nothing) };
        if player.backed > 0 && tick < player.backed + BACK {
            return Err(No::Early((player.backed + BACK - tick) / SECOND));
        }
        let at = n.unwrap_or(player.past.len().wrapping_sub(1));
        if at >= player.past.len() {
            return Err(No::Nothing);
        }
        player.backed = tick;
        let past = player.past.remove(at);
        if n.is_some() {
            // The body they leave can be come back to as well.
            self.shelve(who, Vec::new());
        }
        self.wear(who, id, past.genes);
        if n.is_none()
            && let Some(player) = self.players.get_mut(&who)
        {
            // The choice was paid for in food when it was first made.
            player.gift = !past.offer.is_empty();
            player.offer = past.offer;
        }
        Ok(())
    }

    /// Seconds until a step back, and until a free look at new bodies.
    #[must_use]
    pub fn waits(&self, who: i64) -> (u32, u32) {
        let Some(p) = self.players.get(&who) else { return (0, 0) };
        let left = |at: u32, long: u32| if at > 0 { (at + long).saturating_sub(self.tick).div_ceil(SECOND) } else { 0 };
        (left(p.backed, BACK), left(p.looked, LOOK))
    }

    /// Shows a player three bodies chance would make of theirs. Free once in a while; paid for, or an admin's, always.
    ///
    /// # Errors
    /// As `undo`.
    pub fn look(&mut self, who: i64, free: bool) -> Result<(), No> {
        let id = self.at_ease(who)?;
        if free && self.waits(who).1 > 0 {
            return Err(No::Early(self.waits(who).1));
        }
        let mut luck = self.luck;
        let Some(rung) = self.players.get(&who).map(|p| p.rung) else { return Err(No::Nothing) };
        let most = rise::of(rung).cells.max(1);
        let Some(c) = self.find(id) else { return Err(No::Nothing) };
        let mutants = mutants(&c.genes, rung, most, &mut luck);
        self.luck = luck;
        let tick = self.tick;
        if let Some(player) = self.players.get_mut(&who) {
            player.mutants = mutants;
            if free {
                player.looked = tick;
            }
        }
        Ok(())
    }

    /// Takes one of the bodies shown.
    ///
    /// # Errors
    /// As `undo`; the bodies shown stay to be taken later.
    pub fn take(&mut self, who: i64, n: usize) -> Result<(), No> {
        let id = self.at_ease(who)?;
        let Some(genes) = self.players.get(&who).and_then(|p| p.mutants.get(n)).cloned() else { return Err(No::Nothing) };
        self.shelve(who, Vec::new());
        self.wear(who, id, genes);
        Ok(())
    }
}

/// Three bodies of the same cells, each made another way and none like the first or each other: the arms set round
/// anew, the chains made longer and thinner or short and thick, and what grows where all shuffled, with an organ more.
fn mutants(from: &Genes, rung: u8, most: usize, luck: &mut Luck) -> Vec<Genes> {
    let shape = |genes: &Genes| {
        let s = measure(genes, &build(genes, most));
        [s.cells / 8.0, s.long, s.flat, s.rays / 2.0, s.reach / 3.0]
    };
    let far = |a: [f32; 5], b: [f32; 5]| a.iter().zip(b).map(|(a, b)| (a - b).abs()).sum::<f32>();
    let mut seen = vec![shape(from)];
    let (mut three, had) = (Vec::new(), build(from, most).len());
    let now = would(from, had.max(4).min(most));
    for way in 0..3 {
        let mut best: (f32, Option<Genes>) = (-1.0, None);
        for step in 0..240 {
            if best.1.is_some() && (best.0 > 2.0 || step > 80) {
                break;
            }
            // Where its own way gives no fair trade another is tried.
            let way = if step < 80 { way } else { step % 3 };
            let mut to = from.clone();
            // A body with little to rearrange is given something first.
            while to.parts.len() < 3 {
                let kind = [Kind::Tail, Kind::Fin, Kind::Belly, Kind::Eye][luck.below(4)];
                to.edit(Edit::Add(kind, kind.best()), luck);
            }
            match way {
                0 => {
                    let rays = [3, 4, 5, 6, 8][luck.below(5)];
                    for p in to.parts.iter_mut().skip(1).filter(|p| p.on == 0) {
                        if luck.part() < 0.6 {
                            (p.times, p.lean) = (rays, luck.between(0.9, 2.5));
                        }
                    }
                    to.parts[0].long = (to.parts[0].long / 2).max(1);
                }
                1 => {
                    let long = luck.part() < 0.6;
                    to.parts[0].long = if long { (to.parts[0].long * 2 + 3).min(16) } else { 1 };
                    to.parts[0].size = if long { 0.75 } else { 1.7 };
                    to.parts[0].sway = if long { 0.5 } else { 0.05 };
                    for p in to.parts.iter_mut().skip(1).filter(|p| p.kind == Kind::Tail) {
                        p.long = if long { 1 } else { 4 };
                    }
                }
                _ => {
                    let n = to.parts.len();
                    for k in 1..n {
                        let other = 1 + luck.below(n - 1);
                        (to.parts[k].kind, to.parts[other].kind) = (to.parts[other].kind, to.parts[k].kind);
                        to.parts[k] = Part { along: luck.part(), lean: luck.between(0.4, 2.7), times: [1, 2, 2, 3, 5][luck.below(5)], on: if luck.part() < 0.4 { luck.below(k) as u8 } else { 0 }, ..to.parts[k] };
                    }
                    let rare = [Kind::Gas, Kind::Grip, Kind::Bud, Kind::Belly, Kind::Shell, Kind::Light, Kind::Gland];
                    let rare: Vec<Kind> = rare.into_iter().filter(|k| rise::grows(rung, *k)).collect();
                    let kind = rare[luck.below(rare.len())];
                    to.edit(Edit::Add(kind, kind.best()), luck);
                }
            }
            to.hue = to.hue.wrapping_add(30 + luck.below(150) as u8);
            to.other = to.other.wrapping_add(luck.below(120) as u8);
            for r in (1..=rung).filter(|r| *r != rise::LONG) {
                rise::adorn(&mut to, r, luck);
            }
            // Another body, and no stump of one.
            if build(&to, most).len() * 5 < had * 3 {
                continue;
            }
            // Each is a trade: better at something and worse at something else.
            let (more, less) = trade(&now, &would(&to, had.max(4).min(most)));
            if !(more && less) {
                continue;
            }
            let own = shape(&to);
            let apart = seen.iter().map(|s| far(*s, own)).fold(f32::MAX, f32::min);
            if apart > best.0 {
                best = (apart, Some(to));
            }
        }
        if let Some(genes) = best.1 {
            seen.push(shape(&genes));
            three.push(genes);
        }
    }
    three
}

/// Whether a body is better than another at something, and whether it is worse at something, by as much as is told of
/// on the page (`SAYS` in self.js has the same measures and the same bound).
#[must_use]
pub fn trade(was: &Able, is: &Able) -> (bool, bool) {
    let of = |a: &Able| [a.speed, a.bite, a.life, a.sight, a.reach, a.thorn, a.belly, a.light];
    let by: Vec<f32> = of(was).into_iter().zip(of(is)).map(|(a, b)| ((b + 0.4) / (a + 0.4)).ln()).collect();
    (by.iter().any(|x| *x > 0.1), by.iter().any(|x| *x < -0.1))
}

/// What a body with these genes could do with so many cells.
#[must_use]
pub fn would(genes: &Genes, most: usize) -> Able {
    able(&build(genes, most.clamp(1, MOST)), genes.rate)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sea::Ask;

    #[test]
    fn every_body_shown_is_better_at_something_and_worse_at_something() {
        for (seed, rung) in [(1, 2), (2, 3), (3, 3), (4, 5), (5, 6), (6, 8), (7, 11), (8, 14), (9, 17)] {
            let mut luck = Luck(seed);
            let mut genes = Genes::first(&mut luck);
            let most = rise::of(rung).cells;
            for r in 1..=rung {
                rise::adorn(&mut genes, r, &mut luck);
            }
            while build(&genes, 40).len() < most {
                let kind = Kind::GROWN[luck.below(12)];
                genes.edit(Edit::Add(kind, kind.best()), &mut luck);
            }
            let three = mutants(&genes, rung, most, &mut luck);
            assert_eq!(three.len(), 3, "seed {seed} rung {rung}");
            let cells = build(&genes, most).len().max(4).min(most);
            for to in &three {
                assert_eq!(trade(&would(&genes, cells), &would(to, cells)), (true, true), "seed {seed} rung {rung}");
            }
        }
    }

    fn grown() -> Sea {
        let mut sea = Sea::new(14);
        sea.ask(Ask::Enter { who: 7, name: "Вася".into(), guest: false });
        // Alone in the water: nobody is after them.
        sea.all.retain(|c| c.owner == 7);
        let id = sea.players[&7].creature;
        sea.all[0].raised(1);
        sea.players.get_mut(&7).unwrap().rung = 5;
        for r in 1..=5 {
            rise::adorn(&mut sea.all[0].genes, r, &mut Luck(2));
        }
        for _ in 0..3 {
            sea.players.get_mut(&7).unwrap().offer = vec![Edit::Add(Kind::Tail, crate::Place::Back), Edit::Add(Kind::Fin, crate::Place::Sides), Edit::Longer(0)];
            sea.all[0].food = 99.0;
            let n = sea.players[&7].past.len();
            sea.ask(Ask::Choose { who: 7, n, place: None });
        }
        assert_eq!((sea.all[0].id, sea.players[&7].past.len()), (id, 3));
        sea
    }

    #[test]
    fn a_growth_is_taken_back_with_its_choices_and_the_rung_stays() {
        let mut sea = grown();
        sea.tick = 100;
        let had = sea.all[0].cells.len();
        sea.undo(7).unwrap();
        let p = &sea.players[&7];
        assert!(sea.all[0].cells.len() < had && p.offer.len() == 3 && p.gift && p.rung == 5);
        assert!(matches!(sea.undo(7), Err(No::Early(s)) if s > 170));
        sea.all[0].food = 0.0;
        sea.ask(Ask::Choose { who: 7, n: 0, place: None });
        assert!(sea.players[&7].offer.is_empty(), "and the choice is made for nothing");
        sea.tick += BACK + 1;
        sea.bring(7, Some(0)).unwrap();
        sea.tick += BACK + 1;
        sea.all[0].sore = 5;
        assert_eq!(sea.undo(7), Err(No::Chased), "it is no way out of a bite");
    }

    #[test]
    fn chance_shows_three_bodies_truly_unlike_and_one_can_be_taken() {
        let mut sea = grown();
        sea.tick = 100;
        for rung in [5, 9, 17] {
            sea.players.get_mut(&7).unwrap().rung = rung;
            sea.look(7, false).unwrap();
            let most = rise::of(rung).cells;
            let mut bodies: Vec<Genes> = sea.players[&7].mutants.clone();
            assert_eq!(bodies.len(), 3);
            bodies.push(sea.all[0].genes.clone());
            for (n, a) in bodies.iter().enumerate() {
                assert!(build(a, most).len() * 5 >= build(&sea.all[0].genes, most).len() * 3, "a body and no stump");
                for b in &bodies[..n] {
                    let (a, b) = (measure(a, &build(a, most)), measure(b, &build(b, most)));
                    let apart = (a.cells - b.cells).abs() / 8.0 + (a.long - b.long).abs() + (a.flat - b.flat).abs() + (a.rays - b.rays).abs() / 2.0 + (a.reach - b.reach).abs() / 3.0;
                    assert!(apart > 0.7, "rung {rung}: {a:?} and {b:?}");
                }
            }
        }
        let want = sea.players[&7].mutants[1].hue;
        sea.take(7, 1).unwrap();
        assert!(sea.all[0].genes.hue == want && sea.players[&7].mutants.is_empty() && sea.all[0].glue > 0);
        sea.look(7, true).unwrap();
        assert!(matches!(sea.look(7, true), Err(No::Early(_))));
        sea.look(7, false).unwrap();
    }
}
