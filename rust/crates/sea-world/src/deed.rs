//! A deed is what a living card does, said as data: one to three plain acts, each with whom or where and how much,
//! made from what is happening in the water just now. The whole of it is written into the order, so what is paid for
//! is what was shown. `able_to` says whether it can be done; the same is asked when a card is made, before its
//! invoice, before its payment, and when it is carried out.

use crate::body::{Edit, Kind};
use crate::power::{Done, Refused};
use crate::sea::{Creature, SECOND, Sea};
use crate::space::{V, v};
use serde::{Deserialize, Serialize};

/// The most acts in one deed, and how many times over it may be bought.
const ACTS: usize = 3;
pub const STRENGTHS: [u8; 3] = [1, 2, 5];
/// How long after a card's time an invoice for it may still be paid.
const PAYING: u32 = 150 * SECOND;
/// The least and the most of one stake in a dispute.
pub const STAKES: (u32, u32) = (5, 2500);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Verb {
    /// Blinds a creature and has it lose whom it was after, for seconds.
    #[default]
    Blind,
    /// Slows a creature, for seconds.
    Glue,
    /// Nobody bites a creature, for seconds.
    Guard,
    /// The asker's own bites three times as hard, for seconds.
    Fury,
    /// So many crumbs about a place; about the asker, wherever they are by then, when no place is said.
    Feast,
    /// So many young of a species, from one who lives or from memory.
    Brood,
    /// So many of a hundred of a species fall ill.
    Sicken,
    /// So many of the wild grow an organ.
    Grant,
    /// So many hunters of the past come back.
    Wake,
    /// The wild hunt nobody, for seconds.
    Lull,
    /// So many of a hundred crumbs are gone.
    Drain,
    /// The disaster on its way is so many percent softer, or harder.
    Soften,
    Stoke,
}

impl Verb {
    /// The most of it at once, and how much of it is worth five stars.
    const fn bounds(self) -> (u16, u16) {
        match self {
            Self::Blind => (180, 5),
            Self::Glue => (150, 4),
            Self::Guard => (600, 14),
            Self::Fury => (360, 10),
            // The sea has no room for many more crumbs than it holds.
            Self::Feast => (900, 32),
            Self::Brood => (60, 1),
            Self::Sicken => (100, 6),
            Self::Grant => (90, 2),
            Self::Wake => (25, 1),
            Self::Lull => (300, 6),
            Self::Drain => (80, 5),
            Self::Soften | Self::Stoke => (60, 3),
        }
    }

    /// The most a card may do of it, so that the strongest that is sold is not beyond the bounds.
    pub(crate) const fn most(self) -> u16 {
        self.bounds().0 / 5
    }

    /// What so much of it costs, by fives.
    #[must_use]
    pub fn price(self, much: u16) -> u32 {
        u32::from(much).div_ceil(u32::from(self.bounds().1)) * 5
    }

    /// It is done to one creature, and that one must be there.
    const fn to_one(self) -> bool {
        matches!(self, Self::Blind | Self::Glue | Self::Guard)
    }

    /// What it will do, `%` standing for how much.
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::Blind => "Чернила в глаза: не видит и не гонится, секунд: %",
            Self::Glue => "Вязнет и еле ползёт, секунд: %",
            Self::Guard => "Никто не укусит, секунд: %",
            Self::Fury => "Ты кусаешь втрое сильнее, секунд: %",
            Self::Feast => "Крошек посыплется: %",
            Self::Brood => "Родится новых: %",
            Self::Sicken => "Заболеет из каждой сотни: %",
            Self::Grant => "Диких, у кого он вырастет: %",
            Self::Wake => "Хищников вернётся: %",
            Self::Lull => "Дикие ни за кем не гонятся, секунд: %",
            Self::Soften => "Беда станет слабее, на сколько из сотни: %",
            Self::Stoke => "Беда станет злее, на сколько из сотни: %",
            Self::Drain => "Пропадёт крошек из каждой сотни: %",
        }
    }
}

/// One act: which of `one`, `species`, `organ` and `place` it minds is the verb's to say.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Atom {
    pub verb: Verb,
    pub much: u16,
    /// A creature by its number, and its line: a number is given anew once its bearer is dead.
    pub one: u16,
    pub line: u32,
    pub species: u16,
    pub organ: Kind,
    pub place: [i16; 3],
}

