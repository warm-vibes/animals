//! What an animal has from its parents beyond its build: how bold it is, how it raises its young, how long it
//! lives, what it sees by night, what cold and heat do to it, what it eats, whether it wades, how it keeps with its
//! own. Every one of these is a gain in one thing and a loss in another, so none is best everywhere: what the land
//! asks of a kind is what the kind becomes.

use crate::animal::Genes;
use crate::sky::Rates;
use crate::STUBBLE;
use island_core::Rng;
use serde::{Deserialize, Serialize};

/// How much of what sets its parents apart from their kind a child keeps.
const LIKE_PARENTS: f32 = 0.97;
/// How far a child is thrown from the mean of its parents, and how far a founder from the usual.
const THROW: f32 = 0.22;
const FOUNDER: f32 = 0.32;
/// One birth in so many throws one of these far to one side, and how far.
const LEAP: f32 = 45.0;
const LEAPS: (f32, f32) = (0.3, 0.55);
/// What a frost takes a second from one with no coat to speak of, and a drought from one in a coat twice too thick;
/// and the most of either. One that is well fed mends nearly as fast: it is the hungry whom weather kills.
const EXPOSED: f32 = 4.5;
const EXPOSED_AT_MOST: f32 = 1.5;
/// No trait goes past these.
const LEAST: f32 = 0.45;
pub(crate) const MOST: f32 = 1.9;

/// The traits a breed may be told by, in the order of `Genes::traits`.
pub const TRAITS: usize = 14;
/// Their names, for whoever prints them.
pub const NAMES: [&str; TRAITS] = ["speed", "sense", "need", "size", "bold", "care", "years", "night", "warm", "diet", "swim", "kin", "light", "red"];

/// Each about 1, the usual of a kind. A save from before one of them has it usual.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Nature {
    /// How near it lets danger come: more time to eat, and less to run. A bold hunter strikes surer and is hurt
    /// oftener.
    pub bold: f32,
    /// Few young, each fed and guarded longer; or many, each left to itself.
    pub care: f32,
    /// How long it lives, and how long it is in growing up and in bearing again.
    pub years: f32,
    /// What it sees by night, at the cost of what it sees by day.
    pub night: f32,
    /// How thick its coat is: a stay against frost and a burden in heat.
    pub warm: f32,
    /// How low it crops and what else it eats, and how much less good a full meal does it.
    pub diet: f32,
    /// How deep it wades; it is the slower on dry land.
    pub swim: f32,
    /// How close it keeps to its own: safer together, and sick together.
    pub kin: f32,
}

impl Default for Nature {
    fn default() -> Self {
        Self { bold: 1.0, care: 1.0, years: 1.0, night: 1.0, warm: 1.0, diet: 1.0, swim: 1.0, kin: 1.0 }
    }
}

impl Nature {
    const fn all(&self) -> [f32; 8] {
        [self.bold, self.care, self.years, self.night, self.warm, self.diet, self.swim, self.kin]
    }

    const fn of([bold, care, years, night, warm, diet, swim, kin]: [f32; 8]) -> Self {
        Self { bold, care, years, night, warm, diet, swim, kin }
    }

    pub fn first(rng: &mut Rng) -> Self {
        Self::of([(); 8].map(|()| rng.about(1.0, FOUNDER)))
    }

    /// The mean of its parents with a throw in it, and once in a while a leap: what a kind drifts and is chosen by.
    pub fn child(a: &Self, b: &Self, rng: &mut Rng) -> Self {
        let (a, b) = (a.all(), b.all());
        let mut own = [0, 1, 2, 3, 4, 5, 6, 7].map(|n| rng.about(1.0 + ((a[n] + b[n]) / 2.0 - 1.0) * LIKE_PARENTS, THROW));
        if rng.chance(1.0 / LEAP) {
            let far = rng.between(LEAPS.0, LEAPS.1);
            own[rng.below(8)] += if rng.chance(0.5) { far } else { -far };
        }
        Self::of(own.map(|one| one.clamp(LEAST, MOST)))
    }
}

impl Genes {
    /// Every trait a breed may be told by, each about 1; the last two are how light its coat is and how red.
    #[must_use]
    pub fn traits(&self) -> [f32; TRAITS] {
        let [bold, care, years, night, warm, diet, swim, kin] = self.nature.all();
        let light = self.coat.iter().sum::<f32>() / 3.0;
        [self.speed, self.sense, self.thrift, self.size, bold, care, years, night, warm, diet, swim, kin, light, 1.0 + (self.coat[0] - self.coat[2]) / 2.0]
    }

    /// What its body costs to keep, of a usual one's: a large one and a swift one eat more, keen senses, night eyes
    /// and a thick coat a little more.
    #[must_use]
    pub fn upkeep(&self) -> f32 {
        let n = &self.nature;
        let build = (0.45 + 0.55 * self.size) * (0.7 + 0.3 * self.speed * self.speed);
        self.thrift * build * (1.0 + 0.06 * (self.sense - 1.0) + 0.05 * (n.night - 1.0) + 0.05 * (n.warm - 1.0))
    }

    /// How fast hunger comes in the cold and thirst in the heat, of what they are in mild weather: a thick coat
    /// takes from the one and adds to the other, and shelter, 0 to 1, takes from both.
    #[must_use]
    pub fn weather(&self, rates: &Rates, shelter: f32) -> (f32, f32) {
        let warm = (self.nature.warm * self.mark.warmth()).powi(2);
        let open = 1.0 - 0.6 * shelter;
        let hunger = if rates.cold > 0.0 { 1.0 + (rates.metabolism - 1.0) / warm * open } else { rates.metabolism };
        let thirst = if rates.thirst > 1.0 { 1.0 + (rates.thirst - 1.0) * warm * open } else { rates.thirst };
        (hunger, thirst)
    }

