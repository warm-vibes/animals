//! Families: who was whose child, what each is called, and whose line stands highest.

use crate::sea::{Player, Sea};
use crate::space::Luck;
use serde::{Deserialize, Serialize};

/// The most of a family that is remembered.
const FAMILY: usize = 36;

/// One of a player's line, living or not.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Kinsman {
    pub id: u16,
    pub parent: u16,
    pub name: String,
    pub hue: u8,
    /// The most cells it had, and when it was born and died, in steps of the sea; 0 while it lives.
    pub cells: u16,
    pub born: u32,
    pub died: u32,
    pub by: String,
    /// A player has led it.
    pub led: bool,
}

/// A line as the list of the highest shows it.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Rank {
    pub name: String,
    pub cells: u16,
    pub alive: u16,
    pub kills: u32,
    #[serde(default)]
    pub status: u8,
}

/// A name for one just born: soft, short and its own.
#[must_use]
pub fn nick(luck: &mut Luck) -> String {
    const ONE: [&str; 20] = ["Бу", "Мо", "Лю", "Ки", "Зу", "Па", "Ту", "Ро", "Не", "Гу", "Ши", "Во", "Да", "Фи", "Ло", "Ры", "Со", "Чу", "Ми", "Хо"];
    const TWO: [&str; 16] = ["ля", "ня", "зик", "лик", "ша", "мба", "ська", "пс", "рт", "ндя", "ник", "мка", "ф", "ка", "рик", "сь"];
    let first = ONE[luck.below(ONE.len())];
    let middle = if luck.part() < 0.3 { ONE[luck.below(ONE.len())].to_lowercase() } else { String::new() };
    format!("{first}{middle}{}", TWO[luck.below(TWO.len())])
}

impl Player {
    /// Remembers one just born; the oldest dead are forgotten first.
    pub(crate) fn remember(&mut self, one: Kinsman) {
        self.family.push(one);
        while self.family.len() > FAMILY {
            let gone = self.family.iter().position(|k| k.died > 0).unwrap_or(0);
            self.family.remove(gone);
        }
    }

    pub(crate) fn bury(&mut self, id: u16, cells: usize, when: u32, by: String) {
        if let Some(k) = self.family.iter_mut().rev().find(|k| k.id == id && k.died == 0) {
            (k.died, k.by) = (when.max(1), by);
            k.cells = k.cells.max(cells as u16);
        }
    }
}

impl Sea {
    /// A player's family as it stands, with the sizes of the living as they are now.
    #[must_use]
    pub fn family(&self, who: i64) -> Vec<Kinsman> {
        let Some(player) = self.players.get(&who) else { return Vec::new() };
        let mut all = player.family.clone();
        for k in all.iter_mut().filter(|k| k.died == 0) {
            if let Some(c) = self.find(k.id) {
                k.cells = k.cells.max(c.cells.len() as u16);
                k.name.clone_from(&c.nick);
            }
            k.led |= k.id == player.creature;
        }
        all
    }

    /// The ten lines that stand highest now: by the largest of the living, then by whom they ate.
    pub(crate) fn rank(&mut self) {
        let mut top: Vec<Rank> = self.players.iter().filter(|(_, p)| !p.guest).filter_map(|(who, p)| {
            let own = self.all.iter().filter(|c| c.owner == *who);
            let (alive, cells) = own.fold((0, 0), |(n, most), c| (n + 1, most.max(c.cells.len())));
            (alive > 0 && cells > 0).then(|| Rank { name: p.name.clone(), cells: cells as u16, alive, kills: p.kills, status: p.status })
        }).collect();
        top.sort_by(|a, b| (b.cells, b.kills, b.alive).cmp(&(a.cells, a.kills, a.alive)).then_with(|| a.name.cmp(&b.name)));
        top.truncate(10);
        self.top = top;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sea::Ask;

    #[test]
    fn a_family_is_remembered_named_and_written_of() {
        let mut sea = Sea::new(3);
        sea.ask(Ask::Enter { who: 7, name: "Вася".into(), guest: false });
        let id = sea.players[&7].creature;
        sea.all.iter_mut().find(|c| c.id == id).unwrap().raised(1);
        sea.child(id);
        sea.child(id);
        let family = sea.family(7);
        assert_eq!((family.len(), family[1].parent, family[0].led), (3, id, true));
        assert!(family.iter().all(|k| k.name.chars().count() >= 2 && k.died == 0));
        sea.ask(Ask::Name { who: 7, name: "Клёцка".into() });
        assert_eq!(sea.family(7)[0].name, "Клёцка");
        sea.rank();
        assert_eq!((sea.top[0].name.as_str(), sea.top[0].alive), ("Вася", 3));
        sea.step();
        assert!(sea.letters().is_empty(), "no letters to who is here");
        sea.ask(Ask::Leave { who: 7 });
        sea.all.iter_mut().find(|c| c.id == family[2].id).unwrap().hp = -1.0;
        sea.step();
        assert!(sea.family(7).iter().any(|k| k.id == family[2].id && k.died > 0));
        assert!(sea.letters().is_empty(), "nor to who has only just left: see `people`");
    }

    #[test]
    fn a_family_does_not_grow_without_end_and_the_living_stay_in_it() {
        let mut player = Player::default();
        for id in 1..100u16 {
            player.remember(Kinsman { id, ..Kinsman::default() });
            if id > 3 {
                player.bury(id, 2, 5, String::new());
            }
        }
        assert_eq!(player.family.len(), FAMILY);
        assert!((1..=3).all(|id| player.family.iter().any(|k| k.id == id)));
    }
}
