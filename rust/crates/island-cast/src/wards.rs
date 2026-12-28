//! What became of each viewer's own animal, for whoever tells them of it when they are away. The world's thread
//! notes it here as it happens; `push` writes it into the book, where it outlives the animal and the server.

use island_core::Kind;
use island_world::animal::{Animal, Cause, Doing};
use island_world::{Event, World, TICKS};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// Seconds a moment is news to its viewer's page, and the tale of a dead animal is kept here after it.
const NEWS: u64 = 120;
const MOURNED: u64 = 600;
/// Hunger or thirst past which an animal is told of as hungry, of 100.
const HUNGRY: f32 = 60.0;

/// One viewer's animal, or the last of those that followed one another under their care.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tale {
    pub id: u32,
    /// The number of the world it lives in.
    pub world: u32,
    pub kind: Kind,
    pub name: String,
    pub female: bool,
    pub alive: bool,
    /// What it died of. None while it lives, and when no one saw.
    #[serde(default)]
    pub cause: Option<Cause>,
    /// Its whole world ended.
    #[serde(default)]
    pub ended: bool,
    /// The young born to those under this viewer's care, all together.
    #[serde(default)]
    pub young: u32,
    /// How many times their care passed on to another animal by itself.
    #[serde(default)]
    pub heirs: u32,
    #[serde(skip)]
    pub hungry: bool,
    #[serde(skip)]
    pub sick: bool,
    /// It has little life left.
    #[serde(skip)]
    pub weak: bool,
    /// A hunter is after it.
    #[serde(skip)]
    pub hunted: bool,
    /// The last thing worth stopping for that happened to it, and when, in seconds since 1970.
    #[serde(skip)]
    pub moment: Option<(u64, String)>,
}

impl Tale {
    fn of(a: &Animal, world: &World) -> Self {
        let mut tale =
            Self { id: a.id, world: world.number, kind: a.kind, name: world.shown_name(a).to_owned(), female: a.female, alive: true, cause: None, ended: false, young: 0, heirs: 0, hungry: false, sick: false, weak: false, hunted: false, moment: None };
        tale.look(a, world);
        tale
    }

    fn look(&mut self, a: &Animal, world: &World) {
        self.weak = a.health < 40.0;
        self.hunted = a.doing == Doing::Flee;
        (self.hungry, self.sick) = (a.hunger.max(a.thirst) > HUNGRY, a.sick_until > world.time);
    }

    /// A word that is so for a female, or for a male.
    #[must_use]
    pub const fn she<'a>(&self, hers: &'a str, his: &'a str) -> &'a str {
        if self.female { hers } else { his }
    }
}

#[derive(Debug, Default)]
pub struct Wards {
    own: HashMap<i64, Tale>,
    /// Those whose tale has changed since the book last took it.
    fresh: HashSet<i64>,
    /// Each viewer's living animal as their page is told of it, made anew every second; and how the one before it
    /// ended, till the server is started again.
    told: HashMap<i64, serde_json::Value>,
    passed: HashMap<i64, String>,
}

/// The viewers an animal is under the care of, those of them that Telegram knows: where few are free, one animal may
/// have several.
fn viewers_of(a: &Animal) -> impl Iterator<Item = i64> {
    a.ward.iter().chain(&a.co_keepers).filter_map(|(key, _)| key.strip_prefix("tg:")?.parse().ok())
}

impl Wards {
    /// A viewer's own animal for their page; nothing when they have none. `passed` is how the last one ended, which
    /// is told even when no other has come after it.
    pub fn mine(&self, viewer: i64) -> serde_json::Value {
        match (self.told.get(&viewer), self.passed.get(&viewer)) {
            (Some(told), _) => told.clone(),
            (None, Some(passed)) => serde_json::json!({ "passed": passed }),
            (None, None) => serde_json::Value::Null,
        }
    }

    /// What threatens a viewer's animal just now, in words for them alone.
    pub fn danger(&self, viewer: i64) -> Option<String> {
        let tale = self.own.get(&viewer).filter(|tale| tale.alive)?;
        if tale.sick {
            Some(format!("{}: мор. Нужно лекарство", tale.name))
        } else {
            tale.weak.then(|| format!("{}: силы на исходе", tale.name))
        }
    }

    /// Every viewer's tale as it is now.
    #[must_use]
    pub fn all(&self) -> Vec<(i64, Tale)> {
        self.own.iter().map(|(uid, tale)| (*uid, tale.clone())).collect()
    }

