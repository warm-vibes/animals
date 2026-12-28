//! What each animal has lived through, and how it is told: who its mother and father were, where and when it was
//! born, the winters, fires and losses it outlived, and who among the viewers mended it or struck at it. A life is
//! a few words long however much happens in it: like things are counted together and the lightest let go.

use crate::animal::{Animal, Cause};
use crate::gift::Gift;
use crate::lines::Kin;
use crate::{tell, words, World, SEASON, YEAR};
use island_core::feed::{ELDER, LAST, MOTHER, ORPHAN};
use island_core::{Kind, Vec2};
use serde::{Deserialize, Serialize};
use std::mem::discriminant;

/// Moments kept of one life.
const MOMENTS: usize = 6;
/// Lines told of one life, its birth the last of them.
const TOLD: usize = 5;
/// Children named to whoever asks; more are only counted.
const NAMED: usize = 12;

/// Nothing to write in a save: a life is mostly empty, and there are many lives.
pub(crate) fn nothing<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

/// Something an animal lived through. `by` is the viewer whose doing it was, if it was one's.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Moment {
    /// Its mother died while it was small.
    LostMother { cause: Cause, hunter: Option<Kind>, by: Option<String> },
    LostYoung { name: String },
    Fire { by: Option<String> },
    Sickness { by: Option<String> },
    /// A meteor fell close by.
    Meteor { by: Option<String> },
    Healed { by: String },
    /// It came to be the oldest of its kind.
    Oldest,
    /// It was the only one of its kind left.
    Last,
    /// It was born under a rainbow; one that shines passed by it on a winter's night; it was the hundredth of a line.
    Rainbow,
    Moonlit,
    Hundredth,
    /// It came out of a bout alive; what had come for it, last.
    Stood { from: String },
}

impl Moment {
    /// How much it says of a life: the heaviest is told first, the lightest let go first.
    const fn weight(&self) -> u8 {
        match self {
            Self::LostMother { .. } | Self::Hundredth | Self::Stood { .. } => 9,
            Self::Healed { .. } | Self::Oldest => 8,
            Self::LostYoung { .. } | Self::Meteor { .. } | Self::Last | Self::Rainbow | Self::Moonlit => 7,
            Self::Fire { .. } => 6,
            Self::Sickness { .. } => 5,
        }
    }
}

/// A moment, when it was last so, and how many times.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Passed {
    pub at: f64,
    pub what: Moment,
    pub times: u16,
}

/// The nearest loss an animal has had: whom, and when.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Grief {
    pub at: f64,
    pub kin: Kin,
    pub id: u32,
    pub name: String,
    pub cause: Cause,
}

/// An animal's own past. Each field is left out of a save while it is empty.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Past {
    /// When it was born; before the world began for the first ones in it.
    #[serde(skip_serializing_if = "nothing")]
    pub born: f64,
    /// Where it was born, or came out of the mist.
    #[serde(skip_serializing_if = "nothing")]
    pub place: Vec2,
    /// When it came, for one that was not born here; 0 for the rest.
    #[serde(skip_serializing_if = "nothing")]
    pub came: f64,
    /// Its parents' numbers, 0 when they are not known, and the names they went by when it was born.
    #[serde(skip_serializing_if = "nothing")]
    pub mother: u32,
    #[serde(skip_serializing_if = "nothing")]
    pub father: u32,
    #[serde(skip_serializing_if = "nothing")]
    pub mother_name: String,
    #[serde(skip_serializing_if = "nothing")]
    pub father_name: String,
    /// The first mother of its mothers, and which generation from her it is, she being the first: whoever comes
    /// back after a long time finds their family by it, though all between are dead.
    #[serde(skip_serializing_if = "nothing")]
    pub clan: u32,
    #[serde(skip_serializing_if = "nothing")]
    pub depth: u16,
    /// Its mother died before it was grown.
    #[serde(skip_serializing_if = "nothing")]
    pub orphan: bool,
    #[serde(skip_serializing_if = "nothing")]
    pub young: u16,
    #[serde(skip_serializing_if = "nothing")]
    pub winters: u16,
    #[serde(skip_serializing_if = "nothing")]
    pub moments: Vec<Passed>,
    #[serde(skip_serializing_if = "nothing")]
    pub grief: Option<Grief>,
    /// When fire was last beside it, until it is known to have come out of it; and whether it has been seen sick
    /// and not yet well.
    #[serde(skip_serializing_if = "nothing")]
    pub(crate) fire_at: f64,
    #[serde(skip_serializing_if = "nothing")]
    pub(crate) ill: bool,
    /// Who struck it down this tick: asked as it is buried, before any save.
    #[serde(skip)]
    pub(crate) slain_by: u32,
}

