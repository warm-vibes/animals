//! What viewers may do to the world, for good or ill. A good power mends and adds; an ill one burns, starves and
//! sickens. Nothing guards the world from them: enough ill and it ends.

use crate::animal::{Animal, Cause, Genes};
use crate::deck::Element;
use crate::lives::Moment;
use crate::sky::Force;
use crate::{Event, World};
use island_core::{Kind, Vec2};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Power {
    Rain,
    Bloom,
    Heal,
    Litter,
    Ark,
    NewLand,
    Drought,
    Frost,
    Plague,
    Wolves,
    Fire,
    Meteor,
    // Of the chase: laid only while one is on, into its round.
    Breath,
    Fog,
    Bone,
    Trap,
    Aid,
}

/// Why a power could not be carried out; whoever paid for it is owed it back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// It needs a kind and none, or one that it cannot be for, was named.
    NoKind,
    /// None of that kind is left to bear young or to sicken.
    NoneLeft,
    NoLand,
    /// The world has ended.
    Ended,
    /// What it would do is so already.
    Already,
    /// There are as many as the land bears.
    Full,
    /// Too few are left for it.
    Few,
    /// It rains: nothing would catch.
    Wet,
    /// The card has left the table, or was one of a kind and is spent.
    Gone,
    /// Nobody hunts them now: there is nothing to shelter them from.
    Needless,
    /// As many shelters and revolts go on at once as may.
    Busy,
    /// It is for a chase, and none is on that it could still change.
    NoChase,
}

impl Power {
    pub const ALL: [Self; 17] = [
        Self::Rain, Self::Bloom, Self::Heal, Self::Litter, Self::Ark, Self::NewLand,
        Self::Drought, Self::Frost, Self::Plague, Self::Wolves, Self::Fire, Self::Meteor,
        Self::Breath, Self::Fog, Self::Bone, Self::Trap, Self::Aid,
    ];

    /// Whether it is of the chase, and does nothing to the world beside.
    #[must_use]
    pub const fn of_chase(self) -> bool {
        matches!(self, Self::Breath | Self::Fog | Self::Bone | Self::Trap | Self::Aid)
    }

    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Rain => "rain",
            Self::Bloom => "bloom",
            Self::Heal => "heal",
            Self::Litter => "litter",
            Self::Ark => "ark",
            Self::NewLand => "land",
            Self::Drought => "drought",
            Self::Frost => "frost",
            Self::Plague => "plague",
            Self::Wolves => "wolves",
            Self::Fire => "fire",
            Self::Meteor => "meteor",
            Self::Breath => "breath",
            Self::Fog => "fog",
            Self::Bone => "bone",
            Self::Trap => "trap",
            Self::Aid => "aid",
        }
    }

    #[must_use]
    pub fn of(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.id() == id)
    }

    #[must_use]
    pub const fn good(self) -> bool {
        matches!(self, Self::Rain | Self::Bloom | Self::Heal | Self::Litter | Self::Ark | Self::NewLand | Self::Breath | Self::Fog | Self::Bone)
    }

    #[must_use]
    pub const fn of_a_kind(self) -> bool {
        matches!(self, Self::Litter | Self::Ark | Self::Plague)
    }

    /// Its price in Telegram Stars.
    #[must_use]
    pub const fn stars(self) -> u32 {
        match self {
            Self::Rain | Self::Bloom | Self::Breath | Self::Trap => 25,
            Self::Fog | Self::Bone | Self::Aid | Self::Heal | Self::Litter | Self::Drought | Self::Frost => 50,
            Self::Plague => 75,
            Self::Wolves | Self::Fire => 100,
            Self::Ark => 150,
            Self::NewLand => 200,
            Self::Meteor => 250,
        }
    }

    /// Its name and what it does, for a button.
    #[must_use]
    pub const fn words(self) -> (&'static str, &'static str) {
        match self {
            Self::Rain => ("Ливень", "Озёра полнеют, пожары гаснут, трава идёт в рост"),
            Self::Bloom => ("Буйная трава", "Полторы минуты трава растёт вчетверо быстрее"),
            Self::Heal => ("Исцеление", "Все сыты, напоены и здоровы. Мор уходит"),
            Self::Litter => ("Выводок", "У десяти самок вида прямо сейчас рождаются детёныши"),
            Self::Ark => ("Ковчег", "Шесть зверей вида приходят на остров, даже если вид вымер"),
            Self::NewLand => ("Новые земли", "Туман отступает: новая земля и звери на ней"),
            Self::Drought => ("Сушь", "Две минуты озёра мелеют, трава сохнет, пожары злее"),
            Self::Frost => ("Стужа", "Минуту все голодают втрое быстрее"),
            Self::Plague => ("Мор", "Болезнь у вида: слабеют, заражают своих"),
            Self::Wolves => ("Стая волков", "Пять голодных волков выходят к самому большому стаду"),
            Self::Fire => ("Пожар", "Огонь там, куда смотрит камера. Дальше как повезёт"),
            Self::Breath => ("Второе дыхание", "Отрыв +1 сразу"),
            Self::Fog => ("Туман", "В этом раунде отрыв не сократится"),
            Self::Bone => ("Кость", "Стая грызётся: раунд за жертвой, отрыв +1"),
            Self::Trap => ("Капкан", "Отрыв −1 сразу"),
            Self::Aid => ("Подмога", "Удача охотников в этом раунде весит на 1 больше"),
            Self::Meteor => ("Метеорит", "Удар в центр кадра: воронка, огонь, никого живого рядом"),
        }
    }
}

