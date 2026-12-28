//! The editor: a body put together by hand. The page only says what is to be done, one thing at a time; the draft
//! itself is kept here and changes only into what is allowed, so there is nothing a page could make up. A draft never
//! has more cells than the stage gives, nor organs that are neither known to this way of life nor opened with genes.

use crate::body::{Cell, Genes, Kind, MOST, PARTS, Place, build, owned, part, whole};
use crate::lab::{No, Past};
use crate::life::Calling;
use crate::rise;
use crate::sea::{Flash, SECOND, Sea, What};
use crate::space::{Luck, v};
use crate::swim::{Able, able};
use std::f32::consts::PI;

/// How long a body takes to change while its owner lives in it: long enough to be bitten.
pub const MOLT: u32 = 3 * SECOND;
/// While a player works at their body nothing bites it, for so long at most; and that again only after so long.
const SHIELD: u32 = 90 * SECOND;
const REST: u32 = 180 * SECOND;
/// The least a plan of a new life may have: whoever stands on the first rungs must have something to put together.
const LEAST: usize = 6;
/// The longest chain, and the most around.
const LONG: u8 = 16;
const TIMES: u8 = 8;

/// A body being put together.
#[derive(Debug, Clone)]
pub struct Draft {
    pub genes: Genes,
    /// As it was when the editor was opened, within the same bounds.
    pub base: Genes,
    /// The way of the life it is for; none for the one that goes on.
    pub anew: Option<Calling>,
    /// Whose body it is of.
    creature: u16,
    /// What has been sold of it.
    pub sold: Sold,
    /// As it was before each step, the last one last.
    past: Vec<(Genes, Sold)>,
}

/// Cells of the living body sold in the editor: what they bring in DNA, how many they are, and how many of each kind it
/// has left. Only what has really grown is paid for: a cell costs food, and one that is drawn costs nothing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Sold {
    pub gems: u32,
    cells: usize,
    left: [u16; 13],
}

impl Draft {
    /// How many steps there are to take back.
    #[must_use]
    pub fn steps(&self) -> usize {
        self.past.len()
    }
}

/// A body that is changing: into what, and when it is done.
#[derive(Debug, Clone)]
pub struct Molt {
    genes: Genes,
    /// Cells that were sold: the new body is so much smaller.
    less: usize,
    creature: u16,
    rung: u8,
    pub done: u32,
}

/// One thing done in the editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    Open(Option<Calling>),
    Add(Kind),
    Move(u8, Place),
    Longer(u8),
    Shorter(u8),
    More(u8),
    Fewer(u8),
    Drop(u8),
    /// Takes a part off for DNA.
    Sell(u8),
    /// Puts a new organ, or one there is, at a spot of the body: hundredths of its own measure.
    Put(Kind, [i16; 3]),
    Set(u8, [i16; 3]),
    /// One step back.
    Back,
    /// Puts on a skin of the player's own, or none; and one by chance.
    Dress(u8),
    Throw,
    /// Opens an organ for good.
    Buy(Kind),
    Done,
    Cancel,
}

/// The organs there are to add, the simple ones first.
pub const TRAY: [Kind; 12] = [Kind::Tail, Kind::Eye, Kind::Fin, Kind::Belly, Kind::Jaw, Kind::Spike, Kind::Shell, Kind::Light, Kind::Gland, Kind::Bud, Kind::Gas, Kind::Grip];

/// What it takes to open an organ, in DNA: nothing for the basic ones; the first comes from one short life.
#[must_use]
pub const fn price(kind: Kind) -> u32 {
    match kind {
        Kind::Flesh | Kind::Eye | Kind::Tail | Kind::Fin | Kind::Belly => 0,
        Kind::Gas | Kind::Grip => 8,
        Kind::Bud => 10,
        Kind::Spike => 12,
        Kind::Jaw | Kind::Light => 15,
        Kind::Shell => 20,
        Kind::Gland => 25,
    }
}

/// Where a new one of a kind goes until it is moved: a ring of five is too much to begin with.
const fn seat(kind: Kind) -> Place {
    match kind.best() {
        Place::Around => Place::Sides,
        place => place,
    }
}

/// How many cells a new one takes.
#[must_use]
pub const fn cells(kind: Kind) -> usize {
    if matches!(seat(kind), Place::Sides) { 2 } else { 1 }
}

/// What a cell of a kind brings when it is sold.
const fn worth(kind: Kind) -> u32 {
    if price(kind) > 0 { 2 } else { 1 }
}

/// How many cells of each kind a body of so many has.
fn kinds(genes: &Genes, most: usize) -> [u16; 13] {
    let mut many = [0; 13];
    for c in &owned(genes, most).0 {
        many[c.kind as usize] += 1;
    }
    many
}

