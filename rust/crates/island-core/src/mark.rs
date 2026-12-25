//! Marks: the rare large changes an animal may be born with. A mark is seen at a glance, is a gain in one thing
//! and a loss in another, and is handed on to about half of the young. The marks of one kind that spread through
//! it become a breed, whose name is made here by rule.

use crate::rng::mix;
use crate::Kind;
use serde::{Deserialize, Serialize};

/// Saved by its name and sent by its number: a new one goes at the end, and none is renamed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum Mark {
    #[default]
    Plain,
    White,
    Black,
    Golden,
    Giant,
    Dwarf,
    Swift,
    Leggy,
    Shaggy,
    Glowing,
}

/// How many marks there are, the plain one counted.
pub const MARKS: usize = 10;

/// How a mark is said of an animal: «белый», «белые», «белого», «белых»; or a word after its kind, «олень-великан».
enum Word {
    Before([&'static str; 4]),
    After([&'static str; 4]),
}

impl Mark {
    /// Every mark but the plain one.
    pub const RARE: [Self; MARKS - 1] = 
        [Self::White, Self::Black, Self::Golden, Self::Giant, Self::Dwarf, Self::Swift, Self::Leggy, Self::Shaggy, Self::Glowing];

    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// The mark of a number in the feed; one this build does not know is drawn as plain.
    #[must_use]
    pub fn of(index: u8) -> Self {
        Self::RARE.into_iter().find(|m| *m as u8 == index).unwrap_or(Self::Plain)
    }

    #[must_use]
    pub const fn size(self) -> f32 {
        match self {
            Self::Giant => 1.45,
            Self::Dwarf => 0.65,
            _ => 1.0,
        }
    }

    #[must_use]
    pub const fn pace(self) -> f32 {
        match self {
            Self::Swift => 1.2,
            Self::Leggy => 1.1,
            Self::Giant => 0.96,
            Self::Dwarf | Self::Shaggy => 0.94,
            _ => 1.0,
        }
    }

    /// Hunger against a plain one's: the large and the swift are the first to starve in a bare year.
    #[must_use]
    pub const fn eats(self) -> f32 {
        match self {
            Self::Giant => 1.3,
            Self::Swift => 1.18,
            Self::Leggy => 1.12,
            Self::Shaggy | Self::Glowing => 1.05,
            Self::Dwarf => 0.85,
            _ => 1.0,
        }
    }

    /// Its weight in a fight between two of a kind.
    #[must_use]
    pub const fn might(self) -> f32 {
        match self {
            Self::Giant => 1.6,
            Self::Dwarf => 0.7,
            _ => 1.0,
        }
    }

    /// How easily it is seen and brought down against a plain one: a white coat is lost in snow and shines on
    /// grass, a black one is lost at night and shines on snow, gold is seen from afar at any time.
    #[must_use]
    pub const fn seen(self, snow: bool, night: bool) -> f32 {
        match self {
            Self::White => if snow { 0.3 } else { 1.7 },
            Self::Black => if night { 0.4 } else if snow { 1.8 } else { 1.1 },
            Self::Golden => 1.3,
            Self::Giant => 0.85,
            Self::Dwarf => 0.7,
            Self::Leggy => 1.15,
            Self::Shaggy => if snow { 0.75 } else { 1.1 },
            Self::Glowing => if night { 1.6 } else { 1.1 },
            Self::Plain | Self::Swift => 1.0,
        }
    }

    /// How warm its coat is against a plain one's: a stay in frost, a burden in heat.
    #[must_use]
    pub const fn warmth(self) -> f32 {
        if matches!(self, Self::Shaggy) { 1.4 } else { 1.0 }
    }

    /// How much deeper than its kind it wades, in the lakes' level.
    #[must_use]
    pub const fn wades(self) -> f32 {
        if matches!(self, Self::Leggy) { 0.5 } else { 0.0 }
    }

    /// How far it sees against a plain one: by its own light at night.
    #[must_use]
    pub const fn eyes(self, night: bool) -> f32 {
        if matches!(self, Self::Glowing) && night { 1.35 } else { 1.0 }
    }

    /// How wide and how tall it is drawn against its size.
    #[must_use]
    pub const fn shape(self) -> [f32; 2] {
        match self {
            Self::Leggy => [0.96, 1.3],
            Self::Shaggy => [1.26, 1.08],
            _ => [1.0, 1.0],
        }
    }

    /// What the kind's picture is multiplied by, over 256, to be of this mark's colour: each kind's own art needs
    /// its own numbers to come out white. The swift are blue as steel; the large and the small are told by their size,
    /// and there is none for them.
    #[must_use]
    pub const fn tint(self, kind: Kind) -> Option<[u32; 3]> {
        let row = match self {
            Self::White => [[600, 930, 1080], [420, 1150, 1150], [480, 490, 500], [560, 760, 850], [980, 930, 640]],
            Self::Black => [[90, 120, 170], [84, 130, 190], [90, 96, 120], [96, 130, 170], [110, 100, 80]],
            Self::Golden => [[560, 640, 230], [440, 600, 200], [520, 400, 150], [540, 560, 200], [960, 700, 170]],
            Self::Swift => [[330, 650, 940], [170, 620, 900], [230, 320, 450], [270, 490, 730], [520, 640, 600]],
            Self::Glowing => [[300, 900, 900], [220, 1000, 1000], [260, 470, 480], [300, 760, 800], [560, 1000, 760]],
            Self::Plain | Self::Giant | Self::Dwarf | Self::Leggy | Self::Shaggy => return None,
        };
        Some(row[kind.index()])
    }

    /// The light under one while its mark is rare.
    #[must_use]
    pub const fn aura(self) -> [u8; 3] {
        match self {
            Self::Plain => [0; 3],
            Self::White => [196, 226, 255],
            Self::Black => [150, 92, 236],
            Self::Golden => [255, 206, 74],
            Self::Giant => [255, 138, 62],
            Self::Dwarf => [136, 240, 150],
            Self::Swift => [96, 222, 255],
            Self::Leggy => [255, 170, 190],
            Self::Shaggy => [226, 196, 150],
            Self::Glowing => [110, 255, 214],
        }
    }

    /// The name one of this mark goes by, picked by its number; none for a plain one, which has its kind's. There
    /// are few of them, so they are for the first to bear a mark, and a breed goes by its kind's names.
    #[must_use]
    pub fn name(self, female: bool, id: u32) -> Option<&'static str> {
        let names: [[&str; 10]; 2] = match self {
            Self::Plain => return None,
            Self::White => [
                ["Белянка", "Снежка", "Жемчужина", "Метелица", "Льдинка", "Вьюга", "Зимушка", "Лилия", "Лебёдка", "Пороша"],
                ["Беляк", "Снежок", "Иней", "Мороз", "Белый", "Буран", "Лебедь", "Айсберг", "Снеговик", "Декабрь"],
            ],
            Self::Black => [
                ["Чернушка", "Ночка", "Смуглянка", "Сажа", "Полночь", "Тень", "Ворона", "Смола", "Галка", "Мгла"],
                ["Уголёк", "Чернец", "Ворон", "Мрак", "Дёготь", "Грач", "Чёрный", "Чугун", "Антрацит", "Сумрак"],
            ],
            Self::Golden => [
                ["Злата", "Зорька", "Искра", "Янтарка", "Заряна", "Монетка", "Златовласка", "Жар-птица", "Солнышко", "Корона"],
                ["Золотой", "Янтарь", "Луч", "Златогор", "Червонец", "Рассвет", "Самородок", "Царевич", "Дукат", "Огонёк"],
            ],
            Self::Giant => [
                ["Громада", "Глыба", "Скала", "Буря", "Лавина", "Гроза", "Богатырка", "Башня", "Царица", "Крепость"],
                ["Великан", "Исполин", "Богатырь", "Утёс", "Гром", "Титан", "Добрыня", "Силач", "Святогор", "Валун"],
            ],
            Self::Dwarf => [
                ["Кроха", "Малышка", "Крошка", "Кнопка", "Бусинка", "Дюймовочка", "Горошинка", "Пуговка", "Мышка", "Песчинка"],
                ["Малыш", "Карапуз", "Мизинчик", "Гномик", "Горошек", "Напёрсток", "Жёлудь", "Воробей", "Орешек", "Кузнечик"],
            ],
            Self::Swift => [
                ["Стрела", "Молния", "Искорка", "Ласточка", "Пуля", "Ракета", "Комета", "Вьюнка", "Серна", "Быстрина"],
                ["Вихрь", "Стриж", "Ветер", "Скороход", "Сапсан", "Гонец", "Ураган", "Метеор", "Шквал", "Рысак"],
            ],
            Self::Leggy => [
                ["Цапля", "Верба", "Тростинка", "Осинка", "Лоза", "Журавушка", "Ходуля", "Мачта", "Былина", "Антилопа"],
                ["Журавль", "Циркуль", "Каланча", "Аист", "Ходок", "Шест", "Верзила", "Кипарис", "Жираф", "Колокольчик"],
            ],
            Self::Shaggy => [
                ["Шубка", "Пушинка", "Варежка", "Кудряшка", "Рукавичка", "Муфта", "Овчинка", "Копна", "Шапка", "Перинка"],
                ["Тулуп", "Валенок", "Космач", "Леший", "Барашек", "Мохнач", "Стог", "Медведь", "Кудряш", "Домовой"],
            ],
            Self::Glowing => [
                ["Звезда", "Луна", "Лучина", "Венера", "Радуга", "Свеча", "Лампада", "Полярная", "Жемчужная", "Аврора"],
                ["Светлячок", "Месяц", "Маяк", "Светозар", "Сириус", "Фонарь", "Лунь", "Факел", "Юпитер", "Маячок"],
            ],
        };
        let list = names[usize::from(!female)];
        Some(list[(mix(u64::from(id)) % list.len() as u64) as usize])
    }

    const fn word(self) -> Word {
        match self {
            Self::Plain => Word::Before([""; 4]),
            Self::White => Word::Before(["белый", "белые", "белого", "белых"]),
            Self::Black => Word::Before(["чёрный", "чёрные", "чёрного", "чёрных"]),
            Self::Golden => Word::Before(["золотой", "золотые", "золотого", "золотых"]),
            Self::Giant => Word::After(["великан", "великаны", "великана", "великанов"]),
            Self::Dwarf => Word::Before(["крошечный", "крошечные", "крошечного", "крошечных"]),
            Self::Swift => Word::Before(["быстроногий", "быстроногие", "быстроногого", "быстроногих"]),
            Self::Leggy => Word::Before(["длинноногий", "длинноногие", "длинноногого", "длинноногих"]),
            Self::Shaggy => Word::Before(["лохматый", "лохматые", "лохматого", "лохматых"]),
            Self::Glowing => Word::Before(["светящийся", "светящиеся", "светящегося", "светящихся"]),
        }
    }

    fn say(self, form: usize, noun: &str) -> String {
        match self.word() {
            Word::Before(forms) if forms[form].is_empty() => noun.to_owned(),
            Word::Before(forms) => format!("{} {noun}", forms[form]),
            Word::After(forms) => format!("{noun}-{}", forms[form]),
        }
    }

    /// The breed: «белые олени», «зайцы-великаны».
    #[must_use]
    pub fn breed(self, kind: Kind) -> String {
        self.say(1, kind.life().many)
    }

    /// Of the breed: «белых оленей», «зайцев-великанов».
    #[must_use]
    pub fn of_breed(self, kind: Kind) -> String {
        self.say(3, kind.life().of_many)
    }

    /// A newborn one: «белый оленёнок»; and as the one borne: «белого оленёнка».
    #[must_use]
    pub fn young(self, kind: Kind) -> [String; 2] {
        let (young, borne) = match kind {
            Kind::Deer => ("оленёнок", "оленёнка"),
            Kind::Fox => ("лисёнок", "лисёнка"),
            Kind::Wolf => ("волчонок", "волчонка"),
            Kind::Hare => ("зайчонок", "зайчонка"),
            Kind::Grouse => ("птенец", "птенца"),
        };
        [self.say(0, young), self.say(2, borne)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_breed_is_named_by_rule_and_a_number_is_a_mark() {
        assert_eq!(Mark::White.breed(Kind::Deer), "белые олени");
        assert_eq!(Mark::Giant.breed(Kind::Hare), "зайцы-великаны");
        assert_eq!(Mark::Black.of_breed(Kind::Wolf), "чёрных волков");
        assert_eq!(Mark::Giant.of_breed(Kind::Fox), "лис-великанов");
        assert_eq!(Mark::Golden.young(Kind::Fox), ["золотой лисёнок", "золотого лисёнка"]);
        assert_eq!(Mark::Plain.breed(Kind::Deer), "олени");
        for mark in Mark::RARE {
            assert_eq!(Mark::of(mark as u8), mark);
            assert!(mark.name(true, 7).is_some() && mark.aura() != [0; 3] && mark.index() < MARKS);
        }
        assert_eq!((Mark::of(0), Mark::of(200)), (Mark::Plain, Mark::Plain));
    }
}
