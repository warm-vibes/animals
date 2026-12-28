//! Disasters. Each hits some ways of living harder than others, so that a body decides who is left; none of them asks
//! who is the strongest just now but the plague, which asks who is the most numerous. When one comes is chance, and
//! the chance follows from the water itself and is shown to everybody: much oxygen brings the souring, much green the
//! ice, a crowded line the plague. It is told of a minute and a half before, with what will live through it, and
//! people may soften it or make it worse. A creature somebody leads is hurt by it and never killed.

use crate::body::Kind;
use crate::chem::{heat, vents};
use crate::sea::{Creature, SECOND, Sea};
use crate::space::Luck;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// From the word of it to its beginning, how long it goes on, and the least from its end to the word of the next.
const AHEAD: u32 = 90 * SECOND;
const LASTS: u32 = 60 * SECOND;
const REST: u32 = 1800 * SECOND;
/// With so small a part of its creatures left the water has died; it lies still for so long before life comes back.
const DEAD: usize = 12;
const STILL: u32 = 45 * SECOND;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Doom {
    #[default]
    Plague,
    Sour,
    Ice,
    Boil,
    Hunger,
}

impl Doom {
    pub const ALL: [Self; 5] = [Self::Plague, Self::Sour, Self::Ice, Self::Boil, Self::Hunger];

    #[must_use]
    pub const fn id(self) -> &'static str {
        ["plague", "sour", "ice", "boil", "hunger"][self as usize]
    }

    /// What it is called, and who will live through it.
    #[must_use]
    pub const fn words(self) -> (&'static str, &'static str) {
        match self {
            Self::Plague => ("Мор", "Бьёт самый многочисленный вид и похожих на него. Редкие уцелеют"),
            Self::Sour => ("Окисление", "Жжёт всех, кто не дышит. Спасут дыхание, панцирь и крупное тело"),
            Self::Ice => ("Ледяная ночь", "Бьёт зелёных и мелких. Спасут живот, много клеток и тёплое жерло"),
            Self::Boil => ("Жар жерл", "Кипит вода у дна. Уцелеет, кто плавает высоко или живёт у жерл"),
            Self::Hunger => ("Голод", "Крошек не будет. Уцелеют мелкие, зелёные и те, кто охотится"),
        }
    }
}

/// One that has been told of, or goes on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Coming {
    pub doom: Doom,
    pub from: u32,
    pub till: u32,
    /// How hard it is: with 1 most of those it is hardest on die.
    pub hard: f32,
    /// The species there was most of when it was told of, for the plague.
    pub species: u16,
    /// How many wild there were as it began.
    pub had: u16,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Fate {
    pub coming: Option<Coming>,
    /// The end of the last, and until when dead water lies still, 0 when it lives.
    pub last: u32,
    pub still: u32,
    /// How many there have been, and how often the water died.
    pub count: u32,
    pub deaths: u32,
}

impl Sea {
    /// How likely each is to be told of in the next minute, in quiet water.
    fn threats(&self) -> [f32; 5] {
        let wild: Vec<&Creature> = self.all.iter().filter(|c| c.owner == 0 && !c.guest).collect();
        let all = wild.len().max(1) as f32;
        let top = self.tree.species.iter().map(|s| f32::from(s.now)).fold(0.0, f32::max) / all;
        let green = wild.iter().filter(|c| c.genes.ways[1] > 0.25).count() as f32 / all;
        let hot = f32::from(self.level) * 0.0005;
        [0.0008 + 0.024 * (top - 0.2).max(0.0), 0.0009 + 0.01 * self.air.mean().min(0.5), 0.001 + 0.005 * green, 0.0014 + hot, 0.002]
    }

    /// The chance of each to come within the next hour, in percent, as the water is now.
    #[must_use]
    pub fn calendar(&self) -> [u32; 5] {
        let calm = (self.fate.last + REST).saturating_sub(self.tick) / (60 * SECOND);
        let minutes = if self.fate.last == 0 || calm == 0 { 60 } else { 60 - calm.min(60) };
        self.threats().map(|p| ((1.0 - (1.0 - p).powf(minutes as f32)) * 100.0).round() as u32)
    }

    /// Tells everybody of a disaster to come, and lets them quarrel over it.
    pub fn doom(&mut self, doom: Doom) {
        let mut luck = Luck(u64::from(self.tick) ^ 0xd00d);
        let species = self.tree.species.iter().max_by_key(|s| s.now).map_or(0, |s| s.id);
        let from = self.tick + AHEAD;
        self.fate.coming = Some(Coming { doom, from, till: from + LASTS, hard: luck.between(0.75, 1.15), species, had: 0 });
        self.fate.count += 1;
        let (name, who) = doom.words();
        self.marvel(format!("{name}: через полторы минуты. {who}"));
        self.quarrel_over(name, from);
    }

    /// Makes what is coming, or goes on, so many percent harder or softer.
    pub(crate) fn harden(&mut self, percent: f32) {
        if let Some(c) = &mut self.fate.coming {
            c.hard = (c.hard * (1.0 + percent / 100.0)).clamp(0.2, 2.2);
        }
    }

    /// Whether nobody comes in from the water's memory just now.
    pub(crate) fn hushed(&self) -> bool {
        self.fate.still > self.tick || self.struck()
    }

    /// Whether a disaster goes on.
    #[must_use]
    pub fn struck(&self) -> bool {
        self.fate.coming.is_some_and(|c| self.tick >= c.from)
    }