/// What a change of a living body costs in DNA, from 1 to 5: the parts that are new or not as they were, or the cells
/// that come with them if that is more. What is only taken off costs nothing.
#[must_use]
pub fn toll(was: &Genes, is: &Genes) -> u32 {
    if was.parts == is.parts {
        return 0;
    }
    let of = |genes: &Genes| (0..genes.parts.len()).map(|n| (genes.parts[n].kind, place(genes, n), genes.parts[n].long, genes.parts[n].times)).collect::<Vec<_>>();
    let (mut old, mut new) = (of(was), of(is));
    new.retain(|one| old.iter().position(|o| o == one).map(|n| old.swap_remove(n)).is_none());
    (new.len().max(whole(is).saturating_sub(whole(was))) as u32).min(5)
}

/// Where a part is, in the words of the editor.
#[must_use]
pub fn place(genes: &Genes, n: usize) -> Option<Place> {
    let p = genes.parts.get(n).filter(|_| n > 0)?;
    Some(match p.times {
        0 | 1 if p.lean < PI * 0.5 => Place::Front,
        0 | 1 => Place::Back,
        2 => Place::Sides,
        _ => Place::Around,
    })
}

/// Sets a part where it runs into the rest of the body least, of a few places tried.
fn settle(genes: &mut Genes, n: usize, luck: &mut Luck, spot: impl Fn(&mut crate::body::Part, &mut Luck)) {
    let mut best = (f32::MAX, genes.parts[n]);
    for _ in 0..14 {
        spot(&mut genes.parts[n], luck);
        let (cells, of) = owned(genes, MOST);
        let mut deep = 0.0;
        for (a, c) in cells.iter().enumerate() {
            for (b, o) in cells[..a].iter().enumerate() {
                if usize::from(c.parent) != b && (usize::from(of[a]) == n || usize::from(of[b]) == n) {
                    deep += ((c.r + o.r) * 0.8 - c.at.far(o.at)).max(0.0);
                }
            }
        }
        if deep < best.0 {
            best = (deep, genes.parts[n]);
        }
    }
    genes.parts[n] = best.1;
}

/// Puts a part on the trunk at a place, as a cell that was chosen is put.
fn put(genes: &mut Genes, n: usize, place: Place, luck: &mut Luck) {
    genes.parts[n].on = 0;
    settle(genes, n, luck, |p, luck| {
        let up = if luck.part() < 0.5 { PI * 0.5 } else { -PI * 0.5 };
        (p.times, p.along, p.lean, p.round) = match place {
            Place::Front => (1, 0.0, luck.between(0.0, 1.0), up),
            Place::Back => (1, 1.0, PI - luck.between(0.0, 0.9), up),
            Place::Sides => (2, luck.part(), luck.between(0.9, 2.3), luck.between(-0.7, 0.9)),
            Place::Around => (p.times.max(5), luck.part(), luck.between(1.0, 2.4), luck.between(0.0, 1.2)),
        };
    });
}

/// Puts a part where the finger let it go: on the cell of the trunk that is nearest, growing towards the spot. Off the
/// middle it is in a mirror, as bodies are; a ring stays a ring.
fn put_at(genes: &mut Genes, n: usize, spot: [i16; 3]) {
    let [x, y, z] = spot.map(|x| f32::from(x) / 100.0);
    let spot = v(x, y, z);
    let (cells, of) = owned(genes, MOST);
    let trunk: Vec<&Cell> = cells.iter().zip(&of).filter(|(_, of)| **of == 0).map(|(c, _)| c).collect();
    let Some((at, cell)) = trunk.iter().enumerate().min_by(|a, b| a.1.at.far(spot).total_cmp(&b.1.at.far(spot))) else { return };
    let way = spot - cell.at;
    let way = if way.len() > 0.05 { way.unit() } else { v(0.0, 1.0, 0.0) };
    let p = &mut genes.parts[n];
    p.on = 0;
    p.along = if trunk.len() > 1 { at as f32 / (trunk.len() - 1) as f32 } else { 0.0 };
    p.lean = way.z.clamp(-1.0, 1.0).acos();
    p.round = way.y.atan2(way.x);
    if p.times < 3 {
        p.times = if way.x.abs() < 0.3 { 1 } else { 2 };
    }
    if p.times == 1 {
        // Just over, under or before: a little off the middle is the middle.
        p.round = if way.y >= 0.0 { PI * 0.5 } else { -PI * 0.5 };
    }
}

/// Another number of a part around, each where the others are not.
fn many(genes: &mut Genes, n: usize, times: u8, luck: &mut Luck) {
    genes.parts[n].times = times;
    let lean = genes.parts[n].lean;
    settle(genes, n, luck, |p, luck| {
        (p.lean, p.round) = match times {
            1 => (lean, if luck.part() < 0.5 { PI * 0.5 } else { -PI * 0.5 }),
            2 => (lean.clamp(0.9, 2.3), luck.between(-0.7, 0.9)),
            _ => (lean.clamp(0.9, 2.3), luck.between(0.0, 1.2)),
        };
    });
}

