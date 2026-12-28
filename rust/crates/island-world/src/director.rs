//! The camera with no one at it: it stays with one animal for a while, leaves at once for what viewers do to the
//! world, and goes to a hunt or a birth when nothing weightier is on.

use crate::animal::Doing;
use crate::deed::Verb;
use crate::fate::Turn;
use crate::gift::Gift;
use crate::saga::Told;
use crate::tell::capital;
use crate::{words, Event, Power, World, NATURE};
use island_core::{Kind, Rng, Vec2};
use std::collections::VecDeque;

/// Farther than this the camera does not glide: it cuts.
const CUT: f32 = 2400.0;
/// How long a drama is held before another may take the camera, and how long one waits its turn before it is stale.
const HELD: f64 = 7.0;
const STALE: f64 = 20.0;
/// An omen waits longer for its turn than a drama does: there are a few in an hour.
const AWAITED: f64 = 40.0;
/// How long the words under what a viewer did stay: nothing else is written there meanwhile.
const CREDIT: f32 = 9.0;

/// A scene of the saga, or an omen, waiting for the camera.
#[derive(Debug, Clone)]
struct Scene {
    id: u32,
    /// The place it is, for one that is of no animal.
    place: Option<Vec2>,
    wide: f32,
    seconds: f32,
    caption: String,
    /// When it began, and how long it waits.
    from: f64,
    waits: f64,
    /// For so long no other drama takes the camera from it: a fight is seen to its end.
    held: f64,
}

#[derive(Debug, Clone)]
pub struct Director {
    pub at: Vec2,
    pub zoom: f32,
    pub follow: Option<u32>,
    /// A place held, how wide, and until when.
    hold: Option<(Vec2, f32, f64)>,
    until: f64,
    since: f64,
    /// How weighty the scene on is: 0 a stroll, 1 a birth, 2 a hunt, 3 a drama.
    weight: u8,
    /// How near the animal followed is seen.
    wide: f32,
    waiting: VecDeque<Scene>,
    /// How long the scene on is held, and whether it is a fight not decided yet.
    held: f64,
    fight: bool,
    /// Until when a viewer's name stands under the picture.
    credit: f64,
    /// The camera leapt this tick.
    pub cut: bool,
    /// A caption to show, for so many seconds; taken by whoever shows it.
    pub caption: Option<(String, f32)>,
    rng: Rng,
    /// When the camera last went where viewers looked.
    visited: f64,
}

/// Seconds between two turns of the camera to what viewers look at, and how long it stays.
const VISITS: f64 = 60.0;
const VISIT: f32 = 9.0;

impl Director {
    #[must_use]
    pub fn new(world: &World) -> Self {
        let at = world.animals.first().map_or(Vec2::ZERO, |a| a.at);
        Self { at, zoom: 1.0, follow: None, hold: None, until: 0.0, since: 0.0, weight: 0, wide: 1.0, waiting: VecDeque::new(), held: HELD, fight: false, credit: 0.0, cut: true, caption: None, rng: Rng::new(world.land.seed ^ 0xCA), visited: 0.0 }
    }

    /// Where a power for a place would land now: what the camera looks at.
    #[must_use]
    pub const fn focus(&self) -> Vec2 {
        self.at
    }

    /// Several viewers look at one thing: the camera turns to it for a little, if nothing weightier is on and it has not
    /// done so a moment ago. True when it does.
    pub fn visit(&mut self, world: &World, place: Option<Vec2>, who: u32) -> bool {
        let time = world.time;
        let busy = world.bouts.on.is_some() || !world.openings.idle() || self.hold.is_some() || self.weight > 2 || time < self.credit;
        if busy || time - self.visited < VISITS {
            return false;
        }
        if world.animals.iter().any(|a| a.id == who) {
            self.scene(world, who, 2, VISIT, String::new());
            self.caption = None;
        } else if let Some(place) = place {
            (self.follow, self.hold) = (None, Some((place, 1.0, time + f64::from(VISIT))));
        } else {
            return false;
        }
        self.visited = time;
        true
    }

    /// Whether what stands under the picture is the name of a viewer who did something.
    #[must_use]
    pub fn credits(&self, world: &World) -> bool {
        world.time < self.credit
    }