    /// The health a second that cold takes from a thinner coat than its kind's, and heat from a thicker one.
    #[must_use]
    pub fn exposed(&self, rates: &Rates, shelter: f32) -> (f32, f32) {
        let warm = self.nature.warm * self.mark.warmth();
        let open = EXPOSED * (1.0 - 0.6 * shelter);
        let cold = rates.cold * (1.0 - warm).max(0.0);
        let heat = ((rates.thirst - 1.0) / 0.8).max(0.0) * (warm - 1.0).max(0.0);
        ((cold * open).min(EXPOSED_AT_MOST), (heat * open).min(EXPOSED_AT_MOST))
    }

    /// How far it sees by this light, of what its kind sees.
    #[must_use]
    pub fn eyes(&self, night: bool) -> f32 {
        self.sense * self.mark.eyes(night) * if night { 0.85 * self.nature.night } else { 1.12 - 0.12 * self.nature.night }
    }

    /// How far it wades: a lake is dry land to it when the lakes would be, lower by so much.
    #[must_use]
    pub fn wades(&self) -> f32 {
        ((self.nature.swim - 1.0) * 1.6).max(0.0) + self.mark.wades()
    }

    /// Its pace on land, of its kind's.
    #[must_use]
    pub fn pace(&self) -> f32 {
        self.speed * (1.0 + 0.06 * (1.0 - self.nature.swim))
    }

    /// The sward it can bite no lower than, and how much good a bite does it.
    #[must_use]
    pub fn bite(&self) -> (f32, f32) {
        ((STUBBLE / self.nature.diet).clamp(0.14, 0.4), 1.18 - 0.18 * self.nature.diet)
    }

    /// How easily it is brought down for its build alone: a large one fights back.
    #[must_use]
    pub fn brittle(&self) -> f32 {
        (1.3 - 0.3 * self.size).max(0.6)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sky::{Force, Sky};

    #[test]
    fn no_trait_is_a_gain_in_everything() {
        let usual = || Genes { speed: 1.0, sense: 1.0, thrift: 1.0, size: 1.0, coat: [1.0; 3], ..Genes::first(&mut Rng::new(1)) };
        let of = |nature: Nature| Genes { nature, ..usual() };
        let plain = of(Nature::default());
        assert!((plain.upkeep() - 1.0).abs() < 1e-5 && (plain.bite().1 - 1.0).abs() < 1e-5 && plain.wades() == 0.0);
        let mut sky = Sky::default();
        sky.bring(Force::Frost, 1e9);
        let frost = sky.rates(10.0);
        let mut sky = Sky::default();
        sky.bring(Force::Drought, 1e9);
        let drought = sky.rates(10.0);
        let shaggy = of(Nature { warm: 1.4, ..Nature::default() });
        assert!(shaggy.weather(&frost, 0.0).0 < plain.weather(&frost, 0.0).0 && shaggy.weather(&drought, 0.0).1 > plain.weather(&drought, 0.0).1);
        assert_eq!((plain.exposed(&frost, 0.0), plain.exposed(&drought, 0.0)), ((0.0, 0.0), (0.0, 0.0)), "a usual one takes no harm");
        assert!(shaggy.exposed(&drought, 0.0).1 > 1.0 && shaggy.exposed(&frost, 0.0).0 == 0.0);
        assert!(of(Nature { warm: 0.7, ..Nature::default() }).exposed(&frost, 0.0).0 > 1.0);
        assert!(plain.weather(&frost, 1.0).0 < plain.weather(&frost, 0.0).0, "a shelter helps");
        let owl = of(Nature { night: 1.4, ..Nature::default() });
        assert!(owl.eyes(true) > plain.eyes(true) && owl.eyes(false) < plain.eyes(false) && owl.upkeep() > plain.upkeep());
        let wader = of(Nature { swim: 1.4, ..Nature::default() });
        assert!(wader.wades() > 0.5 && wader.pace() < plain.pace());
        let wide = of(Nature { diet: 1.4, ..Nature::default() }).bite();
        assert!(wide.0 < STUBBLE && wide.1 < 1.0);
        let large = Genes { size: 1.4, ..usual() };
        assert!(large.upkeep() > 1.15 && large.brittle() < 1.0);
    }

    #[test]
    fn a_trait_moves_as_it_is_chosen_and_keeps_its_bounds() {
        let mut rng = Rng::new(5);
        let mut herd: Vec<Nature> = (0..60).map(|_| Nature::first(&mut rng)).collect();
        let mean = |herd: &[Nature], of: fn(&Nature) -> f32| herd.iter().map(of).sum::<f32>() / herd.len() as f32;
        let (begun, others) = (mean(&herd, |n| n.warm), mean(&herd, |n| n.bold));
        for _ in 0..12 {
            // The warmer two thirds have the young.
            herd.sort_by(|a, b| b.warm.total_cmp(&a.warm));
            herd.truncate(40);
            herd = (0..60).map(|_| Nature::child(&herd[rng.below(40)], &herd[rng.below(40)], &mut rng)).collect();
        }
        assert!(mean(&herd, |n| n.warm) > begun + 0.2, "{} from {begun}", mean(&herd, |n| n.warm));
        assert!((mean(&herd, |n| n.bold) - others).abs() < 0.15, "nobody chose by it");
        assert!(herd.iter().all(|n| n.all().iter().all(|t| (LEAST..=MOST).contains(t))));
    }
}
