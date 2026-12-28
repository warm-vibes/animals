//! Lives: the way one is begun, what it has come to when it ends, and what it pays. A short one pays best by the
//! minute, so that to begin again is never a loss; all that end are written down with the form of their body, so that
//! what does well can be found by trying.

use crate::body::{Edit, Genes, Kind, Place};
use crate::form::Form;
use crate::rise;
use crate::sea::{SECOND, Sea};
use crate::space::Luck;
use serde::{Deserialize, Serialize};

/// The way of a life: its first organs, and what it is offered more often than anything else.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Calling {
    #[default]
    None,
    Hunter,
    Grazer,
    Armour,
    Speed,
    Light,
}

impl Calling {
    pub const ALL: [Self; 5] = [Self::Hunter, Self::Grazer, Self::Armour, Self::Speed, Self::Light];

    #[must_use]
    pub const fn id(self) -> &'static str {
        ["none", "hunter", "grazer", "armour", "speed", "light"][self as usize]
    }

    /// Its name, and what it is like.
    #[must_use]
    pub const fn words(self) -> (&'static str, &'static str) {
        match self {
            Self::None => ("Сам по себе", "Как сложится"),
            Self::Hunter => ("Хищник", "Пасть сразу, кусаешь со второй ступени"),
            Self::Grazer => ("Пастух", "Крошки сытнее, больше детёнышей"),
            Self::Armour => ("Броня", "Панцирь и шипы: укуси меня"),
            Self::Speed => ("Скорость", "Хвост и плавники: не догонишь"),
            Self::Light => ("Свет", "Зелёная клетка кормит у поверхности"),
        }
    }

    /// What fits it, the first of them first of all.
    #[must_use]
    pub const fn organs(self) -> &'static [Kind] {
        match self {
            Self::None => &[],
            Self::Hunter => &[Kind::Jaw, Kind::Tail, Kind::Eye, Kind::Gland, Kind::Fin],
            Self::Grazer => &[Kind::Belly, Kind::Tail, Kind::Bud, Kind::Light, Kind::Fin],
            Self::Armour => &[Kind::Shell, Kind::Spike, Kind::Belly, Kind::Gland, Kind::Tail],
            Self::Speed => &[Kind::Tail, Kind::Fin, Kind::Eye, Kind::Bud, Kind::Belly],
            Self::Light => &[Kind::Belly, Kind::Light, Kind::Gas, Kind::Tail, Kind::Eye],
        }
    }

    /// The genes a life of it begins with.
    #[must_use]
    pub fn begin(self, luck: &mut Luck) -> Genes {
        let mut genes = Genes::first(luck);
        for kind in self.organs().iter().take(2) {
            let place = if *kind == Kind::Jaw { Place::Front } else { kind.best() };
            genes.edit(Edit::Add(*kind, place), luck);
        }
        if self == Self::Light {
            genes.ways[1] = 0.6;
        }
        genes
    }
}

/// A life as it goes: everything since its strand.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Life {
    /// Steps played, crumbs and prey eaten, bites given.
    pub played: u32,
    pub eaten: f32,
    pub kills: u32,
    pub bitten: u32,
    pub top: u8,
    /// The highest rung whose deed has been paid for.
    pub deeds: u8,
}

/// The DNA a new stage gives, and a deed done.
pub const STAGE: u32 = 2;
pub const DEED: u32 = 2;

/// And the `n`th prey of a life: less after the first ten, and in the end nothing, so that nobody is fed for it.
#[must_use]
pub const fn prey(n: u32) -> u32 {
    match n {
        0..=10 => 3,
        11..=40 => 1,
        _ => 0,
    }
}

impl Life {
    /// The DNA it pays when it ends: twelve for the first three minutes and a trickle after. Rungs, deeds and prey were
    /// paid for as they came.
    #[must_use]
    pub fn pays(&self) -> u32 {
        let seconds = self.played / SECOND;
        let time = seconds.min(180) / 15 + seconds.saturating_sub(180) / 120;
        // Whoever only lies still is paid for no time.
        if self.eaten < 5.0 { 0 } else { time }
    }
}