    fn scene(&mut self, world: &World, id: u32, weight: u8, seconds: f32, caption: String) {
        (self.follow, self.weight, self.since, self.until) = (Some(id), weight, world.time, world.time + f64::from(seconds));
        (self.wide, self.held, self.fight) = (1.0, HELD, false);
        if world.time >= self.credit {
            self.caption = Some((caption, 7.0));
        }
    }

    /// What of the saga is worth the camera: whom to stay with, how near, for how long, and what to write under it.
    fn drama(world: &World, told: &Told) -> Option<Scene> {
        let (id, wide, seconds, caption) = match told {
            Told::Mutant { id, kind, mark, name, .. } => (*id, 1.35, 11.0, format!("Родился {}: {name}", mark.young(*kind)[0])),
            Told::Breed { id, kind, mark, .. } => (*id, 0.9, 12.0, format!("Новая порода: {}", mark.breed(*kind))),
            Told::Rules { id, kind, mark, .. } => (*id, 0.75, 12.0, format!("{} берут верх", capital(&mark.breed(*kind)))),
            Told::Legend { id, title, deed, .. } => (*id, 1.3, 15.0, format!("Легенда: {title}, {deed}")),
            Told::Duel { feud, ids, names: [a, b] } => (ids[0], 1.25, 14.0, format!("{}: {a} и {b}", if *feud { "Вражда стай" } else { "Гон" })),
            Told::DuelWon { winner: (id, name, _), .. } => (*id, 1.15, 8.0, format!("Победа: {name}")),
            Told::Split { id, names: [_, b] } => (*id, 0.75, 13.0, format!("Стая раскололась, {b} уводит своих")),
            Told::Trek { id, name, .. } => (*id, 0.66, 26.0, format!("Стадо уходит за травой, ведёт {name}")),
            Told::Arrived { id, name, .. } => (*id, 0.8, 9.0, format!("{name} и стадо на свежей траве")),
            Told::Halted { id, name } => (*id, 0.8, 8.0, format!("{name} и стадо остались на полпути")),
            Told::Orphan { id, name, .. } => (*id, 1.3, 15.0, format!("{name} без матери")),
            Told::Grown { id, name, female } => (*id, 1.1, 9.0, format!("{name}: сирота, а {}", if *female { "выстояла" } else { "выстоял" })),
            Told::Rescue { fawn: (id, name, _), fox } => (*id, 1.2, 11.0, format!("Стадо закрывает собой: {name}. {fox} бежит")),
            Told::Last { id, kind, name } => (*id, 1.2, 15.0, format!("{name}: больше {} нет", kind.life().of_many)),
            Told::Returned { id, kind, mark, .. } => (*id, 1.1, 14.0, format!("Вернулись из тумана: {}", mark.breed(*kind))),
            Told::Strain { id, name, .. } => (*id, 1.0, 12.0, format!("Новая порода: {name}")),
            Told::StrainSpread { id, name, .. } => (*id, 0.75, 9.0, format!("{} расселились", capital(name))),
            Told::StrainRules { id, name } | Told::StrainWon { id, name, .. } => (*id, 0.75, 12.0, format!("{} берут верх", capital(name))),
            Told::BreedGone { .. } | Told::StrainGone { .. } | Told::LegendDied { .. } => return None,
        };
        let held = if matches!(told, Told::Duel { .. }) { f64::from(seconds) } else { HELD };
        Some(Scene { id, place: None, wide, seconds, caption, from: world.time, waits: STALE, held })
    }

    /// The same of an omen.
    fn omen(world: &World, turn: &Turn) -> Option<Scene> {
        let (id, at, wide, seconds, caption) = turn.view()?;
        let place = if id.is_some() { None } else { Some(at) };
        Some(Scene { id: id.unwrap_or(0), place, wide, seconds, caption, from: world.time, waits: AWAITED, held: HELD })
    }

    /// The saga's next scene, if the one on is lighter or has been held long enough. A fight's end follows the
    /// fight at once.
    fn turn(&mut self, world: &World) {
        let time = world.time;
        self.waiting.retain(|scene| time - scene.from < scene.waits && (scene.place.is_some() || world.animals.iter().any(|a| a.id == scene.id)));
        if self.hold.is_none()
            && time >= self.credit
            && (self.weight < 3 || time - self.since > self.held)
            && let Some(scene) = self.waiting.pop_front()
        {
            self.scene(world, scene.id, 3, scene.seconds, scene.caption);
            (self.wide, self.held, self.fight) = (scene.wide, scene.held, scene.held > HELD);
            if let Some(place) = scene.place {
                self.follow = None;
                self.hold = Some((place, scene.wide, time + f64::from(scene.seconds)));
            }
        }
    }

