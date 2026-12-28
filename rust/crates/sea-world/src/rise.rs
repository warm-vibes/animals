//! The ladder a player climbs, from a strand to the largest thing in the water, and round again. Each rung gives one
//! thing that is felt at once and seen on the body, and opens something to fear or somewhere to go. What it takes is
//! food: all that is eaten counts. A rung is the line's and not the body's: the child who goes on keeps it.
//!
//! What a rung gives is done where it belongs, by asking `at_least` or by the numbers here; nothing is only a name.

use crate::body::{Edit, Genes, Kind, Place};
use crate::space::Luck;

/// One rung: what it is called, what it takes to leave it, how many cells it has room for, and its words: the gift,
/// as the end of «ещё 9 крошек: …», how it is used, and what comes with it.
#[derive(Debug, Clone, Copy, serde::Serialize)]
pub struct Rung {
    pub name: &'static str,
    #[serde(skip)]
    pub food: f32,
    #[serde(skip)]
    pub cells: usize,
    pub gift: &'static str,
    pub how: &'static str,
    pub fear: &'static str,
}

const fn rung(name: &'static str, food: f32, cells: usize, gift: &'static str, how: &'static str, fear: &'static str) -> Rung {
    Rung { name, food, cells, gift, how, fear }
}

pub const RUNGS: [Rung; 17] = [
    rung("Нить", 8.0, 0, "ты живая", "Плыви на светлые крошки", "Пока тебя никто не тронет"),
    rung("Клетка", 14.0, 2, "сомкнётся оболочка", "Наелась и растёшь: выбирай, что вырастить", "Вокруг плавают большие"),
    rung("Комочек", 26.0, 4, "научишься рывку", "Кнопка «Рывок» бросает тебя вперёд", "Скоро тебя заметят"),
    rung("Плавунец", 40.0, 6, "вырастут плавники, поплывёшь быстрее", "Теперь ты быстрее многих: догоняй крошки", "На дне темнее, там своя еда"),
    rung("Глазастик", 75.0, 8, "увидишь дальше", "Вода видна дальше, хищник виден раньше", "Хищники теперь видят и тебя"),
    rung("Кусака", 110.0, 10, "сможешь кусать", "Плыви пастью на того, кто меньше: он станет едой", "Кого укусишь, тот ответит"),
    rung("Червь", 150.0, 13, "станешь длиннее, рывок будет чаще", "Рывок возвращается за три секунды", "Длинное тело легче укусить"),
    rung("Панцирный", 300.0, 15, "панцирь: укусы вдвое слабее", "Можно идти туда, где кусают", "Шипы ранят и сквозь панцирь"),
    rung("Дышащий", 500.0, 18, "задышишь: крошки сытнее вдвое", "Ешь то же, растёшь быстрее", "Из-за жара тебя видно издалека"),
    rung("Охотник", 650.0, 20, "укус вдвое сильнее, добыча лечит", "Бей тех, кто с тебя ростом", "Другие охотники делят воду"),
    rung("Светящийся", 1000.0, 23, "загоришься: еда поплывёт к тебе", "Свет тянет крошки издалека, ночь не страшна", "В темноте ты виден всем"),
    rung("Стайный", 3200.0, 25, "детёныши станут биться рядом", "Кого кусаешь ты, кусают и они", "Стае нужно больше еды"),
    rung("Ядовитый", 4100.0, 28, "яд в укусе, чернила от чужого", "Укусил и отплыви: яд доделает", "Ядовитых бьют первыми"),
    rung("Глубинный", 4700.0, 31, "станешь кормиться у горячих жерл", "Держись у жерла на дне: оно кормит само", "У жерл живут чужие"),
    rung("Хозяин рифа", 5300.0, 34, "мелкие хищники станут бояться", "Кто меньше тебя, тот не нападёт", "Остались только крупные"),
    rung("Исполин", 6000.0, 37, "вырастешь на треть, малых глотаешь целиком", "Малого не надо кусать дважды", "Тебя видит весь залив"),
    rung("Левиафан", 0.0, 40, "станешь больше всех, рывок раскидает воду", "Рывок отбрасывает всех рядом. Бейся с гигантом", "Больше тебя только гигант"),
];

