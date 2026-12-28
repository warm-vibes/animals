//! A keeper's line. A viewer takes an animal under their care, and when it dies their care passes to its nearest
//! living kin, so that what is theirs is a family that goes on and not one short life. The line of a viewer who
//! has not been here for a while sleeps: it takes no heir, so that animals are free for those who watch, and wakes
//! with one of the same family when they are back.

use crate::animal::{Animal, Cause};
use crate::chronicle::Deed;
use crate::lives::{doing_of, nothing, plural, why, Moment};
use crate::sky::DAY;
use crate::{Event, World};
use island_core::{Kind, Vec2};
use serde::{Deserialize, Serialize};

/// Seconds a keeper may be unseen before their line takes no more heirs: three days of the world.
pub const SLEEPS_AFTER: f64 = 3.0 * DAY;
/// The most viewers who keep one animal together, when few are free.
pub const KEEPERS_AT_MOST: usize = 6;
/// Of a kind, one in so many must be free, or a newcomer may keep an animal along with others.
const FREE: usize = 10;
/// The lines a world remembers. Past it those longest unseen are forgotten, of the ones that sleep.
const LINES_AT_MOST: usize = 2000;
/// Who led a line, remembered by name: the last so many.
const BEARERS: usize = 12;

/// How two animals are of one family.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kin {
    Child,
    /// Of one mother.
    Sibling,
    Mother,
    Father,
    /// Of one first mother, however far back.
    Clan,
    /// Of one kind and no nearer.
    Kind,
}

impl Kin {
    /// The word for one of that kin.
    #[must_use]
    pub const fn word(self, female: bool) -> &'static str {
        match (self, female) {
            (Self::Child, true) => "дочь",
            (Self::Child, false) => "сын",
            (Self::Sibling, true) => "сестра",
            (Self::Sibling, false) => "брат",
            (Self::Mother, _) => "мать",
            (Self::Father, _) => "отец",
            (Self::Clan, _) => "потомок",
            (Self::Kind, _) => "",
        }
    }
}

/// One that led a line and is dead.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bearer {
    pub name: String,
    pub kind: Kind,
    pub female: bool,
    pub born: f64,
    pub died: f64,
    pub cause: Cause,
    #[serde(default, skip_serializing_if = "nothing")]
    pub by: Option<String>,
}

/// What a viewer's care has come to.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Line {
    /// The keeper as they are shown.
    pub shown: String,
    pub kind: Kind,
    /// The animal that leads it now; none while it sleeps or waits for its kind to come back.
    pub bearer: Option<u32>,
    /// Which generation of the line that is, 1 the first. It never falls.
    pub generation: u16,
    /// The family of the one that leads it, or led it last, and which generation of the family that one was.
    pub clan: u32,
    pub depth: u16,
    pub since: f64,
    /// When its keeper was last here.
    pub seen: f64,
    /// Those that led it and are dead, the last few, the earliest first; and how many there were in all.
    #[serde(default, skip_serializing_if = "nothing")]
    pub bearers: Vec<Bearer>,
    #[serde(default, skip_serializing_if = "nothing")]
    pub gone: u32,
    /// What they lived through, added up.
    #[serde(default, skip_serializing_if = "nothing")]
    pub winters: u32,
    #[serde(default, skip_serializing_if = "nothing")]
    pub fires: u32,
    #[serde(default, skip_serializing_if = "nothing")]
    pub sicknesses: u32,
    #[serde(default, skip_serializing_if = "nothing")]
    pub young: u32,
    /// How many hundreds of its young have been told of.
    #[serde(default, skip_serializing_if = "nothing")]
    pub hundreds: u32,
}

impl Line {
    fn begun(shown: &str, a: &Animal, time: f64) -> Self {
        Self {
            shown: shown.to_owned(),
            kind: a.kind,
            bearer: None,
            generation: 0,
            clan: a.past.clan,
            depth: a.past.depth,
            since: time,
            seen: time,
            bearers: Vec::new(),
            gone: 0,
            winters: 0,
            fires: 0,
            sicknesses: 0,
            young: 0,
            hundreds: 0,
        }
    }