/// A finished life, written down.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Done {
    pub who: i64,
    pub name: String,
    pub form: Form,
    pub calling: Calling,
    pub genes: Genes,
    pub cells: u8,
    pub rung: u8,
    pub seconds: u32,
    pub eaten: u32,
    pub kills: u32,
    pub bitten: u32,
    /// The step of the sea it ended at.
    pub at: u32,
}

/// The most lives kept.
const KEPT: usize = 4000;

impl Sea {
    /// Ends a player's life with its result, and begins another by the way they choose. What they were, and its
    /// young, stay in the water and are nobody's.
    pub fn fresh(&mut self, who: i64, calling: Calling) {
        self.begin(who, calling, None);
    }

    /// The same, for a body planned beforehand if there is one.
    pub(crate) fn begin(&mut self, who: i64, calling: Calling, plan: Option<Genes>) {
        let Some(player) = self.players.get(&who) else { return };
        let (id, life, name, old, rung) = (player.creature, player.life, player.name.clone(), player.calling, player.rung);
        let pays = life.pays();
        if let Some(c) = self.find(id).filter(|c| !c.cells.is_empty()) {
            let done = Done { who, name, form: c.form, calling: old, genes: c.genes.clone(), cells: c.cells.len() as u8, rung, seconds: life.played / SECOND, eaten: life.eaten as u32, kills: life.kills, bitten: life.bitten, at: self.tick };
            self.done.push(done);
            if self.done.len() > KEPT {
                self.done.remove(0);
            }
        }
        for c in self.all.iter_mut().filter(|c| c.owner == who) {
            (c.owner, c.rung, c.big) = (0, 0, 1.0);
            c.name.clear();
            c.rev = c.rev.wrapping_add(1);
        }
        let tick = self.tick;
        if let Some(p) = self.players.get_mut(&who) {
            p.gems += pays;
            (p.calling, p.plan, p.draft, p.molt) = (calling, plan, None, None);
            p.life = Life::default();
            (p.rung, p.eaten, p.record, p.line, p.deed, p.grown) = (1, 0.0, 0, 0, 0, 0);
            p.fallen = None;
            p.past.clear();
            p.mutants.clear();
            p.reached.clear();
            p.steered = tick;
            if pays > 0 {
                p.note(format!("Жизнь окончена: +{pays} ДНК. Новая: {}", calling.words().0.to_lowercase()));
            }
        }
        self.room();
        self.strand(who);
    }

    /// Whom a player's creature could eat now, and who could eat it, of those near.
    #[must_use]
    pub fn sides(&self, c: &crate::sea::Creature) -> (Vec<u16>, Vec<u16>) {
        let (mut food, mut fear) = (Vec::new(), Vec::new());
        let bites = c.fanged || c.rung >= rise::BITE;
        for k in self.all.iter().filter(|k| k.id != c.id && !k.cells.is_empty() && k.line != c.line && k.go.at.far(c.go.at) < 45.0) {
            let (own, its) = (c.cells.len() as f32 * c.big, k.cells.len() as f32 * k.big);
            if bites && its <= own * 1.3 && k.able.thorn * 5.0 <= c.able.life && k.safe == 0 && k.tender == 0 && !(k.rung > 0 && k.rung < rise::HUNTED) {
                food.push(k.id);
            } else if self.may_eat(k, c) {
                fear.push(k.id);
            }
        }
        (food, fear)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_life_pays_best_by_the_minute_and_an_idle_one_nothing() {
        let of = |minutes: u32, top| Life { played: minutes * 60 * SECOND, eaten: 50.0, kills: 0, bitten: 0, top, deeds: 0 };
        let each = |minutes, top| of(minutes, top).pays() as f32 / minutes as f32;
        assert!(each(3, 5) > each(10, 8) && each(10, 8) > each(60, 12), "{} {} {}", each(3, 5), each(10, 8), each(60, 12));
        assert_eq!(Life { eaten: 0.0, ..of(30, 1) }.pays(), 0);
    }
}