/// The rungs by what they give, counted from 1 as a player counts them.
pub const DASH: u8 = 3;
pub const FINS: u8 = 4;
pub const EYES: u8 = 5;
pub const BITE: u8 = 6;
pub const LONG: u8 = 7;
pub const SHELL: u8 = 8;
pub const BREATH: u8 = 9;
pub const HUNTER: u8 = 10;
pub const LIGHT: u8 = 11;
pub const FLOCK: u8 = 12;
pub const VENOM: u8 = 13;
pub const DEEP: u8 = 14;
pub const LORD: u8 = 15;
pub const HUGE: u8 = 16;
pub const TOP: u8 = 17;
/// The first rung on which teeth are for a player too.
pub const HUNTED: u8 = EYES;

/// The rung a player stands on; before the first there is none.
#[must_use]
pub fn of(rung: u8) -> &'static Rung {
    &RUNGS[usize::from(rung.clamp(1, TOP)) - 1]
}

/// What there is to do with a rung's gift, at once: its words, how many times, and what counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Deed {
    Grow,
    Eat,
    Dash,
    Escape,
    Bite,
    Survive,
    Kill,
    /// Bitten together with the young.
    Pack,
    Vent,
    /// A smaller hunter is close, and does nothing.
    Awe,
    Whole,
    Throw,
}

/// The deed of each rung from the second on.
const DEEDS: [(&str, u16, Deed); 16] = [
    ("Вырасти на одну часть", 1, Deed::Grow),
    ("Сделай рывок", 1, Deed::Dash),
    ("Догони 12 крошек", 12, Deed::Eat),
    ("Уйди от хищника", 1, Deed::Escape),
    ("Укуси кого-нибудь", 1, Deed::Bite),
    ("Сделай три рывка", 3, Deed::Dash),
    ("Уйди от хищника целым", 1, Deed::Survive),
    ("Съешь 25 крошек", 25, Deed::Eat),
    ("Победи одну добычу", 1, Deed::Kill),
    ("Собери светом 40 крошек", 40, Deed::Eat),
    ("Укуси троих вместе с детёнышем", 3, Deed::Pack),
    ("Отрави и победи добычу", 1, Deed::Kill),
    ("Покормись у жерла", 10, Deed::Vent),
    ("Подплыви к мелкому хищнику", 1, Deed::Awe),
    ("Проглоти кого-нибудь целиком", 1, Deed::Whole),
    ("Раскидай троих рывком", 3, Deed::Throw),
];

/// The deed of a rung; the first has none but to eat.
#[must_use]
pub fn deed(rung: u8) -> Option<(&'static str, u16, Deed)> {
    DEEDS.get(usize::from(rung).checked_sub(2)?).copied()
}

/// The part of a rung's food that its deed is worth.
pub const WORTH: f32 = 0.12;

/// How large a body of this rung is for its cells.
#[must_use]
pub const fn large(rung: u8) -> f32 {
    match rung {
        HUGE => 1.35,
        TOP => 1.7,
        _ => 1.0,
    }
}

/// The part of a rung a line loses when nobody of it is left to go on, and the most of it in food: a couple of minutes
/// of eating, however high it stands. More, and those who die often would never get up at all.
pub const LOSS: f32 = 0.35;
pub const MOST: f32 = 70.0;

/// Where a line stands after a death: with a child to go on it loses a little of what was eaten; with none a part of a
/// rung, which may bring it one down and never more.
#[must_use]
pub fn after(rung: u8, eaten: f32, heir: bool) -> (u8, f32) {
    if heir || rung < 3 {
        return (rung, (eaten - 25.0).max(eaten * 0.5));
    }
    let left = eaten - if rung == TOP { MOST } else { (LOSS * of(rung).food).min(MOST) };
    if left >= 0.0 { (rung, left) } else { (rung - 1, (of(rung - 1).food + left).max(0.0)) }
}

