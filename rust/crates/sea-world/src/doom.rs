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
    /// The species there is most of, for the plague.
    pub species: u16,
    /// The unfitness from which it is hard.
    pub line: f32,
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
        [0.0016 + 0.048 * (top - 0.2).max(0.0), 0.0018 + 0.02 * self.air.mean().min(0.5), 0.002 + 0.01 * green, 0.0028 + 2.0 * hot, 0.004]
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
        self.fate.coming = Some(Coming { doom, from, till: from + LASTS, hard: luck.between(0.8, 1.15), species, line: 0.0, had: 0 });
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

    /// How unfit a body is for a disaster where it is: 0 is safe, and 1 has nothing against it.
    fn unfit(&self, doom: Doom, species: u16, c: &Creature) -> f32 {
        let count = |kind: Kind| c.cells.iter().filter(|cell| cell.kind == kind).count() as f32;
        let (ways, many) = (c.genes.ways, c.cells.len() as f32);
        match doom {
            Doom::Plague => if c.species == species { 1.0 } else if self.tree.get(species).is_some_and(|s| s.form == c.form) { 0.4 } else { 0.0 },
            Doom::Sour => (1.0 - 1.3 * ways[2]).max(0.0) / (1.0 + 0.5 * count(Kind::Shell) + 0.03 * many),
            Doom::Ice => ((0.6 + 0.8 * ways[1]) * (1.0 - heat(c.go.at, &vents(self.level))) * 12.0 / (4.0 + many) / (1.0 + 0.4 * count(Kind::Belly))).min(1.5),
            Doom::Boil => (1.0 - 1.5 * c.go.at.y / self.bay().deep).max(0.0) * (1.0 - ways[3]),
            Doom::Hunger => many / (many + 8.0) * (1.0 - 1.3 * ways[1]).max(0.0) * if c.able.bite > 0.0 { 0.4 } else { 1.0 },
        }
    }

    /// How hard it is on a body: 1 is death to most by its end. Whoever is less fit for it than half of the water
    /// bears nearly all of it, and the rest next to nothing; made worse by people it reaches further, up to everybody.
    fn harm(&self, what: &Coming, c: &Creature) -> f32 {
        let unfit = self.unfit(what.doom, what.species, c);
        let steep = ((unfit - what.line) / (0.12 * what.line + 0.02) + 0.5).clamp(0.0, 1.0);
        1.7 * what.hard * steep + 0.12 * what.hard.powi(4) * (1.0 - steep)
    }

    /// The unfitness from which a disaster is hard: that of the middle of the water, lower the harder it is, and never
    /// so low that those who are truly fit are taken for the lack of others.
    fn line(&self, what: &Coming) -> f32 {
        let mut all: Vec<f32> = self.all.iter().filter(|c| c.owner == 0 && !c.guest && !c.cells.is_empty()).map(|c| self.unfit(what.doom, what.species, c)).collect();
        if all.is_empty() || what.doom == Doom::Plague {
            return 0.55;
        }
        all.sort_unstable_by(f32::total_cmp);
        let reach = (0.55 * what.hard.powf(1.5)).min(1.0);
        all[((all.len() - 1) as f32 * (1.0 - reach)) as usize].max(0.2)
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
            // The plague falls on whoever is the most numerous as it begins, and not on who was when it was told of.
            let mut many: Vec<(u16, u16)> = Vec::new();
            for c in self.all.iter().filter(|c| c.owner == 0 && c.species > 0) {
                match many.iter_mut().find(|m| m.1 == c.species) {
                    Some(m) => m.0 += 1,
                    None => many.push((1, c.species)),
                }
            }
            now.species = many.into_iter().max().map_or(now.species, |m| m.1);
            now.line = self.line(&now);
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
            let much = self.harm(&now, c) * fate * part;
            let c = &mut self.all[n];
            // Those who are led have their own hunger, and it is not this one.
            if much > 0.0 && (now.doom != Doom::Hunger || c.owner == 0) {
                // No wound heals while it lasts.
                c.sore = c.sore.max(9);
                if c.owner == 0 {
                    c.bitten = 0;
                    c.hp -= c.able.life * much;
                    // It lives on what it had laid by: whoever came through hardly has none left for young, and the
                    // room there is now goes to those it passed over.
                    c.food = 3.0f32.mul_add(-c.need() * much, c.food).max(0.0);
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