    #[must_use]
    pub fn sleeps(&self, time: f64) -> bool {
        time - self.seen > SLEEPS_AFTER
    }

    /// What the line has come through before the one that leads it now.
    #[must_use]
    pub fn told(&self) -> Vec<String> {
        let mut lines = Vec::new();
        let mut through = Vec::new();
        for (n, forms) in [(self.winters, ["зиму", "зимы", "зим"]), (self.fires, ["пожар", "пожара", "пожаров"]), (self.sicknesses, ["мор", "мора", "моров"])] {
            if n > 0 {
                through.push(format!("{n} {}", plural(u64::from(n), forms)));
            }
        }
        if !through.is_empty() {
            lines.push(format!("Род пережил {}", through.join(", ")));
        }
        if self.young > 0 {
            lines.push(format!("В роду {} {}", self.young, plural(u64::from(self.young), ["детёныш", "детёныша", "детёнышей"])));
        }
        if let Some(last) = self.bearers.last() {
            lines.push(format!("До этого род {}: {}. {}{}", if last.female { "вела" } else { "вёл" }, last.name, crate::tell::capital(why(last.cause, None)), doing_of(last.by.as_ref())));
        }
        lines
    }

    /// Takes leave of one that led it.
    fn bury(&mut self, a: &Animal, time: f64, by: Option<String>) {
        self.bearer = None;
        self.gone += 1;
        self.bearers.push(Bearer { name: a.name().to_owned(), kind: a.kind, female: a.female, born: a.past.born, died: time, cause: a.cause, by });
        if self.bearers.len() > BEARERS {
            self.bearers.remove(0);
        }
        self.winters += u32::from(a.past.winters);
        self.fires += u32::from(a.past.times(&Moment::Fire { by: None }));
        self.sicknesses += u32::from(a.past.times(&Moment::Sickness { by: None }));
        self.young += u32::from(a.past.young);
    }
}

impl World {
    /// Whether an animal of a viewer's is alive. Asked of the living and not of the line's word alone.
    fn has_bearer(&self, viewer: &str) -> bool {
        self.lines.get(viewer).and_then(|line| line.bearer).is_some_and(|id| self.animals.iter().any(|a| a.id == id && a.health > 0.0))
    }

    /// Who keeps an animal, as it is written over it: «Аня», «Аня и ещё 2»; empty when no one does.
    #[must_use]
    pub fn keepers(&self, a: &Animal) -> String {
        match (&a.ward, a.co_keepers.len()) {
            (None, _) => String::new(),
            (Some((_, shown)), 0) => shown.clone(),
            (Some((_, shown)), more) => format!("{shown} и ещё {more}"),
        }
    }

    /// Which generation of its keeper's line an animal is; 0 for one no one keeps.
    #[must_use]
    pub fn generation(&self, a: &Animal) -> u16 {
        a.ward.as_ref().and_then(|(key, _)| self.lines.get(key)).map_or(0, |line| line.generation)
    }

    /// Whether so few of a kind are free that keepers share.
    fn few_free(&self, kind: Kind) -> bool {
        let (mut all, mut free) = (0, 0);
        for a in self.animals.iter().filter(|a| a.kind == kind) {
            all += 1;
            free += usize::from(a.ward.is_none());
        }
        free * FREE < all
    }

    /// Whether a viewer with no animal of their own may take this one: free, or shared where few are free.
    #[must_use]
    pub fn may_take(&self, a: &Animal) -> bool {
        a.health > 0.0 && !self.passing(a) && (a.ward.is_none() || (1 + a.co_keepers.len() < KEEPERS_AT_MOST && self.few_free(a.kind)))
    }