impl Past {
    /// The past of one put down at `at` at the age it has: born this moment, or come from elsewhere.
    pub(crate) fn begun(id: u32, at: Vec2, age: f32, time: f64) -> Self {
        Self { born: time - f64::from(age), place: at, came: if age > 0.0 { time } else { 0.0 }, clan: id, depth: 1, ..Self::default() }
    }

    /// Adds a moment to the life; one of a sort it has had is counted with it.
    pub fn mark(&mut self, at: f64, what: Moment) {
        if let Some(same) = self.moments.iter_mut().find(|passed| discriminant(&passed.what) == discriminant(&what)) {
            *same = Passed { at, what, times: same.times.saturating_add(1) };
            return;
        }
        self.moments.push(Passed { at, what, times: 1 });
        if self.moments.len() > MOMENTS {
            let lightest = self.moments.iter().enumerate().min_by_key(|(_, passed)| passed.what.weight()).map_or(0, |(index, _)| index);
            self.moments.remove(lightest);
        }
    }

    pub(crate) fn times(&self, what: &Moment) -> u16 {
        self.moments.iter().find(|passed| discriminant(&passed.what) == discriminant(what)).map_or(0, |passed| passed.times)
    }
}

/// What an animal is called by its kind and sex: «лиса» or «лис».
#[must_use]
pub const fn called(kind: Kind, female: bool) -> &'static str {
    match (kind, female) {
        (Kind::Deer, true) => "олениха",
        (Kind::Deer, false) => "олень",
        (Kind::Fox, true) => "лиса",
        (Kind::Fox, false) => "лис",
        (Kind::Wolf, true) => "волчица",
        (Kind::Wolf, false) => "волк",
        (Kind::Hare, true) => "зайчиха",
        (Kind::Hare, false) => "заяц",
        (Kind::Grouse, true) => "тетёрка",
        (Kind::Grouse, false) => "тетерев",
    }
}

