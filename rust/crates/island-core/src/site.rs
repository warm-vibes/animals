//! What the land comes to have on it that was not there when the world began: what the animals make and leave, what
//! grows of itself, and what a power or a fire has left. Each is of one of these sorts, does something to whoever
//! is beside it, and is told of when the first of its sort appears in a world.

use crate::Kind;
use serde::{Deserialize, Serialize};

/// Saved by its name and sent by its number: a new one goes at the end, and none is renamed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum Sort {
    /// Where a hunter or a hare bears its young, and where a grouse sits.
    Den,
    Nest,
    /// Where many have died.
    Bones,
    /// Grown where a herd kept for years.
    GreatTree,
    Berries,
    Mushrooms,
    Reeds,
    /// Where a meteor fell, and what the rains make of it.
    Crater,
    CraterLake,
    /// What comes up where a wood has burnt.
    Grove,
    /// Trodden by the herds. It is kept by cells and not as a site: here only so that it is told of like the rest.
    Path,
    /// Opened by a long golden age, where no one is told: no one hunts there and the ill get well.
    Glade,
    /// What comes up where the land has burnt again and again. Fire feeds it.
    Emberwood,
}

/// How far from its middle a crater lake is water.
pub const CRATER: f32 = 78.0;

impl Sort {
    pub const ALL: [Self; 13] =
        [Self::Den, Self::Nest, Self::Bones, Self::GreatTree, Self::Berries, Self::Mushrooms, Self::Reeds, Self::Crater, Self::CraterLake, Self::Grove, Self::Path, Self::Glade, Self::Emberwood];

    /// The sort of a number in the feed; none for one this build does not know, which is not drawn.
    #[must_use]
    pub fn of(index: i32) -> Option<Self> {
        Self::ALL.into_iter().find(|sort| *sort as i32 == index)
    }

    /// How far from its middle it does what it does.
    #[must_use]
    pub const fn reach(self) -> f32 {
        match self {
            Self::Den | Self::Nest => 130.0,
            Self::Bones => 240.0,
            Self::GreatTree => 280.0,
            // From so far off it draws the hungry.
            Self::Berries | Self::Mushrooms => 330.0,
            Self::Reeds => 150.0,
            Self::Crater | Self::CraterLake => 120.0,
            Self::Glade => 200.0,
            Self::Grove | Self::Emberwood => 230.0,
            Self::Path => 48.0,
        }
    }

    /// What is said when the first of it appears in a world, and in how few words under the picture. `kind` is whose
    /// it is, for what one kind makes.
    #[must_use]
    pub const fn first(self, kind: Option<Kind>) -> (&'static str, &'static str) {
        match (self, kind) {
            (Self::Den, Some(Kind::Wolf)) => ("Первое волчье логово: волчата рождаются под землёй, там их не достать", "Волчье логово"),
            (Self::Den, Some(Kind::Hare)) => ("Первая заячья нора: зайчата рождаются под землёй, там их не достать", "Заячья нора"),
            (Self::Den, _) => ("Первая лисья нора: лисята рождаются под землёй, там их не достать", "Лисья нора"),
            (Self::Nest, _) => ("Первое гнездо: птенцов прячет трава", "Первое гнездо"),
            (Self::Bones, _) => ("Здесь пали многие. Осталось поле костей, и трава на нём гуще", "Поле костей"),
            (Self::GreatTree, _) => ("Там, где стадо пряталось годами, поднялось Великое дерево. Под ним не страшна стужа", "Великое дерево"),
            (Self::Berries, _) => ("Созрел первый ягодник. Звери разнесут семена дальше", "Первый ягодник"),
            (Self::Mushrooms, _) => ("После дождя встал ведьмин круг. У отведавших грибов рождаются необычные малыши", "Ведьмин круг"),
            (Self::Reeds, _) => ("У воды поднялся камыш. Малышам есть где спрятаться", "Камыши у воды"),
            (Self::Crater, _) => ("От метеорита осталась воронка. Дожди её наполнят", "Воронка от метеорита"),
            (Self::CraterLake, _) => ("Воронка стала озером. Оно не мелеет даже в сушь", "Озеро из воронки"),
            (Self::Grove, _) => ("На гари поднялась новая роща. Таких деревьев здесь ещё не было", "Роща на гари"),
            (Self::Glade, _) => ("На острове открылась тайная поляна. Где она, не знает никто", "Тайная поляна"),
            (Self::Emberwood, _) => ("Земля горела снова и снова, и на ней вырос огнелес. Огонь его только кормит", "Огнелес"),
            (Self::Path, _) => ("Стада протоптали первую тропу. По ней шагают быстрее", "Первая тропа"),
        }
    }

    /// The few of a sort that are told of each time: each is years in the making.
    #[must_use]
    pub const fn rare(self) -> bool {
        matches!(self, Self::GreatTree | Self::CraterLake | Self::Emberwood)
    }

    /// What is said of one more of a rare sort.
    #[must_use]
    pub const fn again(self) -> &'static str {
        match self {
            Self::GreatTree => "Ещё одно Великое дерево поднялось над стадом",
            Self::CraterLake => "Ещё одна воронка стала озером",
            Self::Emberwood => "На старой гари поднялся ещё один огнелес",
            _ => "",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sort_has_its_number_its_reach_and_its_words() {
        for (index, sort) in Sort::ALL.into_iter().enumerate() {
            assert_eq!((sort as usize, Sort::of(index as i32)), (index, Some(sort)));
            assert!(sort.reach() > 0.0);
            let (news, short) = sort.first(None);
            assert!(news.chars().count() < 90 && short.chars().count() < 26, "{news}");
            assert_eq!(sort.rare(), !sort.again().is_empty());
        }
        assert_eq!((Sort::of(-1), Sort::of(200)), (None, None));
    }
}