    pub fn update(&mut self, world: &World, events: &[Event], dt: f32) {
        let time = world.time;
        self.cut = false;
        for event in events {
            match event {
                Event::Cast { power, at, by, kind } => {
                    let wide = if matches!(power, Power::Fire | Power::Meteor | Power::Wolves) { 0.72 } else { 0.9 };
                    if matches!(power, Power::Fire | Power::Meteor | Power::Wolves | Power::Ark | Power::Litter | Power::Plague) {
                        self.hold = Some((*at, wide, time + 16.0));
                        self.follow = None;
                    }
                    let of = kind.map_or_else(String::new, |k| format!(": {}", k.life().many));
                    // What nature does is not written over what a viewer did.
                    if by != NATURE || time >= self.credit {
                        self.caption = Some((format!("{}{of} · {by}", power.words().0), CREDIT));
                    }
                    if by != NATURE {
                        self.credit = time + f64::from(CREDIT);
                    }
                }
                // A card is a viewer's deed as a power is, and what it did is always somewhere.
                Event::Deed { deed, by, at } => {
                    let wide = if matches!(deed.verb, Verb::Burn | Verb::Strike) || (deed.verb == Verb::Come && !deed.good) { 0.72 } else { 0.9 };
                    self.hold = Some((*at, wide, time + 16.0));
                    self.follow = None;
                    self.caption = Some((format!("{} · {by}", deed.name), CREDIT));
                    self.credit = time + f64::from(CREDIT);
                }
                Event::Mutant { id, kind, gift, .. } => {
                    if let Some(a) = world.animals.iter().find(|a| a.id == *id) {
                        let caption = format!("Мутант! {} {} {}", capital(kind.life().one), a.name(), words::of_one(*gift));
                        self.waiting.push_back(Scene { id: *id, place: None, wide: 1.35, seconds: 11.0, caption, from: time, waits: STALE, held: HELD });
                    }
                }
                // What has come up is looked at once, unless something is on already.
                Event::Arose { what, at, kind, .. } if self.hold.is_none() && self.weight < 3 && time >= self.credit => {
                    self.hold = Some((*at, 1.1, time + 9.0));
                    self.follow = None;
                    self.caption = Some((what.first(*kind).1.to_owned(), 8.0));
                }
                Event::Saga(Told::LegendDied { at, title, .. }) if self.hold.is_none() && time >= self.credit => {
                    self.hold = Some((*at, 1.2, time + 9.0));
                    self.follow = None;
                    self.caption = Some((format!("Прощай, {title}"), 8.0));
                }
                // The end of a fight comes before whatever else waits, and at once if the fight is on; a fight not
                // shown yet is shown no more.
                Event::Saga(told @ Told::DuelWon { .. }) => {
                    self.waiting.retain(|scene| scene.held <= HELD);
                    if let Some(scene) = Self::drama(world, told) {
                        self.waiting.push_front(scene);
                    }
                    if self.fight {
                        self.held = 0.0;
                    }
                }
                Event::Saga(told) => self.waiting.extend(Self::drama(world, told)),
                // An omen comes before every drama that waits, after the omens before it.
                Event::Turn(turn) => {
                    if let Some(scene) = Self::omen(world, turn) {
                        let after = self.waiting.iter().take_while(|scene| scene.waits > STALE).count();
                        self.waiting.insert(after, scene);
                    }
                }
                Event::Chase { hunter, .. } if self.hold.is_none() && time >= self.credit && self.weight < 3 && (self.weight < 2 || time - self.since > 12.0) => {
                    if let Some(a) = world.animals.iter().find(|a| a.id == *hunter) {
                        self.scene(world, *hunter, 2, 22.0, format!("Охота: {} {}", a.kind.life().one, a.name()));
                    }
                }
                Event::Born { mother, kind, young, .. } if self.hold.is_none() && time >= self.credit && self.weight == 0 && time - self.since > 10.0 => {
                    self.scene(world, *mother, 1, 14.0, format!("Пополнение: {}, +{young}", kind.life().many));
                }
                _ => {}
            }
        }
        if self.hold.is_some_and(|(.., until)| time > until) {
            self.hold = None;
            self.until = 0.0;
        }
        let followed = self.follow.and_then(|id| world.animals.iter().find(|a| a.id == id));
        if self.hold.is_none() && (followed.is_none() || time > self.until) {
            self.next(world);
        }
        self.turn(world);
        // A bout is the one thing on: the camera is with its hero, and nothing is written under it.
        if let Some((at, wide, hero)) = world.bout_view() {
            self.waiting.clear();
            (self.follow, self.hold, self.weight, self.caption) = (Some(hero), Some((at, wide, time + 1.0)), 3, None);
        }
        let (target, wide) = match (self.hold, self.follow.and_then(|id| world.animals.iter().find(|a| a.id == id))) {
            (Some((at, wide, _)), _) => (at, wide),
            (None, Some(a)) => (a.at, self.wide),
            (None, None) => (self.at, 1.0),
        };
        if target.distance(self.at) > CUT {
            (self.at, self.zoom, self.cut) = (target, wide, true);
        } else {
            self.at += (target - self.at) * (dt * 1.7).min(1.0);
            self.zoom += (wide - self.zoom) * (dt * 1.2).min(1.0);
        }
    }