/// The form of a word that goes with a number: 1 зима, 2 зимы, 5 зим.
#[must_use]
pub const fn plural(n: u64, forms: [&'static str; 3]) -> &'static str {
    match (n % 10, n % 100) {
        (1, tens) if tens != 11 => forms[0],
        (2..=4, tens) if tens < 12 || tens > 14 => forms[1],
        _ => forms[2],
    }
}

const SEASONS: [[&str; 3]; 4] = [["этой", "прошлой", "весной"], ["этим", "прошлым", "летом"], ["этой", "прошлой", "осенью"], ["этой", "прошлой", "зимой"]];

/// When something was, as it is said now: «этой осенью», «прошлой зимой», «2 года назад».
#[must_use]
pub fn when(then: f64, now: f64) -> String {
    let season = |time: f64| (time / f64::from(SEASON)).floor() as i64;
    let [this, last, name] = SEASONS[season(then).rem_euclid(4) as usize];
    match season(now) - season(then) {
        ..=0 => format!("{this} {name}"),
        1..=3 => format!("{last} {name}"),
        _ => match ((now - then) / f64::from(YEAR)).round().max(1.0) as u64 {
            1 => "год назад".to_owned(),
            years => format!("{years} {} назад", plural(years, ["год", "года", "лет"])),
        },
    }
}

/// An age in years of the world.
fn aged(age: f32) -> String {
    match (age / YEAR) as u64 {
        0 => "меньше года".to_owned(),
        years => format!("{years} {}", plural(years, ["год", "года", "лет"])),
    }
}

/// What someone died of: the hunters by their kind, the rest by its name.
#[must_use]
pub fn why(cause: Cause, hunter: Option<Kind>) -> &'static str {
    match (cause, hunter) {
        (Cause::Killed, Some(hunter)) => hunter.life().many,
        _ => tell::cause(cause),
    }
}

/// The viewer whose doing it was, after what they did; nothing for the elements'. A name is never declined: nobody
/// knows how a name one gave oneself is.
#[must_use]
pub fn doing_of(by: Option<&String>) -> String {
    by.map_or_else(String::new, |name| format!(" ({name})"))
}

impl Passed {
    fn told(&self, a: &Animal, now: f64, gone: bool) -> String {
        let she = |her: &'static str, his: &'static str| if a.female { her } else { his };
        let when = when(self.at, now);
        // One of a thing, or so many of it and when the last was.
        let count = |one: &str, forms: [&'static str; 3], by: &Option<String>| match self.times {
            1 => format!("{one}{}, {when}", doing_of(by.as_ref())),
            n => format!("{n} {}, последний раз {when}{}", plural(u64::from(n), forms), doing_of(by.as_ref())),
        };
        let kind = a.kind.life();
        match &self.what {
            Moment::LostMother { cause, hunter, by } => {
                format!("{} без матери совсем {}: {}{}, {when}", she("Осталась", "Остался"), she("маленькой", "маленьким"), why(*cause, *hunter), doing_of(by.as_ref()))
            }
            Moment::LostYoung { name } if self.times == 1 => format!("{} детёныша: {name}, {when}", she("Потеряла", "Потерял")),
            Moment::LostYoung { .. } => format!("{} {} {}", she("Потеряла", "Потерял"), self.times, plural(u64::from(self.times), ["детёныша", "детёнышей", "детёнышей"])),
            Moment::Fire { by } => format!("{} {}", she("Пережила", "Пережил"), count("пожар", ["пожар", "пожара", "пожаров"], by)),
            Moment::Sickness { by } if self.times == 1 => format!("{} {}", she("Перенесла", "Перенёс"), count("мор", [""; 3], by)),
            Moment::Sickness { by } => format!("{} мор {}", she("Перенесла", "Перенёс"), count("", ["раз", "раза", "раз"], by)),
            Moment::Meteor { by } => format!("{} рядом с метеоритом{}, {when}", she("Уцелела", "Уцелел"), doing_of(by.as_ref())),
            Moment::Healed { by } => format!("Помощь подоспела вовремя: {by}, {when}"),
            Moment::Oldest if gone => format!("{} дольше всех {} своего времени", she("Прожила", "Прожил"), kind.of_many),
            Moment::Oldest => format!("Дольше всех живёт среди {}", kind.of_many),
            Moment::Last if gone => format!("{} на острове из {}", she("Оставалась последней", "Оставался последним"), kind.of_many),
            Moment::Rainbow => format!("{} под радугой", she("Родилась", "Родился")),
            Moment::Moonlit => format!("{} Лунного Оленя, {when}", she("Видела", "Видел")),
            // Of a hundred or of two: which, the child does not know.
            Moment::Hundredth => "Юбилейный малыш в большом роду".to_owned(),
            Moment::Stood { from } if self.times == 1 => format!("{} из схватки со шрамом, {when}. Противник: {}", she("Вышла", "Вышел"), from.to_lowercase()),
            Moment::Stood { .. } => format!("Схваток за спиной: {}, последняя {when}", self.times),
            Moment::Last => format!("{} из {}, но род ожил", she("Оставалась последней", "Оставался последним"), kind.of_many),
        }
    }
}

/// One of an animal's family, for whoever taps it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Relative {
    pub id: u32,
    pub name: String,
    pub alive: bool,
}

