//! Skins: patterns a creature wears over its own colours. They win nothing, they are seen by everybody. One that was
//! bought is its player's for good, whatever body or life they go on to; chance deals one for nothing now and then, and
//! for a little DNA in between; and now and then a wild one is born with one.

use crate::sea::{Flash, SECOND, Sea, What};

/// The first of the numbers in `Genes::skin` that mean a pattern: those below it mean none.
pub const FIRST: u8 = 10;
/// From one free throw to the next; and what one costs in between, in DNA.
pub const EVERY: u32 = 600 * SECOND;
pub const THROW: u32 = 2;

/// Their names and what they cost for good, in stars; numbered from 1.
pub const SKINS: [(&str, u32); 8] = [("Леопард", 35), ("Тигр", 35), ("Космос", 35), ("Зебра", 25), ("Жираф", 25), ("Неон", 25), ("Горошек", 15), ("Радуга", 15)];

#[must_use]
pub fn of(n: u8) -> Option<(&'static str, u32)> {
    SKINS.get(usize::from(n).checked_sub(1)?).copied()
}

impl Sea {
    /// Seconds until chance deals a skin for nothing again.
    #[must_use]
    pub fn throw_in(&self, who: i64) -> u32 {
        self.players.get(&who).filter(|p| p.thrown > 0).map_or(0, |p| (p.thrown + EVERY).saturating_sub(self.tick).div_ceil(SECOND))
    }

    /// Puts on one of a player's own skins, or none with 0.
    ///
    /// # Errors
    /// With words for the player, when it is not theirs.
    pub fn dress(&mut self, who: i64, n: u8) -> Result<(), &'static str> {
        let Some(p) = self.players.get_mut(&who) else { return Err("Сначала войди в воду") };
        if n > 0 && !p.skins.contains(&n) {
            return Err("Этот окрас ещё не твой");
        }
        p.skin = if n > 0 { FIRST + n } else { 0 };
        self.dyed(who, None);
        Ok(())
    }

    /// A skin by chance and new colours with it, worn until another is put on; it is not theirs for good.
    ///
    /// # Errors
    /// With words for the player, when it is too soon and there is no DNA for it.
    pub fn throw_skin(&mut self, who: i64) -> Result<(), &'static str> {
        let free = self.throw_in(who) == 0;
        let mut luck = self.luck;
        // The dear ones come seldom; and never the one that is worn already.
        let mut n = 0;
        for _ in 0..12 {
            n = if luck.part() < 0.2 { 1 + luck.below(3) } else { 4 + luck.below(5) } as u8;
            if self.players.get(&who).is_some_and(|p| p.skin != FIRST + n) {
                break;
            }
        }
        let hue = luck.draw() as u8;
        let other = hue.wrapping_add(50 + luck.below(150) as u8);
        self.luck = luck;
        let tick = self.tick;
        let Some(p) = self.players.get_mut(&who) else { return Err("Сначала войди в воду") };
        if free {
            p.thrown = tick.max(1);
        } else if p.gems >= THROW {
            p.gems -= THROW;
        } else {
            return Err("Не хватает ДНК: продай ненужную часть или подожди");
        }
        p.skin = FIRST + n;
        self.dyed(who, Some((hue, other)));
        Ok(())
    }

    /// Whoever a player has in the water wears what the player has on.
    pub(crate) fn dyed(&mut self, who: i64, colours: Option<(u8, u8)>) {
        let Some((id, skin)) = self.players.get(&who).map(|p| (p.creature, p.skin)) else { return };
        let Some(c) = self.all.iter_mut().find(|c| c.id == id) else { return };
        if c.genes.skin == skin && colours.is_none() {
            return;
        }
        c.genes.skin = skin;
        if let Some((hue, other)) = colours {
            (c.genes.hue, c.genes.other) = (hue, other);
        }
        c.rev = c.rev.wrapping_add(1);
        let at = c.go.at;
        self.flashes.push(Flash { what: What::Light, at, a: id, b: 0 });
        // An editor that is open shows the body as it is worn.
        let worn = c_colours(self, who);
        if let (Some(p), Some((hue, other))) = (self.players.get_mut(&who), worn)
            && let Some(d) = &mut p.draft
        {
            for genes in [&mut d.genes, &mut d.base] {
                (genes.skin, genes.hue, genes.other) = (skin, hue, other);
            }
        }
    }
}

fn c_colours(sea: &Sea, who: i64) -> Option<(u8, u8)> {
    sea.players.get(&who).and_then(|p| sea.find(p.creature)).map(|c| (c.genes.hue, c.genes.other))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::power::{Power, Refused, Target};
    use crate::sea::Ask;

    #[test]
    fn a_bought_skin_is_kept_for_good_and_a_thrown_one_is_not() {
        let mut sea = Sea::new(3);
        sea.ask(Ask::Enter { who: 7, name: "Вася".into(), guest: false });
        assert!(sea.dress(7, 1).is_err(), "not theirs yet");
        let leopard = Target { who: 7, n: 1 };
        sea.cast(Power::Skin, leopard, "Вася").unwrap();
        assert_eq!(sea.cast(Power::Skin, leopard, "Вася").unwrap_err(), Refused::Had, "nobody pays twice for one");
        assert_eq!(sea.fits(Power::Skin, Target { who: 7, n: 9 }), Err(Refused::Gone));
        let worn = |sea: &Sea| sea.find(sea.players[&7].creature).unwrap().genes.skin;
        assert_eq!(worn(&sea), FIRST + 1);
        sea.throw_skin(7).unwrap();
        assert!(worn(&sea) > FIRST && worn(&sea) != FIRST + 1);
        assert!(sea.throw_skin(7).is_err(), "once in ten minutes for nothing, and there is no DNA");
        sea.players.get_mut(&7).unwrap().gems = 3;
        sea.throw_skin(7).unwrap();
        assert_eq!(sea.players[&7].gems, 1);
        sea.dress(7, 1).unwrap();
        // A new life wears it as well.
        sea.ask(Ask::Fresh { who: 7, calling: crate::life::Calling::Speed });
        (0..2 * SECOND).for_each(|_| sea.step());
        assert_eq!(worn(&sea), FIRST + 1);
        sea.dress(7, 0).unwrap();
        assert_eq!(worn(&sea), 0);
    }
}