impl World {
    /// Carries a power out for `by`, about `at` (where the camera looks) when it has a place.
    pub fn cast(&mut self, power: Power, kind: Option<Kind>, by: &str, at: Vec2) -> Result<(), Refused> {
        if self.ended {
            return Err(Refused::Ended);
        }
        if power.of_chase() {
            return self.chase_card(power, by);
        }
        let kind = if power.of_a_kind() { Some(kind.ok_or(Refused::NoKind)?) } else { None };
        let time = self.time;
        let mut place = at;
        match power {
            Power::Rain => self.force(Force::Rain, 45.0),
            Power::Bloom => self.force(Force::Bloom, 90.0),
            Power::Heal => {
                self.heal(by, |_| true);
            }
            Power::Litter => {
                let kind = kind.ok_or(Refused::NoKind)?;
                let mut mothers: Vec<(u32, f32, Vec2)> =
                    self.animals.iter().filter(|a| a.kind == kind && a.female && a.grown()).map(|a| (a.id, a.at.distance_squared(at), a.at)).collect();
                if mothers.is_empty() {
                    return Err(Refused::NoneLeft);
                }
                mothers.sort_by(|a, b| a.1.total_cmp(&b.1));
                place = mothers[0].2;
                for (id, ..) in mothers.into_iter().take(10) {
                    let young = 1 + self.rng.below(kind.life().litter.1.min(3));
                    self.births.push((id, young));
                }
            }
            Power::Ark => {
                let kind = kind.ok_or(Refused::NoKind)?;
                place = self.nearest_land(at, 600.0).unwrap_or_else(|| self.anywhere());
                self.settle(kind, 6, Some(place));
            }
            Power::NewLand => {
                // The world has all the land it can keep alive: refused, so that whoever paid has it back.
                place = island_core::Land::hex_middle(self.grow_land(Some(by)).ok_or(Refused::NoLand)?);
            }
            Power::Drought => self.force(Force::Drought, 120.0),
            Power::Frost => self.force(Force::Frost, 60.0),
            Power::Plague => {
                let kind = kind.ok_or(Refused::NoKind)?;
                let mut any = false;
                let mut nearest = f32::MAX;
                for a in self.animals.iter_mut().filter(|a| a.kind == kind) {
                    if !any || self.rng.chance(0.3) {
                        (a.sick_until, a.immune_until) = (time + 60.0, time + 400.0);
                        any = true;
                        if a.at.distance_squared(at) < nearest {
                            (nearest, place) = (a.at.distance_squared(at), a.at);
                        }
                    }
                }
                if !any {
                    return Err(Refused::NoneLeft);
                }
            }
            Power::Wolves => {
                let herd = self.scratch.groups.values().filter(|g| g.0 == Kind::Deer).max_by_key(|g| g.2).map(|g| g.1);
                place = self.hungry_pack(Kind::Wolf, 5, herd.unwrap_or(at));
            }
            Power::Fire => {
                if !self.ignite(at) {
                    return Err(Refused::NoLand);
                }
            }
            Power::Meteor => {
                // It must fall on something: open land within its reach.
                self.nearest_land(at, 300.0).ok_or(Refused::NoLand)?;
                let spared = self.last_pairs(at, 270.0);
                for a in &mut self.animals {
                    if a.at.distance(at) < 270.0 && a.health > 0.0 && !spared.contains(&a.id) {
                        (a.health, a.cause) = (0.0, Cause::Meteor);
                    }
                }
                for ring in 0..10 {
                    let around = Vec2::from_angle(ring as f32 * 0.63) * 300.0;
                    self.ignite(at + around);
                }
                self.ignite(at);
                self.crater(at);
            }
            // Carried out above: they are the chase's.
            Power::Breath | Power::Fog | Power::Bone | Power::Trap | Power::Aid => {}
        }
        self.note_cast(power, kind, by, place);
        self.events.push(Event::Cast { power, kind, by: by.to_owned(), at: place });
        self.answered(power, kind, by, place);
        self.stir(match power {
            Power::Rain => Some(Element::Water),
            Power::Fire => Some(Element::Fire),
            Power::Frost => Some(Element::Cold),
            Power::Plague => Some(Element::Sickness),
            Power::Meteor => Some(Element::Stone),
            Power::Bloom | Power::Litter => Some(Element::Life),
            _ => None,
        });
        self.done(power.good(), by);
        Ok(())
    }