/// All that is told of one animal to whoever asks for it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Story {
    pub id: u32,
    pub name: String,
    /// Its kind by its index, and what one of its kind and sex is called.
    pub kind: u8,
    pub called: &'static str,
    pub female: bool,
    pub alive: bool,
    pub age: String,
    /// Its state as on its card, and in a word; empty for none.
    pub state: u8,
    pub state_words: &'static str,
    pub mother: Option<Relative>,
    pub father: Option<Relative>,
    /// Its living young, the first few by name, and how many live and were ever born.
    pub children: Vec<Relative>,
    pub children_alive: usize,
    pub young: u16,
    /// Its life, the weightiest first and its birth last.
    pub lines: Vec<String>,
    /// Who keeps it, as they are shown; empty for no one.
    pub keeper: String,
    /// Its keeper's line: which generation it is, who led it before, and what the line has lived through.
    pub generation: u16,
    pub before: Vec<String>,
    pub line: Vec<String>,
    /// A viewer with no animal of their own may take this one, alone or along with its keepers.
    pub free: bool,
    /// The breed it is of and what sets that apart; empty for none.
    pub breed: String,
    pub breed_why: &'static str,
    /// Where it is, or where it fell; not told of a riddle.
    pub at: Option<[i32; 2]>,
}

impl World {
    /// The part of the open land a place is in, as people say it.
    fn side(&self, p: Vec2) -> &'static str {
        let out = p - self.middle();
        if out.length() < 1000.0 {
            "в самом сердце острова"
        } else if out.x.abs() > out.y.abs() {
            if out.x > 0.0 { "на востоке острова" } else { "на западе острова" }
        } else if out.y > 0.0 {
            "на юге острова"
        } else {
            "на севере острова"
        }
    }

    fn birth(&self, a: &Animal) -> String {
        let (past, she) = (&a.past, |her: &'static str, his: &'static str| if a.female { her } else { his });
        if past.born < 0.0 {
            return "Из самых первых зверей острова".to_owned();
        }
        if past.came > 0.0 {
            return format!("{} из тумана, {}", she("Пришла", "Пришёл"), when(past.came, self.time));
        }
        let season = SEASONS[(past.born / f64::from(SEASON)) as usize % 4][2];
        let year = crate::sky::Sky::year(past.born);
        let place = if past.place == Vec2::ZERO { String::new() } else { format!(" {}", self.side(past.place)) };
        format!("{} {season} {year}-го года{place}", she("Родилась", "Родился"))
    }

    /// An animal's young that live.
    pub(crate) fn children<'a>(&'a self, a: &'a Animal) -> impl Iterator<Item = &'a Animal> {
        self.animals.iter().filter(move |b| b.past.mother == a.id || b.past.father == a.id)
    }

    /// A life in at most `most` lines, the weightiest first, how it began always the last. `gone` when it is over.
    pub(crate) fn life_lines(&self, a: &Animal, gone: bool, most: usize) -> Vec<String> {
        let past = &a.past;
        let she = |her: &'static str, his: &'static str| if a.female { her } else { his };
        let mut lines: Vec<(u8, String)> = Vec::new();
        let last = !gone && self.count(a.kind) == 1;
        if last {
            lines.push((10, format!("{} {} на острове", she("Последняя", "Последний"), called(a.kind, a.female))));
        }
        lines.extend(past.moments.iter().filter(|passed| !(last && passed.what == Moment::Last)).map(|passed| (passed.what.weight(), passed.told(a, self.time, gone))));
        if past.winters > 0 {
            let n = u64::from(past.winters);
            lines.push((if n > 2 { 6 } else { 4 }, format!("{} {n} {}", she("Пережила", "Пережил"), plural(n, ["зиму", "зимы", "зим"]))));
        }
        if a.genes.gift != Gift::Plain {
            lines.push((6, format!("Мутант: {}", words::of_one(a.genes.gift))));
        }
        if past.young > 0 {
            let (n, alive) = (u64::from(past.young), self.children(a).count() as u64);
            let living = match alive {
                0 => String::new(),
                all if all == n && n > 1 => ", все живы".to_owned(),
                some => format!(", {some} {}", plural(some, ["жив", "живы", "живы"])),
            };
            lines.push((3, format!("{} {n} {}{living}", she("Мать", "Отец"), plural(n, ["детёныша", "детёнышей", "детёнышей"]))));
        }
        lines.sort_by_key(|(weight, _)| std::cmp::Reverse(*weight));
        lines.truncate(most.saturating_sub(1));
        lines.into_iter().map(|(_, line)| line).chain([self.birth(a)]).collect()
    }

    /// The state of an animal that a viewer sees at a glance, a number of the feed's; 0 for none.
    #[must_use]
    pub fn state(&self, a: &Animal) -> u8 {
        if self.count(a.kind) == 1 {
            LAST
        } else if a.past.orphan && !a.grown() {
            ORPHAN
        } else if self.chronicle.nursing.contains(&a.id) {
            MOTHER
        } else if a.old() {
            ELDER
        } else {
            0
        }
    }

    /// The story of an animal by its number, living or lately dead; None for one nobody remembers.
    #[must_use]
    pub fn life(&self, id: u32) -> Option<Story> {
        let Some(a) = self.animals.iter().find(|a| a.id == id) else { return self.chronicle.grave(id).map(|grave| grave.story(self.time)) };
        let past = &a.past;
        let relative = |id: u32, name: &str| (id != 0).then(|| Relative { id, name: name.to_owned(), alive: self.animals.iter().any(|b| b.id == id) });
        let children: Vec<Relative> = self.children(a).map(|b| Relative { id: b.id, name: b.name().to_owned(), alive: true }).collect();
        let (state, gift) = (self.state(a), a.genes.gift);
        let line = a.ward.as_ref().and_then(|(key, _)| self.lines.get(key));
        Some(Story {
            id,
            name: self.shown_name(a).to_owned(),
            kind: a.kind as u8,
            called: called(a.kind, a.female),
            female: a.female,
            alive: true,
            age: aged(a.age),
            state,
            state_words: match (state, a.female) {
                (LAST, true) => "последняя на острове",
                (LAST, false) => "последний на острове",
                (ORPHAN, _) => "сирота",
                (MOTHER, _) => "мать с малышами",
                (ELDER, true) => "старая и мудрая",
                (ELDER, false) => "старый и мудрый",
                _ => "",
            },
            mother: relative(past.mother, &past.mother_name),
            father: relative(past.father, &past.father_name),
            children_alive: children.len(),
            children: children.into_iter().take(NAMED).collect(),
            young: past.young,
            lines: self.life_lines(a, false, TOLD),
            keeper: self.keepers(a),
            generation: line.map_or(0, |line| line.generation),
            before: line.map_or_else(Vec::new, |line| line.bearers.iter().map(|b| b.name.clone()).collect()),
            line: line.map_or_else(Vec::new, crate::lines::Line::told),
            free: self.may_take(a),
            // Of a breed by descent and of one by gift the first is told here, the other in the lines above.
            breed: self.strain(a).map_or_else(|| if gift == Gift::Plain { String::new() } else { words::breed(a.kind, gift) }, |s| s.name.clone()),
            breed_why: self.strain(a).map_or(words::of_one(gift), crate::strains::Strain::why),
            at: (!self.riddle(a)).then_some([a.at.x as i32, a.at.y as i32]),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animal::Genes;

    #[test]
    fn words_agree_with_their_numbers_and_seasons() {
        let winters = |n| plural(n, ["зима", "зимы", "зим"]);
        assert_eq!([1, 2, 4, 5, 11, 12, 14, 21, 22, 25, 111, 112].map(winters), ["зима", "зимы", "зимы", "зим", "зим", "зим", "зим", "зима", "зимы", "зим", "зим", "зим"]);
        let season = f64::from(SEASON);
        assert_eq!(when(season * 2.1, season * 2.9), "этой осенью");
        assert_eq!(when(season * 1.5, season * 4.5), "прошлым летом");
        assert_eq!(when(season * 3.5, season * 4.1), "прошлой зимой");
        assert_eq!(when(season * 0.5, season * 4.5), "год назад");
        assert_eq!(when(0.0, season * 8.0), "2 года назад");
        assert_eq!(when(0.0, season * 20.0), "5 лет назад");
        assert_eq!(when(-season * 0.5, season * 0.5), "прошлой зимой");
    }

    #[test]
    fn a_life_is_a_few_moments_long_however_much_happens() {
        let mut past = Past::default();
        let by = || Some("Вася".to_owned());
        for n in 0..500 {
            let at = f64::from(n);
            for what in [
                Moment::Sickness { by: None }, Moment::Fire { by: by() }, Moment::Last, Moment::Oldest, Moment::LostYoung { name: "Ветка".to_owned() },
                Moment::Meteor { by: by() }, Moment::Healed { by: "Маша".to_owned() }, Moment::LostMother { cause: Cause::Killed, hunter: Some(Kind::Wolf), by: None },
            ] {
                past.mark(at, what);
                assert!(past.moments.len() <= MOMENTS);
            }
        }
        // What weighs most is still there, counted.
        assert!(matches!(past.moments.iter().map(|passed| &passed.what).max_by_key(|what| what.weight()), Some(Moment::LostMother { .. })));
        assert_eq!(past.times(&Moment::Healed { by: String::new() }), 500);
        assert_eq!(past.times(&Moment::Sickness { by: None }), 0, "the lightest was let go");
    }

    /// Every way a line can come out, for both sexes of every kind: nothing empty, nothing doubled, not too long.
    #[test]
    fn every_line_of_a_life_reads_well() {
        let mut world = World::new(11, 1);
        world.time = f64::from(YEAR) * 6.3;
        let long = "Константин Константинопо".to_owned();
        for kind in Kind::ALL {
            for female in [true, false] {
                let genes = Genes::first(&mut world.rng);
                let mut a = Animal::new(9000, kind, female, Vec2::new(4000.0, 100.0), 700.0, 0, genes, 0.0);
                for (born, came) in [(-5.0, 0.0), (1300.0, 0.0), (1300.0, 1500.0)] {
                    (a.past.born, a.past.came, a.past.place) = (born, came, a.at);
                    for by in [None, Some(long.clone())] {
                        for times in [1, 2, 5, 21] {
                            for what in [
                                Moment::Sickness { by: by.clone() }, Moment::Fire { by: by.clone() }, Moment::Last, Moment::Oldest, Moment::LostYoung { name: "Веснянка".to_owned() },
                                Moment::Meteor { by: by.clone() }, Moment::Healed { by: long.clone() }, Moment::LostMother { cause: Cause::Killed, hunter: Some(Kind::Wolf), by: by.clone() },
                            ] {
                                (a.past.moments, a.past.winters, a.past.young) = (vec![Passed { at: 1400.0, what, times }], times, times);
                                for gone in [false, true] {
                                    let lines = world.life_lines(&a, gone, TOLD);
                                    assert_eq!(lines.len(), 4, "{lines:?}");
                                    for line in lines {
                                        assert!(line.chars().count() <= 120 && line.chars().next().is_some_and(|c| c.is_uppercase() || c.is_numeric()), "{line}");
                                        assert!(!line.contains("  ") && !line.contains(" ,") && !line.contains("()") && !line.ends_with(' '), "{line:?}");
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