/// How much more all food counts for a line that has gone round so many times.
#[must_use]
pub fn round(rounds: u16) -> f32 {
    0.25f32.mul_add(f32::from(rounds.min(8)), 1.0)
}

/// The rung a line kept by an older server stood on, by the most cells it had.
#[must_use]
pub fn by_cells(record: u16) -> u8 {
    let up = RUNGS.iter().skip(1).filter(|r| r.cells <= usize::from(record)).count() as u8;
    // Below the top: that is reached by climbing.
    if record == 0 { 1 } else { (1 + up).clamp(2, HUGE) }
}

/// Which organs a player may be offered on a rung: none before the rung that is about them.
#[must_use]
pub const fn grows(rung: u8, kind: Kind) -> bool {
    rung >= match kind {
        Kind::Jaw | Kind::Spike => BITE,
        Kind::Shell => SHELL,
        Kind::Light => LIGHT,
        Kind::Gland => VENOM,
        _ => 0,
    }
}

/// Puts a rung's gift on the body, where it is not there already.
pub fn adorn(genes: &mut Genes, rung: u8, luck: &mut Luck) {
    let part = match rung {
        FINS => Some((Kind::Fin, Place::Sides)),
        EYES => Some((Kind::Eye, Place::Front)),
        BITE => Some((Kind::Jaw, Place::Front)),
        SHELL => Some((Kind::Shell, Place::Sides)),
        LIGHT => Some((Kind::Light, Place::Front)),
        VENOM => Some((Kind::Gland, Place::Sides)),
        LORD => Some((Kind::Spike, Place::Around)),
        _ => None,
    };
    if let Some((kind, place)) = part.filter(|(kind, _)| !genes.parts.iter().any(|p| p.kind == *kind)) {
        genes.edit(Edit::Add(kind, place), luck);
    }
    match rung {
        LONG => (0..2).for_each(|_| genes.edit(Edit::Longer(0), luck)),
        BREATH => genes.ways[2] = genes.ways[2].max(0.7),
        DEEP => genes.ways[3] = genes.ways[3].max(0.8),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ladder_only_goes_up_and_every_rung_says_what_it_gives() {
        for (n, pair) in RUNGS.windows(2).enumerate() {
            assert!(pair[1].cells > pair[0].cells && (pair[1].food > pair[0].food || n == 15));
        }
        for r in &RUNGS {
            assert!(r.name.chars().count() <= 11 && r.gift.chars().count() <= 46 && r.how.chars().count() <= 52 && r.fear.chars().count() <= 36, "{}", r.name);
        }
        assert_eq!((by_cells(0), by_cells(1), by_cells(6), by_cells(40)), (1, 2, 4, 16));
    }

    #[test]
    fn a_death_is_never_more_than_a_rung() {
        assert_eq!(after(9, 500.0, true), (9, 475.0));
        assert_eq!(after(9, 500.0, false), (9, 430.0));
        for rung in 3..=TOP {
            let (down, eaten) = after(rung, 0.0, false);
            assert!(down == rung - 1 && eaten > 0.0 && eaten < of(down).food, "{rung}");
        }
        assert_eq!(after(2, 0.0, false).0, 2);
    }

    #[test]
    fn a_gift_is_seen_on_the_body() {
        let mut luck = Luck(3);
        let mut genes = Genes::first(&mut luck);
        for rung in 1..=TOP {
            adorn(&mut genes, rung, &mut luck);
        }
        for kind in [Kind::Fin, Kind::Eye, Kind::Jaw, Kind::Shell, Kind::Light, Kind::Gland, Kind::Spike] {
            assert!(genes.parts.iter().any(|p| p.kind == kind), "{kind:?}");
        }
        assert!(genes.parts[0].long == 3 && genes.ways[2] > 0.6 && genes.ways[3] > 0.6);
    }
}