    /// As the book kept them: animals alive when the last server ended.
    #[must_use]
    pub fn from(own: HashMap<i64, Tale>) -> Self {
        Self { own, ..Self::default() }
    }

    #[must_use]
    pub fn of(&self, uid: i64) -> Option<&Tale> {
        self.own.get(&uid)
    }

    /// What has just happened to a viewer's animal, while it is news.
    #[must_use]
    pub fn moment(&self, uid: i64, now: u64) -> Option<&str> {
        self.own.get(&uid)?.moment.as_ref().filter(|(at, _)| now.saturating_sub(*at) < NEWS).map(|(_, text)| text.as_str())
    }

    /// The tales that changed, taken once; `keep` gives them back when the book did not take them.
    pub fn changed(&mut self) -> Vec<(i64, Tale)> {
        let Self { own, fresh, .. } = self;
        fresh.drain().filter_map(|uid| Some((uid, own.get(&uid)?.clone()))).collect()
    }

    pub fn keep(&mut self, uids: impl Iterator<Item = i64>) {
        self.fresh.extend(uids);
    }

    /// One tick of the world: what happened in it, and once a second a look at every animal that is someone's.
    pub fn note(&mut self, world: &World, events: &[Event], now: u64) {
        for event in events {
            self.hear(world, event, now);
        }
        if world.tick.is_multiple_of(TICKS) {
            self.look(world, now);
        }
    }

    /// The viewers whose living animal this is.
    fn whose(&mut self, world: &World, id: u32) -> impl Iterator<Item = (i64, &mut Tale)> {
        let number = world.number;
        self.own.iter_mut().filter(move |(_, tale)| tale.alive && tale.id == id && tale.world == number).map(|(uid, tale)| (*uid, tale))
    }

    fn hear(&mut self, world: &World, event: &Event, now: u64) {
        let (mut changed, mut ended) = (Vec::new(), Vec::new());
        match event {
            Event::Adopted { id, .. } => {
                let Some(a) = world.animals.iter().find(|a| a.id == *id) else { return };
                for uid in viewers_of(a) {
                    // Taken by the viewer's own hand: a tale of its own, whatever there was before. Whoever kept the
                    // animal already goes on with theirs.
                    if self.own.get(&uid).is_none_or(|tale| (tale.id, tale.world) != (a.id, world.number)) {
                        self.own.insert(uid, Tale::of(a, world));
                        changed.push(uid);
                    }
                }
            }
            Event::Born { mother, young, .. } => {
                for (uid, tale) in self.whose(world, *mother) {
                    tale.young += *young as u32;
                    tale.moment = Some((now, format!("{} стала мамой: +{young}!", tale.name)));
                    changed.push(uid);
                }
            }
            Event::Died { id, cause, .. } => {
                for (uid, tale) in self.whose(world, *id) {
                    (tale.alive, tale.cause) = (false, Some(*cause));
                    tale.moment = Some((now, crate::push::end_of(tale)));
                    ended.push((uid, crate::push::end_of(tale)));
                    changed.push(uid);
                }
            }
            _ => {}
        }
        self.fresh.extend(changed);
        self.passed.extend(ended);
    }

