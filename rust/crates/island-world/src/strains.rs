//! Breeds by descent. Now and then the animals of a kind that live in one place have come to be unlike the rest of
//! it in some trait: by what the place asks of them, or by who their fathers happened to be. They are then a breed
//! of their own, with a name made by rule from the trait and the place, and a marking to be known by. It is found,
//! never arranged: when no part of a kind has drifted away there is no new breed. Its young belong to it as long
//! as they have the trait it is told by; it spreads, takes the kind over, or dies out.

use crate::animal::{Animal, Genes};
use crate::saga::Told;
use crate::traits::TRAITS;
use crate::{World, SEASON, TICKS, YEAR};
use island_core::feed::Dress;
use island_core::{Ground, Hex, Kind, Land, Vec2};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// So many alike in one place are a breed: of the grazers, and of the hunters, who are few.
const ENOUGH: (usize, usize) = (9, 5);
/// How far their mean must be from the kind's, and how much surer than chance.
const APART: f32 = 0.12;
const SURE: f32 = 3.6;
/// So many breeds of a kind live at once: more, and no one could tell them apart.
const AT_MOST: usize = 2;
/// How far from the middle of the place its members may live when it is found.
const HOME: f32 = 2300.0;
/// Seconds after one breed before the next, in the whole world and in one kind.
const REST: f64 = 40.0;
const KIND_RESTS: f64 = SEASON as f64;

