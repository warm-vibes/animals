//! Evolution and drama: marks that arise and spread into breeds, animals whose deeds make them legends, and the
//! scenes that come of how the living stand: a rut, a feud of packs, a great walk to grass, an orphan, a rescue,
//! the last of a kind and its return. Each is looked for once a second in the state of the world, never on a
//! timetable, and rests a while after it has been, so that no one of them fills the news or wears a kind out.

use crate::animal::{Animal, Cause, Doing, Genes};
use crate::lives::nothing;
use crate::{Event, World, SEASON, STUBBLE, TICKS, YEAR};
use island_core::{Kind, Land, Mark, Vec2};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// How seldom a new mark arises, one birth in so many, in the kinds' order: the more a kind bears, the seldomer
/// in it, so that a rare wolf is met about as often as a rare hare.
const NEW_MARK: [f32; 5] = [16.0, 8.0, 8.0, 40.0, 45.0];
/// How much likelier it is of a mother that ate of the mushrooms.
const CHARMED: f32 = 5.0;
/// Seconds after a new mark before another may arise.
const MARK_REST: f64 = 75.0;
/// So many alive with one mark, and it is a breed: of the grazers, and of the hunters, who are few.
const BREED: (u32, u32) = (12, 5);
/// While no more than this many of a kind bear its mark, each has a light under it.
const RARE: u32 = 6;
const LEGENDS_AT_MOST: usize = 6;
/// The bearers of one title that are numbered; the next is again the first. A golden world has no end, and a number
/// counted for months would be longer than the name.
const BEARERS: u32 = 20;
/// The winters that make a legend of a hare.
const HARE_WINTERS: u16 = 5;
const DUEL: f64 = 9.0;
/// A herd walks this far for grass at most, and at least.
const WALK: (f32, f32) = (700.0, 3400.0);

/// Where a drama has an animal go, and until when.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Led {
    pub to: Vec2,
    pub run: bool,
    pub until: f64,
}

/// What has happened to an animal. Every field is filled in when an older save has none.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tale {
    #[serde(skip_serializing_if = "nothing")]
    pub mother: u32,
    #[serde(skip_serializing_if = "nothing")]
    pub young: u16,
    #[serde(skip_serializing_if = "nothing")]
    pub kills: u16,
    /// Hunts it came out of alive, and until when one more is counted as the same hunt.
    #[serde(skip_serializing_if = "nothing")]
    pub escapes: u16,
    #[serde(skip_serializing_if = "nothing")]
    escaped_until: f64,
    /// Fights it won, and fawns it stood up for.
    #[serde(skip_serializing_if = "nothing")]
    pub wins: u16,
    #[serde(skip_serializing_if = "nothing")]
    pub saved: u16,
    /// Of the first few to bear its mark: it goes by a name of the mark.
    #[serde(skip_serializing_if = "nothing")]
    pub first: bool,
    /// A legend's title; empty for all the others.
    #[serde(skip_serializing_if = "nothing")]
    pub title: String,
    #[serde(skip_serializing_if = "nothing")]
    pub orphan: bool,
    /// The winner of a rut has the herd's young until then.
    #[serde(skip_serializing_if = "nothing")]
    pub champion_until: f64,
    /// Until when its name is written over it.
    #[serde(skip_serializing_if = "nothing")]
    pub(crate) noted_until: f64,
    #[serde(skip_serializing_if = "nothing")]
    pub led: Option<Led>,
    /// Bouts it came out of alive; and whom it has not forgotten: one that got away from it, or its mother's hunter.
    #[serde(skip_serializing_if = "nothing")]
    pub scars: u16,
    /// What it is called since it got away: its name and a byname.
    #[serde(skip_serializing_if = "nothing")]
    pub nick: String,
    #[serde(skip_serializing_if = "nothing")]
    pub grudge: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Breed {
    pub since: f64,
    /// It has come to be a third of its kind.
    pub rules: bool,
    /// Who of it died last, and whether a female: the last one when none is left.
    last: (String, bool),
}

/// Two that fight, until when, and whether for a feud of packs and not for a herd.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Duel {
    a: u32,
    b: u32,
    until: f64,
    feud: bool,
}

/// A herd on its way to grass.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Trek {
    herd: u32,
    leader: u32,
    to: Vec2,
    until: f64,
}

/// Until when each sort of drama rests.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Rests {
    mark: f64,
    legend: f64,
    orphan: f64,
    rut: f64,
    feud: f64,
    rescue: f64,
    trek: f64,
    /// Any drama that begins by itself: two never begin at once.
    any: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Saga {
    pub breeds: BTreeMap<(Kind, Mark), Breed>,
    /// For each title how many have borne it, and until when it is not given again.
    titles: BTreeMap<String, (u32, f64)>,
    /// Kinds whose last one has been told of.
    last: BTreeSet<Kind>,
    /// Packs that parted, and until when they are at feud.
    feuds: Vec<(u32, u32, f64)>,
    duel: Option<Duel>,
    trek: Option<Trek>,
    rests: Rests,
}