    /// What a power or a deed leaves behind it, whichever it was: who did good or ill, and the world looked at anew.
    pub(crate) fn done(&mut self, good: bool, by: &str) {
        if by == crate::NATURE || by == crate::VOTE {
            // No viewer's doing: not counted for or against them.
        } else if good {
            self.tally.good += 1;
            self.relieved(by);
        } else {
            self.tally.bad += 1;
            self.deck.struck(self.stage);
            // Ill done to a world in hell keeps its storm up for a year more.
            if self.stage == crate::Stage::Hell {
                self.storm_until = self.time + f64::from(crate::YEAR);
            }
        }
        // Who lives has changed: the counts and herds are taken again, for the next to ask.
        self.look();
    }

    /// Heals those it is for: fed, watered, well, and safe from sickness for a while. Those it came in time for
    /// remember who sent it, and so do their herds.
    pub(crate) fn heal(&mut self, by: &str, whom: impl Fn(&Animal) -> bool) {
        self.mended(by, &whom);
        let time = self.time;
        for a in self.animals.iter_mut().filter(|a| a.health > 0.0 && whom(a)) {
            if by != crate::NATURE && by != crate::VOTE && a.in_need(time) {
                a.past.mark(time, Moment::Healed { by: by.to_owned() });
            }
            (a.hunger, a.thirst, a.health, a.sick_until) = (a.hunger.min(15.0), a.thirst.min(15.0), 100.0, 0.0);
            a.immune_until = a.immune_until.max(time + 300.0);
        }
    }

