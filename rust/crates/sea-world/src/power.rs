//! What can be asked of the sea for stars. For oneself: help that is worth its price and wins nothing outright. For
//! the world: a disbalance, the same for everybody in the water, with an end that is told, and a way for anyone to
//! end it sooner. An act that cannot be done is refused, and its stars go back.

use crate::body::{Edit, Genes, Kind, Place};
use crate::mind;
use crate::lab::No;
use crate::rise;
use crate::skins;
use crate::sea::{Kin, SECOND, Sea, Show};
use crate::space::V;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Power {
    Shield,
    Return,
    Rare,
    Brood,
    Leap,
    Calm,
    Rain,
    Murk,
    Float,
    Honey,
    Whirl,
    Famine,
    Jaws,
    Blood,
    Ocean,
    Huge,
    Giant,
    Wave,
    /// A skin for good: which one is in the target.
    Skin,
    /// Of the heights: see `heights`.
    Comet,
    Rescue,
    Spores,
    Wind,
    StarName,
    /// Of the land: see `shore`.
    Shower,
    Wings,
    Flock,
    Invade,
    Raise,
}

/// Who asks: a player's own number, for what is done to their own creature.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Target {
    pub who: i64,
    /// Which of them, for what there are several of: a skin by its number.
    #[serde(default)]
    pub n: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// Two disbalances at once are the most, and each only once at a time.
    Full,
    /// The asker has no creature in the water it could be done to.
    Nobody,
    /// There is nothing to be brought back, or nothing to be ended.
    Gone,
    /// Somebody is after the asker.
    Chased,
    /// It is the asker's already.
    Had,
    /// The asker has no world yet, or it needs nothing of the kind.
    Low,
    Idle,
    /// The asker is not on the land.
    Dry,
}

impl Refused {
    const ALL: [Self; 8] = [Self::Full, Self::Nobody, Self::Gone, Self::Chased, Self::Low, Self::Idle, Self::Dry, Self::Had];

    /// The word kept with an order that was refused.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Full => "Full",
            Self::Nobody => "Nobody",
            Self::Gone => "Gone",
            Self::Chased => "Chased",
            Self::Had => "Had",
            Self::Low => "Low",
            Self::Idle => "Idle",
            Self::Dry => "Dry",
        }
    }
    #[must_use]
    pub fn of(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|refused| refused.id() == id)
    }
    /// In words for whoever asked.
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::Full => "Сейчас для этого нет места. Попробуй позже",
            Self::Nobody => "Сначала вырасти до клетки",
            Self::Gone => "Сейчас это ни к чему",
            Self::Chased => "Пока за тобой гонятся, тело не меняют",
            Self::Had => "Это уже твоё",
            Self::Low => "Сначала вырасти до своего живого мира",
            Self::Idle => "Сейчас твоему миру это ни к чему",
            Self::Dry => "Сначала выйди на берег",
        }
    }
    /// As the end of a sentence.
    #[must_use]
    pub const fn why(self) -> &'static str {
        match self {
            Self::Full => "вода была уже занята другим",
            Self::Nobody => "твоего существа не было в воде",
            Self::Gone => "отменять или возвращать было нечего",
            Self::Chased => "за тобой гнались",
            Self::Had => "это уже было твоим",
            Self::Low => "у тебя ещё нет живого мира",
            Self::Idle => "твоему миру это было уже ни к чему",
            Self::Dry => "тебя не было на суше",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Done {
    /// What everybody is told.
    pub text: String,
}

/// A disbalance that goes on.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Mod {
    pub power: Power,
    pub by: String,
    pub till: u32,
}