/// What the saga tells of, for the news and the camera.
#[derive(Debug, Clone, PartialEq)]
pub enum Told {
    Mutant { id: u32, kind: Kind, mark: Mark, name: String, mother: String },
    /// `third`: it is a third of its kind already.
    Breed { kind: Kind, mark: Mark, count: u32, third: bool, id: u32 },
    Rules { kind: Kind, mark: Mark, id: u32 },
    BreedGone { kind: Kind, mark: Mark, last: String, female: bool },
    Legend { id: u32, was: String, title: String, deed: &'static str },
    LegendDied { at: Vec2, title: String, female: bool, cause: Cause },
    Duel { feud: bool, ids: [u32; 2], names: [String; 2] },
    DuelWon { feud: bool, winner: (u32, String, bool), loser: (String, bool) },
    Split { id: u32, names: [String; 2] },
    Trek { id: u32, name: String, count: usize },
    Arrived { id: u32, name: String, female: bool },
    Halted { id: u32, name: String },
    Orphan { id: u32, name: String, female: bool, mother: String },
    Grown { id: u32, name: String, female: bool },
    Rescue { fawn: (u32, String, bool), fox: String },
    Last { id: u32, kind: Kind, name: String },
    Returned { id: u32, kind: Kind, mark: Mark, names: [String; 2] },
    /// A breed by descent is found; spreads; is half of its kind; is all of it; ends. `last` is who of it died last.
    Strain { id: u32, name: String, why: &'static str, count: u32 },
    StrainSpread { id: u32, name: String, count: u32 },
    StrainRules { id: u32, name: String },
    StrainWon { id: u32, kind: Kind, name: String },
    StrainGone { name: String, last: String, female: bool },
}

impl Told {
    /// Its sort, for whoever counts them.
    #[must_use]
    pub const fn sort(&self) -> &'static str {
        match self {
            Self::Mutant { .. } => "mutant",
            Self::Breed { .. } => "breed",
            Self::Rules { .. } => "breed rules",
            Self::BreedGone { .. } => "breed gone",
            Self::Legend { .. } => "legend",
            Self::LegendDied { .. } => "legend died",
            Self::Duel { feud: false, .. } => "rut",
            Self::Duel { feud: true, .. } => "feud",
            Self::DuelWon { .. } => "fight won",
            Self::Split { .. } => "split",
            Self::Trek { .. } => "migration",
            Self::Arrived { .. } => "arrival",
            Self::Halted { .. } => "halt",
            Self::Orphan { .. } => "orphan",
            Self::Grown { .. } => "orphan grown",
            Self::Rescue { .. } => "rescue",
            Self::Last { .. } => "last of kind",
            Self::Returned { .. } => "return",
            Self::Strain { .. } => "strain",
            Self::StrainSpread { .. } => "strain spreads",
            Self::StrainRules { .. } => "strain rules",
            Self::StrainWon { .. } => "strain won",
            Self::StrainGone { .. } => "strain gone",
        }
    }
}

/// Every title, and how it is said of one who is no more: «не стало Белого Князя».
const TITLES: [(&str, &str); 25] = [
    (crate::secrets::SPIRIT, "Лунного Оленя"),
    ("Чёрная Волчица", "Чёрной Волчицы"),
    ("Зимний Дед", "Зимнего Деда"),
    ("Зимняя Бабка", "Зимней Бабки"),
    ("Северное Сияние", "Северного Сияния"),
    ("Серый Исполин", "Серого Исполина"),
    ("Кровавый Клык", "Кровавого Клыка"),
    ("Красная Охотница", "Красной Охотницы"),
    ("Рыжий Разбойник", "Рыжего Разбойника"),
    ("Рыжая Погибель", "Рыжей Погибели"),
    ("Неуловимый", "Неуловимого"),
    ("Неуловимая", "Неуловимой"),
    ("Старый Хромой", "Старого Хромого"),
    ("Седая Матерь", "Седой Матери"),
    ("Хозяин Стада", "Хозяина Стада"),
    ("Белый Князь", "Белого Князя"),
    ("Золотой Рог", "Золотого Рога"),
    ("Чёрный Вожак", "Чёрного Вожака"),
    ("Белая Мать", "Белой Матери"),
    ("Чёрная Мать", "Чёрной Матери"),
    ("Золотая Мать", "Золотой Матери"),
    ("Мать Стада", "Матери Стада"),
    ("Мать Стаи", "Матери Стаи"),
    ("Лисья Матерь", "Лисьей Матери"),
    ("Мать Выводков", "Матери Выводков"),
];

/// A title said of one who is no more, its number after it as it was.
pub(crate) fn of_title(title: &str) -> String {
    let said = TITLES.iter().find_map(|(plain, of)| title.strip_prefix(plain).filter(|rest| rest.is_empty() || rest.starts_with(' ')).map(|rest| format!("{of}{rest}")));
    said.unwrap_or_else(|| format!("легенды: {title}"))
}

/// What an animal has done that a watcher may have seen, the greatest first; none for one that has only lived.
const fn proof(a: &Animal) -> Option<&'static str> {
    let tale = &a.tale;
    match a.kind {
        Kind::Wolf if tale.wins > 0 => Some("победил в бою стай"),
        Kind::Wolf | Kind::Fox if tale.kills >= 5 => Some("пять удачных охот"),
        Kind::Deer if tale.wins > 0 => Some("взял верх в бою за стадо"),
        Kind::Deer if tale.saved > 0 => Some(if a.female { "закрыла собой оленёнка" } else { "закрыл собой оленёнка" }),
        Kind::Deer | Kind::Hare | Kind::Grouse if tale.escapes > 0 => Some(if a.female { "ушла от погони" } else { "ушёл от погони" }),
        _ => None,
    }
}

/// The deed that makes an animal a legend: its title, and what it did in a few words. Neither a coat nor long
/// years are enough: a legend is one that did something.
fn deed(a: &Animal) -> Option<(&'static str, &'static str)> {
    let (tale, mark, by) = (&a.tale, a.genes.mark, |male, female| if a.female { female } else { male });
    let life = a.kind.life();
    if a.kind == Kind::Wolf && tale.kills >= 10 {
        return Some((by("Кровавый Клык", "Красная Охотница"), "десять удачных охот"));
    }
    if a.kind == Kind::Fox && tale.kills >= 30 {
        return Some((by("Рыжий Разбойник", "Рыжая Погибель"), "тридцать удачных охот"));
    }
    if a.kind == Kind::Deer && tale.escapes >= 5 {
        return Some((by("Неуловимый", "Неуловимая"), "пять погонь, и все мимо"));
    }
    if a.kind == Kind::Deer && tale.wins >= 3 {
        return Some(("Хозяин Стада", "три победы в гоне"));
    }
    // A hare sees a winter or two: one that has come through five has the blood and the luck of ages.
    if a.kind == Kind::Hare && a.past.winters >= HARE_WINTERS {
        return Some((by("Зимний Дед", "Зимняя Бабка"), "пять зим за спиной, а заячий век короток"));
    }
    if a.kind == Kind::Wolf && a.female && mark == Mark::Black && a.grown() && (tale.wins > 0 || tale.kills >= 3) {
        return Some(("Чёрная Волчица", "ночью её не видит никто, а добыча узнаёт слишком поздно"));
    }
    if a.kind == Kind::Wolf && !a.female && a.genes.size * mark.size() > 1.6 && tale.wins > 0 {
        return Some(("Серый Исполин", "больше любого волка на острове, и победил"));
    }
    if mark == Mark::Glowing && a.grown()
        && let Some(deed) = proof(a)
    {
        return Some(("Северное Сияние", deed));
    }
    if a.age > 2.0 * life.old_at {
        if a.female && tale.young >= 3 {
            return Some(("Седая Матерь", "вырастила детей и пережила ровесников"));
        }
        if !a.female && proof(a).is_some() {
            return Some(("Старый Хромой", "прошёл всё и пережил ровесников"));
        }
    }
    if !a.female && a.grown() {
        let title = match (a.kind, mark) {
            (Kind::Deer, Mark::White) => Some("Белый Князь"),
            (Kind::Deer, Mark::Golden) => Some("Золотой Рог"),
            (Kind::Wolf, Mark::Black) => Some("Чёрный Вожак"),
            _ => None,
        };
        if let Some(named) = title.zip(proof(a)) {
            return Some(named);
        }
    }
    let many = match a.kind {
        Kind::Deer | Kind::Wolf => 9,
        Kind::Fox => 14,
        Kind::Hare | Kind::Grouse => 26,
    };
    if tale.young >= many {
        let title = match (mark, a.kind) {
            (Mark::White, _) => "Белая Мать",
            (Mark::Black, _) => "Чёрная Мать",
            (Mark::Golden, _) => "Золотая Мать",
            (_, Kind::Deer) => "Мать Стада",
            (_, Kind::Wolf) => "Мать Стаи",
            (_, Kind::Fox) => "Лисья Матерь",
            (_, Kind::Hare | Kind::Grouse) => "Мать Выводков",
        };
        return Some((title, "от неё пошёл большой род"));
    }
    None
}