    /// Takes the animal under a viewer's care; false when it is gone, is someone's and others are free, or they
    /// have one. A viewer who had one before goes on with their line.
    pub fn adopt(&mut self, viewer: &str, shown: &str, id: u32) -> bool {
        if self.has_bearer(viewer) {
            return false;
        }
        let Some(index) = self.animals.iter().position(|a| a.id == id && self.may_take(a)) else { return false };
        self.take(viewer, shown, index, Kin::Kind);
        if let Some(line) = self.lines.get_mut(viewer) {
            line.seen = self.time;
        }
        self.events.push(Event::Adopted { id, by: shown.to_owned() });
        self.note_of(Deed::Adopted, index, Some(shown.to_owned()));
        true
    }

    /// Lets the viewer's animal go free, so that they may take another: their line goes on from the one they take.
    pub fn release(&mut self, viewer: &str) {
        for a in &mut self.animals {
            a.co_keepers.retain(|(key, _)| key != viewer);
            if a.ward.as_ref().is_some_and(|(key, _)| key == viewer) {
                a.ward = if a.co_keepers.is_empty() { None } else { Some(a.co_keepers.remove(0)) };
            }
        }
        if let Some(line) = self.lines.get_mut(viewer) {
            line.bearer = None;
        }
    }

    /// A viewer is here: their line sleeps no more, and one with no animal to lead it finds one if it can.
    pub fn greet(&mut self, viewer: &str) {
        let time = self.time;
        let Some(line) = self.lines.get_mut(viewer) else { return };
        line.seen = time;
        if self.ended || self.has_bearer(viewer) {
            return;
        }
        let line = self.lines[viewer].clone();
        let at = self.animals.iter().find(|a| a.kind == line.kind).map_or(Vec2::ZERO, |a| a.at);
        let Some((index, kin)) = self.heir(None, line.kind, line.clan, at) else { return };
        self.take(viewer, &line.shown, index, kin);
        let a = &self.animals[index];
        self.events.push(Event::Woke { to: a.id, key: viewer.to_owned(), shown: line.shown.clone(), name: a.name().to_owned(), generation: self.lines[viewer].generation });
        self.note_of(Deed::Woke, index, Some(line.shown));
    }

    /// Who is to lead a line after `dead`, or after a sleep: a child, one of the same mother, a parent, one of the
    /// family however far, the nearest of the kind to `place`. Of children the youngest, who has longest to live;
    /// of the rest one that is grown and not old before any other. A free one before all that are kept, unless
    /// the whole kind is kept: then the line shares the nearest kin with its keepers.
    fn heir(&self, dead: Option<&Animal>, kind: Kind, clan: u32, place: Vec2) -> Option<(usize, Kin)> {
        let mut best: Option<((u8, f32, u32), usize, Kin)> = None;
        for (index, a) in self.animals.iter().enumerate().filter(|(_, a)| a.kind == kind && a.health > 0.0 && !self.passing(a)) {
            let (rank, kin) = match dead.map(|dead| (dead.id, &dead.past)) {
                Some((id, _)) if a.past.mother == id || a.past.father == id => (0, Kin::Child),
                Some((_, past)) if past.mother != 0 && a.past.mother == past.mother => (1, Kin::Sibling),
                Some((_, past)) if past.mother == a.id => (2, Kin::Mother),
                Some((_, past)) if past.father == a.id => (2, Kin::Father),
                _ if clan != 0 && a.past.clan == clan => (3, Kin::Clan),
                _ => (4, Kin::Kind),
            };
            let kept = match &a.ward {
                None => 0,
                Some(_) if 1 + a.co_keepers.len() < KEEPERS_AT_MOST => 10,
                Some(_) => continue,
            };
            let unfit = if a.grown() && !a.old() { 0.0 } else { 1e6 };
            let liking = match kin {
                Kin::Child => a.age,
                Kin::Kind => unfit + a.at.distance(place),
                _ => unfit + a.age,
            };
            let entry = (rank + kept, liking, a.id);
            if best.is_none_or(|(b, ..)| entry < b) {
                best = Some((entry, index, kin));
            }
        }
        best.map(|(_, index, kin)| (index, kin))
    }