impl Power {
    pub const ALL: [Self; 29] = [
        Self::Shield, Self::Return, Self::Rare, Self::Brood, Self::Leap, Self::Rain, Self::Murk, Self::Float, Self::Honey, Self::Whirl, Self::Famine, Self::Jaws, Self::Blood, Self::Ocean, Self::Huge,
        Self::Giant, Self::Wave, Self::Calm, Self::Comet, Self::Rescue, Self::Spores, Self::Wind, Self::StarName, Self::Shower, Self::Wings, Self::Flock, Self::Invade, Self::Raise, Self::Skin,
    ];

    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Shield => "shield",
            Self::Return => "return",
            Self::Rare => "rare",
            Self::Brood => "brood",
            Self::Leap => "leap",
            Self::Calm => "calm",
            Self::Rain => "rain",
            Self::Murk => "murk",
            Self::Float => "float",
            Self::Honey => "honey",
            Self::Whirl => "whirl",
            Self::Famine => "famine",
            Self::Jaws => "jaws",
            Self::Blood => "blood",
            Self::Ocean => "ocean",
            Self::Huge => "huge",
            Self::Giant => "giant",
            Self::Wave => "wave",
            Self::Skin => "skin",
            Self::Comet => "comet",
            Self::Rescue => "rescue",
            Self::Spores => "spores",
            Self::Wind => "wind",
            Self::StarName => "star",
            Self::Shower => "shower",
            Self::Wings => "wings",
            Self::Flock => "flock",
            Self::Invade => "invade",
            Self::Raise => "raise",
        }
    }

    #[must_use]
    pub fn of(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|power| power.id() == id)
    }

    /// Its name, what will happen and to whom, and what may come of it.
    #[must_use]
    pub const fn words(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Shield => ("Щит", "Минуту тебя никто не укусит, но и ты кусать не сможешь", "Успеешь уйти или наесться"),
            Self::Return => ("Вернуться", "Оживёшь, где съели: тело и съеденное при тебе, минуту кусаешь втрое сильнее", "Найди обидчика"),
            Self::Rare => ("Дар глубин", "Сразу выберешь одну из трёх редких клеток", "Есть для этого не нужно"),
            Self::Brood => ("Выводок", "Родятся трое детёнышей, полторы минуты их не тронут", "Род продолжат они"),
            Self::Leap => ("Мутация", "Сразу покажет три новых тела из твоих клеток", "Возьмёшь одно или оставишь своё"),
            Self::Calm => ("Стоп", "Всё, что сейчас творится с водой, прекратится", "Мир вернётся как был"),
            Self::Rain => ("Дождь еды", "С поверхности посыплются три сотни крошек", "Еда на всех"),
            Self::Murk => ("Чернила", "Полминуты никто не видит дальше носа", "Хищники теряют добычу"),
            Self::Float => ("Невесомость", "Минуту всех тянет вверх и крутит", "Кто с плавниками, тот правит"),
            Self::Honey => ("Мёд", "Полминуты вода густая: все еле ползут", "Рывок решает всё"),
            Self::Whirl => ("Вихрь", "Полминуты всех сносит в одну воронку", "Едоки и еда в одной куче"),
            Self::Famine => ("Голод", "Половина крошек пропадёт, минуту новых не будет", "Все посмотрят друг на друга"),
            Self::Jaws => ("Обмен пастями", "Минуту кусают те, у кого пасти нет, а зубастые беззубы", "Добыча мстит"),
            Self::Blood => ("Красная луна", "Минуту охотятся все на всех, даже свои", "Только начавших не трогают"),
            Self::Ocean => ("Вдох океана", "В воде разом прибавится кислорода: дышащие станут сильнее", "За час он уйдёт, если его не держит жизнь"),
            Self::Huge => ("Все огромные", "Минуту каждый в воде вдвое больше", "Тесно будет всем"),
            Self::Giant => ("Твой гигант", "Полторы минуты лагуну обходит гигант с твоим именем", "Его пасть открыта"),
            Self::Skin => ("Окрас", "Наденешь узор, и он твой навсегда", "Останется в каждой новой жизни"),
            Self::Wave => ("Волна мутаций", "Все дикие в воде разом изменятся", "Такого никто ещё не видел"),
            Self::Comet => ("Комета", "Комета упадёт в твой мир: прибавит воды, а жар удара подтопит лёд", "Моря вернутся"),
            Self::Rescue => ("Спасти мир", "Тепло, моря, воздух и жизнь твоего мира сразу вернутся к середине", "Держать его дальше тебе"),
            Self::Spores => ("Дождь спор", "Сразу созреют три споры: бросай их к трём звёздам", "Приживутся ли, решит отбор"),
            Self::Wind => ("Попутный ветер", "Твоя ближняя к цели спора долетит сейчас же", "Отбор на звезде начнётся сразу"),
            Self::StarName => ("Имя звезды", "Самая старая из твоих звёзд без имени получит твоё имя для всех", "Его увидит каждый в небе"),
            Self::Shower => ("Ливень", "Все кусты суши сразу в плодах, а пожар и сушь кончатся", "Угощай любое племя"),
            Self::Wings => ("Крылья", "Три минуты умеешь летать: держи «Полёт», отпусти и планируй", "И над морем тоже"),
            Self::Flock => ("Стая", "Трое чужих спутников идут с тобой три минуты, поют и кусают за тебя", "Песня впятеро слышнее"),
            Self::Invade => ("Гигант с моря", "На сушу выйдет гигант и пойдёт к гнезду: прогнать его можно вместе", "Награда всем, кто помог"),
            Self::Raise => ("Поднять остров", "Суша сразу вырастет на ступень: новая земля, кусты и место на годы", "Твоё имя на ней навсегда"),
        }
    }

    #[must_use]
    pub const fn stars(self) -> u32 {
        match self {
            Self::Shield | Self::Calm | Self::Wind => 25,
            Self::Rain | Self::Murk | Self::Shower | Self::Skin => 35,
            Self::Return | Self::Comet | Self::Wings => 40,
            Self::Float | Self::Honey => 50,
            Self::Rare | Self::Whirl | Self::Rescue | Self::Flock => 60,
            Self::Brood | Self::Famine | Self::Jaws | Self::Spores => 75,
            Self::Leap | Self::Blood | Self::StarName => 100,
            Self::Ocean | Self::Invade => 120,
            Self::Huge => 150,
            Self::Giant | Self::Raise => 250,
            Self::Wave => 500,
        }
    }

    /// For the asker alone, not for the world.
    #[must_use]
    pub const fn own(self) -> bool {
        matches!(self, Self::Shield | Self::Return | Self::Rare | Self::Brood | Self::Leap | Self::Comet | Self::Rescue | Self::Spores | Self::Wind | Self::Wings | Self::Flock | Self::Skin)
    }

    /// What it costs for this target, in stars: skins are not all of one price.
    #[must_use]
    pub fn price(self, target: Target) -> u32 {
        if self == Self::Skin { skins::of(target.n).map_or(self.stars(), |skin| skin.1) } else { self.stars() }
    }

    /// How it is called on a bill.
    #[must_use]
    pub fn title(self, target: Target) -> String {
        let skin = skins::of(target.n).filter(|_| self == Self::Skin);
        skin.map_or_else(|| self.words().0.to_owned(), |skin| format!("Окрас «{}»", skin.0))
    }

    #[must_use]
    pub const fn ashore(self) -> bool {
        matches!(self, Self::Shower | Self::Wings | Self::Flock | Self::Invade | Self::Raise)
    }

    /// Where it is of use, for the page to show it there: in the water, on the land or above it.
    #[must_use]
    pub const fn of_place(self) -> &'static str {
        if self.ashore() { "land" } else if self.high() { "high" } else { "sea" }
    }

    /// Of the worlds and the stars above the land.
    #[must_use]
    pub const fn high(self) -> bool {
        matches!(self, Self::Comet | Self::Rescue | Self::Spores | Self::Wind | Self::StarName)
    }

    /// How long it goes on; none for what is done at once.
    #[must_use]
    pub const fn lasts(self) -> Option<u32> {
        match self {
            Self::Murk | Self::Honey | Self::Whirl => Some(30 * SECOND),
            Self::Float | Self::Famine | Self::Jaws | Self::Blood | Self::Huge => Some(60 * SECOND),
            _ => None,
        }
    }
}

