//! Those who care for animals: how the world names them, and the meal they give for nothing.

use crate::World;

impl World {
    /// Names anew those who keep animals, by their key: a save of before knew them by names that cannot be taken back.
    pub fn rename(&mut self, name: impl Fn(i64) -> Option<String>) {
        let of = |key: &str| name(key.strip_prefix("tg:")?.parse().ok()?);
        for (key, shown) in self.animals.iter_mut().flat_map(|a| a.ward.iter_mut().chain(&mut a.co_keepers)) {
            if let Some(name) = of(key) {
                *shown = name;
            }
        }
        for (key, line) in &mut self.lines {
            if let Some(name) = of(key) {
                line.shown = name;
            }
        }
    }

    /// Feeds a viewer's own animal: it is full, has drunk, and is somewhat stronger. Its name; none when they have no
    /// living one.
    pub fn feed(&mut self, viewer: &str) -> Option<String> {
        if self.ended {
            return None;
        }
        let index = self.animals.iter().position(|a| a.health > 0.0 && a.ward.iter().chain(&a.co_keepers).any(|(key, _)| key == viewer))?;
        let a = &mut self.animals[index];
        (a.hunger, a.thirst) = (0.0, 0.0);
        a.health = (a.health + 25.0).min(a.health.max(100.0));
        Some(self.shown_name(&self.animals[index]).to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_keeper_is_named_anew_and_feeds_their_own() {
        let mut world = World::new(3, 1);
        let id = world.animals[0].id;
        assert!(world.feed("tg:7").is_none() && world.adopt("tg:7", "Вася", id));
        let a = world.animals.iter_mut().find(|a| a.id == id).unwrap();
        (a.hunger, a.thirst, a.health) = (80.0, 90.0, 50.0);
        assert!(world.feed("tg:7").is_some());
        let a = world.animals.iter().find(|a| a.id == id).unwrap();
        assert!(a.hunger == 0.0 && a.thirst == 0.0 && a.health == 75.0);
        world.rename(|uid| (uid == 7).then(|| "\u{f0001}".to_owned()));
        let a = world.animals.iter().find(|a| a.id == id).unwrap();
        assert_eq!((world.keepers(a).as_str(), world.lines["tg:7"].shown.as_str()), ("\u{f0001}", "\u{f0001}"));
    }
}