/// The number after a title, as kings have it; nothing for the first.
fn roman(mut n: u32) -> String {
    let mut out = String::new();
    if n > 1 {
        out.push(' ');
        for (worth, letters) in [(100, "C"), (90, "XC"), (50, "L"), (40, "XL"), (10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I")] {
            while n >= worth {
                out.push_str(letters);
                n -= worth;
            }
        }
    }
    out
}

impl World {
    pub(crate) fn told(&mut self, told: Told) {
        self.events.push(Event::Saga(told));
    }

    /// The animal of a number, as it stood when everyone was last looked at.
    pub(crate) fn who(&self, id: u32) -> Option<&Animal> {
        self.scratch.by_id.get(&id).and_then(|&i| self.animals.get(i as usize)).filter(|a| a.id == id && a.health > 0.0)
    }

    pub(crate) fn who_mut(&mut self, id: u32) -> Option<&mut Animal> {
        let index = *self.scratch.by_id.get(&id)?;
        self.animals.get_mut(index as usize).filter(|a| a.id == id && a.health > 0.0)
    }

    /// Has an animal's name written over it for so many seconds.
    pub(crate) fn write_name(&mut self, id: u32, seconds: f64) {
        let until = self.time + seconds;
        if let Some(a) = self.who_mut(id) {
            a.tale.noted_until = a.tale.noted_until.max(until);
        }
    }

    /// Has an animal go somewhere for a while, whatever it would rather do. Whole herds are sent so: a name over each
    /// of a hundred would hide them.
    pub(crate) fn send(&mut self, id: u32, to: Vec2, run: bool, seconds: f64) {
        let until = self.time + seconds;
        if let Some(a) = self.who_mut(id) {
            a.tale.led = Some(Led { to, run, until });
        }
    }

    /// The same for one of the few that a scene is about, its name written over it.
    pub(crate) fn lead(&mut self, id: u32, to: Vec2, run: bool, seconds: f64) {
        self.send(id, to, run, seconds);
        self.write_name(id, seconds + 4.0);
    }

    /// A drama of one sort begins: it rests `seconds`, and no other begins for a little while.
    const fn begun(time: f64, seconds: f64, rest: &mut f64, any: &mut f64) {
        *rest = time + seconds;
        *any = time + 25.0;
    }

    /// Whether an animal's name is written over it. A riddle is not answered so.
    #[must_use]
    pub fn noted(&self, a: &Animal) -> bool {
        !self.riddle(a) && (!a.tale.title.is_empty() || a.tale.orphan || a.tale.scars > 0 || a.tale.noted_until > self.time)
    }

    /// The light under an animal: gold for a legend, pale for an orphan, a mark's own while few of the kind bear it, and
    /// a gift's while few carry it.
    #[must_use]
    pub fn aura(&self, a: &Animal) -> [u8; 3] {
        let mark = a.genes.mark;
        if self.passing(a) {
            Mark::Glowing.aura()
        } else if !a.tale.title.is_empty() {
            [255, 214, 96]
        } else if a.tale.orphan {
            [150, 176, 226]
        } else if mark == Mark::Glowing || (mark != Mark::Plain && self.scratch.marks[a.kind.index()][mark.index()] <= RARE) {
            mark.aura()
        } else if self.carriers(a.kind, a.genes.gift) <= RARE {
            a.genes.gift.aura()
        } else {
            [0; 3]
        }
    }

    /// How many of a kind bear a mark.
    #[must_use]
    pub fn bearers(&self, kind: Kind, mark: Mark) -> u32 {
        self.scratch.marks[kind.index()][mark.index()]
    }

    /// How many of a kind may bear a mark and it still be new to the kind: fewer among the hunters, who are few.
    #[must_use]
    pub fn few(&self, kind: Kind) -> u32 {
        (self.count(kind) / 20).clamp(2, RARE)
    }

    /// What a drama has an animal doing, in words; none for one that does as it likes.
    #[must_use]
    pub fn led_to(&self, a: &Animal) -> Option<&'static str> {
        let led = a.tale.led.filter(|led| self.time < led.until)?;
        Some(if self.saga.duel.as_ref().is_some_and(|duel| [duel.a, duel.b].contains(&a.id)) {
            "бьётся"
        } else if let Some(trek) = self.saga.trek.as_ref().filter(|trek| trek.herd == a.group) {
            if trek.leader == a.id { "ведёт стадо" } else { "идёт со стадом" }
        } else if led.run {
            "бежит"
        } else if self.fate.walks(a.group) {
            "идёт со стадом"
        } else if self.saga.feuds.iter().any(|(_, new, _)| *new == a.group) {
            "уходит с новой стаей"
        } else if self.passing(a) {
            "идёт по снегу"
        } else {
            "идёт к своим"
        })
    }

    /// The breeds that live, with their numbers, the largest first.
    #[must_use]
    pub fn breeds(&self) -> Vec<(Kind, Mark, u32)> {
        let mut breeds: Vec<(Kind, Mark, u32)> = self.saga.breeds.keys().map(|&(kind, mark)| (kind, mark, self.bearers(kind, mark))).filter(|b| b.2 > 0).collect();
        breeds.sort_by_key(|b| std::cmp::Reverse(b.2));
        breeds
    }

    /// At a birth: now and then a mark that neither parent has and hardly any of the kind. True when one arose.
    /// Among a hundred golden deer one more is no news.
    pub(crate) fn mutates(&mut self, genes: &mut Genes, kind: Kind, parents: [Mark; 2], charmed: bool) -> bool {
        if genes.mark != Mark::Plain || (self.time < self.saga.rests.mark && !charmed) || !self.rng.chance(if charmed { CHARMED } else { 1.0 } / NEW_MARK[kind.index()]) {
            return false;
        }
        let few = self.few(kind);
        let new: Vec<Mark> = Mark::RARE.into_iter().filter(|mark| !parents.contains(mark) && self.bearers(kind, *mark) <= few).collect();
        if new.is_empty() {
            return false;
        }
        self.saga.rests.mark = self.time + MARK_REST;
        genes.mark = new[self.rng.below(new.len())];
        true
    }

    /// The one just born knows its mother, and she her young; a new mark is told of.
    pub(crate) fn born(&mut self, id: u32, mother: &Animal, new: bool) {
        if let Some(m) = self.who_mut(mother.id) {
            m.tale.young = m.tale.young.saturating_add(1);
        }
        let (marks, few) = (self.scratch.marks[mother.kind.index()], self.few(mother.kind));
        let Some(child) = self.animals.last_mut().filter(|a| a.id == id) else { return };
        child.tale.mother = mother.id;
        child.tale.first = new || (child.genes.mark != Mark::Plain && marks[child.genes.mark.index()] <= few);
        if new {
            child.tale.noted_until = self.time + 40.0;
            let told = Told::Mutant { id, kind: child.kind, mark: child.genes.mark, name: child.name().to_owned(), mother: mother.name().to_owned() };
            self.told(told);
        }
    }

    /// Prey whose hunter gave up has one more hunt behind it; the many of one pack are one hunt.
    pub(crate) fn settle_escapes(&mut self) {
        let time = self.time;
        for id in std::mem::take(&mut self.scratch.escaped) {
            if let Some(a) = self.who_mut(id).filter(|a| a.tale.escaped_until < time) {
                a.tale.escapes = a.tale.escapes.saturating_add(1);
                a.tale.escaped_until = time + 40.0;
            }
        }
    }

    /// What a death leaves behind: a breed's last name, a legend's end, an orphan.
    pub(crate) fn mourn(&mut self, a: &Animal) {
        if let Some(breed) = self.saga.breeds.get_mut(&(a.kind, a.genes.mark)) {
            breed.last = (a.name().to_owned(), a.female);
        }
        if let Some(strain) = self.strains.alive.iter_mut().find(|s| s.id == a.strain) {
            strain.last = (a.name().to_owned(), a.female);
        }
        if !a.tale.title.is_empty() {
            let rested = self.time + 1.5 * f64::from(YEAR);
            if let Some(held) = self.saga.titles.iter_mut().find(|(base, held)| a.tale.title == format!("{base}{}", roman(held.0))) {
                held.1.1 = rested;
            }
            self.told(Told::LegendDied { at: a.at, title: a.tale.title.clone(), female: a.female, cause: a.cause });
        }
        // Hares and grouse lose their mothers daily; that is no news.
        if !a.female || a.tale.young == 0 || self.time < self.saga.rests.orphan || matches!(a.kind, Kind::Hare | Kind::Grouse) {
            return;
        }
        let left = self.animals.iter_mut().filter(|c| c.tale.mother == a.id && c.health > 0.0 && c.age < 0.75 * c.kind.life().grown_at).min_by_key(|c| c.id);
        if let Some(child) = left {
            child.tale.orphan = true;
            let told = Told::Orphan { id: child.id, name: child.name().to_owned(), female: child.female, mother: a.name().to_owned() };
            self.saga.rests.orphan = self.time + 70.0;
            self.told(told);
        }
    }

    /// A pack grown too large has parted: the two that lead the halves, and the feud between them from now on.
    pub(crate) fn pack_parted(&mut self, old: u32, new: u32, middle: Vec2) {
        let (time, away) = (self.time, Vec2::from_angle(old as f32) * 850.0);
        self.saga.feuds.push((old, new, time + f64::from(YEAR)));
        let to = self.nearest_land(middle + away, 600.0).unwrap_or(middle);
        for a in self.animals.iter_mut().filter(|a| a.group == new) {
            a.tale.led = Some(Led { to: to + Vec2::from_angle(a.id as f32 * 2.4) * 60.0, run: false, until: time + 22.0 });
        }
        // Two of one name would be told as one at feud with itself: the next in might speaks for its half then.
        let leader = |group: u32, but: &str| self.animals.iter().filter(|a| a.group == group && a.health > 0.0 && a.name() != but).max_by(|a, b| Self::might(a).total_cmp(&Self::might(b)));
        if let Some(a) = leader(old, "")
            && let Some(b) = leader(new, a.name())
        {
            let told = Told::Split { id: b.id, names: [a.name().to_owned(), b.name().to_owned()] };
            self.told(told);
        }
    }

    /// A pair that came back out of the mist: the animals from `first` on. The land beyond has often changed them.
    pub(crate) fn returned(&mut self, kind: Kind, first: usize) {
        // Told here, and not a second time as a kind come back.
        self.lost.remove(&kind);
        let mark = if self.rng.chance(0.6) { Mark::RARE[self.rng.below(Mark::RARE.len())] } else { Mark::Plain };
        for a in &mut self.animals[first..] {
            a.genes.mark = mark;
            a.tale.first = true;
            a.tale.noted_until = self.time + 40.0;
        }
        if let [a, b, ..] = &self.animals[first..] {
            let told = Told::Returned { id: a.id, kind, mark, names: [a.name().to_owned(), b.name().to_owned()] };
            self.told(told);
        }
    }

    /// Once a second, before the animals act: everyone was looked at as the last tick ended.
    pub(crate) fn saga_step(&mut self) {
        self.follow_breeds();
        self.raise_legend();
        self.mind_the_few();
        self.fight();
        self.walk_on();
        if self.time >= self.saga.rests.any {
            let _ = self.rescue() || self.rut() || self.feud() || self.set_out();
        }
    }

    /// Breeds arise, come to rule their kind, and end.
    fn follow_breeds(&mut self) {
        for kind in Kind::ALL {
            let all = self.count(kind);
            let enough = if kind.life().prey.is_empty() { BREED.0 } else { BREED.1 };
            for mark in Mark::RARE {
                let count = self.bearers(kind, mark);
                let known = self.saga.breeds.get(&(kind, mark)).map(|b| (b.rules, b.since));
                let one = |world: &Self| world.animals.iter().find(|a| a.kind == kind && a.genes.mark == mark).map_or(0, |a| a.id);
                match known {
                    None if count >= enough => {
                        // Of a small kind the first of a breed are a third of it at once: that is one piece of news.
                        let third = count * 3 >= all;
                        self.saga.breeds.insert((kind, mark), Breed { since: self.time, rules: third, ..Breed::default() });
                        let id = one(self);
                        self.told(Told::Breed { kind, mark, count, third, id });
                    }
                    Some(_) if count == 0 => {
                        let (last, female) = self.saga.breeds.remove(&(kind, mark)).unwrap_or_default().last;
                        self.told(Told::BreedGone { kind, mark, last, female });
                    }
                    Some((rules, since)) => {
                        // Told again only after it has sunk well below a third, and never on the heels of its birth.
                        let old = self.time > since + f64::from(SEASON);
                        let now = if rules { count * 6 >= all } else { old && count >= enough && count * 3 >= all };
                        if now != rules
                            && let Some(breed) = self.saga.breeds.get_mut(&(kind, mark))
                        {
                            breed.rules = now;
                            if now {
                                let id = one(self);
                                self.told(Told::Rules { kind, mark, id });
                            }
                        }
                    }
                    None => {}
                }
            }
        }
    }

    /// One whose deeds are enough becomes a legend. A title has one bearer at a time and rests
    /// a year and a half after them.
    fn raise_legend(&mut self) {
        let time = self.time;
        if time < self.saga.rests.legend || self.animals.iter().filter(|a| !a.tale.title.is_empty()).count() >= LEGENDS_AT_MOST {
            return;
        }
        let titles = &self.saga.titles;
        let found = self.animals.iter().filter(|a| a.tale.title.is_empty()).find_map(|a| deed(a).filter(|(title, _)| titles.get(*title).is_none_or(|t| t.1 < time)).map(|(title, deed)| (a.id, title, deed)));
        let Some((id, base, deed)) = found else { return };
        let borne = self.saga.titles.get(base).map_or(0, |t| t.0) % BEARERS + 1;
        let title = format!("{base}{}", roman(borne));
        let Some(a) = self.who_mut(id) else { return };
        let was = a.name().to_owned();
        a.tale.title.clone_from(&title);
        self.saga.titles.insert(base.to_owned(), (borne, f64::MAX));
        self.saga.rests.legend = time + 100.0;
        self.told(Told::Legend { id, was, title, deed });
    }

    /// Orphans who have grown up, and a kind with one left.
    fn mind_the_few(&mut self) {
        let mut grown = Vec::new();
        for a in self.animals.iter_mut().filter(|a| a.tale.orphan && a.grown()) {
            a.tale.orphan = false;
            grown.push(Told::Grown { id: a.id, name: a.name().to_owned(), female: a.female });
        }
        for told in grown {
            self.told(told);
        }
        for kind in Kind::ALL {
            match self.count(kind) {
                1 if self.saga.last.insert(kind) => {
                    let until = self.time + 60.0;
                    if let Some(a) = self.animals.iter_mut().find(|a| a.kind == kind) {
                        a.tale.noted_until = until;
                        let told = Told::Last { id: a.id, kind, name: a.name().to_owned() };
                        self.told(told);
                    }
                }
                0..4 => {}
                _ => {
                    self.saga.last.remove(&kind);
                }
            }
        }
    }

    /// What one weighs in a fight: its size, its health, its youth, its mark.
    pub(crate) fn might(a: &Animal) -> f32 {
        a.size() * a.genes.mark.might() * (0.4 + 0.6 * a.health / 100.0) * if a.old() { 0.8 } else { 1.0 } * if a.grown() { 1.0 } else { 0.5 }
    }

    /// Two stags of an autumn within sight of each other, both fit.
    fn rut(&mut self) -> bool {
        if self.season != 2 || self.time < self.saga.rests.rut || self.saga.duel.is_some() {
            return false;
        }
        let stags: Vec<(u32, Vec2)> = self.scratch.seen.iter().filter(|s| s.kind == Kind::Deer && s.grown_male && !s.weak).map(|s| (s.id, s.at)).collect();
        let from = self.rng.below(stags.len());
        let mut pair = None;
        for n in 0..stags.len().min(12) {
            let (id, at) = stags[(from + n) % stags.len()];
            let mut rival: Option<(u32, f32)> = None;
            self.near(at, 330.0, |s| {
                let far = s.at.distance_squared(at);
                if s.id != id && s.kind == Kind::Deer && s.grown_male && !s.weak && rival.is_none_or(|(_, r)| far < r) {
                    rival = Some((s.id, far));
                }
            });
            let fit = |id: u32| self.who(id).is_some_and(|a| a.thirst < 50.0 && a.hunger < 75.0 && a.doing != Doing::Flee && a.tale.led.is_none());
            let named = |id: u32| self.who(id).map(Animal::name);
            if let Some((rival, _)) = rival.filter(|(rival, _)| fit(id) && fit(*rival) && named(id) != named(*rival)) {
                pair = Some((id, rival));
                break;
            }
        }
        let Some((a, b)) = pair else { return false };
        Self::begun(self.time, 45.0, &mut self.saga.rests.rut, &mut self.saga.rests.any);
        self.face(a, b, false)
    }

    /// Two packs at feud that have come near each other: the nearest fit wolf of each.
    fn feud(&mut self) -> bool {
        let time = self.time;
        self.saga.feuds.retain(|(.., until)| *until > time);
        if time < self.saga.rests.feud || self.saga.duel.is_some() {
            return false;
        }
        let groups = &self.scratch.groups;
        let met = self.saga.feuds.iter().find_map(|(a, b, _)| {
            let (a_at, b_at) = (groups.get(a)?.1, groups.get(b)?.1);
            (a_at.distance(b_at) < 1000.0).then_some((*a, *b, a_at, b_at))
        });
        let Some((a, b, a_at, b_at)) = met else { return false };
        let nearest = |group: u32, to: Vec2| {
            self.animals
                .iter()
                .filter(|w| w.group == group && w.grown() && w.health > 50.0 && w.thirst < 55.0)
                .min_by(|x, y| x.at.distance_squared(to).total_cmp(&y.at.distance_squared(to)))
                .map(|w| w.id)
        };
        let (Some(a), Some(b)) = (nearest(a, b_at), nearest(b, a_at)) else { return false };
        Self::begun(time, 170.0, &mut self.saga.rests.feud, &mut self.saga.rests.any);
        self.face(a, b, true)
    }

    fn face(&mut self, a: u32, b: u32, feud: bool) -> bool {
        let (Some(x), Some(y)) = (self.who(a), self.who(b)) else { return false };
        // Told of two of one name, no one would know who won.
        if x.name() == y.name() {
            return false;
        }
        // The time to come together is not counted as the fight's.
        let near = f64::from(x.at.distance(y.at) / 220.0);
        let told = Told::Duel { feud, ids: [a, b], names: [x.name().to_owned(), y.name().to_owned()] };
        self.saga.duel = Some(Duel { a, b, until: self.time + near + DUEL, feud });
        self.told(told);
        true
    }

    /// A second of the fight: they run at each other head on, part and run again, until one gives way.
    fn fight(&mut self) {
        let Some(duel) = self.saga.duel.clone() else { return };
        let (Some(a), Some(b)) = (self.who(duel.a), self.who(duel.b)) else {
            self.saga.duel = None;
            return;
        };
        let (middle, along) = ((a.at + b.at) / 2.0, (a.at - b.at).normalize_or(Vec2::X));
        if self.time < duel.until {
            let clash = (self.tick / TICKS).is_multiple_of(2) || a.at.distance(b.at) > 220.0;
            let apart = along * if clash { 20.0 } else { 80.0 };
            self.lead(duel.a, middle + apart, true, 1.6);
            self.lead(duel.b, middle - apart, true, 1.6);
            return;
        }
        let odds = Self::might(a) / (Self::might(a) + Self::might(b));
        // A little weightier is much likelier to win.
        let first = self.rng.chance((0.5 + (odds - 0.5) * 2.4).clamp(0.05, 0.95));
        self.saga.duel = None;
        let (winner, loser, away) = if first { (duel.a, duel.b, -along) } else { (duel.b, duel.a, along) };
        let time = self.time;
        let Some(l) = self.who_mut(loser) else { return };
        // Beaten, never killed: no fight may cost a kind its last.
        l.health = (l.health - 28.0).max(25.0_f32.min(l.health));
        let (beaten, pack, from) = ((l.name().to_owned(), l.female), l.group, l.at);
        let Some(w) = self.who_mut(winner) else { return };
        w.tale.noted_until = time + 12.0;
        w.tale.wins = w.tale.wins.saturating_add(1);
        if !duel.feud {
            w.tale.champion_until = time + f64::from(YEAR);
        }
        let won = (winner, w.name().to_owned(), w.female);
        let to = self.nearest_land(from + away * 620.0, 300.0).unwrap_or(from);
        self.lead(loser, to, true, 7.0);
        if duel.feud {
            let rest: Vec<u32> = self.animals.iter().filter(|a| a.group == pack && a.id != loser).map(|a| a.id).collect();
            for id in rest {
                self.lead(id, to + Vec2::from_angle(id as f32 * 2.4) * 50.0, true, 6.0);
            }
        }
        self.told(Told::DuelWon { feud: duel.feud, winner: won, loser: beaten });
    }

    /// A fox near a fawn it hunts, with grown deer about: they turn on it.
    fn rescue(&mut self) -> bool {
        if self.time < self.saga.rests.rescue {
            return false;
        }
        let mut found = None;
        for fox in self.animals.iter().filter(|a| a.kind == Kind::Fox && a.doing == Doing::Hunt) {
            let Some(fawn) = fox.prey.and_then(|id| self.who(id)).filter(|p| p.kind == Kind::Deer && !p.grown() && p.at.distance(fox.at) < 260.0) else { continue };
            let mut deer = Vec::new();
            self.near(fawn.at, 330.0, |s| {
                if s.kind == Kind::Deer && !s.weak {
                    deer.push((s.at.distance_squared(fox.at), s.id));
                }
            });
            if deer.len() >= 3 {
                deer.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
                deer.truncate(4);
                found = Some((fox.id, fox.at, fox.name().to_owned(), (fawn.id, fawn.name().to_owned(), fawn.female), fawn.at, deer));
                break;
            }
        }
        let Some((fox, at, name, fawn, fawn_at, deer)) = found else { return false };
        Self::begun(self.time, 110.0, &mut self.saga.rests.rescue, &mut self.saga.rests.any);
        for (n, (_, id)) in deer.into_iter().enumerate() {
            self.lead(id, at + Vec2::from_angle(n as f32 * 1.6) * 34.0, true, 3.5);
            if let Some(a) = self.who_mut(id) {
                a.tale.saved = a.tale.saved.saturating_add(1);
            }
        }
        let away = (at - fawn_at).normalize_or(Vec2::X);
        let to = self.nearest_land(at + away * 700.0, 300.0).unwrap_or(at);
        self.lead(fox, to, true, 7.0);
        let time = self.time;
        if let Some(fox) = self.who_mut(fox) {
            (fox.prey, fox.busy_until) = (None, time + 16.0);
        }
        if let Some(fawn) = self.who_mut(fawn.0) {
            fawn.tale.noted_until = time + 14.0;
        }
        self.told(Told::Rescue { fawn, fox: name });
        true
    }

    /// The sward about a place, of a full one.
    pub(crate) fn sward(&self, p: Vec2) -> f32 {
        [(0.0, 0.0), (160.0, 0.0), (-160.0, 0.0), (0.0, 160.0), (0.0, -160.0)].iter().map(|(x, y)| self.grass_at(Land::cell_of(p + Vec2::new(*x, *y)))).sum::<f32>() / 5.0
    }

    /// Whether a herd can walk straight from one place to another. Looked at every few steps: a narrow lake across
    /// the way would hold it at the shore.
    pub(crate) fn dry_way(&self, from: Vec2, to: Vec2) -> bool {
        let steps = (from.distance(to) / 75.0).ceil() as i32;
        (1..steps).all(|n| self.walkable(from.lerp(to, n as f32 / steps as f32)))
    }

    /// A herd whose range is bitten bare sets out for the best grass there is a dry way to.
    fn set_out(&mut self) -> bool {
        let time = self.time;
        if time < self.saga.rests.trek || self.saga.trek.is_some() || self.fate.exodus() || !(self.tick / TICKS).is_multiple_of(3) {
            return false;
        }
        let bare = self.scratch.groups.iter().filter(|(_, (kind, _, size))| *kind == Kind::Deer && *size >= 8).map(|(herd, (_, middle, _))| (*herd, *middle, self.sward(*middle))).min_by(|a, b| a.2.total_cmp(&b.2));
        let Some((herd, from, here)) = bare.filter(|b| b.2 < STUBBLE + 0.13) else { return false };
        let mut best: Option<(Vec2, f32)> = None;
        for _ in 0..26 {
            let p = from + Vec2::from_angle(self.rng.unit() * std::f32::consts::TAU) * self.rng.between(WALK.0, WALK.1);
            let there = if self.walkable(p) { self.sward(p) } else { 0.0 };
            if there > here + 0.14 && best.is_none_or(|(_, b)| there > b) && self.dry_way(from, p) {
                best = Some((p, there));
            }
        }
        // Nowhere to go: it is asked again in a while.
        let Some((to, _)) = best else {
            self.saga.rests.trek = time + 12.0;
            return false;
        };
        let count = self.animals.iter().filter(|a| a.group == herd).count();
        // The eldest female leads, as with deer.
        let Some(leader) = self.animals.iter().filter(|a| a.group == herd && a.female).max_by(|a, b| a.age.total_cmp(&b.age)) else { return false };
        let told = Told::Trek { id: leader.id, name: leader.name().to_owned(), count };
        let long = f64::from(from.distance(to) / Kind::Deer.life().walk);
        self.saga.trek = Some(Trek { herd, leader: leader.id, to, until: time + long * 1.6 + 20.0 });
        Self::begun(time, 220.0, &mut self.saga.rests.trek, &mut self.saga.rests.any);
        self.told(told);
        true
    }

    /// Whether a herd is on its way to grass by itself.
    pub(crate) const fn on_a_trek(&self) -> bool {
        self.saga.trek.is_some()
    }

    /// A second of the walk: whoever is not there yet is led on, and most of the herd being there ends it.
    fn walk_on(&mut self) {
        let Some(trek) = self.saga.trek.clone() else { return };
        let (mut there, mut on_the_way) = (0, Vec::new());
        for a in self.animals.iter().filter(|a| a.group == trek.herd) {
            if a.at.distance(trek.to) < 330.0 {
                there += 1;
            } else {
                on_the_way.push(a.id);
            }
        }
        let done = there > 0 && there * 5 >= (there + on_the_way.len()) * 3;
        if done || self.time > trek.until || there + on_the_way.len() == 0 {
            self.saga.trek = None;
            // The one that led may have died on the way: then the eldest female there is speaks for the herd.
            let eldest = || self.animals.iter().filter(|a| a.group == trek.herd && a.female).max_by(|a, b| a.age.total_cmp(&b.age));
            if let Some(leader) = self.who(trek.leader).or_else(eldest) {
                let (id, name, female) = (leader.id, leader.name().to_owned(), leader.female);
                self.told(if done { Told::Arrived { id, name, female } } else { Told::Halted { id, name } });
            }
            return;
        }
        for id in on_the_way {
            let place = trek.to + Vec2::from_angle(id as f32 * 2.4) * (40.0 + (id % 9) as f32 * 22.0);
            self.send(id, place, false, 2.0);
        }
        self.write_name(trek.leader, 3.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sky::Spell;
    use crate::{Stage, DT, SEASON};

    fn seconds(world: &mut World, seconds: f32) -> Vec<Told> {
        let mut told = Vec::new();
        for _ in 0..(seconds / DT) as u32 {
            world.step();
            told.extend(world.events.drain(..).filter_map(|event| if let Event::Saga(t) = event { Some(t) } else { None }));
        }
        told
    }

    /// The share of the prey that is white at first and after `years` of a world whose snow never melts, or never
    /// falls; and of all that hunters killed in it, how many were white.
    fn white_share(seed: u64, years: u32, snow: bool) -> [f32; 3] {
        let mut world = World::new(seed, 1);
        let prey = |a: &&mut Animal| matches!(a.kind, Kind::Deer | Kind::Hare);
        for a in world.animals.iter_mut().filter(prey) {
            a.genes.mark = if a.id.is_multiple_of(3) { Mark::White } else { Mark::Plain };
        }
        let share = |world: &World| {
            let prey: Vec<&Animal> = world.animals.iter().filter(|a| matches!(a.kind, Kind::Deer | Kind::Hare)).collect();
            prey.iter().filter(|a| a.genes.mark == Mark::White).count() as f32 / prey.len().max(1) as f32
        };
        let begun = share(&world);
        // No new marks, and no winner of a rut to father a whole herd's young: hunters alone choose here. A third of
        // the prey being white, no mate is favoured for it either.
        (world.saga.rests.mark, world.saga.rests.rut) = (f64::MAX, f64::MAX);
        world.fate.off = crate::fate::Omen::ALL.into_iter().collect();
        let (mut whites, mut killed, mut killed_white) = (BTreeSet::new(), 0.0, 0.0);
        for tick in 0..(years as f32 * YEAR / DT) as u32 {
            if tick % 10 == 0 {
                whites.extend(world.animals.iter().filter(|a| a.genes.mark == Mark::White).map(|a| a.id));
            }
            // The sky is held; the calendar goes on, so that there are springs to be born in.
            world.sky.spell = if snow { Spell::Snow } else { Spell::Clear };
            // Nor does a golden age open land, whose own animals, all plain, would thin the white ones out.
            (world.stage, world.stage_for, world.glut.ripe) = (Stage::Calm, 0.0, 0.0);
            world.step();
            for event in world.events.drain(..) {
                if let Event::Died { id, kind: Kind::Deer | Kind::Hare, cause: Cause::Killed, .. } = event {
                    killed += 1.0;
                    killed_white += if whites.contains(&id) { 1.0 } else { 0.0 };
                }
            }
        }
        [begun, share(&world), killed_white / f32::max(killed, 1.0)]
    }

    #[test]
    fn white_coats_spread_through_the_prey_under_a_lasting_snow_and_dwindle_on_lasting_grass() {
        // Ten worlds each way, so that what is seen is the choosing and not one world's luck.
        let mean = |snow: bool| {
            let shares: Vec<[f32; 3]> = (3..13).map(|seed| white_share(seed, 6, snow)).collect();
            println!("snow {snow}: {shares:.2?}");
            [0, 1, 2].map(|n| shares.iter().map(|s| s[n]).sum::<f32>() / shares.len() as f32)
        };
        let ([begun, snowed, taken_in_snow], [_, green, taken_on_grass]) = (mean(true), mean(false));
        println!("begun {begun:.3}; in snow {snowed:.3}, of the killed {taken_in_snow:.3}; on grass {green:.3}, of the killed {taken_on_grass:.3}");
        assert!(taken_in_snow < snowed && taken_on_grass > green, "whom the hunters take");
        assert!(snowed > begun + 0.04 && green < begun - 0.04, "what comes of it");
    }

    #[test]
    fn a_mark_is_new_only_while_few_of_the_kind_bear_it_and_never_a_parents() {
        let mut world = World::new(7, 1);
        for (n, a) in world.animals.iter_mut().filter(|a| a.kind == Kind::Deer).enumerate() {
            // The first four marks are borne by many, and the swift is a parent's.
            a.genes.mark = [Mark::White, Mark::Black, Mark::Giant, Mark::Dwarf][n % 4];
        }
        world.look();
        assert!(world.bearers(Kind::Deer, Mark::Dwarf) > world.few(Kind::Deer));
        let mut arose = BTreeSet::new();
        for _ in 0..3000 {
            world.saga.rests.mark = 0.0;
            let mut genes = Genes::first(&mut world.rng);
            if world.mutates(&mut genes, Kind::Deer, [Mark::Swift, Mark::Plain], false) {
                arose.insert(genes.mark);
            }
        }
        assert_eq!(arose, BTreeSet::from([Mark::Golden, Mark::Leggy, Mark::Shaggy, Mark::Glowing]));
    }

    #[test]
    fn genes_that_help_climb_a_little_and_never_to_their_end() {
        let mut rng = island_core::Rng::new(5);
        let mut herd: Vec<Genes> = (0..60).map(|_| Genes::first(&mut rng)).collect();
        for _ in 0..200 {
            // Only the faster half has young: harder choosing than any hunter's.
            herd.sort_by(|a, b| b.speed.total_cmp(&a.speed));
            herd.truncate(30);
            let young: Vec<Genes> = (0..60).map(|_| Genes::child(&herd[rng.below(30)], &herd[rng.below(30)], &mut rng)).collect();
            herd = young;
        }
        let mean = herd.iter().map(|g| g.speed).sum::<f32>() / 60.0;
        assert!((1.05..1.3).contains(&mean), "{mean}");
    }

    #[test]
    fn a_coat_alone_makes_no_legend_and_every_title_is_mourned_in_its_own_case() {
        let mut world = an_autumn();
        world.season = 0;
        let stag = &mut world.animals[1];
        (stag.genes.mark, stag.age) = (Mark::Golden, 2.1 * Kind::Deer.life().old_at);
        assert_eq!(deed(stag), None, "it has done nothing");
        stag.age = 400.0;
        stag.tale.wins = 1;
        assert_eq!(deed(stag), Some(("Золотой Рог", "взял верх в бою за стадо")));
        let doe = &mut world.animals[2];
        doe.age = 2.1 * Kind::Deer.life().old_at;
        assert_eq!(deed(doe), None, "no one's mother is no Матерь");
        doe.tale.young = 3;
        let (title, _) = deed(doe).expect("a legend");
        assert_eq!(of_title(title), "Седой Матери");
        assert_eq!((of_title("Белый Князь XIV").as_str(), of_title("Мать Стаи").as_str()), ("Белого Князя XIV", "Матери Стаи"));
        let died = Told::LegendDied { at: Vec2::ZERO, title: "Белый Князь II".to_owned(), female: false, cause: Cause::Age };
        let line = crate::tell::tell(&Event::Saga(died), &world).map(|(text, _)| text);
        assert_eq!(line.as_deref(), Some("Не стало Белого Князя II: годы взяли своё. Остров его помнит"));
    }

    #[test]
    fn a_herd_that_does_not_come_to_its_grass_is_told_of_too() {
        let mut world = an_autumn();
        world.season = 0;
        let doe = world.animals[2].id;
        let far = world.animals[2].at + Vec2::new(5000.0, 0.0);
        world.saga.trek = Some(Trek { herd: 1, leader: doe, to: far, until: world.time + 3.0 });
        world.look();
        world.walk_on();
        assert_eq!(world.led_to(&world.animals[2]), Some("ведёт стадо"));
        assert_eq!(world.led_to(&world.animals[1]), Some("идёт со стадом"));
        let told = seconds(&mut world, 5.0);
        assert!(told.iter().any(|t| matches!(t, Told::Halted { id, .. } if *id == doe)), "{told:?}");
        assert!(world.saga.trek.is_none());
    }

    #[test]
    fn a_mark_goes_to_about_half_of_the_young_and_two_of_a_mark_breed_nearly_true() {
        let mut rng = island_core::Rng::new(5);
        let plain = Genes::first(&mut rng);
        let white = Genes { mark: Mark::White, ..plain.clone() };
        let whites = (0..1000).filter(|_| Genes::child(&white, &plain, &mut rng).mark == Mark::White).count();
        assert!((430..570).contains(&whites), "{whites}");
        assert!((0..50).all(|_| Genes::child(&plain, &plain, &mut rng).mark == Mark::Plain));
        let bred = (0..1000).filter(|_| Genes::child(&white, &white, &mut rng).mark == Mark::White).count();
        assert!((900..980).contains(&bred), "{bred}");
    }

    /// Two stags and a doe on dry land in an autumn, the first a giant.
    fn an_autumn() -> World {
        let mut world = World::new(7, 1);
        let at = world.animals.iter().find(|a| a.kind == Kind::Deer).map(|a| a.at).expect("a deer");
        world.animals.clear();
        world.time = f64::from(SEASON) * 2.1;
        world.season = 2;
        for (n, female) in [(0, false), (1, false), (2, true)] {
            let genes = Genes::first(&mut world.rng);
            let spot = world.land_near(at + Vec2::new(n as f32 * 60.0, 0.0), 60.0);
            world.spawn(Kind::Deer, spot, 400.0, 1, genes, female);
        }
        world.animals[0].genes.mark = Mark::Giant;
        world.look();
        world
    }

    #[test]
    fn two_stags_of_an_autumn_fight_and_the_loser_runs_and_lives() {
        let mut won = 0;
        for round in 0..6 {
            let mut world = an_autumn();
            world.rng = island_core::Rng::new(round);
            let told = seconds(&mut world, 16.0);
            assert!(matches!(told.iter().find(|t| t.sort() == "rut"), Some(Told::Duel { feud: false, .. })), "{told:?}");
            let Some(Told::DuelWon { winner, .. }) = told.iter().find(|t| t.sort() == "fight won") else { panic!("no one won: {told:?}") };
            let giant = world.animals.iter().find(|a| a.genes.mark == Mark::Giant).expect("the giant").id;
            won += u32::from(winner.0 == giant);
            assert_eq!(world.animals.len(), 3, "no one dies of it");
            let champion = world.animals.iter().find(|a| a.id == winner.0).expect("the winner");
            assert!(champion.tale.champion_until > world.time);
        }
        assert!(won >= 4, "the giant won {won} of 6");
    }

    #[test]
    fn a_mother_dead_leaves_an_orphan_and_a_legend_a_line_and_an_heir_a_number() {
        let mut world = an_autumn();
        let mother = world.animals[2].id;
        let genes = Genes::first(&mut world.rng);
        let at = world.animals[2].at;
        let child = world.spawn(Kind::Deer, at, 5.0, 1, genes, true);
        world.animals[2].tale.young = 1;
        let last = world.animals.len() - 1;
        world.animals[last].tale.mother = mother;
        world.animals[0].tale.escapes = 5;
        world.look();
        let told = seconds(&mut world, 1.5);
        let Some(Told::Legend { title, .. }) = told.iter().find(|t| t.sort() == "legend") else { panic!("{told:?}") };
        assert_eq!((title.as_str(), world.animals[0].name()), ("Неуловимый", "Неуловимый"));
        assert_ne!(world.aura(&world.animals[0]), [0; 3]);
        for index in [0, 2] {
            (world.animals[index].health, world.animals[index].cause) = (0.0, Cause::Killed);
        }
        let told = seconds(&mut world, 0.5);
        assert!(told.iter().any(|t| matches!(t, Told::Orphan { id, .. } if *id == child)), "{told:?}");
        assert!(told.iter().any(|t| matches!(t, Told::LegendDied { title, .. } if title == "Неуловимый")));
        let heir = world.animals.iter_mut().find(|a| !a.female).expect("a stag");
        heir.tale.escapes = 5;
        world.time += f64::from(YEAR) * 1.6;
        let told = seconds(&mut world, 1.5);
        assert!(told.iter().any(|t| matches!(t, Told::Legend { title, .. } if title == "Неуловимый II")), "{told:?}");
    }

    #[test]
    fn a_pack_past_nine_parts_and_deer_turn_on_a_fox_at_a_fawn() {
        let mut world = World::new(7, 1);
        let at = world.animals.iter().find(|a| a.kind == Kind::Wolf).map(|a| a.at).expect("a wolf");
        let group = world.animals.iter().find(|a| a.kind == Kind::Wolf).map_or(0, |a| a.group);
        for n in 0..9 {
            let genes = Genes::first(&mut world.rng);
            let spot = world.land_near(at, 90.0);
            world.spawn(Kind::Wolf, spot, 400.0, group, genes, n % 2 == 0);
        }
        world.look();
        let told = seconds(&mut world, 3.0);
        assert!(told.iter().any(|t| t.sort() == "split") && !world.saga.feuds.is_empty(), "{told:?}");
        let mut world = an_autumn();
        world.season = 0;
        let at = world.animals[0].at;
        let genes = Genes::first(&mut world.rng);
        let fawn = world.spawn(Kind::Deer, at, 5.0, 1, genes.clone(), true);
        let spot = world.land_near(at, 120.0);
        let fox = world.spawn(Kind::Fox, spot, 300.0, 0, genes, true);
        for a in &mut world.animals {
            if a.id == fox {
                (a.doing, a.prey, a.hunger) = (Doing::Hunt, Some(fawn), 70.0);
            }
        }
        world.time = f64::from(SEASON) * 0.2;
        world.look();
        let told = world.rescue();
        assert!(told && world.who(fox).is_some_and(|f| f.prey.is_none() && f.tale.led.is_some()));
    }

    #[test]
    fn the_last_of_a_kind_is_told_of_once_and_by_name() {
        let mut world = World::new(9, 1);
        let last = world.animals.iter().find(|a| a.kind == Kind::Wolf).map(|a| (a.id, a.name().to_owned())).expect("a wolf");
        world.animals.retain(|a| a.kind != Kind::Wolf || a.id == last.0);
        world.look();
        let told = seconds(&mut world, 5.0);
        let lines: Vec<String> = told.iter().filter(|t| t.sort() == "last of kind").filter_map(|t| crate::tell::tell(&Event::Saga(t.clone()), &world)).map(|(text, _)| text).collect();
        assert_eq!(lines, [format!("Остался последний волк: {}", last.1)]);
    }

    #[test]
    fn a_mark_that_spreads_is_a_breed_and_its_end_is_told() {
        let mut world = World::new(9, 1);
        let mut deer: Vec<&mut Animal> = world.animals.iter_mut().filter(|a| a.kind == Kind::Deer).collect();
        deer.iter_mut().take(13).for_each(|a| a.genes.mark = Mark::White);
        world.look();
        let told = seconds(&mut world, 1.2);
        assert!(told.iter().any(|t| matches!(t, Told::Breed { kind: Kind::Deer, mark: Mark::White, .. })), "{told:?}");
        assert!(!told.iter().any(|t| t.sort() == "breed rules"), "two lines of one breed in one second: {told:?}");
        assert_eq!(world.breeds().first().map(|b| (b.0, b.1)), Some((Kind::Deer, Mark::White)));
        for a in world.animals.iter_mut().filter(|a| a.genes.mark == Mark::White) {
            (a.health, a.cause) = (0.0, Cause::Cold);
        }
        let told = seconds(&mut world, 1.5);
        assert!(told.iter().any(|t| matches!(t, Told::BreedGone { last, .. } if !last.is_empty())), "{told:?}");
        assert_eq!((roman(1), roman(4), roman(19)), (String::new(), " IV".to_owned(), " XIX".to_owned()));
    }

    #[test]
    fn a_title_borne_for_months_keeps_a_short_number_and_rests_after_each_bearer() {
        let mut world = World::new(7, 1);
        let ids: Vec<u32> = world.animals.iter().filter(|a| a.kind == Kind::Deer && a.female).map(|a| a.id).take(3).collect();
        let [first, second, third] = ids[..] else { panic!("three does") };
        // The twentieth, and after her the first again.
        world.saga.titles.insert("Мать Стада".to_owned(), (BEARERS - 1, 0.0));
        for (id, title) in [(first, "Мать Стада XX"), (second, "Мать Стада"), (third, "Мать Стада II")] {
            for a in &mut world.animals {
                (a.tale.young, a.genes.mark) = (if a.id == id { 9 } else { 0 }, Mark::Plain);
                (a.tale.wins, a.tale.kills, a.tale.escapes, a.tale.saved, a.past.winters, a.age) = (0, 0, 0, 0, 0, 300.0);
            }
            world.saga.rests.legend = 0.0;
            world.look();
            world.raise_legend();
            assert_eq!(world.who(id).expect("a doe").name(), title);
            assert_eq!(world.saga.titles["Мать Стада"].1, f64::MAX, "one bearer at a time");
            let a = world.who_mut(id).expect("a doe");
            (a.health, a.cause) = (0.0, Cause::Age);
            world.bury();
            world.look();
            assert!(world.saga.titles["Мать Стада"].1 < f64::MAX, "it rests after {title}");
            world.time += 2.0 * f64::from(YEAR);
        }
    }

    #[test]
    fn a_black_she_wolf_a_shining_deer_and_a_hare_of_five_winters_are_legends_for_what_they_did() {
        let mut world = an_autumn();
        let genes = |mark: Mark| Genes { mark, ..Genes::first(&mut island_core::Rng::new(3)) };
        let at = world.animals[0].at;
        let mut put = |kind: Kind, mark: Mark| {
            world.spawn(kind, at, 400.0, 0, genes(mark), true);
            world.animals.pop().expect("the one put down")
        };
        let (mut wolf, mut deer, mut hare) = (put(Kind::Wolf, Mark::Black), put(Kind::Deer, Mark::Glowing), put(Kind::Hare, Mark::Plain));
        assert_eq!((deed(&wolf), deed(&deer), deed(&hare)), (None, None, None), "none has done anything");
        (wolf.tale.kills, deer.tale.escapes, hare.past.winters) = (3, 1, HARE_WINTERS);
        let titles = [&wolf, &deer, &hare].map(|a| deed(a).expect("a legend").0);
        assert_eq!(titles, ["Чёрная Волчица", "Северное Сияние", "Зимняя Бабка"]);
        assert_eq!(titles.map(of_title), ["Чёрной Волчицы", "Северного Сияния", "Зимней Бабки"]);
    }
}