impl Sea {
    /// Whether this goes on now.
    #[must_use]
    pub fn has(&self, power: Power) -> bool {
        self.mods.iter().any(|m| m.power == power)
    }

    /// Whether it could be done just now.
    ///
    /// # Errors
    /// When not, and why.
    pub fn fits(&self, power: Power, target: Target) -> Result<(), Refused> {
        let me = self.players.get(&target.who);
        let own = me.and_then(|p| self.find(p.creature)).filter(|c| !c.cells.is_empty());
        match power {
            Power::Return => match me {
                Some(p) if p.fallen.as_ref().is_some_and(|f| self.tick.saturating_sub(f.when) < 180 * SECOND) => Ok(()),
                _ => Err(Refused::Gone),
            },
            Power::Calm => if self.mods.is_empty() { Err(Refused::Gone) } else { Ok(()) },
            Power::Giant => if self.all.iter().any(|c| c.guest) || self.show.kin == Kin::Giant && self.tick + 30 * SECOND > self.show.from { Err(Refused::Full) } else { Ok(()) },
            Power::Ocean => if self.air.mean() > 0.9 { Err(Refused::Full) } else { Ok(()) },
            Power::Rare => match own {
                Some(c) if c.cells.len() < me.map_or(0, |p| rise::of(p.rung).cells) => Ok(()),
                Some(_) => Err(Refused::Full),
                None => Err(Refused::Nobody),
            },
            Power::Skin => match me {
                None => Err(Refused::Nobody),
                Some(_) if skins::of(target.n).is_none() => Err(Refused::Gone),
                Some(p) if p.skins.contains(&target.n) => Err(Refused::Had),
                Some(_) => Ok(()),
            },
            Power::Leap => match self.at_ease(target.who) {
                Ok(_) => Ok(()),
                Err(No::Chased) => Err(Refused::Chased),
                Err(_) => Err(Refused::Nobody),
            },
            power if power.high() => self.height_fits(power, target.who),
            power if power.ashore() => self.land_fits(power, target.who),
            power if power.own() => own.map(|_| ()).ok_or(Refused::Nobody),
            power if power.lasts().is_some() && (self.mods.len() >= 2 || self.has(power)) => Err(Refused::Full),
            _ => Ok(()),
        }
    }