/// What a breed is told by, far to one side or to the other: how many are said to be, and of how many something is
/// said, what sets them apart, and the colour of their marking. In the order of `Genes::traits`.
type Side = (&'static str, &'static str, &'static str, [u8; 3]);
const SAID: [[Side; 2]; TRAITS] = [
    [("неторопливые", "неторопливых", "никуда не спешат и едят меньше", [150, 140, 120]), ("быстрые", "быстрых", "бегают быстрее сородичей", [70, 190, 235])],
    [("беспечные", "беспечных", "не оглядываются на каждый шорох", [240, 200, 150]), ("чуткие", "чутких", "замечают всё раньше других", [250, 235, 120])],
    [("выносливые", "выносливых", "обходятся малым", [120, 150, 90]), ("прожорливые", "прожорливых", "едят за двоих", [225, 150, 60])],
    [("малые", "малых", "мельче сородичей и сыты малым", [170, 220, 130]), ("рослые", "рослых", "крупнее сородичей, их труднее взять", [215, 110, 60])],
    [("пугливые", "пугливых", "убегают от любой тени", [190, 200, 215]), ("бесстрашные", "бесстрашных", "подпускают опасность совсем близко", [220, 50, 50])],
    [("плодовитые", "плодовитых", "малышей у них больше всех", [255, 170, 190]), ("заботливые", "заботливых", "малышей мало, но растут они крепкими", [240, 130, 170])],
    [("скороспелые", "скороспелых", "взрослеют раньше сородичей", [190, 235, 110]), ("вековые", "вековых", "живут дольше сородичей", [200, 200, 205])],
    [("дневные", "дневных", "при солнце видят дальше всех", [255, 220, 90]), ("ночные", "ночных", "видят в темноте", [70, 70, 160])],
    [("летние", "летних", "легко переносят жару", [250, 190, 80]), ("снежные", "снежных", "им не страшна стужа", [250, 252, 255])],
    [("разборчивые", "разборчивых", "едят только лучшее", [150, 210, 150]), ("всеядные", "всеядных", "едят то, что другие обходят", [150, 100, 60])],
    [("сухопутные", "сухопутных", "держатся подальше от воды", [215, 185, 120]), ("речные", "речных", "идут вброд там, где другие сворачивают", [50, 160, 170])],
    [("вольные", "вольных", "гуляют сами по себе", [180, 160, 230]), ("дружные", "дружных", "держатся вместе, их труднее взять", [255, 140, 90])],
    [("тёмные", "тёмных", "темнее сородичей", [50, 44, 52]), ("светлые", "светлых", "светлее сородичей", [255, 244, 214])],
    [("сизые", "сизых", "отливают синевой", [120, 150, 205]), ("огненные", "огненных", "ярче сородичей", [245, 90, 30])],
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Strain {
    pub id: u32,
    pub kind: Kind,
    /// «снежные зайцы», and of them, «снежных зайцев».
    pub name: String,
    pub of: String,
    /// The trait it is told by, which side of the kind it is on, and half the way there: from that on one is of it.
    pub led_by: u8,
    pub more: bool,
    half: f32,
    pub since: f64,
    /// How many it began with, and how many there are.
    began: u32,
    #[serde(default)]
    pub count: u32,
    #[serde(default)]
    spread: bool,
    #[serde(default)]
    pub rules: bool,
    /// Who of it died last, and whether a female.
    #[serde(default)]
    pub(crate) last: (String, bool),
}

impl Strain {
    const fn side(&self) -> &'static Side {
        &SAID[self.led_by as usize][self.more as usize]
    }

    /// What sets them apart, in words.
    #[must_use]
    pub const fn why(&self) -> &'static str {
        self.side().2
    }

    /// The marking they are known by: its colour, and where on the body it is, which goes by the breed's number.
    #[must_use]
    pub const fn dress(&self) -> Dress {
        Dress { colour: self.side().3, pattern: 1 + (self.id % 3) as u8 }
    }

    /// Whether one with these genes is on its side.
    #[must_use]
    pub fn has(&self, genes: &Genes) -> bool {
        let own = genes.traits()[self.led_by as usize];
        if self.more { own > self.half } else { own < self.half }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Strains {
    pub alive: Vec<Strain>,
    next: u32,
    rests: f64,
    kinds: BTreeMap<Kind, f64>,
    /// How many there have been.
    pub minted: u32,
}

/// The mean of each trait of some animals, and how far one strays from it.
fn mean_of(all: &[[f32; TRAITS]]) -> ([f32; TRAITS], [f32; TRAITS]) {
    let n = all.len().max(1) as f32;
    let (mut mean, mut spread) = ([0.0; TRAITS], [0.0; TRAITS]);
    for one in all {
        for t in 0..TRAITS {
            mean[t] += one[t] / n;
        }
    }
    for one in all {
        for t in 0..TRAITS {
            spread[t] += (one[t] - mean[t]).powi(2) / n;
        }
    }
    (mean, spread.map(f32::sqrt))
}

impl World {
    /// The mean and the spread of each trait among the living of a kind.
    #[must_use]
    pub fn traits_of(&self, kind: Kind) -> ([f32; TRAITS], [f32; TRAITS]) {
        let all: Vec<[f32; TRAITS]> = self.animals.iter().filter(|a| a.kind == kind).map(|a| a.genes.traits()).collect();
        mean_of(&all)
    }

    /// The breed an animal is of, if of one.
    #[must_use]
    pub fn strain(&self, a: &Animal) -> Option<&Strain> {
        if a.strain == 0 { None } else { self.strains.alive.iter().find(|s| s.id == a.strain) }
    }

    /// Of which of its parents' breeds a newborn is: the first whose trait it has; 0 for neither.
    pub(crate) fn bred(&self, genes: &Genes, parents: [u32; 2]) -> u32 {
        parents.into_iter().filter(|id| *id != 0).find(|id| self.strains.alive.iter().any(|s| s.id == *id && s.has(genes))).unwrap_or(0)
    }

    /// Every other second, one kind after another: whether its breeds live and spread, and whether a new one is there.
    pub(crate) fn strains_step(&mut self) {
        let second = self.tick / TICKS;
        if !second.is_multiple_of(2) {
            return;
        }
        let kind = Kind::ALL[(second / 2) as usize % Kind::ALL.len()];
        self.follow_strains(kind);
        if self.time >= self.strains.rests && self.strains.kinds.get(&kind).is_none_or(|until| self.time >= *until) {
            self.find_strain(kind);
        }
    }

    fn follow_strains(&mut self, kind: Kind) {
        let all = self.count(kind);
        let mut told = Vec::new();
        let mut usual = Vec::new();
        let (animals, time) = (&self.animals, self.time);
        self.strains.alive.retain_mut(|s| {
            if s.kind != kind {
                return true;
            }
            let mut homes: Vec<Hex> = Vec::new();
            let (mut count, mut one) = (0, 0);
            for a in animals.iter().filter(|a| a.strain == s.id) {
                count += 1;
                one = a.id;
                let hex = Land::hex_of(a.at);
                if !homes.contains(&hex) {
                    homes.push(hex);
                }
            }
            s.count = count;
            let old = time - s.since > f64::from(SEASON);
            if count == 0 {
                told.push(Told::StrainGone { name: s.of.clone(), last: s.last.0.clone(), female: s.last.1 });
                return false;
            }
            if count * 10 >= all * 9 && time - s.since > f64::from(2.0 * YEAR) {
                // All that is left of the kind: it is the kind now, and new breeds will come of it.
                usual.push(s.id);
                told.push(Told::StrainWon { id: one, kind, name: s.name.clone() });
                return false;
            }
            if !s.rules && old && count * 2 >= all {
                s.rules = true;
                s.spread = true;
                told.push(Told::StrainRules { id: one, name: s.name.clone() });
            } else if s.rules && count * 3 < all {
                s.rules = false;
            } else if !s.spread && old && homes.len() >= 3 && count * 2 >= s.began * 5 {
                s.spread = true;
                told.push(Told::StrainSpread { id: one, name: s.name.clone(), count });
            }
            true
        });
        for a in self.animals.iter_mut().filter(|a| usual.contains(&a.strain)) {
            a.strain = 0;
        }
        for one in told {
            self.told(one);
        }
    }

    /// Looks for a part of the kind that has drifted from the rest: those of one hex against all that are of no
    /// breed, trait by trait. What they are farthest apart in, for how surely, is what the breed is told by.
    fn find_strain(&mut self, kind: Kind) {
        if self.strains.alive.iter().filter(|s| s.kind == kind).count() >= AT_MOST {
            return;
        }
        let enough = if kind.life().prey.is_empty() { ENOUGH.0 } else { ENOUGH.1 };
        // Those of no breed, and those of one that has all but become the kind.
        let ruling: Vec<u32> = self.strains.alive.iter().filter(|s| s.rules).map(|s| s.id).collect();
        let kin: Vec<(usize, [f32; TRAITS])> = self
            .animals
            .iter()
            .enumerate()
            .filter(|(_, a)| a.kind == kind && (a.strain == 0 || ruling.contains(&a.strain)))
            .map(|(index, a)| (index, a.genes.traits()))
            .collect();
        if kin.len() < enough * 2 {
            return;
        }
        let usual: Vec<[f32; TRAITS]> = kin.iter().map(|(_, traits)| *traits).collect();
        let (mean, spread) = mean_of(&usual);
        let mut homes: BTreeMap<Hex, Vec<usize>> = BTreeMap::new();
        for (n, (index, _)) in kin.iter().enumerate() {
            homes.entry(Land::hex_of(self.animals[*index].at)).or_default().push(n);
        }
        let mut best: Option<(f32, Hex, usize, f32)> = None;
        for (hex, members) in homes.iter().filter(|(_, members)| members.len() >= enough) {
            for t in 0..TRAITS {
                let here = members.iter().map(|n| kin[*n].1[t]).sum::<f32>() / members.len() as f32;
                let apart = here - mean[t];
                let sure = apart.abs() / spread[t].max(0.03) * (members.len() as f32).sqrt();
                let taken = self.strains.alive.iter().any(|s| s.kind == kind && usize::from(s.led_by) == t && s.more == (apart > 0.0));
                // The old traits are held closer to the usual than the rest, and less of them is as much.
                let far = apart.abs() / if (4..12).contains(&t) { 1.0 } else { 0.45 };
                if far > APART && sure > SURE && !taken && best.is_none_or(|(b, ..)| far > b) {
                    best = Some((far, *hex, t, here));
                }
            }
        }
        let Some((_, hex, led_by, here)) = best else { return };
        let (more, half) = (here > mean[led_by], (here + mean[led_by]) / 2.0);
        let middle = homes[&hex].iter().map(|n| self.animals[kin[*n].0].at).sum::<Vec2>() / homes[&hex].len() as f32;
        let members: Vec<usize> = homes
            .values()
            .flatten()
            .filter(|n| if more { kin[**n].1[led_by] > half } else { kin[**n].1[led_by] < half })
            .map(|n| kin[*n].0)
            .filter(|index| self.animals[*index].at.distance(middle) < HOME)
            .collect();
        if members.len() < enough {
            return;
        }
        self.mint(kind, led_by, more, half, middle, &members);
    }

    fn mint(&mut self, kind: Kind, led_by: usize, more: bool, half: f32, middle: Vec2, members: &[usize]) {
        let (many, of_many) = (kind.life().many, kind.life().of_many);
        let (adjective, of_adjective, ..) = SAID[led_by][usize::from(more)];
        let (place, of_place, strong) = self.called_after(kind, middle, members);
        let taken = |name: &str| self.strains.alive.iter().any(|s| s.name == name);
        // A breed of one sort of ground goes by it; the rest by what they are; both words when each alone is taken.
        let by_place = (format!("{place} {many}"), format!("{of_place} {of_many}"));
        let by_trait = (format!("{adjective} {many}"), format!("{of_adjective} {of_many}"));
        let (name, of) = if strong && !taken(&by_place.0) {
            by_place
        } else if !taken(&by_trait.0) {
            by_trait
        } else {
            (format!("{adjective} {place} {many}"), format!("{of_adjective} {of_place} {of_many}"))
        };
        self.strains.next += 1;
        self.strains.minted += 1;
        let (id, count) = (self.strains.next, members.len() as u32);
        for &index in members {
            self.animals[index].strain = id;
        }
        let first = self.animals[members[0]].id;
        let strain = Strain { id, kind, name: name.clone(), of, led_by: led_by as u8, more, half, since: self.time, began: count, count, spread: false, rules: false, last: (String::new(), false) };
        let why = strain.why();
        self.strains.alive.push(strain);
        self.strains.rests = self.time + REST;
        self.strains.kinds.insert(kind, self.time + KIND_RESTS);
        self.told(Told::Strain { id: first, name, why, count });
    }

    /// What the place of a breed is called, one and of it, and whether it is a place of its own: most of the breed
    /// on ground that few of its kind live on.
    fn called_after(&self, kind: Kind, middle: Vec2, members: &[usize]) -> (&'static str, &'static str, bool) {
        let named = |ground: Ground| match ground {
            Ground::Forest => Some(("лесные", "лесных")),
            Ground::Swamp => Some(("болотные", "болотных")),
            Ground::Dry => Some(("степные", "степных")),
            Ground::Sand => Some(("береговые", "береговых")),
            Ground::Meadow | Ground::Lake | Ground::Sea => None,
        };
        let share = |of: &mut dyn Iterator<Item = &Animal>| {
            let (mut n, mut on) = (0.0_f32, BTreeMap::new());
            for a in of {
                n += 1.0;
                if let Some(words) = named(self.ground(a.at)) {
                    *on.entry(words).or_insert(0.0_f32) += 1.0;
                }
            }
            on.values_mut().for_each(|count| *count /= n.max(1.0));
            on
        };
        let here = share(&mut members.iter().map(|index| &self.animals[*index]));
        let all = share(&mut self.animals.iter().filter(|a| a.kind == kind));
        if let Some((words, part)) = here.into_iter().max_by(|a, b| a.1.total_cmp(&b.1)).filter(|(_, part)| *part >= 0.4) {
            return (words.0, words.1, part >= 0.55 && all.get(&words).copied().unwrap_or(0.0) < 0.6 * part);
        }
        let out = middle - self.middle();
        let words = if out.length() < 900.0 {
            ("луговые", "луговых")
        } else if out.x.abs() > out.y.abs() {
            if out.x > 0.0 { ("восточные", "восточных") } else { ("западные", "западных") }
        } else if out.y > 0.0 {
            ("южные", "южных")
        } else {
            ("северные", "северных")
        };
        (words.0, words.1, false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Event, DT};

    fn heard(world: &mut World) -> Vec<Told> {
        world.events.drain(..).filter_map(|event| if let Event::Saga(told) = event { Some(told) } else { None }).collect()
    }

    /// Every deer usual, and those of the hex with the most of them made unlike the rest by `change`.
    fn a_part_apart(change: impl Fn(&mut Genes)) -> (World, Vec<u32>) {
        let mut world = World::new(9, 1);
        world.settle(Kind::Deer, 60, None);
        let mut homes: BTreeMap<Hex, Vec<u32>> = BTreeMap::new();
        for a in world.animals.iter_mut().filter(|a| a.kind == Kind::Deer) {
            a.genes.nature = crate::traits::Nature::default();
            homes.entry(Land::hex_of(a.at)).or_default().push(a.id);
        }
        let part = homes.into_values().max_by_key(Vec::len).expect("deer");
        for a in world.animals.iter_mut().filter(|a| part.contains(&a.id)) {
            change(&mut a.genes);
        }
        world.look();
        (world, part)
    }

    #[test]
    fn a_part_of_a_kind_that_has_drifted_apart_is_a_breed_and_no_other_is() {
        let (mut world, part) = a_part_apart(|genes| genes.nature.warm = 1.45);
        world.find_strain(Kind::Deer);
        let told = heard(&mut world);
        let [Told::Strain { name, why, count, .. }] = &told[..] else { panic!("{told:?}") };
        assert_eq!((*why, *count as usize), ("им не страшна стужа", part.len()));
        assert!(name.ends_with(" олени"), "{name}");
        assert!(world.animals.iter().all(|a| (a.strain != 0) == part.contains(&a.id)));
        let strain = world.strains.alive[0].clone();
        assert!(strain.of.ends_with(" оленей") && strain.dress().colour == [250, 252, 255]);
        // Its young are of it while they have what it is told by.
        let warm = world.animals.iter().find(|a| a.strain != 0).expect("one of it").genes.clone();
        let usual = world.animals.iter().find(|a| a.strain == 0 && a.kind == Kind::Deer).expect("one not").genes.clone();
        assert_eq!((world.bred(&warm, [0, strain.id]), world.bred(&usual, [strain.id, 0]), world.bred(&warm, [0, 0])), (strain.id, 0, 0));
        // Told once, and not found again in the same place.
        world.find_strain(Kind::Deer);
        assert!(heard(&mut world).is_empty());
        let (mut alike, _) = a_part_apart(|_| ());
        alike.animals.iter_mut().for_each(|a| (a.genes.size, a.genes.speed, a.genes.sense, a.genes.thrift, a.genes.coat) = (1.0, 1.0, 1.0, 1.0, [1.0; 3]));
        alike.find_strain(Kind::Deer);
        assert!(heard(&mut alike).is_empty() && alike.strains.alive.is_empty(), "a kind all alike has no breeds");
    }

    #[test]
    fn a_breed_spreads_rules_becomes_its_kind_or_ends() {
        let (mut world, _) = a_part_apart(|genes| genes.nature.swim = 1.5);
        world.find_strain(Kind::Deer);
        heard(&mut world);
        let id = world.strains.alive[0].id;
        world.time += f64::from(SEASON) * 1.5;
        let deer = world.count(Kind::Deer) as usize;
        world.animals.iter_mut().filter(|a| a.kind == Kind::Deer).take(deer * 6 / 10).for_each(|a| a.strain = id);
        world.follow_strains(Kind::Deer);
        assert!(matches!(&heard(&mut world)[..], [Told::StrainRules { .. }]));
        let mut ending = world.clone();
        world.time += f64::from(YEAR) * 3.0;
        world.animals.iter_mut().filter(|a| a.kind == Kind::Deer).for_each(|a| a.strain = id);
        world.follow_strains(Kind::Deer);
        assert!(matches!(&heard(&mut world)[..], [Told::StrainWon { .. }]));
        assert!(world.strains.alive.is_empty() && world.animals.iter().all(|a| a.strain == 0));
        ending.animals.iter_mut().for_each(|a| a.strain = 0);
        ending.follow_strains(Kind::Deer);
        assert!(matches!(&heard(&mut ending)[..], [Told::StrainGone { .. }]) && ending.strains.alive.is_empty());
    }

    #[test]
    fn frost_after_frost_makes_the_coats_thicker_and_drought_the_thinner() {
        // Nine worlds each way, so that what is seen is the choosing and not one world's luck.
        let grown = |force: crate::sky::Force| {
            let (mut begun, mut ended, mut worlds) = (0.0, 0.0, 0.0_f32);
            for seed in 3..12 {
                let mut world = World::new(seed, 1);
                // The weather alone chooses here: no hidden glade mends the frozen, no year of the waters helps them.
                world.fate.off = crate::fate::Omen::ALL.into_iter().collect();
                let warm = |world: &World| {
                    let coats: Vec<f32> = world.animals.iter().filter(|a| a.kind.life().prey.is_empty()).map(|a| a.genes.nature.warm).collect();
                    (coats.len(), coats.iter().sum::<f32>() / coats.len().max(1) as f32)
                };
                let before = warm(&world).1;
                for _ in 0..(5.0 * YEAR / DT) as u32 {
                    // A part of every season; the rest of it is for bearing young.
                    if world.time.rem_euclid(f64::from(SEASON)) < f64::from(SEASON) * 0.35 {
                        world.sky.bring(force, world.time + 1.0);
                    }
                    world.glut.ripe = 0.0;
                    world.step();
                    world.events.clear();
                }
                let (left, after) = warm(&world);
                println!("{force:?} of seed {seed}: warm {before:.3} to {after:.3}, {left} left");
                if left > 20 {
                    (begun, ended, worlds) = (begun + before, ended + after, worlds + 1.0);
                }
            }
            assert!(worlds > 2.0, "too few outlived it to tell");
            (begun / worlds, ended / worlds)
        };
        let ((from, frost), (_, drought)) = (grown(crate::sky::Force::Frost), grown(crate::sky::Force::Drought));
        assert!(frost > from + 0.05 && drought < frost - 0.1, "from {from}: after frosts {frost}, after droughts {drought}");
    }
}