    /// Brings a force on the world for so many seconds, with what it does at once.
    pub(crate) fn force(&mut self, force: Force, seconds: f64) {
        self.sky.bring(force, self.time + seconds);
        match force {
            Force::Rain => {
                self.sky.forces.retain(|(f, _)| *f != Force::Drought);
                self.sky.level = (self.sky.level + 0.5).min(1.0);
            }
            Force::Bloom => {
                for grass in self.grass.values_mut() {
                    for sward in grass.iter_mut().filter(|s| **s > 0.03) {
                        *sward = (*sward + 0.12).min(1.0);
                    }
                }
            }
            Force::Drought | Force::Frost => {}
        }
    }

    /// So many hungry hunters of a kind put down together on the land nearest a place; where that is.
    pub(crate) fn hungry_pack(&mut self, kind: Kind, count: u16, near: Vec2) -> Vec2 {
        let place = self.nearest_land(near, 600.0).unwrap_or_else(|| self.anywhere());
        let group = self.next_group + 1;
        self.next_group = group;
        for n in 0..count {
            let spot = self.land_near(place, 90.0);
            let genes = Genes::first(&mut self.rng);
            let id = self.spawn(kind, spot, 400.0, group, genes, n % 2 == 0);
            if let Some(hunter) = self.animals.iter_mut().find(|a| a.id == id) {
                hunter.hunger = 70.0;
            }
        }
        place
    }

    /// Of every kind all of which stand within `reach` of a place, the outermost female and the outermost male:
    /// one stroke may bring a kind down to them and no further, so that none can end a world.
    fn last_pairs(&self, at: Vec2, reach: f32) -> Vec<u32> {
        let mut spared = Vec::new();
        for kind in Kind::ALL {
            let living = || self.animals.iter().filter(|a| a.kind == kind && a.health > 0.0);
            if living().any(|a| a.at.distance(at) >= reach) {
                continue;
            }
            for female in [true, false] {
                let outermost = living().filter(|a| a.female == female).max_by(|a, b| a.at.distance_squared(at).total_cmp(&b.at.distance_squared(at)).then(a.id.cmp(&b.id)));
                spared.extend(outermost.map(|a| a.id));
            }
        }
        spared
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Stage, DT, YEAR};

    fn run(world: &mut World, seconds: f32) {
        for _ in 0..(seconds / DT) as u32 {
            world.step();
        }
    }

    fn middle(world: &World) -> Vec2 {
        world.animals.iter().find(|a| a.kind == Kind::Deer).map_or(Vec2::ZERO, |a| a.at)
    }

    #[test]
    fn good_powers_add_and_mend() {
        let mut world = World::new(21, 1);
        let at = middle(&world);
        let deer = world.animals.iter().filter(|a| a.kind == Kind::Deer).count();
        world.cast(Power::Litter, Some(Kind::Deer), "Вася", at).expect("deer to bear");
        world.step();
        assert!(world.animals.iter().filter(|a| a.kind == Kind::Deer).count() >= deer + 10);
        assert_eq!(world.cast(Power::Litter, None, "Вася", at), Err(Refused::NoKind));
        let open = world.hexes.len();
        world.cast(Power::NewLand, None, "Вася", at).expect("land beside");
        assert_eq!(world.hexes.len(), open + 1);
        world.animals.retain(|a| a.kind != Kind::Wolf);
        assert_eq!(world.cast(Power::Litter, Some(Kind::Wolf), "Вася", at), Err(Refused::NoneLeft));
        world.cast(Power::Ark, Some(Kind::Wolf), "Вася", at).expect("an ark");
        assert_eq!(world.animals.iter().filter(|a| a.kind == Kind::Wolf).count(), 6);
        assert_eq!(world.tally.good, 3);
        assert_eq!(Power::of("meteor"), Some(Power::Meteor));
        assert!(Power::ALL.iter().all(|p| Power::of(p.id()) == Some(*p) && p.stars() > 0));
    }