    /// Puts an animal at the head of a viewer's line, begun now if they had none.
    fn take(&mut self, viewer: &str, shown: &str, index: usize, kin: Kin) {
        let a = &mut self.animals[index];
        let line = self.lines.entry(viewer.to_owned()).or_insert_with(|| Line::begun(shown, a, self.time));
        // In one family the generations are counted by it, so that a long sleep is counted too; a father's child is
        // the next one, and so is a stranger; a parent or a sister leads on the generation there was.
        let on = if a.past.clan == line.clan { a.past.depth.saturating_sub(line.depth) } else { u16::from(!matches!(kin, Kin::Sibling | Kin::Mother | Kin::Father)) };
        line.generation = if line.generation == 0 { 1 } else { line.generation.saturating_add(on) };
        shown.clone_into(&mut line.shown);
        (line.kind, line.bearer, line.clan, line.depth) = (a.kind, Some(a.id), a.past.clan, a.past.depth);
        let keeper = (viewer.to_owned(), shown.to_owned());
        if a.ward.is_none() { a.ward = Some(keeper) } else { a.co_keepers.push(keeper) }
    }

    /// The lines of a dead animal's keepers go on: each to an heir of its own, or to sleep when its keeper has
    /// not been here.
    pub(crate) fn pass_on(&mut self, dead: &Animal, by: Option<&String>) {
        for (key, shown) in dead.ward.iter().chain(&dead.co_keepers) {
            let time = self.time;
            let heir = self.heir(Some(dead), dead.kind, dead.past.clan, dead.at);
            let line = self.lines.entry(key.clone()).or_insert_with(|| Line { generation: 1, ..Line::begun(shown, dead, time) });
            line.bury(dead, time, by.cloned());
            if line.sleeps(time) {
                // Its own young by a mother of another family are the family to look for on waking.
                if let Some((index, Kin::Child)) = heir {
                    let past = &self.animals[index].past;
                    (line.clan, line.depth) = (past.clan, past.depth.saturating_sub(1));
                }
                self.events.push(Event::Slept { key: key.clone(), shown: shown.clone() });
                self.note(Deed::Slept, dead.at, dead.kind, dead.id, dead.name(), Some(shown.clone()));
                continue;
            }
            let Some((index, kin)) = heir else {
                self.events.push(Event::LineWaits { key: key.clone(), shown: shown.clone(), kind: dead.kind });
                self.note(Deed::Waits, dead.at, dead.kind, dead.id, dead.name(), Some(shown.clone()));
                continue;
            };
            self.take(key, shown, index, kin);
            let a = &self.animals[index];
            self.events.push(Event::Heir {
                from: dead.id,
                to: a.id,
                key: key.clone(),
                shown: shown.clone(),
                kin,
                name: a.name().to_owned(),
                female: a.female,
                generation: self.lines[key].generation,
            });
            self.note_of(Deed::Heir(kin), index, Some(shown.clone()));
        }
    }

    /// The lines of a world that has ended go on in this one: each waits until its keeper is here, and then takes
    /// one of its kind. Who has been away longest is still known, for `forget_lines`.
    pub fn carry_lines(&mut self, ended: &mut Self) {
        self.lines = std::mem::take(&mut ended.lines);
        for line in self.lines.values_mut() {
            (line.bearer, line.clan, line.depth) = (None, 0, 0);
            (line.since, line.seen) = (self.time, self.time - (ended.time - line.seen).max(0.0));
        }
    }

    /// Whom each viewer keeps and what each animal says of its keepers made one again: a save from before the
    /// lines has keepers only, and each begins a line.
    pub(crate) fn mend_lines(&mut self) {
        let time = self.time;
        let mut led = std::collections::BTreeMap::new();
        for a in &self.animals {
            for (key, shown) in a.ward.iter().chain(&a.co_keepers) {
                let line = self.lines.entry(key.clone()).or_insert_with(|| Line { generation: 1, ..Line::begun(shown, a, time) });
                line.bearer = Some(a.id);
                led.insert(key.clone(), a.id);
            }
        }
        for (key, line) in &mut self.lines {
            line.bearer = led.get(key).copied();
        }
    }