impl Atom {
    #[must_use]
    pub fn of(verb: Verb, much: u16) -> Self {
        Self { verb, much, ..Self::default() }
    }
    #[must_use]
    pub const fn to(self, c: &Creature) -> Self {
        Self { one: c.id, line: c.line, ..self }
    }
    #[must_use]
    pub fn at(self, at: V) -> Self {
        Self { place: [at.x, at.y, at.z].map(|x| x as i16), ..self }
    }
    #[must_use]
    pub const fn about(self, species: u16) -> Self {
        Self { species, ..self }
    }
    /// As much as so many times over makes, never more than there may be of it.
    #[must_use]
    pub fn times(self, strength: u8) -> u16 {
        self.much.saturating_mul(u16::from(strength)).min(self.verb.bounds().0)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Deed {
    /// The card it was.
    pub id: String,
    /// Who asked for it.
    pub who: i64,
    pub acts: Vec<Atom>,
    pub strength: u8,
    /// In stars, of strength one.
    pub price: u32,
    /// For the asker's own sake, and not for the water's.
    pub own: bool,
    pub name: String,
    /// Why there is such a card, with the names of those concerned.
    pub reason: String,
    /// The step its card's time is up.
    pub until: u32,
    /// A stake in a dispute: which, and on which of its two sides. It has no acts of its own then.
    pub side: Option<(u32, u8)>,
}

impl Deed {
    #[must_use]
    pub fn stars(&self) -> u32 {
        self.price * u32::from(self.strength)
    }

    /// What it will do, in words, of the strength it has.
    #[must_use]
    pub fn note(&self) -> String {
        self.acts.iter().map(|a| a.verb.words().replace('%', &a.times(self.strength).to_string())).collect::<Vec<_>>().join(". ")
    }

    /// Whether it is within bounds, whoever wrote it.
    fn sound(&self) -> bool {
        match self.side {
            Some((_, side)) => side < 2 && self.acts.is_empty() && self.strength == 1 && (STAKES.0..=STAKES.1).contains(&self.price),
            None => STRENGTHS.contains(&self.strength) && (1..=ACTS).contains(&self.acts.len()) && (5..=1000).contains(&self.price) && self.acts.iter().all(|a| a.much > 0 && u32::from(a.much) * u32::from(self.strength) <= u32::from(a.verb.bounds().0)),
        }
    }
}

impl Sea {
    /// Whether a deed could be done just now.
    ///
    /// # Errors
    /// When not, and why.
    pub fn able_to(&self, deed: &Deed) -> Result<(), Refused> {
        if !deed.sound() {
            return Err(Refused::Gone);
        }
        if let Some((id, _)) = deed.side {
            return if self.deck.dispute.as_ref().is_some_and(|d| d.id == id) { Ok(()) } else { Err(Refused::Gone) };
        }
        let me = self.players.get(&deed.who).and_then(|p| self.find(p.creature));
        for act in &deed.acts {
            match act.verb {
                verb if verb.to_one() => {
                    let one = self.all.iter().find(|c| c.id == act.one && c.line == act.line).ok_or(Refused::Gone)?;
                    if verb == Verb::Guard && one.owner != deed.who {
                        return Err(Refused::Gone);
                    }
                }
                Verb::Soften | Verb::Stoke if self.fate.coming.is_none() => return Err(Refused::Gone),
                Verb::Fury if me.is_none_or(|c| c.cells.is_empty()) => return Err(Refused::Nobody),
                Verb::Brood if self.tree.get(act.species).is_none() => return Err(Refused::Gone),
                Verb::Sicken if !self.all.iter().any(|c| c.species == act.species && c.owner == 0 && act.species > 0) => return Err(Refused::Gone),
                _ => {}
            }
        }
        Ok(())
    }

    /// Whether a card may be paid for now: it can be done, and its time was not up long ago. A payment let through is
    /// carried out if it can be, however late it comes.
    ///
    /// # Errors
    /// When not, and why.
    pub fn payable(&self, deed: &Deed) -> Result<(), Refused> {
        self.able_to(deed)?;
        let long = if deed.side.is_some() { 0 } else { PAYING };
        if self.tick > deed.until + long { Err(Refused::Gone) } else { Ok(()) }
    }

    /// Does it, for `by`, and tells everybody.
    ///
    /// # Errors
    /// When it cannot be done, and why; nothing has happened then.
    pub fn carry(&mut self, deed: &Deed, by: &str) -> Result<Done, Refused> {
        self.able_to(deed)?;
        if let Some((_, side)) = deed.side {
            self.deck.stake(usize::from(side), deed.price, by);
            let text = format!("{by}: {} ★ за «{}»", deed.price, deed.name);
            self.tell(text.clone());
            return Ok(Done { text });
        }
        for act in &deed.acts {
            // One it is done to who is somebody else's hears whose will it was.
            let owner = if act.verb.to_one() { self.all.iter().find(|c| c.id == act.one).map_or(0, |c| c.owner) } else { 0 };
            if owner != deed.who
                && let Some(p) = self.players.get_mut(&owner)
            {
                p.note(format!("{by}: {}", deed.name));
            }
            self.act(act, act.times(deed.strength), deed.who);
        }
        let text = format!("{by}: {}", deed.name);
        if deed.own { self.tell(text.clone()) } else { self.marvel(text.clone()) }
        self.sold(deed, by);
        Ok(Done { text })
    }

    /// One act, so much of it.
    pub(crate) fn act(&mut self, act: &Atom, much: u16, who: i64) {
        let steps = much.saturating_mul(SECOND as u16);
        let mut luck = self.luck;
        match act.verb {
            Verb::Blind | Verb::Glue | Verb::Guard => {
                if let Some(c) = self.all.iter_mut().find(|c| c.id == act.one && c.line == act.line) {
                    match act.verb {
                        Verb::Blind => (c.blind, c.rest, c.prey, c.stalk, c.chase) = (c.blind.max(steps), c.rest.max(steps), 0, 0, 0),
                        Verb::Glue => c.glue = c.glue.max(steps),
                        _ => c.safe = c.safe.max(steps),
                    }
                }
            }
            Verb::Fury => {
                let id = self.players.get(&who).map_or(0, |p| p.creature);
                if let Some(c) = self.all.iter_mut().find(|c| c.id == id) {
                    c.fury = c.fury.max(steps);
                }
            }
            Verb::Feast => {
                let [x, y, z] = act.place.map(f32::from);
                let me = self.players.get(&who).filter(|_| act.place == [0; 3]).and_then(|p| self.all.iter().find(|c| c.id == p.creature)).map(|c| c.go.at + c.go.turn.z * 5.0);
                let about = me.unwrap_or_else(|| v(x, y, z));
                // The more there is of it the wider it lies.
                let wide = f32::from(much).cbrt().mul_add(2.2, 3.0);
                for _ in 0..much {
                    let at = about + luck.way() * (luck.part().sqrt() * wide);
                    self.crumb(at, 1.0);
                }
            }
            Verb::Brood => {
                let alive: Vec<&Creature> = self.all.iter().filter(|c| c.species == act.species && c.owner == 0).collect();
                let genes = if alive.is_empty() { self.tree.get(act.species).map(|s| s.first.clone()) } else { Some(alive[luck.below(alive.len())].genes.clone()) };
                if let Some(genes) = genes {
                    self.luck = luck;
                    for _ in 0..much {
                        self.room();
                        let (born, _) = genes.copied(&mut luck);
                        self.let_in_of(born, act.species);
                    }
                }
            }
            Verb::Sicken => {
                for c in self.all.iter_mut().filter(|c| c.species == act.species && c.owner == 0) {
                    if luck.below(100) < usize::from(much) {
                        (c.poison, c.bitten) = (c.poison.max(14 * SECOND as u16), 0);
                    }
                }
            }
            Verb::Grant => {
                let have = |c: &Creature| c.genes.parts.iter().any(|p| p.kind == act.organ);
                let bare: Vec<usize> = self.all.iter().enumerate().filter(|(_, c)| c.owner == 0 && !c.guest && !have(c)).map(|(n, _)| n).collect();
                let most = self.bay().cells;
                for k in 0..usize::from(much).min(bare.len()) {
                    // Spread evenly over all who lack it.
                    let c = &mut self.all[bare[k * bare.len() / usize::from(much).min(bare.len())]];
                    c.genes.edit(Edit::Add(act.organ, act.organ.best()), &mut luck);
                    let grown = c.cells.len().max(4) + 2;
                    c.raised(grown.min(most));
                }
            }
            Verb::Wake => {
                self.luck = luck;
                for _ in 0..much {
                    self.room();
                    self.rescue(true);
                }
            }
            Verb::Lull => {
                for c in self.all.iter_mut().filter(|c| c.owner == 0 && !c.guest) {
                    (c.rest, c.prey, c.stalk, c.chase) = (c.rest.max(steps), 0, 0, 0);
                }
            }
            Verb::Soften => self.harden(-f32::from(much)),
            Verb::Stoke => self.harden(f32::from(much)),
            Verb::Drain => {
                for n in 0..self.crumbs.len() {
                    if self.crumbs[n].is_some() && luck.below(100) < usize::from(much) {
                        self.crumbs[n] = None;
                        self.gone.push((n as u16, 0));
                    }
                }
            }
        }
        // What was done above may have used luck too: both go on.
        self.luck.0 = self.luck.0.wrapping_add(luck.0);
    }
}