    /// The next animal to stay with: a ward now and then, else any, the hunters oftener than their numbers.
    fn next(&mut self, world: &World) {
        if world.animals.is_empty() {
            return;
        }
        let known: Vec<&crate::animal::Animal> = world.animals.iter().filter(|a| world.noted(a)).collect();
        let wards: Vec<&crate::animal::Animal> = world.animals.iter().filter(|a| a.ward.is_some()).collect();
        // Mutants are few and worth a look: one in four scenes is of one, while there are any.
        let mutants: Vec<&crate::animal::Animal> = world.animals.iter().filter(|a| a.genes.gift != Gift::Plain).collect();
        let pick = if !mutants.is_empty() && self.rng.chance(0.25) {
            mutants[self.rng.below(mutants.len())]
        } else if !wards.is_empty() && self.rng.chance(0.3) {
            wards[self.rng.below(wards.len())]
        } else if !known.is_empty() && self.rng.chance(0.4) {
            known[self.rng.below(known.len())]
        } else {
            let wanted = [Kind::Deer, Kind::Fox, Kind::Wolf, Kind::Deer, Kind::Hare, Kind::Grouse, Kind::Wolf, Kind::Fox][self.rng.below(8)];
            let of_kind: Vec<&crate::animal::Animal> = world.animals.iter().filter(|a| a.kind == wanted).collect();
            if of_kind.is_empty() { &world.animals[self.rng.below(world.animals.len())] } else { of_kind[self.rng.below(of_kind.len())] }
        };
        let doing = world.led_to(pick).unwrap_or(match pick.doing {
            Doing::Graze => "пасётся",
            Doing::Drink => "идёт к воде",
            Doing::Rest => "отдыхает",
            Doing::Flee => "спасается",
            Doing::Hunt => "охотится",
            Doing::Eat => "ест",
            Doing::Roam => "ищет добычу",
            Doing::Idle => "гуляет",
        });
        let ward = pick.ward.as_ref().map_or_else(String::new, |w| format!(" · опекун {}", w.1));
        let caption = format!("{} {} {doing}{ward}", capital(pick.kind.life().one), world.shown_name(pick));
        let (id, seconds) = (pick.id, self.rng.between(18.0, 30.0));
        self.scene(world, id, 0, seconds, caption);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DT;

    #[test]
    fn the_camera_follows_life_and_leaps_to_what_viewers_do() {
        let mut world = World::new(41, 1);
        let mut director = Director::new(&world);
        let mut followed = std::collections::BTreeSet::new();
        for _ in 0..900 {
            world.step();
            let events = std::mem::take(&mut world.events);
            director.update(&world, &events, DT);
            followed.extend(director.follow);
        }
        assert!(followed.len() >= 3, "{followed:?}");
        let far = world.animals.iter().map(|a| a.at).max_by(|a, b| a.distance(director.at).total_cmp(&b.distance(director.at))).expect("animals");
        world.cast(Power::Fire, None, "Вася", far).expect("a fire");
        let events = std::mem::take(&mut world.events);
        director.update(&world, &events, DT);
        for _ in 0..40 {
            director.update(&world, &[], DT);
        }
        assert!(director.at.distance(far) < 400.0 && director.follow.is_none());
        assert!(director.caption.as_ref().is_some_and(|c| c.0.contains("Пожар") && c.0.contains("Вася")));
    }

    fn mutant(world: &World, of: usize) -> Event {
        let a = &world.animals[of];
        Event::Saga(Told::Mutant { id: a.id, kind: a.kind, mark: island_core::Mark::White, name: a.name().to_owned(), mother: "Мята".to_owned() })
    }

    #[test]
    fn the_name_of_one_who_paid_stands_its_whole_time() {
        let mut world = World::new(41, 1);
        let mut director = Director::new(&world);
        // Rain holds no camera, and a drama waits already.
        let rain = Event::Cast { power: Power::Rain, kind: None, by: "Вася".to_owned(), at: Vec2::ZERO };
        director.update(&world, &[rain, mutant(&world, 0)], DT);
        assert!(director.caption.take().is_some_and(|c| c.0.contains("Вася")));
        for _ in 0..(CREDIT / DT) as u32 - 2 {
            world.time += f64::from(DT);
            director.update(&world, &[], DT);
            assert_eq!(director.caption, None);
        }
        for _ in 0..5 {
            world.time += f64::from(DT);
            director.update(&world, &[], DT);
        }
        assert!(director.caption.take().is_some_and(|c| c.0.starts_with("Родился")));
    }

    #[test]
    fn the_camera_turns_to_what_viewers_look_at_but_not_too_often() {
        let mut world = World::new(41, 1);
        world.time = 100.0;
        let mut director = Director::new(&world);
        let id = world.animals[4].id;
        assert!(director.visit(&world, None, id) && director.follow == Some(id));
        assert!(!director.visit(&world, Some(Vec2::ZERO), 0), "not again at once");
        world.time += VISITS + 1.0;
        assert!(director.visit(&world, Some(Vec2::ZERO), 0) && director.follow.is_none());
        world.time += VISITS + 1.0;
        assert!(!director.visit(&world, None, 0), "nowhere to go");
    }

    #[test]
    fn an_omen_comes_before_the_dramas_and_may_be_of_a_place() {
        let mut world = World::new(41, 1);
        let mut director = Director::new(&world);
        let at = Vec2::new(900.0, -300.0);
        let omens = [Event::Turn(Turn::Birthday { years: 10, at }), Event::Turn(Turn::Loved { id: world.animals[3].id, kind: world.animals[3].kind }), Event::Turn(Turn::GladeOpens)];
        director.update(&world, &[mutant(&world, 0)], DT);
        director.update(&world, &[mutant(&world, 1)], DT);
        director.update(&world, &omens, DT);
        world.time += HELD + 0.5;
        director.update(&world, &[], DT);
        assert!(director.follow.is_none() && director.caption.take().is_some_and(|caption| caption.0 == "Острову 10 лет"));
        for _ in 0..300 {
            director.update(&world, &[], DT);
        }
        assert!(director.at.distance(at) < 60.0 && director.zoom < 0.5, "{} {}", director.at, director.zoom);
        world.time += 16.5;
        director.update(&world, &[], DT);
        assert_eq!(director.follow, Some(world.animals[3].id), "then the next omen, and the riddle is given no scene");
    }

    #[test]
    fn a_fight_is_seen_to_its_end_and_its_end_at_once() {
        let mut world = World::new(41, 1);
        let mut director = Director::new(&world);
        let (a, b) = (world.animals[0].id, world.animals[1].id);
        let names = ["Гром".to_owned(), "Иней".to_owned()];
        director.update(&world, &[Event::Saga(Told::Duel { feud: false, ids: [a, b], names })], DT);
        assert_eq!(director.follow, Some(a));
        world.time += 9.0;
        director.update(&world, &[mutant(&world, 5)], DT);
        assert_eq!(director.follow, Some(a), "a birth waits for the end of a fight");
        let won = Told::DuelWon { feud: false, winner: (b, "Иней".to_owned(), false), loser: ("Гром".to_owned(), false) };
        world.time += 1.0;
        director.update(&world, &[Event::Saga(won)], DT);
        assert_eq!(director.follow, Some(b));
        world.time += 7.5;
        director.update(&world, &[], DT);
        assert_eq!(director.follow, Some(world.animals[5].id));
    }
}