/// Takes a part off with all that grows on it.
fn shed(genes: &mut Genes, n: usize) {
    let mut to = vec![None; genes.parts.len()];
    let mut kept = Vec::new();
    for (k, p) in genes.parts.iter().enumerate() {
        let on = if k == 0 { Some(0) } else { to[usize::from(p.on).min(k - 1)] };
        if let Some(on) = on.filter(|_| k != n) {
            to[k] = Some(kept.len() as u8);
            kept.push(crate::body::Part { on, ..*p });
        }
    }
    genes.parts = kept;
}

/// What has been sold once this part has gone too, with all that grows on it.
#[must_use]
pub fn selling(genes: &Genes, n: usize, had: Sold) -> Sold {
    let mut after = genes.clone();
    shed(&mut after, n);
    let (was, is, mut sold) = (kinds(genes, MOST), kinds(&after, MOST), had);
    for kind in Kind::GROWN {
        let k = kind as usize;
        let gone = was[k].saturating_sub(is[k]).min(sold.left[k]);
        sold.left[k] -= gone;
        sold.cells += usize::from(gone);
        sold.gems += u32::from(gone) * worth(kind);
    }
    sold
}

/// Whether every part of a body is there to be seen.
fn even(genes: &Genes) -> bool {
    let (_, of) = owned(genes, MOST);
    (0..genes.parts.len()).all(|n| of.contains(&(n as u8)))
}

/// Genes cut down to what a body of so many cells shows of them: a plan has nothing in it that is not on the body.
fn fit(from: &Genes, most: usize) -> Genes {
    let mut to = from.clone();
    to.parts.truncate(PARTS);
    let (cells, of) = owned(&to, most);
    for n in (0..to.parts.len()).rev() {
        let long = cells.iter().zip(&of).filter(|(_, k)| usize::from(**k) == n).map(|(c, _)| c.step + 1).max();
        match long {
            Some(long) => to.parts[n].long = long,
            None => shed(&mut to, n),
        }
    }
    while (whole(&to) > most || !even(&to)) && (to.parts.len() > 1 || to.parts[0].long > 1) {
        let last = to.parts.len() - 1;
        if to.parts[last].long > 1 { to.parts[last].long -= 1 } else { shed(&mut to, last) }
    }
    to
}

impl Sea {
    /// Whether a player may put an organ on the body of their draft.
    #[must_use]
    pub fn opened(&self, who: i64, kind: Kind) -> bool {
        let Some(p) = self.players.get(&who) else { return false };
        let Some(d) = &p.draft else { return false };
        price(kind) == 0
            || p.opened.contains(&kind)
            || d.anew.unwrap_or(p.calling).organs().contains(&kind)
            // What one already lives with is known; a new life is not given it.
            || d.anew.is_none() && d.base.parts.iter().any(|part| part.kind == kind)
    }

    /// The most cells a draft may have.
    #[must_use]
    pub fn budget(&self, who: i64) -> usize {
        let Some(p) = self.players.get(&who) else { return 0 };
        let most = rise::of(p.rung).cells;
        if p.draft.as_ref().is_some_and(|d| d.anew.is_some()) { most.max(LEAST) } else { most }
    }

