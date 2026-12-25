//! The camera with no one at it: it stays with one animal for a while, leaves at once for what viewers do to the
//! world, and goes to a hunt or a birth when nothing weightier is on.

use crate::animal::Doing;
use crate::deed::Verb;
use crate::gift::Gift;
use crate::tell::capital;
use crate::{words, Event, Power, World};
use island_core::{Kind, Rng, Vec2, SECTOR};

/// Farther than this the camera does not glide: it cuts.
const CUT: f32 = 2400.0;

#[derive(Debug, Clone)]
pub struct Director {
    pub at: Vec2,
    pub zoom: f32,
    pub follow: Option<u32>,
    /// A place held, how wide, and until when.
    hold: Option<(Vec2, f32, f64)>,
    until: f64,
    since: f64,
    /// How weighty the scene on is: 0 a stroll, 1 a birth, 2 a hunt.
    weight: u8,
    /// The camera leapt this tick.
    pub cut: bool,
    /// A caption to show, for so many seconds; taken by whoever shows it.
    pub caption: Option<(String, f32)>,
    rng: Rng,
}

impl Director {
    #[must_use]
    pub fn new(world: &World) -> Self {
        let at = world.animals.first().map_or(Vec2::ZERO, |a| a.at);
        Self { at, zoom: 1.0, follow: None, hold: None, until: 0.0, since: 0.0, weight: 0, cut: true, caption: None, rng: Rng::new(world.land.seed ^ 0xCA) }
    }

    /// Where a power for a place would land now: what the camera looks at.
    #[must_use]
    pub const fn focus(&self) -> Vec2 {
        self.at
    }

    fn scene(&mut self, world: &World, id: u32, weight: u8, seconds: f32, caption: String) {
        (self.follow, self.weight, self.since, self.until) = (Some(id), weight, world.time, world.time + f64::from(seconds));
        self.caption = Some((caption, 7.0));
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
                    self.caption = Some((format!("{}{of} · {by}", power.words().0), 9.0));
                }
                Event::Deed { deed, by, at } => {
                    let wide = if matches!(deed.verb, Verb::Burn | Verb::Strike) || (deed.verb == Verb::Come && !deed.good) { 0.72 } else { 0.9 };
                    self.hold = Some((*at, wide, time + 16.0));
                    self.follow = None;
                    self.caption = Some((format!("{} · {by}", deed.name), 9.0));
                }
                Event::Mutant { id, kind, gift, .. } if self.hold.is_none() && self.weight < 2 => {
                    if let Some(a) = world.animals.iter().find(|a| a.id == *id) {
                        self.scene(world, *id, 1, 14.0, format!("Мутант! {} {} {}", capital(kind.life().one), a.name(), words::of_one(*gift)));
                    }
                }
                Event::NewLand { sector, .. } => {
                    let middle = Vec2::new(sector.0 as f32 + 0.5, sector.1 as f32 + 0.5) * SECTOR;
                    self.hold = Some((middle, 0.34, time + 12.0));
                    self.follow = None;
                }
                Event::Chase { hunter, .. } if self.hold.is_none() && (self.weight < 2 || time - self.since > 12.0) => {
                    if let Some(a) = world.animals.iter().find(|a| a.id == *hunter) {
                        self.scene(world, *hunter, 2, 22.0, format!("Охота: {} {}", a.kind.life().one, a.name()));
                    }
                }
                Event::Born { mother, kind, young, .. } if self.hold.is_none() && self.weight == 0 && time - self.since > 10.0 => {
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
        let (target, wide) = match (self.hold, self.follow.and_then(|id| world.animals.iter().find(|a| a.id == id))) {
            (Some((at, wide, _)), _) => (at, wide),
            (None, Some(a)) => (a.at, 1.0),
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
        let wards: Vec<&crate::animal::Animal> = world.animals.iter().filter(|a| a.ward.is_some()).collect();
        // Mutants are few and worth a look: one in four scenes is of one, while there are any.
        let mutants: Vec<&crate::animal::Animal> = world.animals.iter().filter(|a| a.genes.gift != Gift::Plain).collect();
        let pick = if !mutants.is_empty() && self.rng.chance(0.25) {
            mutants[self.rng.below(mutants.len())]
        } else if !wards.is_empty() && self.rng.chance(0.3) {
            wards[self.rng.below(wards.len())]
        } else {
            let wanted = [Kind::Deer, Kind::Fox, Kind::Wolf, Kind::Deer, Kind::Hare, Kind::Grouse, Kind::Wolf, Kind::Fox][self.rng.below(8)];
            let of_kind: Vec<&crate::animal::Animal> = world.animals.iter().filter(|a| a.kind == wanted).collect();
            if of_kind.is_empty() { &world.animals[self.rng.below(world.animals.len())] } else { of_kind[self.rng.below(of_kind.len())] }
        };
        let doing = match pick.doing {
            Doing::Graze => "пасётся",
            Doing::Drink => "идёт к воде",
            Doing::Rest => "отдыхает",
            Doing::Flee => "спасается",
            Doing::Hunt => "охотится",
            Doing::Eat => "ест",
            Doing::Roam => "ищет добычу",
            Doing::Idle => "гуляет",
        };
        let ward = pick.ward.as_ref().map_or_else(String::new, |w| format!(" · опекун {}", w.1));
        let caption = format!("{} {} {doing}{ward}", capital(pick.kind.life().one), pick.name());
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
}