    /// Past the most that are kept, the sleeping lines longest without their keeper are forgotten.
    pub(crate) fn forget_lines(&mut self) {
        while self.lines.len() > LINES_AT_MOST {
            let longest = self.lines.iter().filter(|(_, line)| line.bearer.is_none()).min_by(|a, b| a.1.seen.total_cmp(&b.1.seen)).map(|(key, _)| key.clone());
            let Some(key) = longest else { return };
            self.lines.remove(&key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animal::Genes;
    use crate::DT;

    /// A quiet world with only the animals the test puts there.
    fn empty(seed: u64) -> (World, Vec2) {
        let mut world = World::new(seed, 1);
        let at = world.animals.iter().find(|a| a.kind == Kind::Deer).expect("a deer").at;
        world.animals.clear();
        world.events.clear();
        world.time = 10_000.0;
        (world, at)
    }

    fn put(world: &mut World, kind: Kind, at: Vec2, age: f32, parents: (u32, u32)) -> u32 {
        let genes = Genes::first(&mut world.rng);
        let id = world.spawn(kind, at, age, 0, genes, world.animals.len().is_multiple_of(2));
        let mother = world.animals.iter().find(|a| a.id == parents.0).map(|m| (m.past.clan, m.past.depth));
        let a = world.animals.last_mut().expect("just put");
        (a.past.mother, a.past.father) = parents;
        if let Some((clan, depth)) = mother {
            (a.past.clan, a.past.depth) = (clan, depth + 1);
        }
        world.look();
        id
    }

    fn kill(world: &mut World, id: u32) {
        let a = world.animals.iter_mut().find(|a| a.id == id).expect("alive");
        (a.health, a.cause) = (0.0, Cause::Hunger);
        world.bury();
        world.look();
    }

    fn led_by(world: &World, key: &str) -> Option<u32> {
        let line = &world.lines[key];
        let found: Vec<u32> = world.animals.iter().filter(|a| a.ward.iter().chain(&a.co_keepers).any(|(k, _)| k == key)).map(|a| a.id).collect();
        assert_eq!(found, line.bearer.into_iter().collect::<Vec<_>>(), "the line and the animals say the same");
        line.bearer
    }

    #[test]
    fn a_line_passes_on_from_one_to_the_next_until_the_kind_has_run_out() {
        let (mut world, at) = empty(3);
        let father = put(&mut world, Kind::Deer, at, 900.0, (0, 0));
        let ward = put(&mut world, Kind::Deer, at, 500.0, (0, father));
        let stranger = put(&mut world, Kind::Deer, at + Vec2::new(40.0, 0.0), 300.0, (0, 0));
        let hare = put(&mut world, Kind::Hare, at, 100.0, (0, 0));
        // Two of the ward's as their father, their mother unknown to the world.
        let elder = put(&mut world, Kind::Deer, at, 200.0, (9999, ward));
        let child = put(&mut world, Kind::Deer, at, 50.0, (9999, ward));
        assert!(world.adopt("tg:1", "Аня", ward));
        assert_eq!((led_by(&world, "tg:1"), world.lines["tg:1"].generation), (Some(ward), 1));
        // The youngest child is the next generation, its brother is of the same one; then the nearest of the kind.
        for (heir, generation) in [(child, 2), (elder, 2), (father, 3), (stranger, 4)] {
            let before = led_by(&world, "tg:1").expect("a bearer");
            kill(&mut world, before);
            assert_eq!((led_by(&world, "tg:1"), world.lines["tg:1"].generation), (Some(heir), generation));
        }
        world.events.clear();
        kill(&mut world, stranger);
        assert_eq!(led_by(&world, "tg:1"), None);
        assert!(world.animals.iter().any(|a| a.id == hare && a.ward.is_none()), "one of another kind is never taken unasked");
        assert!(world.events.iter().any(|event| matches!(event, Event::LineWaits { kind: Kind::Deer, .. })));
        // Its keeper takes the hare, and the line goes on with it.
        assert!(world.adopt("tg:1", "Аня", hare) && !world.adopt("tg:1", "Аня", hare));
        assert_eq!((led_by(&world, "tg:1"), world.lines["tg:1"].generation, world.lines["tg:1"].gone), (Some(hare), 5, 5));
    }

    #[test]
    fn each_kin_comes_before_the_next() {
        for (gone, kin) in [(0, Kin::Child), (1, Kin::Sibling), (2, Kin::Mother), (3, Kin::Clan), (4, Kin::Kind)] {
            let (mut world, at) = empty(3);
            let mother = put(&mut world, Kind::Fox, at, 800.0, (0, 0));
            let ward = put(&mut world, Kind::Fox, at, 500.0, (mother, 0));
            let sister = put(&mut world, Kind::Fox, at, 400.0, (mother, 0));
            let niece = put(&mut world, Kind::Fox, at, 100.0, (sister, 0));
            let stranger = put(&mut world, Kind::Fox, at, 300.0, (0, 0));
            let child = put(&mut world, Kind::Fox, at, 90.0, (ward, 0));
            let heirs = [child, sister, mother, niece, stranger];
            world.animals.retain(|a| !heirs[..gone].contains(&a.id));
            world.look();
            assert!(world.adopt("tg:1", "Аня", ward));
            world.events.clear();
            kill(&mut world, ward);
            assert_eq!(led_by(&world, "tg:1"), Some(heirs[gone]), "{kin:?}");
            let told = world.events.iter().find_map(|event| if let Event::Heir { kin, generation, .. } = event { Some((*kin, *generation)) } else { None });
            let generation = match kin {
                Kin::Sibling | Kin::Mother | Kin::Father => 1,
                _ => 2,
            };
            assert_eq!(told, Some((kin, generation)));
            let line = &world.lines["tg:1"];
            assert_eq!((line.gone, line.bearers.len(), line.bearers[0].cause), (1, 1, Cause::Hunger));
        }
    }

    #[test]
    fn a_line_whose_keeper_is_away_sleeps_and_wakes_in_the_same_family() {
        let (mut world, at) = empty(5);
        let ward = put(&mut world, Kind::Deer, at, 500.0, (0, 0));
        let child = put(&mut world, Kind::Deer, at, 100.0, (ward, 0));
        for _ in 0..4 {
            put(&mut world, Kind::Deer, at, 300.0, (0, 0));
        }
        assert!(world.adopt("tg:1", "Аня", ward));
        world.time += SLEEPS_AFTER + 1.0;
        kill(&mut world, ward);
        assert_eq!(led_by(&world, "tg:1"), None);
        assert!(world.animals.iter().all(|a| a.ward.is_none()), "all are free for those who are here");
        assert!(world.events.iter().any(|event| matches!(event, Event::Slept { .. })));
        // Generations go by, and all between are dead.
        let grandchild = put(&mut world, Kind::Deer, at, 100.0, (child, 0));
        let late = put(&mut world, Kind::Deer, at, 100.0, (grandchild, 0));
        kill(&mut world, child);
        kill(&mut world, grandchild);
        world.events.clear();
        world.greet("tg:2");
        assert!(world.events.is_empty() && world.lines.len() == 1, "one with no line is only greeted");
        world.greet("tg:1");
        assert_eq!((led_by(&world, "tg:1"), world.lines["tg:1"].generation), (Some(late), 4));
        assert!(matches!(&world.events[..], [Event::Woke { generation: 4, .. }]), "{:?}", world.events);
        world.greet("tg:1");
        assert_eq!(world.events.len(), 1, "once");
        // One that is here goes on at once.
        world.time += SLEEPS_AFTER - 1.0;
        kill(&mut world, late);
        assert!(led_by(&world, "tg:1").is_some());
    }

    #[test]
    fn newcomers_share_an_animal_when_few_are_free_and_part_when_it_dies() {
        let (mut world, at) = empty(7);
        let ids: Vec<u32> = (0..10).map(|n| put(&mut world, Kind::Wolf, at, 300.0 + n as f32, (0, 0))).collect();
        assert!(world.adopt("tg:0", "Аня", ids[0]));
        assert!(!world.adopt("tg:100", "Боря", ids[0]), "others are free");
        for (n, id) in ids.iter().enumerate().skip(1) {
            assert!(world.adopt(&format!("tg:{n}"), "Зритель", *id));
        }
        // None is free: up to so many keep one together.
        for n in 1..KEEPERS_AT_MOST {
            assert!(world.may_take(world.animals.iter().find(|a| a.id == ids[0]).expect("alive")));
            assert!(world.adopt(&format!("tg:10{n}"), "Боря", ids[0]));
        }
        assert!(!world.adopt("tg:200", "Вика", ids[0]));
        let shared = world.animals.iter().find(|a| a.id == ids[0]).expect("alive");
        assert_eq!(world.keepers(shared), format!("Аня и ещё {}", KEEPERS_AT_MOST - 1));
        // It is saved with all of them.
        let mut world = World::load(&world.save()).expect("a save");
        let child = put(&mut world, Kind::Wolf, at, 20.0, (ids[0], 0));
        let other = put(&mut world, Kind::Wolf, at, 21.0, (ids[0], 0));
        kill(&mut world, ids[0]);
        // The young go one to each of the first two, the rest keep someone along with others: all have one.
        assert_eq!((led_by(&world, "tg:0"), led_by(&world, "tg:101")), (Some(child), Some(other)));
        for n in 2..KEEPERS_AT_MOST {
            assert_eq!(led_by(&world, &format!("tg:10{n}")), Some(child), "the nearest kin, shared");
        }
    }

    #[test]
    fn lines_outlive_a_save_and_the_end_of_a_world() {
        let mut world = World::new(11, 1);
        let ward = world.animals.iter().find(|a| a.kind == Kind::Hare && a.female).expect("a hare").id;
        assert!(world.adopt("tg:1", "Аня", ward));
        for step in 0..(1500.0 / DT) as u32 {
            if step % 1000 == 0 {
                world.greet("tg:1");
            }
            world.step();
            world.events.clear();
        }
        assert!(led_by(&world, "tg:1").is_some() && world.lines["tg:1"].generation > 1, "{:?}", world.lines);
        let back = World::load(&world.save()).expect("a save");
        assert_eq!((&back.lines, back.save()), (&world.lines, world.save()));
        let generation = world.lines["tg:1"].generation;
        world.animals.clear();
        let mut next = World::new(12, 2);
        next.carry_lines(&mut world);
        assert_eq!(led_by(&next, "tg:1"), None);
        next.greet("tg:1");
        assert!(led_by(&next, "tg:1").is_some());
        assert_eq!((next.lines["tg:1"].kind, next.lines["tg:1"].generation), (Kind::Hare, generation + 1));
    }

    #[test]
    fn a_world_forgets_the_lines_longest_asleep() {
        let mut world = World::new(11, 1);
        let kept = world.animals[0].id;
        assert!(world.adopt("tg:kept", "Аня", kept));
        let line = Line { bearer: None, ..world.lines["tg:kept"].clone() };
        for n in 0..LINES_AT_MOST + 5 {
            world.lines.insert(format!("tg:{n:05}"), Line { seen: 100.0 + n as f64, ..line.clone() });
        }
        world.forget_lines();
        assert_eq!(world.lines.len(), LINES_AT_MOST);
        assert!(world.lines.contains_key("tg:kept") && !world.lines.contains_key("tg:00005") && world.lines.contains_key("tg:00006"));
        // In the world after it too, whatever their keys: here the first by its key was here last.
        world.time = 9000.0;
        for (n, line) in world.lines.values_mut().enumerate() {
            line.seen = 8000.0 - n as f64;
        }
        let (first, last) = (world.lines.keys().next().expect("a line").clone(), world.lines.keys().last().expect("a line").clone());
        let mut next = World::new(12, 2);
        next.carry_lines(&mut world);
        next.lines.insert("tg:new".to_owned(), Line { seen: next.time, ..line });
        next.forget_lines();
        assert!(next.lines.len() == LINES_AT_MOST && next.lines.contains_key(&first) && !next.lines.contains_key(&last));
    }
}