    /// How hard a disaster is on a body where it is: 1 is death to most, by the end of it.
    fn harm(&self, what: &Coming, c: &Creature) -> f32 {
        let count = |kind: Kind| c.cells.iter().filter(|cell| cell.kind == kind).count() as f32;
        let (ways, many) = (c.genes.ways, c.cells.len() as f32);
        match what.doom {
            Doom::Plague => if c.species == what.species { 1.6 } else if self.tree.get(what.species).is_some_and(|s| s.form == c.form) { 0.6 } else { 0.1 },
            Doom::Sour => 2.2 * (1.0 - 1.3 * ways[2]).max(0.0) / (1.0 + 0.5 * count(Kind::Shell) + 0.045 * many),
            Doom::Ice => {
                let warm = heat(c.go.at, &vents(self.level));
                ((0.7 + 1.5 * ways[1]) * (1.0 - warm) * 9.0 / (4.0 + many) / (1.0 + 0.4 * count(Kind::Belly))).min(1.9)
            }
            Doom::Boil => 2.0 * (1.0 - 1.5 * c.go.at.y / self.bay().deep).max(0.0) * (1.0 - ways[3]),
            // What it takes besides is taken as food: see below.
            Doom::Hunger => 0.0,
        }
    }

    /// Asked once a second: chance, and what goes on.
    pub(crate) fn fates(&mut self) {
        let tick = self.tick;
        let wild = self.all.iter().filter(|c| c.owner == 0 && !c.guest).count();
        let Some(mut now) = self.fate.coming else {
            if self.laws.doom && tick.is_multiple_of(60 * SECOND) && tick > 600 * SECOND && (self.fate.last == 0 || tick >= self.fate.last + REST) {
                let mut luck = self.luck;
                let struck = Doom::ALL.into_iter().zip(self.threats()).find(|(_, p)| luck.part() < *p);
                self.luck = luck;
                if let Some((doom, _)) = struck {
                    self.doom(doom);
                }
            }
            return;
        };
        if tick < now.from {
            return;
        }
        if now.had == 0 {
            now.had = wild as u16;
            self.fate.coming = Some(now);
            self.tell(format!("{}: началось", now.doom.words().0));
        }
        if tick >= now.till {
            self.after(&now, wild);
            return;
        }
        let mut luck = self.luck;
        let part = SECOND as f32 / LASTS as f32;
        if now.doom == Doom::Hunger {
            for n in 0..self.crumbs.len() {
                if self.crumbs[n].is_some() && luck.part() < 0.05 * now.hard {
                    self.crumbs[n] = None;
                    self.gone.push((n as u16, 0));
                }
            }
        }
        for n in 0..self.all.len() {
            let c = &self.all[n];
            if c.guest || c.cells.is_empty() || c.owner != 0 && c.rung < crate::rise::HUNTED {
                continue;
            }
            // Each has its own luck in it, the same from its beginning to its end.
            let fate = Luck(u64::from(c.id) << 32 | u64::from(now.from)).between(0.5, 1.4);
            let much = self.harm(&now, c) * now.hard * fate * part;
            let c = &mut self.all[n];
            if now.doom == Doom::Hunger && c.owner == 0 {
                c.food -= c.need() * 1.5 * now.hard * part;
                if c.food <= 0.0 {
                    c.hp -= c.able.life * 1.6 * now.hard * fate * part;
                }
            }
            if much > 0.1 * part {
                // No wound heals while it lasts.
                c.sore = c.sore.max(9);
                if c.owner == 0 {
                    c.bitten = 0;
                    c.hp -= c.able.life * much;
                } else {
                    c.hp = (c.hp - c.able.life * much).max(c.hp.min(c.able.life * 0.35));
                }
            }
        }
        self.luck = luck;
    }

    /// What is left, told with the names of those who are not.
    fn after(&mut self, was: &Coming, wild: usize) {
        self.fate.coming = None;
        self.fate.last = self.tick;
        let name = was.doom.words().0;
        let of = |s: &crate::evolve::Species| self.blood(s.blood).map_or_else(|| s.name.clone(), |who| format!("{} (род {who})", s.name));
        // The census of the last ten seconds knows who there was, and the water who there is.
        let alive = |id: u16| self.all.iter().any(|c| c.owner == 0 && c.species == id);
        let mut lost: Vec<&crate::evolve::Species> = self.tree.species.iter().filter(|s| !alive(s.id) && (s.died == 0 || s.died + LASTS >= was.from) && s.most >= 4 && (s.died == 0 || s.died >= was.from)).collect();
        lost.sort_by_key(|s| std::cmp::Reverse(s.most));
        let names = lost.iter().take(3).map(|s| of(s)).collect::<Vec<_>>().join(", ");
        if wild * DEAD < self.bay().crowd {
            self.fate.still = self.tick + STILL;
            self.fate.deaths += 1;
            self.marvel(format!("Вода умерла: {name} не пощадило почти никого.{} Скоро проснутся те, кто спал в иле", if names.is_empty() { String::new() } else { format!(" Прощайте, {names}.") }));
        } else {
            self.marvel(format!("{name} позади: уцелели {wild} из {}.{}", was.had, if names.is_empty() { String::new() } else { format!(" Не стало: {names}") }));
        }
    }

    /// What everybody is shown of it: the one that comes or goes on, and the calendar.
    #[must_use]
    pub fn fate(&self) -> Value {
        let now = self.fate.coming.map(|c| {
            let ((name, who), on) = (c.doom.words(), self.tick >= c.from);
            json!({"id": c.doom.id(), "name": name, "who": who, "on": on, "left": if on { c.till } else { c.from }.saturating_sub(self.tick) / SECOND, "hard": (c.hard * 100.0) as u32})
        });
        let chances: Vec<Value> = Doom::ALL.into_iter().zip(self.calendar()).map(|(d, p)| json!([d.words().0, p, d.words().1])).collect();
        json!({"now": now, "hour": chances, "still": self.fate.still.saturating_sub(self.tick) / SECOND, "deaths": self.fate.deaths})
    }
}