    /// Does it, for `by`, and tells everybody.
    ///
    /// # Errors
    /// When it cannot be done, and why; nothing has happened then.
    pub fn cast(&mut self, power: Power, target: Target, by: &str) -> Result<Done, Refused> {
        self.fits(power, target)?;
        let id = self.players.get(&target.who).map_or(0, |p| p.creature);
        let mut luck = self.luck;
        match power {
            power if power.high() => self.height_cast(power, target.who),
            power if power.ashore() => self.land_cast(power, target.who),
            Power::Shield => {
                if let Some(c) = self.all.iter_mut().find(|c| c.id == id) {
                    c.safe = 60 * SECOND as u16;
                }
            }
            Power::Return => self.back(target.who),
            Power::Skin => {
                if let Some(p) = self.players.get_mut(&target.who) {
                    p.skins.push(target.n);
                }
                let _ = self.dress(target.who, target.n);
            }
            Power::Rare => {
                let mut three = Vec::new();
                while three.len() < 3 {
                    let kind = [Kind::Shell, Kind::Gland, Kind::Light, Kind::Bud, Kind::Jaw, Kind::Fin][luck.below(6)];
                    if !three.iter().any(|e| matches!(e, Edit::Add(k, _) if *k == kind)) {
                        three.push(Edit::Add(kind, Place::Around));
                    }
                }
                if let Some(p) = self.players.get_mut(&target.who) {
                    (p.offer, p.gift) = (three, true);
                }
            }
            Power::Brood => {
                let had = self.all.len();
                (0..3).for_each(|_| self.child(id));
                // Bought young are let grow up a little.
                let line = self.find(id).map_or(0, |c| c.line);
                let from = had.saturating_sub(3);
                self.all.iter_mut().skip(from).filter(|c| c.line == line && c.parent == id).for_each(|c| c.safe = c.safe.max(90 * SECOND as u16));
            }
            // Three bodies are shown; which is taken, or none, is theirs to say.
            Power::Leap => drop(self.look(target.who, false)),
            Power::Calm => {
                for m in std::mem::take(&mut self.mods) {
                    self.end(m.power);
                }
            }
            Power::Rain => {
                let bay = self.bay();
                for _ in 0..320 {
                    let at = luck.place(bay);
                    self.crumb(V { y: bay.deep - 2.0 - luck.part() * 9.0, ..at }, 1.0);
                }
            }
            Power::Ocean => self.air.shift(0.04),
            Power::Giant => {
                self.show = Show { kin: Kin::Giant, from: self.tick + 1, till: self.tick + 90 * SECOND, ..self.show };
                self.patron = by.to_owned();
            }
            Power::Wave => {
                let most = self.bay().cells;
                for c in self.all.iter_mut().filter(|c| c.owner == 0 && !c.guest) {
                    c.genes = c.genes.leapt(&mut luck);
                    let grown = c.cells.len().max(4).min(most);
                    c.raised(grown);
                }
            }
            Power::Famine => {
                for n in 0..self.crumbs.len() {
                    if self.crumbs[n].is_some() && luck.part() < 0.5 {
                        self.crumbs[n] = None;
                        self.gone.push((n as u16, 0));
                    }
                }
            }
            Power::Huge => self.all.iter_mut().filter(|c| !c.guest).for_each(|c| c.big = 1.9 * rise::large(c.rung)),
            _ => {}
        }
        // What was done above may have used luck too: both go on.
        self.luck.0 = self.luck.0.wrapping_add(luck.0);
        if let Some(long) = power.lasts() {
            self.mods.push(Mod { power, by: by.to_owned(), till: self.tick + long });
        }
        let text = format!("{by}: {}", power.words().0);
        if power.own() { self.tell(text.clone()) } else { self.marvel(text.clone()) }
        Ok(Done { text })
    }