    /// Does one thing in a player's editor.
    ///
    /// # Errors
    /// With words for the player when it may not be done; the draft is then as it was.
    pub fn draft(&mut self, who: i64, act: Act) -> Result<(), &'static str> {
        match act {
            Act::Open(anew) => return self.open_draft(who, anew),
            Act::Done => return self.finish(who),
            Act::Dress(n) => return self.dress(who, n),
            Act::Throw => return self.throw_skin(who),
            Act::Back => {
                let Some(d) = self.players.get_mut(&who).and_then(|p| p.draft.as_mut()) else { return Err("Редактор закрыт") };
                let Some((genes, sold)) = d.past.pop() else { return Err("Назад некуда") };
                // The skin is no part of a step.
                d.genes = Genes { skin: d.genes.skin, hue: d.genes.hue, other: d.genes.other, ..genes };
                d.sold = sold;
                return Ok(());
            }
            Act::Cancel => {
                if let Some(p) = self.players.get_mut(&who) {
                    p.draft = None;
                }
                return Ok(());
            }
            _ => {}
        }
        if let Act::Buy(kind) = act {
            if self.opened(who, kind) {
                return Ok(());
            }
            let Some(p) = self.players.get_mut(&who).filter(|p| p.draft.is_some()) else { return Err("Редактор закрыт") };
            if p.gems < price(kind) {
                return Err("Не хватает ДНК: её дают ступени, дела и добыча");
            }
            p.gems -= price(kind);
            p.opened.push(kind);
            return Ok(());
        }
        let most = self.budget(who);
        if let Act::Add(kind) | Act::Put(kind, _) = act
            && !self.opened(who, kind)
        {
            return Err("Этот орган ещё закрыт");
        }
        let Some(d) = self.players.get(&who).and_then(|p| p.draft.as_ref()) else { return Err("Редактор закрыт") };
        let (mut to, had, mut luck) = (d.genes.clone(), whole(&d.genes), self.luck);
        let mut sold = d.sold;
        let of = |n: u8| Some(usize::from(n)).filter(|n| *n < d.genes.parts.len()).ok_or("Такой части нет");
        // The trunk is what all else grows on: it has a length, and nothing more is done with it.
        let limb = |n: u8| of(n).and_then(|n| if n > 0 { Ok(n) } else { Err("Это туловище: его можно только растить") });
        match act {
            Act::Add(kind) => {
                if kind == Kind::Flesh || to.parts.len() >= PARTS {
                    return Err("Больше частей не поместится");
                }
                to.parts.push(part(kind));
                let n = to.parts.len() - 1;
                put(&mut to, n, seat(kind), &mut luck);
            }
            Act::Put(kind, spot) => {
                if kind == Kind::Flesh || to.parts.len() >= PARTS {
                    return Err("Больше частей не поместится");
                }
                to.parts.push(part(kind));
                let n = to.parts.len() - 1;
                put_at(&mut to, n, spot);
                // With room for one only, one it is.
                if whole(&to) > most && to.parts[n].times == 2 {
                    to.parts[n].times = 1;
                }
            }
            Act::Set(n, spot) => {
                let n = limb(n)?;
                put_at(&mut to, n, spot);
                if whole(&to) > most && to.parts[n].times == 2 {
                    to.parts[n].times = 1;
                }
            }
            Act::Move(n, place) => {
                let n = limb(n)?;
                put(&mut to, n, place, &mut luck);
            }
            Act::Longer(n) => {
                let p = &mut to.parts[of(n)?];
                p.long = (p.long + 1).min(LONG);
            }
            Act::Shorter(n) => {
                let p = &mut to.parts[of(n)?];
                if p.long < 2 {
                    return Err("Короче некуда");
                }
                p.long -= 1;
            }
            Act::More(n) => {
                let n = limb(n)?;
                let times = to.parts[n].times.clamp(1, TIMES);
                many(&mut to, n, (times + 1).min(TIMES), &mut luck);
            }
            Act::Fewer(n) => {
                let n = limb(n)?;
                let times = to.parts[n].times;
                if times < 2 {
                    return Err("Меньше некуда: эту часть можно убрать");
                }
                many(&mut to, n, times.min(TIMES) - 1, &mut luck);
            }
            Act::Drop(n) => shed(&mut to, limb(n)?),
            Act::Sell(n) => {
                let n = limb(n)?;
                sold = selling(&to, n, sold);
                shed(&mut to, n);
            }
            Act::Open(_) | Act::Buy(_) | Act::Done | Act::Cancel | Act::Back | Act::Dress(_) | Act::Throw => return Ok(()),
        }
        let has = whole(&to);
        // A stage may be lost while one draws: then it may only grow smaller.
        if has > most && has >= had {
            return Err("Нет места: продай часть или поднимись на ступень");
        }
        if !even(&to) || matches!(act, Act::Longer(_) | Act::More(_) | Act::Add(_) | Act::Put(..)) && has <= had {
            return Err("Здесь больше не вырастет");
        }
        self.luck = luck;
        if let Some(d) = self.players.get_mut(&who).and_then(|p| p.draft.as_mut()) {
            let was = std::mem::replace(&mut d.genes, to);
            d.past.push((was, d.sold));
            if d.past.len() > 30 {
                d.past.remove(0);
            }
            d.sold = sold;
        }
        Ok(())
    }

    /// Whether a player's body may be worked at: they have one, and no fresh bite is on it. That somebody is near is no
    /// hindrance: in a full sea somebody always is.
    fn workable(&self, who: i64) -> Result<u16, No> {
        let c = self.players.get(&who).and_then(|p| self.find(p.creature)).filter(|c| !c.cells.is_empty()).ok_or(No::Nothing)?;
        if c.sore > 0 || c.poison > 0 { Err(No::Chased) } else { Ok(c.id) }
    }

    /// Once a second: nothing bites those whose editor is open, and they bite nobody.
    pub(crate) fn shield(&mut self) {
        let tick = self.tick;
        let open: Vec<u16> = self.players.values().filter(|p| p.draft.as_ref().is_some_and(|d| d.anew.is_none()) && tick < p.edited + SHIELD).map(|p| p.creature).collect();
        for c in self.all.iter_mut().filter(|c| open.contains(&c.id)) {
            c.safe = c.safe.max(2 * SECOND as u16);
        }
    }

    fn open_draft(&mut self, who: i64, anew: Option<Calling>) -> Result<(), &'static str> {
        let most = {
            let Some(p) = self.players.get_mut(&who) else { return Err("Сначала войди в воду") };
            p.draft = None;
            rise::of(p.rung).cells
        };
        let Some(c) = self.players.get(&who).and_then(|p| self.find(p.creature)) else { return Err("Сначала войди в воду") };
        let (creature, old, have) = (c.id, c.genes.clone(), c.cells.len());
        let genes = if let Some(calling) = anew {
            // Not what the last life was given: its ways to live, its size, and the organs this one does not know.
            let mut luck = self.luck;
            let first = calling.begin(&mut luck);
            self.luck = luck;
            let known = |kind: Kind| price(kind) == 0 || calling.organs().contains(&kind) || self.players.get(&who).is_some_and(|p| p.opened.contains(&kind));
            let mut to = Genes { ways: first.ways, scale: old.scale.min(1.1), ..old };
            for p in &mut to.parts {
                p.size = p.size.min(1.2);
            }
            for n in (1..to.parts.len()).rev() {
                if to.parts.get(n).is_some_and(|p| !known(p.kind)) {
                    shed(&mut to, n);
                }
            }
            let to = fit(&to, most.max(LEAST));
            if to.parts.len() > 1 { to } else { first }
        } else {
            if self.players.get(&who).is_some_and(|p| p.molt.is_some()) {
                return Err("Тело уже меняется");
            }
            self.workable(who).map_err(|no| if no == No::Chased { "Тебя только что укусили: отплыви и попробуй ещё раз" } else { "Сначала стань клеткой: поешь ещё немного" })?;
            fit(&old, most)
        };
        let tick = self.tick;
        if let Some(p) = self.players.get_mut(&who) {
            if anew.is_none() && (p.edited == 0 || tick >= p.edited + REST) {
                p.edited = tick.max(1);
            }
            // A plan of a new life has nothing grown to sell.
            let left = if anew.is_some() { [0; 13] } else { kinds(&genes, have) };
            p.draft = Some(Draft { base: genes.clone(), genes, anew, creature, sold: Sold { left, ..Sold::default() }, past: Vec::new() });
        }
        self.shield();
        Ok(())
    }

    fn finish(&mut self, who: i64) -> Result<(), &'static str> {
        let most = self.budget(who);
        let Some(p) = self.players.get(&who) else { return Err("Редактор закрыт") };
        let Some(d) = p.draft.clone() else { return Err("Редактор закрыт") };
        if whole(&d.genes) > most {
            return Err("Клеток больше, чем даёт ступень");
        }
        if let Some(calling) = d.anew {
            let past = Past { cells: whole(&d.base) as u8, genes: d.base, rung: 1, offer: Vec::new() };
            self.begin(who, calling, Some(d.genes));
            if let Some(p) = self.players.get_mut(&who) {
                p.past.push(past);
            }
            return Ok(());
        }
        let id = self.workable(who).map_err(|_| "Тебя только что укусили: отплыви и нажми ещё раз")?;
        if id != d.creature {
            return Err("Того тела уже нет");
        }
        let (done, rung, dna, gems) = (self.tick + MOLT, p.rung, toll(&d.base, &d.genes), p.gems);
        if d.base.parts == d.genes.parts {
            return self.draft(who, Act::Cancel);
        }
        if gems + d.sold.gems < dna {
            return Err("Не хватает ДНК: её дают ступени, дела и добыча");
        }
        if let Some(c) = self.find_mut(id) {
            // To take off is no work.
            let toll = if dna > 0 { c.need() * 0.25 } else { 0.0 };
            if c.food < toll {
                return Err("Сначала поешь: перемена стоит четверть еды до роста");
            }
            c.food -= toll;
            // It stands almost still, and nothing keeps teeth from it.
            (c.glue, c.safe) = (c.glue.max(MOLT as u16), 0);
        }
        if let Some(p) = self.players.get_mut(&who) {
            p.draft = None;
            p.gems = p.gems + d.sold.gems - dna;
            p.molt = Some(Molt { genes: d.genes, creature: id, rung, done, less: d.sold.cells });
        }
        Ok(())
    }

    /// Those whose three seconds are over have their new bodies.
    pub(crate) fn molts(&mut self) {
        let tick = self.tick;
        let ready: Vec<(i64, Molt)> = self.players.iter_mut().filter(|(_, p)| p.molt.as_ref().is_some_and(|m| m.done <= tick)).filter_map(|(who, p)| Some((*who, p.molt.take()?))).collect();
        for (who, molt) in ready {
            // Eaten meanwhile: who goes on is somebody else.
            let Some((id, rung)) = self.players.get(&who).filter(|p| p.creature == molt.creature).map(|p| (p.creature, p.rung)) else { continue };
            self.shelve(who, Vec::new());
            let mut luck = self.luck;
            let Some(c) = self.find_mut(id).filter(|c| !c.cells.is_empty()) else { continue };
            // What it lives on and the size of all of it may have changed in the meantime, and are no part of a plan.
            c.genes.parts = molt.genes.parts;
            // A stage reached in those three seconds has given its gift to the old body.
            (molt.rung + 1..=rung).for_each(|r| rise::adorn(&mut c.genes, r, &mut luck));
            // No more cells than there were: the rest grows, as any growth does.
            let have = c.cells.len().saturating_sub(molt.less).clamp(1, rise::of(rung).cells.max(1));
            c.raised(have);
            let (at, now) = (c.go.at, c.cells.len() as u16);
            self.flashes.push(Flash { what: What::Growth, at, a: id, b: now });
            self.flashes.push(Flash { what: What::Light, at, a: id, b: 0 });
            if let Some(p) = self.players.get_mut(&who) {
                p.offer.clear();
                p.mutants.clear();
            }
            self.luck = luck;
            self.crown(who, id);
        }
    }
}