    #[test]
    fn fire_burns_until_rain_and_a_meteor_kills_what_is_under_it() {
        let mut world = World::new(22, 1);
        world.time = f64::from(crate::SEASON) * 1.2;
        let at = middle(&world);
        // The summer is on already: nature adds nothing of its own. A single spark may die where it fell.
        world.season = 1;
        for _ in 0..3 {
            world.cast(Power::Fire, None, "Петя", at).expect("land to burn");
            run(&mut world, 9.0);
        }
        assert!(world.fires.len() + world.scorched.len() > 4, "{} {}", world.fires.len(), world.scorched.len());
        world.cast(Power::Rain, None, "Маша", at).expect("rain");
        run(&mut world, 12.0);
        assert!(world.fires.is_empty(), "{} still burn", world.fires.len());
        let at = middle(&world);
        let near = world.animals.iter().filter(|a| a.at.distance(at) < 250.0).count();
        let before = world.animals.len();
        world.cast(Power::Meteor, None, "Петя", at).expect("a meteor");
        world.step();
        assert!(near > 0 && world.animals.len() <= before - near);
    }

    #[test]
    fn a_meteor_over_all_that_lives_leaves_a_pair_of_each_kind() {
        let mut world = World::new(26, 1);
        let at = middle(&world);
        let mut kept = [0; 10];
        world.animals.retain(|a| {
            let n = &mut kept[a.kind.index() * 2 + usize::from(a.female)];
            *n += 1;
            *n <= 1
        });
        assert_eq!(world.animals.len(), 10);
        for a in &mut world.animals {
            a.at = at;
        }
        world.look();
        world.cast(Power::Meteor, None, "Петя", at).expect("a meteor");
        world.step();
        assert!(!world.ended && Kind::ALL.iter().all(|kind| world.count(*kind) == 2), "{:?}", world.counts());
    }

    #[test]
    fn a_bloom_on_poor_ground_fades_to_what_the_ground_bears() {
        let mut world = World::new(25, 1);
        let at = middle(&world);
        for _ in 0..3 {
            world.cast(Power::Bloom, None, "Вася", at).expect("bloom");
        }
        let ground = world.land.cells(island_core::Land::sector_of(at));
        let over = |world: &World| {
            let grass = &world.grass[&island_core::Land::sector_of(at)];
            grass.iter().zip(&ground).filter(|(sward, ground)| ground.fertility() > 0.0 && **sward > 0.35 + 0.65 * ground.fertility() + 0.001).count()
        };
        assert!(over(&world) > 0, "no poor ground in the sector to try it on");
        run(&mut world, 120.0);
        assert_eq!(over(&world), 0);
    }

    #[test]
    fn enough_ill_brings_hell_and_then_the_end() {
        let mut world = World::new(23, 1);
        let mut hell = false;
        for round in 0..60 {
            let at = middle(&world);
            for power in [Power::Meteor, Power::Fire, Power::Drought, Power::Frost] {
                let _ = world.cast(power, None, "Хаос", at);
            }
            for kind in Kind::ALL {
                let _ = world.cast(Power::Plague, Some(kind), "Хаос", at);
            }
            run(&mut world, 40.0);
            hell |= world.stage == Stage::Hell;
            if world.ended {
                assert!(hell && round > 0);
                assert!(world.events.contains(&Event::End));
                return;
            }
        }
        panic!("the world outlived an hour of ill: {:?}, mood {}", world.counts(), world.mood);
    }

    #[test]
    fn a_tended_world_reaches_a_golden_age() {
        let mut world = World::new(24, 1);
        let mut golden = false;
        for _ in 0..(3.0 * YEAR / 30.0) as u32 {
            let at = middle(&world);
            world.cast(Power::Bloom, None, "Добро", at).expect("bloom");
            for kind in Kind::ALL {
                let _ = world.cast(Power::Litter, Some(kind), "Добро", at);
            }
            run(&mut world, 30.0);
            golden |= world.stage == Stage::Golden;
        }
        assert!(golden, "mood {} counts {:?}", world.mood, world.counts());
    }
}