    fn end(&mut self, power: Power) {
        if power == Power::Huge {
            self.all.iter_mut().filter(|c| !c.guest).for_each(|c| c.big = rise::large(c.rung));
        }
    }

    /// Ends what has gone on for its time.
    pub(crate) fn fade(&mut self) {
        let tick = self.tick;
        let over: Vec<Power> = self.mods.iter().filter(|m| m.till <= tick).map(|m| m.power).collect();
        self.mods.retain(|m| m.till > tick);
        for power in over {
            self.end(power);
        }
    }
}

impl Genes {
    /// A leap: not one mistake but many at once.
    #[must_use]
    pub fn leapt(&self, luck: &mut crate::space::Luck) -> Self {
        let mut to = self.clone();
        for _ in 0..7 {
            to = to.copied(luck).0;
        }
        to.hue = to.hue.wrapping_add(40 + luck.below(120) as u8);
        if luck.part() < 0.5 {
            to.mind = mind::any(luck);
        }
        to
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sea::Ask;

    fn sea() -> Sea {
        let mut sea = Sea::new(8);
        sea.all.retain(|c| c.able.bite <= 0.0);
        sea.ask(Ask::Enter { who: 7, name: "Вася".into(), guest: false });
        let id = sea.players[&7].creature;
        sea.all.iter_mut().find(|c| c.id == id).unwrap().raised(1);
        sea.players.get_mut(&7).unwrap().rung = 4;
        sea
    }

    #[test]
    fn every_act_has_its_name_and_is_done() {
        for power in Power::ALL {
            assert_eq!(Power::of(power.id()), Some(power));
            let (label, note, hope) = power.words();
            assert!(label.chars().count() <= 14 && note.chars().count() < 90 && hope.chars().count() < 60, "{label}");
            assert!((15..=1000).contains(&power.stars()));
            let mut sea = sea();
            let me = Target { who: 7, n: 1 };
            if power.high() {
                assert_eq!(sea.fits(power, me), Err(Refused::Low));
                crate::heights::tests::ready(&mut sea, 7);
            }
            if power.ashore() {
                assert_eq!(sea.fits(power, me), Err(Refused::Dry));
                sea.ask(Ask::Shore { who: 7, free: true });
                sea.step();
            }
            if power == Power::Calm {
                sea.cast(Power::Huge, me, "Аня").unwrap();
            }
            if power == Power::Return {
                assert_eq!(sea.cast(power, me, "Вася"), Err(Refused::Gone));
                let id = sea.players[&7].creature;
                sea.all.iter_mut().find(|c| c.id == id).unwrap().hp = -1.0;
                sea.step();
            }
            let done = sea.cast(power, me, "Вася").unwrap();
            assert!(done.text.starts_with("Вася: "));
            (0..100 * SECOND).for_each(|_| sea.step());
            let odd: Vec<_> = sea.all.iter().filter(|c| !c.guest && c.big != 1.0).map(|c| (c.id, c.owner, c.rung, c.big)).collect();
            assert!(sea.mods.is_empty() && odd.is_empty(), "{label} ends: {odd:?} {}", sea.mods.len());
        }
    }

    #[test]
    fn a_disbalance_is_one_of_two_and_can_be_ended() {
        let (mut sea, me) = (sea(), Target { who: 7, n: 0 });
        assert_eq!(sea.fits(Power::Calm, me), Err(Refused::Gone));
        sea.cast(Power::Huge, me, "А").unwrap();
        assert_eq!(sea.fits(Power::Huge, me), Err(Refused::Full));
        sea.cast(Power::Blood, me, "Б").unwrap();
        assert_eq!(sea.fits(Power::Float, me), Err(Refused::Full));
        sea.cast(Power::Calm, me, "В").unwrap();
        assert!(sea.mods.is_empty() && sea.all.iter().all(|c| c.big == 1.0));
        assert_eq!(sea.fits(Power::Shield, Target { who: 99, n: 0 }), Err(Refused::Nobody));
    }
}