/// A draft as it will be when all of it has grown: its cells, the part each is of, and what it can do.
#[must_use]
pub fn shown(genes: &Genes) -> (Vec<Cell>, Vec<u8>, Able) {
    let (cells, of) = owned(genes, MOST);
    let can = able(&cells, genes.rate);
    debug_assert_eq!(cells.len(), build(genes, MOST).len());
    (cells, of, can)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sea::Ask;

    fn sea(rung: u8) -> Sea {
        let mut sea = Sea::new(14);
        sea.ask(Ask::Enter { who: 7, name: "Вася".into(), guest: false });
        sea.all.retain(|c| c.owner == 7);
        sea.all[0].raised(1);
        sea.players.get_mut(&7).unwrap().rung = rung;
        sea
    }

    #[test]
    fn a_draft_never_has_more_than_the_stage_gives_nor_what_is_closed() {
        let mut sea = sea(6);
        assert!(sea.draft(7, Act::Add(Kind::Tail)).is_err(), "nothing is open yet");
        sea.draft(7, Act::Open(None)).unwrap();
        assert_eq!(sea.draft(7, Act::Add(Kind::Shell)), Err("Этот орган ещё закрыт"));
        assert!(sea.draft(7, Act::Buy(Kind::Shell)).is_err(), "for no genes");
        sea.players.get_mut(&7).unwrap().gems = 21;
        sea.draft(7, Act::Buy(Kind::Shell)).unwrap();
        sea.draft(7, Act::Buy(Kind::Shell)).unwrap();
        assert_eq!(sea.players[&7].gems, 1, "paid once");
        sea.draft(7, Act::Add(Kind::Shell)).unwrap();
        // Whatever is asked, however often: the draft stays a body of the stage, with every part of it seen.
        let mut luck = Luck(5);
        for step in 0..1500 {
            let n = luck.below(256) as u8;
            let n = if step % 3 == 0 { n } else { n % 8 };
            let act = [Act::Add(Kind::GROWN[luck.below(12)]), Act::Add(Kind::Flesh), Act::Move(n, Place::ALL[luck.below(4)]), Act::Longer(n), Act::Shorter(n), Act::More(n), Act::Fewer(n), Act::Drop(n)][luck.below(8)];
            let _ = sea.draft(7, act);
            let genes = &sea.players[&7].draft.as_ref().unwrap().genes;
            let has = whole(genes);
            assert!((1..=rise::of(6).cells).contains(&has) && even(genes) && !genes.parts.is_empty(), "{act:?}: {has}");
            assert!(genes.parts.iter().all(|p| matches!(p.kind, Kind::Flesh | Kind::Eye | Kind::Tail | Kind::Fin | Kind::Belly | Kind::Shell)), "{act:?}");
        }
        assert!(sea.draft(7, Act::Drop(0)).is_err(), "the trunk stays");
    }

    #[test]
    fn what_is_let_go_at_a_spot_grows_there_in_a_mirror_or_alone() {
        let mut sea = sea(8);
        sea.draft(7, Act::Open(None)).unwrap();
        let end = |sea: &Sea| { let (cells, of, _) = shown(&sea.players[&7].draft.as_ref().unwrap().genes); let n = *of.iter().max().unwrap(); cells.iter().zip(of).filter(|(_, of)| *of == n).map(|(c, _)| c.at).collect::<Vec<_>>() };
        sea.draft(7, Act::Put(Kind::Eye, [0, 90, 40])).unwrap();
        let at = end(&sea);
        assert!(at.len() == 1 && at[0].y > 0.5 && at[0].z > 0.1 && at[0].x.abs() < 0.01, "{at:?}");
        sea.draft(7, Act::Put(Kind::Fin, [-90, 10, -20])).unwrap();
        let at = end(&sea);
        assert!(at.len() == 2 && (at[0].x + at[1].x).abs() < 0.01 && at[0].x.abs() > 0.5 && at.iter().all(|a| a.z < 0.0), "{at:?}");
        let n = sea.players[&7].draft.as_ref().unwrap().genes.parts.len() as u8 - 1;
        sea.draft(7, Act::Set(n, [0, -90, 0])).unwrap();
        assert!(end(&sea).iter().all(|a| a.y < -0.5));
        sea.draft(7, Act::Back).unwrap();
        assert_eq!(end(&sea), at, "a step back");
    }

    #[test]
    fn nothing_bites_whoever_works_at_their_body_but_not_for_ever() {
        let mut sea = sea(8);
        sea.tick = 40;
        sea.draft(7, Act::Open(None)).unwrap();
        assert!(sea.all[0].safe > 0);
        let up = |sea: &mut Sea| { sea.all[0].safe = 0; sea.shield(); sea.all[0].safe > 0 };
        sea.tick += SHIELD - 1;
        assert!(up(&mut sea));
        sea.tick += 1;
        assert!(!up(&mut sea), "it runs out");
        sea.draft(7, Act::Open(None)).unwrap();
        assert!(!up(&mut sea), "and is not put up again by opening it again");
        sea.tick += REST;
        sea.draft(7, Act::Open(None)).unwrap();
        assert!(up(&mut sea));
    }

    #[test]
    fn a_body_is_worked_at_on_land_as_in_the_water() {
        let mut sea = sea(8);
        sea.all[0].raised(4);
        sea.ask(Ask::Shore { who: 7, free: true });
        sea.step();
        assert!(sea.land.has(7) && sea.all.iter().all(|c| c.owner != 7));
        let id = sea.players[&7].creature;
        let kinds = |sea: &Sea| sea.find(id).unwrap().genes.parts.iter().filter(|p| p.kind == Kind::Eye).count();
        let had = kinds(&sea);
        sea.players.get_mut(&7).unwrap().gems = 9;
        sea.land.body_mut(id).unwrap().food = 9.0;
        sea.draft(7, Act::Open(None)).unwrap();
        sea.draft(7, Act::Add(Kind::Eye)).unwrap();
        sea.draft(7, Act::Done).unwrap();
        assert_eq!(sea.players[&7].gems, 8);
        (0..=MOLT).for_each(|_| sea.step());
        assert!(sea.land.has(7) && kinds(&sea) == had + 1, "it is paid for and done, there");
        sea.throw_skin(7).unwrap();
        assert!(sea.find(id).unwrap().genes.skin > crate::skins::FIRST);
    }

    #[test]
    fn only_what_has_grown_is_paid_for_and_it_is_gone_from_the_body() {
        let mut sea = sea(8);
        sea.all[0].genes.parts.push(part(Kind::Tail));
        sea.all[0].genes.parts[1].long = 3;
        sea.all[0].genes.parts[1].lean = 3.0;
        sea.all[0].raised(4);
        let had = sea.all[0].cells.len();
        sea.all[0].food = 0.0;
        sea.draft(7, Act::Open(None)).unwrap();
        // Drawn and sold at once: nothing.
        sea.draft(7, Act::Add(Kind::Eye)).unwrap();
        sea.draft(7, Act::Sell(2)).unwrap();
        assert_eq!(sea.players[&7].draft.as_ref().unwrap().sold.gems, 0);
        sea.draft(7, Act::Sell(1)).unwrap();
        assert_eq!(sea.players[&7].draft.as_ref().unwrap().sold.gems, 3);
        sea.draft(7, Act::Back).unwrap();
        assert_eq!(sea.players[&7].draft.as_ref().unwrap().sold.gems, 0, "a step back takes the money back");
        sea.draft(7, Act::Sell(1)).unwrap();
        sea.draft(7, Act::Done).unwrap();
        assert_eq!(sea.players[&7].gems, 3);
        sea.tick += MOLT;
        sea.molts();
        let c = sea.all.iter().find(|c| c.owner == 7).unwrap();
        assert!(c.cells.len() == had - 3 && c.cells.iter().all(|c| c.kind != Kind::Tail), "{} of {had}", c.cells.len());
        // The same again brings nothing: there is nothing left to sell.
        sea.draft(7, Act::Open(None)).unwrap();
        assert!(sea.draft(7, Act::Sell(1)).is_err());
    }

    #[test]
    fn what_the_bars_say_is_what_the_built_body_does() {
        let mut sea = sea(8);
        sea.draft(7, Act::Open(None)).unwrap();
        for kind in [Kind::Tail, Kind::Belly, Kind::Eye] {
            sea.draft(7, Act::Add(kind)).unwrap();
        }
        let genes = sea.players[&7].draft.as_ref().unwrap().genes.clone();
        let can = shown(&genes).2;
        sea.all[0].food = 9.0;
        sea.players.get_mut(&7).unwrap().gems = 9;
        sea.draft(7, Act::Done).unwrap();
        (0..MOLT).for_each(|_| sea.step());
        sea.all[0].raised(MOST);
        let c = sea.all.iter().find(|c| c.owner == 7).unwrap();
        assert_eq!(format!("{can:?}"), format!("{:?}", c.able));
    }

    #[test]
    fn a_running_life_pays_and_waits_and_the_old_body_is_kept() {
        let mut sea = sea(6);
        sea.draft(7, Act::Open(None)).unwrap();
        sea.draft(7, Act::Add(Kind::Tail)).unwrap();
        assert!(sea.draft(7, Act::Done).is_err(), "it is paid for in DNA");
        sea.players.get_mut(&7).unwrap().gems = 9;
        sea.all[0].food = 0.0;
        assert!(sea.draft(7, Act::Done).is_err(), "and in food");
        sea.all[0].food = 9.0;
        sea.all[0].sore = 5;
        assert!(sea.draft(7, Act::Done).is_err(), "it is no way out of a bite");
        sea.all[0].sore = 0;
        let toll = sea.all[0].need() * 0.25;
        sea.draft(7, Act::Done).unwrap();
        assert!((sea.all[0].food - 9.0 + toll).abs() < 1e-4 && sea.all[0].safe == 0 && sea.players[&7].gems == 8);
        let (id, parts) = (sea.all[0].id, sea.all[0].genes.parts.len());
        sea.tick += MOLT - 1;
        sea.molts();
        assert_eq!(sea.find(id).unwrap().genes.parts.len(), parts, "not before its time");
        sea.tick += 1;
        sea.molts();
        let c = sea.find(id).unwrap();
        assert!(c.genes.parts.len() == parts + 1 && c.cells.len() == 1, "and no cell for nothing");
        assert_eq!(sea.players[&7].past.last().unwrap().genes.parts.len(), parts);
    }

    #[test]
    fn a_beginner_earns_the_first_organ_by_the_fourth_stage_and_no_stage_pays_twice() {
        let mut sea = sea(1);
        sea.players.get_mut(&7).unwrap().life.top = 1;
        let feed = |sea: &mut Sea| {
            sea.players.get_mut(&7).unwrap().eaten = 1e4;
            sea.step();
        };
        (0..4).for_each(|_| feed(&mut sea));
        let p = &sea.players[&7];
        assert!(p.rung == 5 && p.gems >= price(Kind::Gas), "{} at {}", p.gems, p.rung);
        let had = p.gems;
        sea.players.get_mut(&7).unwrap().rung = 4;
        feed(&mut sea);
        assert_eq!((sea.players[&7].rung, sea.players[&7].gems), (5, had));
    }

    #[test]
    fn a_new_life_grows_into_its_plan() {
        let mut sea = sea(9);
        for r in 1..=9 {
            rise::adorn(&mut sea.all[0].genes, r, &mut Luck(2));
        }
        sea.draft(7, Act::Open(Some(Calling::Speed))).unwrap();
        let d = sea.players[&7].draft.clone().unwrap();
        assert!(d.genes.parts.iter().all(|p| !matches!(p.kind, Kind::Shell | Kind::Jaw)) && d.genes.ways[2] == 0.0, "gifts of the last life stay in it");
        while sea.draft(7, Act::Add(Kind::Tail)).is_ok() {}
        let plan = sea.players[&7].draft.as_ref().unwrap().genes.clone();
        assert!(whole(&plan) + 1 >= rise::of(9).cells);
        sea.draft(7, Act::Done).unwrap();
        let p = &sea.players[&7];
        assert!(p.rung == 1 && p.calling == Calling::Speed && p.past.len() == 1 && p.draft.is_none());
        let id = p.creature;
        assert!(sea.find(id).unwrap().cells.is_empty(), "a strand yet");
        for want in [1, 4, 8] {
            sea.players.get_mut(&7).unwrap().rung = 9;
            for _ in 0..300 {
                sea.all.retain(|c| c.owner == 7);
                if let Some(c) = sea.all.iter_mut().find(|c| c.id == id).filter(|c| c.cells.len() < want) {
                    c.food = 99.0;
                }
                sea.step();
            }
            let c = sea.find(id).unwrap();
            assert!(c.cells.len() >= want, "{} of {want}", c.cells.len());
            assert_eq!(format!("{:?}", c.cells), format!("{:?}", build(&plan, c.cells.len())));
        }
    }
}