    fn look(&mut self, world: &World, now: u64) {
        let living: HashMap<i64, &Animal> = world.animals.iter().flat_map(|a| viewers_of(a).map(move |uid| (uid, a))).collect();
        self.told.clear();
        for (&uid, &a) in &living {
            let line = world.lines.get(&format!("tg:{uid}"));
            self.told.insert(uid, serde_json::json!({
                "id": a.id, "name": a.name(), "kind": a.kind.index(), "at": [a.at.x.round(), a.at.y.round()],
                "generation": line.map_or(1, |line| line.generation), "last": line.map_or_else(Vec::new, |line| line.told()).join(". "),
                "passed": self.passed.get(&uid),
            }));
            match self.own.get_mut(&uid) {
                Some(tale) if tale.id == a.id && tale.world == world.number => {
                    let was_sick = tale.sick;
                    tale.look(a, world);
                    if was_sick && !tale.sick {
                        tale.moment = Some((now, format!("{} {}!", tale.name, tale.she("поправилась", "поправился"))));
                    }
                    if !tale.alive {
                        // A world loaded from its last save has it alive still.
                        (tale.alive, tale.cause, tale.ended) = (true, None, false);
                        self.fresh.insert(uid);
                    }
                }
                Some(tale) => {
                    // The world itself passed the viewer's care on.
                    let next = Tale::of(a, world);
                    let moment = Some((now, format!("Твой род продолжает {}", next.name)));
                    *tale = Tale { young: tale.young, heirs: tale.heirs + 1, moment, ..next };
                    self.fresh.insert(uid);
                }
                None => {
                    self.own.insert(uid, Tale::of(a, world));
                    self.fresh.insert(uid);
                }
            }
        }
        for (uid, tale) in &mut self.own {
            if tale.alive && !living.contains_key(uid) {
                (tale.alive, tale.ended) = (false, tale.world != world.number);
                self.fresh.insert(*uid);
            }
        }
        let fresh = &self.fresh;
        self.own.retain(|uid, tale| tale.alive || fresh.contains(uid) || tale.moment.as_ref().is_some_and(|(at, _)| now.saturating_sub(*at) < MOURNED));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use island_core::Vec2;

    /// The world a second on, and what is noted of it.
    fn second(world: &mut World, wards: &mut Wards, now: u64) {
        for _ in 0..TICKS {
            world.step();
            let events = std::mem::take(&mut world.events);
            wards.note(world, &events, now);
        }
    }

    #[test]
    fn a_viewers_animal_is_followed_from_their_hand_to_its_end_and_beyond() {
        let (mut world, mut wards) = (World::new(7, 1), Wards::default());
        let (id, kind) = world.animals.iter().find(|a| a.female).map(|a| (a.id, a.kind)).expect("a female");
        assert!(world.adopt("tg:7", "Аня", id));
        second(&mut world, &mut wards, 1000);
        let tale = wards.of(7).expect("a tale").clone();
        assert_eq!((tale.id, tale.kind, tale.alive, tale.young, tale.heirs), (id, kind, true, 0, 0));
        assert_eq!(wards.changed(), [(7, tale.clone())]);
        assert!(wards.changed().is_empty() && wards.moment(7, 1000).is_none(), "taking it is no news to who took it");
        // It bears young; another's young are not counted.
        let born = |mother: u32| Event::Born { kind, at: Vec2::ZERO, mother, young: 3 };
        wards.note(&world, &[born(id), born(id + 1)], 1100);
        assert_eq!((wards.of(7).map(|tale| tale.young), wards.moment(7, 1101)), (Some(3), Some(format!("{} стала мамой: +3!", tale.name).as_str())));
        assert!(wards.moment(7, 1100 + NEWS).is_none(), "news for two minutes");
        // Another takes it under their care beside the first, whose own tale goes on; what happens to it is told to both.
        if let Some(a) = world.animals.iter_mut().find(|a| a.id == id) {
            a.co_keepers.push(("tg:9".to_owned(), "Вера".to_owned()));
        }
        wards.note(&world, &[Event::Adopted { id, by: "Вера".to_owned() }, born(id)], 1150);
        assert_eq!([7, 9].map(|uid| wards.of(uid).map(|tale| (tale.id, tale.young))), [Some((id, 6)), Some((id, 3))]);
        // It dies. In a world where care passes on, its heir is noted as one; a hand's new choice is not.
        world.animals.retain(|a| a.id != id);
        wards.note(&world, &[Event::Died { id, kind, at: Vec2::ZERO, cause: Cause::Cold, name: String::new(), ward: Some("Аня".to_owned()) }], 1200);
        assert_eq!(wards.of(7).map(|tale| (tale.alive, tale.cause, tale.young)), Some((false, Some(Cause::Cold), 6)));
        assert_eq!(wards.of(9).map(|tale| tale.alive), Some(false));
        let heir = world.animals[0].id;
        world.animals[0].ward = Some(("tg:7".to_owned(), "Аня".to_owned()));
        second(&mut world, &mut wards, 1210);
        assert_eq!(wards.of(7).map(|tale| (tale.id, tale.alive, tale.cause, tale.young, tale.heirs)), Some((heir, true, None, 6, 1)));
        world.animals.iter_mut().for_each(|a| a.ward = None);
        let other = world.animals.iter().find(|a| a.id != heir).map(|a| a.id).expect("another");
        assert!(world.adopt("tg:7", "Аня", other));
        second(&mut world, &mut wards, 1220);
        assert_eq!(wards.of(7).map(|tale| (tale.id, tale.young, tale.heirs)), Some((other, 0, 0)));
        // Its world ends and another begins.
        let mut next = World::new(8, 2);
        second(&mut next, &mut wards, 1300);
        assert_eq!(wards.of(7).map(|tale| (tale.alive, tale.ended)), Some((false, true)));
        assert_eq!(wards.changed().len(), 2);
        second(&mut next, &mut wards, 1300 + MOURNED);
        assert!(wards.of(7).is_none(), "the book has it: it is not kept here for ever");
    }
}
