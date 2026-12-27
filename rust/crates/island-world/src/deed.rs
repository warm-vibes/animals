//! Deeds: what a card of the living deck does to the world. A deed is bounded: how many it takes, for how long and
//! how far is written in it when its card is made, so what is paid for is exactly what was shown, whatever has
//! changed since. Whether it can be done is asked by one function, `fits`: when its card is made, each second
//! while it is shown, before its invoice, before its payment is let through, and as it is carried out.

use crate::animal::{Animal, Cause, Doing};
use crate::deck::{Element, Mood, Sort};
use crate::gift::{preys, Gift, CARRIERS};
use crate::power::Refused;
use crate::sky::Force;
use crate::{Event, Power, World, NATURE, VOTE};
use island_core::land::Cell;
use island_core::{Kind, Land, Vec2, CELL};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Of every kind so many grown females and males, the eldest by number, that no stroke and no sickness of a card
/// ever takes; and the most of a kind that one stroke may take, as a part of it.
const KEPT: (usize, usize) = (3, 2);
const STROKE: u32 = 4;
/// Of a hundred of a kind, how many a card of each strength makes sick; the most of them is in `measure`.
const SICKENS: [usize; 3] = [10, 20, 30];
/// The fewest a kind must be for a card to sicken it, to strike it, or to bring hungry hunters to it.
const MANY_ENOUGH: usize = 12;
/// How many hunters a dark winter turns to ghosts; how long the spores of a star lie, and of a legendary one.
const SHADOWS: usize = 5;
const SPORES_LAST: f64 = 120.0;
const STARFALL_LASTS: f64 = 300.0;
/// How much farther a legend's stroke reaches than any other.
const LEGEND_REACH: f32 = 1.5;
/// Cells on fire past which no card lights more.
const BURNING: usize = 60;
/// Shelters and revolts going on at once.
const MOODS: usize = 4;
/// The part of its room past which a kind is given no more, by good cards and by ill ones.
const CROWDED: f32 = 1.2;
const OVERRUN: f32 = 1.5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Verb {
    /// No hunter chooses or strikes them for a while.
    Shelter,
    Heal,
    Litter,
    /// Newcomers out of the mist, or hungry hunters at their prey.
    Come,
    /// Puts fire out.
    Quench,
    Sky,
    Plague,
    Burn,
    Strike,
    /// Gives some of a kind a gift: mutants.
    Awaken,
    /// A kind runs at its hunters.
    Revolt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Target {
    All,
    Kind(Kind),
    Breed(Kind, Gift),
    Place,
    Sky(Force),
}

impl Target {
    /// Whether an animal of this kind and gift is meant.
    #[must_use]
    pub fn covers(self, kind: Kind, gift: Gift) -> bool {
        match self {
            Self::All => true,
            Self::Kind(k) => k == kind,
            Self::Breed(k, g) => k == kind && g == gift,
            Self::Place | Self::Sky(_) => false,
        }
    }

    #[must_use]
    pub const fn kind(self) -> Option<Kind> {
        match self {
            Self::Kind(kind) | Self::Breed(kind, _) => Some(kind),
            Self::All | Self::Place | Self::Sky(_) => None,
        }
    }

    #[must_use]
    pub const fn gift(self) -> Gift {
        if let Self::Breed(_, gift) = self { gift } else { Gift::Plain }
    }

    /// Whether whoever `other` means is meant by this too.
    fn holds(self, other: Self) -> bool {
        self == Self::All || self == other || matches!((self, other), (Self::Kind(a), Self::Breed(b, _)) if a == b)
    }
}

/// What comes with a deed besides what it is for: the mark of a mutant card.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Twist {
    #[default]
    None,
    /// Mushrooms: grass, and the grazers fed.
    Mushroom,
    /// A spring: the sick get well.
    Healing,
    /// Whoever stands near needs less from now on.
    Hardening,
    /// For a while mutants are born there.
    Spores,
    /// The hunters run.
    Scaring,
    /// Everyone is hungrier.
    Hungry,
    /// Of a legend only: everyone is hungrier, and some hunters turn to ghosts.
    Darkness,
    /// Of a legend only: spores that lie longer.
    Starfall,
}

impl Twist {
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::None => "",
            Self::Mushroom => "mushroom",
            Self::Healing => "healing",
            Self::Hardening => "hardening",
            Self::Spores => "spores",
            Self::Scaring => "scaring",
            Self::Hungry => "hungry",
            Self::Darkness => "darkness",
            Self::Starfall => "starfall",
        }
    }
}

/// Why a card is on the table. The first eight are looked for in the world and stand in the order of their need.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Why {
    Edge,
    Blaze,
    Plague,
    Want,
    Breed,
    Golden,
    Tinder,
    Crowd,
    Calm,
    Combo,
    Feat,
}

impl Why {
    /// Something is going wrong, and it is worth telling everyone that there is a card for it.
    #[must_use]
    pub const fn crisis(self) -> bool {
        matches!(self, Self::Edge | Self::Blaze | Self::Plague | Self::Want)
    }

    /// Looked for in the world, and so gone from the table when it is over.
    #[must_use]
    pub const fn watched(self) -> bool {
        !matches!(self, Self::Calm | Self::Combo | Self::Feat)
    }
}

/// Whom a kind of card is for, said of whatever is the matter and not by name: so a card that sold well for deer
/// in need comes again for hares in need.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum To {
    #[default]
    Subject,
    /// The subject's breed.
    Breed,
    /// The subject's hunter.
    Hunter,
    /// The most numerous grazer; for a hunter as the subject, the one it hunts.
    Grazer,
    /// The kind fewest against its room.
    Rarest,
    Deer,
    Fox,
    Wolf,
    All,
    Place,
    Sky(Force),
}

/// How much a deed does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Measure {
    pub many: u16,
    pub seconds: f32,
    pub reach: f32,
}

/// A card's deed, whole: what it does and the words and the price it was shown with. It is kept with the invoice
/// and carried out as it stands.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Deed {
    pub id: String,
    /// The number of the world it was made in: another world owes it nothing.
    pub world: u32,
    pub good: bool,
    pub verb: Verb,
    pub target: Target,
    /// 1 to 3.
    pub strength: u8,
    pub twist: Twist,
    pub many: u16,
    pub seconds: f32,
    pub reach: f32,
    pub place: Vec2,
    pub name: String,
    pub reason: String,
    pub effect: String,
    pub price: u32,
    /// 0 common, 1 rare, 2 epic, 3 legendary.
    pub rarity: u8,
    pub why: Why,
    /// Of a want: it is of water.
    #[serde(default)]
    pub dry: bool,
    #[serde(default)]
    pub to: To,
    pub made_at: f64,
    pub expires_at: f64,
    /// The line of cards it came of, 0 for none; its parent card and the viewer whose purchase bred it.
    pub line: u32,
    pub born_of: String,
    pub by: String,
}

/// Whom a deed would touch and where, found by `fits`.
#[derive(Debug, Clone, PartialEq)]
pub struct Aim {
    pub ids: Vec<u32>,
    pub at: Vec2,
}

/// How much a deed of this sort does at a strength; None for one that is not in the table.
#[must_use]
pub fn measure(verb: Verb, target: Target, good: bool, strength: u8) -> Option<Measure> {
    let n = usize::from(strength.checked_sub(1).filter(|n| *n < 3)?);
    if let Target::Breed(kind, gift) = target
        && !gift.is_for(kind)
    {
        return None;
    }
    let own = matches!(target, Target::Kind(_) | Target::Breed(..));
    let grazer = matches!(target, Target::Kind(kind) if kind.life().prey.is_empty());
    let hunter = matches!(target, Target::Kind(kind) if !kind.life().prey.is_empty());
    let of = |many: u16, seconds: f32, reach: f32| Some(Measure { many, seconds, reach });
    match (verb, target) {
        (Verb::Shelter, _) if good && (own || target == Target::All) => of(0, [45.0, 75.0, 120.0][n], 0.0),
        (Verb::Heal, _) if good && (own || target == Target::All) => of([12, 40, u16::MAX][n], 0.0, 0.0),
        (Verb::Litter, _) if own => of([4, 7, 10][n], 0.0, 0.0),
        (Verb::Come, _) if good && own => of([3, 4, 6][n], 0.0, 0.0),
        (Verb::Come, _) if !good && hunter => of([2, 3, 5][n], 0.0, 0.0),
        (Verb::Quench, Target::Place) if good => of(0, 0.0, [500.0, 900.0, 100_000.0][n]),
        (Verb::Sky, Target::Sky(Force::Rain)) if good => of(0, [30.0, 45.0, 70.0][n], 0.0),
        (Verb::Sky, Target::Sky(Force::Bloom)) if good => of(0, [60.0, 90.0, 140.0][n], 0.0),
        (Verb::Sky, Target::Sky(Force::Drought)) if !good => of(0, [90.0, 120.0, 180.0][n], 0.0),
        (Verb::Sky, Target::Sky(Force::Frost)) if !good => of(0, [40.0, 60.0, 90.0][n], 0.0),
        // Never longer than 55 seconds: 60 take 96 of a health of 100, and 75 were seen to kill nearly all of a kind.
        // The most it makes sick; of a small kind it takes fewer (`sickens`), and more with each step of strength.
        (Verb::Plague, _) if !good && own => of([20, 40, 60][n], [30.0, 45.0, 55.0][n], 0.0),
        (Verb::Burn, Target::Place) if !good => of([2, 4, 7][n], 0.0, 250.0),
        (Verb::Strike, Target::Kind(Kind::Deer | Kind::Grouse)) if !good => of(0, 0.0, [120.0, 180.0, 240.0][n]),
        // Hares and grouse live short lives: five of them were seen to leave no line.
        (Verb::Awaken, Target::Breed(kind, _)) => of([2, 3, 5][n] * if matches!(kind, Kind::Hare | Kind::Grouse) { 2 } else { 1 }, 0.0, 0.0),
        (Verb::Revolt, _) if good && grazer => of(0, [45.0, 60.0, 90.0][n], 0.0),
        _ => None,
    }
}

/// The same for a card that is here for this reason: a legend's stroke reaches farther than any that is bred.
#[must_use]
pub fn measure_for(why: Why, verb: Verb, target: Target, good: bool, strength: u8) -> Option<Measure> {
    let mut does = measure(verb, target, good, strength)?;
    if why == Why::Feat && verb == Verb::Strike {
        does.reach *= LEGEND_REACH;
    }
    Some(does)
}

/// The twists that a deed of this sort may come with. None of them may undo the deed itself, as a healing spring
/// would a plague; and what only a legend has is not among them.
#[must_use]
pub const fn twists(verb: Verb, target: Target, good: bool) -> &'static [Twist] {
    match (verb, target, good) {
        (Verb::Quench, ..) => &[Twist::Mushroom],
        (Verb::Sky, Target::Sky(Force::Drought), _) => &[Twist::Mushroom, Twist::Healing, Twist::Hardening],
        (Verb::Sky, Target::Sky(Force::Frost), _) => &[Twist::Mushroom, Twist::Healing, Twist::Hardening, Twist::Hungry],
        (Verb::Sky, ..) => &[Twist::Mushroom, Twist::Healing, Twist::Spores],
        (Verb::Burn | Verb::Strike, ..) => &[Twist::Mushroom, Twist::Healing, Twist::Spores],
        (Verb::Plague, ..) => &[Twist::Hardening, Twist::Hungry],
        (Verb::Come, _, true) => &[Twist::Mushroom, Twist::Scaring],
        (Verb::Come, _, false) => &[Twist::Hungry],
        (Verb::Litter, ..) => &[Twist::Spores, Twist::Scaring],
        (Verb::Shelter | Verb::Heal, ..) => &[Twist::Scaring],
        (Verb::Awaken | Verb::Revolt, ..) => &[],
    }
}

/// The price in Stars of a deed of this sort. It never rises with the need; a rescue from the edge is cheaper.
#[must_use]
pub fn price(verb: Verb, target: Target, good: bool, strength: u8, twist: Twist, why: Why) -> u32 {
    let base = match (verb, target) {
        (Verb::Shelter | Verb::Plague, _) => if good { 50.0 } else { 60.0 },
        (Verb::Heal | Verb::Quench | Verb::Sky, _) => if good { 25.0 } else { 50.0 },
        (Verb::Litter, _) => 30.0,
        (Verb::Come, _) => if good { 90.0 } else { 75.0 },
        (Verb::Burn | Verb::Awaken, _) => 100.0,
        (Verb::Strike, _) => 150.0,
        (Verb::Revolt, _) => 75.0,
    };
    let reach = match target {
        Target::Breed(..) if verb != Verb::Awaken => 0.8,
        Target::All => 1.6,
        _ => 1.0,
    };
    let power = match strength {
        0 | 1 => 0.6,
        2 => 1.0,
        _ => 1.6,
    };
    let twist = if twist == Twist::None { 1.0 } else { 1.25 };
    let mercy = if good && why == Why::Edge { 0.8 } else { 1.0 };
    let whole: f32 = base * power * reach * twist * mercy;
    ((whole / 5.0).round() * 5.0).clamp(15.0, 500.0) as u32
}

/// 0 common, 1 rare, 2 epic, 3 legendary.
#[must_use]
pub const fn rarity(why: Why, strength: u8, twist: Twist) -> u8 {
    match (why, twist) {
        (Why::Feat, _) => 3,
        (Why::Combo, _) => 2,
        (_, Twist::None) => (strength >= 3 || matches!(why, Why::Edge | Why::Blaze | Why::Plague | Why::Want | Why::Breed)) as u8,
        _ => 2,
    }
}

impl Deed {
    /// Whether its numbers are ones that a card of its sort can have: one made up or spoiled is not carried out.
    #[must_use]
    pub fn sane(&self) -> bool {
        let Some(most) = measure_for(self.why, self.verb, self.target, self.good, 3) else { return false };
        (1..=3).contains(&self.strength)
            && self.many <= most.many
            && (0.0..=most.seconds).contains(&self.seconds)
            && (0.0..=most.reach).contains(&self.reach)
            && self.place.is_finite()
    }

    /// The picture that a page shows on its card: a power's where there is one like it.
    #[must_use]
    pub const fn icon(&self) -> &'static str {
        match (self.verb, self.target) {
            (Verb::Shelter, _) => "ark",
            (Verb::Heal, _) => "heal",
            (Verb::Litter, _) => "litter",
            (Verb::Come, _) => if self.good { "ark" } else { "wolves" },
            (Verb::Quench, _) => "rain",
            (Verb::Sky, Target::Sky(Force::Bloom)) => "bloom",
            (Verb::Sky, Target::Sky(Force::Drought)) => "drought",
            (Verb::Sky, Target::Sky(Force::Frost)) => "frost",
            (Verb::Sky, _) => "rain",
            (Verb::Plague, _) => "plague",
            (Verb::Burn, _) => "fire",
            (Verb::Strike, _) => "meteor",
            (Verb::Awaken, _) => "mutant",
            (Verb::Revolt, _) => "revolt",
        }
    }

    /// The power it is most like: what comes of the one is told, blamed and remembered as what comes of the other. None
    /// for what no power does, and for foxes, whom none brings.
    #[must_use]
    pub const fn like(&self) -> Option<Power> {
        match (self.verb, self.target) {
            (Verb::Heal, _) => Some(Power::Heal),
            (Verb::Litter, _) => Some(Power::Litter),
            (Verb::Come, _) if self.good => Some(Power::Ark),
            (Verb::Come, Target::Kind(Kind::Wolf)) => Some(Power::Wolves),
            (Verb::Quench, _) | (Verb::Sky, Target::Sky(Force::Rain)) => Some(Power::Rain),
            (Verb::Sky, Target::Sky(Force::Bloom)) => Some(Power::Bloom),
            (Verb::Sky, Target::Sky(Force::Drought)) => Some(Power::Drought),
            (Verb::Sky, Target::Sky(Force::Frost)) => Some(Power::Frost),
            (Verb::Plague, _) => Some(Power::Plague),
            (Verb::Burn, _) => Some(Power::Fire),
            (Verb::Strike, _) => Some(Power::Meteor),
            _ => None,
        }
    }

    const fn element(&self) -> Option<Element> {
        match (self.verb, self.target) {
            (Verb::Quench, _) | (Verb::Sky, Target::Sky(Force::Rain)) => Some(Element::Water),
            (Verb::Burn, _) => Some(Element::Fire),
            (Verb::Sky, Target::Sky(Force::Frost)) => Some(Element::Cold),
            (Verb::Plague, _) => Some(Element::Sickness),
            (Verb::Strike, _) => Some(Element::Stone),
            (Verb::Litter, _) | (Verb::Sky, Target::Sky(Force::Bloom)) => Some(Element::Life),
            _ => None,
        }
    }
}

impl World {
    fn meant(&self, target: Target) -> impl Iterator<Item = &Animal> {
        self.animals.iter().filter(move |a| a.health > 0.0 && target.covers(a.kind, a.genes.gift))
    }

    /// Where such animals stand thickest: one of them, near the middle of the most crowded piece of land.
    pub(crate) fn heart(&self, among: impl Fn(&Animal) -> bool) -> Option<Vec2> {
        const PIECE: f32 = 400.0;
        let these = || self.animals.iter().filter(|a| a.health > 0.0 && among(a));
        let mut pieces: BTreeMap<(i32, i32), (u32, Vec2)> = BTreeMap::new();
        for a in these() {
            let piece = pieces.entry(((a.at.x / PIECE).floor() as i32, (a.at.y / PIECE).floor() as i32)).or_default();
            *piece = (piece.0 + 1, piece.1 + a.at);
        }
        let (n, sum) = pieces.values().max_by_key(|(n, _)| *n)?;
        let middle = *sum / *n as f32;
        these().min_by(|a, b| a.at.distance_squared(middle).total_cmp(&b.at.distance_squared(middle))).map(|a| a.at)
    }

    /// The breeders of every kind that no card's stroke or sickness takes.
    pub(crate) fn kept(&self) -> BTreeSet<u32> {
        let mut kept = BTreeSet::new();
        for kind in Kind::ALL {
            for (female, many) in [(true, KEPT.0), (false, KEPT.1)] {
                let mut grown: Vec<u32> = self.animals.iter().filter(|a| a.kind == kind && a.female == female && a.grown() && a.health > 0.0).map(|a| a.id).collect();
                grown.sort_unstable();
                kept.extend(grown.into_iter().take(many));
            }
        }
        kept
    }

    fn living(&self, kind: Kind) -> usize {
        self.meant(Target::Kind(kind)).count()
    }

    /// Whether anyone alive hunts any of these. The bold are not hunted at all; a fox takes a weak deer; and the
    /// fanged leave a kind that is few alone.
    fn hunted(&self, target: Target) -> bool {
        let (mut by, mut foxes) = ([false; 5], false);
        for seen in &self.scratch.seen {
            foxes |= seen.kind == Kind::Fox;
            for prey in preys(seen.kind, seen.gift) {
                by[prey.index()] |= !seen.kind.life().prey.is_empty() || self.plenty(*prey);
            }
        }
        let taken = |kind: Kind, weak: bool| by[kind.index()] || (foxes && weak && kind == Kind::Deer);
        self.scratch.seen.iter().any(|seen| seen.gift != Gift::Bold && target.covers(seen.kind, seen.gift) && taken(seen.kind, seen.weak))
    }

    /// How many of these a plague of such a strength takes as things stand: a part of them, up to the most there
    /// is for it, and always more for a stronger one.
    pub(crate) fn sickens(&self, target: Target, strength: u8) -> usize {
        let most = measure(Verb::Plague, target, false, strength).map_or(0, |does| usize::from(does.many));
        let part = SICKENS[usize::from(strength.clamp(1, 3)) - 1];
        (self.meant(target).count() * part).div_ceil(100).max(2 + usize::from(strength)).min(most)
    }

    /// The hunters that a dark winter would turn to ghosts.
    fn shadows(&self) -> Vec<u32> {
        let plain = |a: &&Animal| !a.kind.life().prey.is_empty() && a.grown() && a.genes.gift == Gift::Plain;
        let mut ids: Vec<u32> = self.meant(Target::All).filter(plain).filter(|a| !self.full_of(a.kind, Gift::Ghost)).map(|a| a.id).collect();
        ids.sort_unstable();
        ids.truncate(SHADOWS);
        ids
    }

    /// The burning and the scorched cells within reach of a place.
    fn hot<'a>(&self, cells: &'a BTreeMap<Cell, f32>, at: Vec2, reach: f32) -> impl Iterator<Item = Cell> + 'a {
        cells.keys().copied().filter(move |cell| Land::middle_of(*cell).distance(at) <= reach)
    }

    /// Up to so many cells about a place that would catch, no two in the order of their places: a fire set in
    /// several spots and not in one.
    fn tinder(&self, at: Vec2, many: u16, reach: f32) -> Vec<Cell> {
        let ((x, y), out) = (Land::cell_of(at), (reach / CELL).ceil() as i32);
        let mut cells: Vec<Cell> = (-out..=out)
            .flat_map(|dy| (-out..=out).map(move |dx| (x + dx, y + dy)))
            .filter(|cell| {
                let middle = Land::middle_of(*cell);
                middle.distance(at) <= reach && self.walkable(middle) && self.grass_at(*cell) > 0.03 && !self.fires.contains_key(cell) && !self.scorched.contains_key(cell)
            })
            .collect();
        cells.sort_by_key(|(x, y)| island_core::rng::at(self.land.seed, *x, *y));
        cells.truncate(usize::from(many));
        cells
    }

    /// Whether a deed can be done now, and to whom. Nothing is changed by asking.
    ///
    /// # Errors
    /// Why it cannot be, by name.
    pub fn fits(&self, d: &Deed) -> Result<Aim, Refused> {
        if self.ended || d.world != self.number {
            return Err(Refused::Ended);
        }
        if !d.sane() {
            return Err(Refused::NoKind);
        }
        // A card that there is one of is spent when it is sold, whoever else holds an invoice for it.
        if self.deck.spent(&d.id) {
            return Err(Refused::Gone);
        }
        if d.twist == Twist::Darkness && self.shadows().is_empty() {
            return Err(Refused::Few);
        }
        // What is on and lasts for more than half of what the card gives is as good as done: nobody is to pay for
        // the few seconds a second card would add.
        let half = self.time + f64::from(d.seconds) / 2.0;
        match d.verb {
            Verb::Shelter => {
                let aim = self.mood_fits(d, Sort::Guard, half)?;
                // Whoever is in revolt is not hunted either.
                if d.target.kind().is_some_and(|kind| self.deck.revolts(kind, half)) {
                    return Err(Refused::Already);
                }
                if self.hunted(d.target) { Ok(aim) } else { Err(Refused::Needless) }
            }
            Verb::Heal => {
                let mut ill: Vec<(bool, f32, u32)> = self.meant(d.target).map(|a| {
                    let needs = a.sick_until > self.time || a.health < 70.0 || a.hunger > 60.0 || a.thirst > 60.0;
                    (!needs, a.health, a.id)
                }).collect();
                if ill.is_empty() {
                    return Err(Refused::NoneLeft);
                }
                if ill.iter().all(|(well, ..)| *well) {
                    return Err(Refused::Already);
                }
                ill.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.cmp(&b.2)));
                ill.truncate(usize::from(d.many));
                self.aim(ill.into_iter().map(|(.., id)| id).collect(), Refused::NoneLeft)
            }
            Verb::Litter => {
                let mut mothers: Vec<&Animal> = self.meant(d.target).filter(|a| a.female && a.grown()).collect();
                if mothers.is_empty() {
                    return Err(Refused::NoneLeft);
                }
                self.has_room(d.target, CROWDED)?;
                // As many carry the gift as may: every one of the young would be born without it.
                if let Target::Breed(kind, gift) = d.target
                    && self.full_of(kind, gift)
                {
                    return Err(Refused::Already);
                }
                mothers.sort_by(|a, b| b.health.total_cmp(&a.health).then(a.id.cmp(&b.id)));
                mothers.truncate(usize::from(d.many));
                self.aim(mothers.into_iter().map(|a| a.id).collect(), Refused::NoneLeft)
            }
            Verb::Come if d.good => {
                self.has_room(d.target, CROWDED)?;
                Ok(Aim { ids: Vec::new(), at: Vec2::ZERO })   // the rim they come from is chosen as they come
            }
            Verb::Come => {
                self.has_room(d.target, OVERRUN)?;
                let prey = d.target.kind().map_or(&[][..], |kind| kind.life().prey);
                if prey.iter().all(|kind| self.living(*kind) == 0) {
                    return Err(Refused::NoneLeft);
                }
                // The dying are not kicked: a pack set beside the last few of a kind would finish it.
                let many: Vec<Kind> = prey.iter().copied().filter(|kind| self.living(*kind) >= MANY_ENOUGH).collect();
                // Wolves come out at deer while there are enough; foxes at whichever stand thickest.
                let deer = many.contains(&Kind::Deer);
                let at = self.heart(|a| if deer { a.kind == Kind::Deer } else { many.contains(&a.kind) }).ok_or(Refused::Few)?;
                Ok(Aim { ids: Vec::new(), at })
            }
            Verb::Quench => {
                if self.hot(&self.fires, d.place, d.reach).next().is_none() {
                    return Err(Refused::Already);
                }
                Ok(Aim { ids: Vec::new(), at: d.place })
            }
            Verb::Sky => {
                let Target::Sky(force) = d.target else { return Err(Refused::NoKind) };
                if self.sky.forces.iter().any(|(f, until)| *f == force && *until > half) {
                    return Err(Refused::Already);
                }
                Ok(Aim { ids: Vec::new(), at: self.heart(|_| true).unwrap_or(d.place) })
            }
            Verb::Plague => {
                let kind = d.target.kind().ok_or(Refused::NoKind)?;
                if self.living(kind) < MANY_ENOUGH {
                    return Err(Refused::Few);
                }
                let kept = self.kept();
                let mut may: Vec<&Animal> = self.meant(d.target).filter(|a| a.sick_until <= self.time && a.immune_until <= self.time && a.ward.is_none() && !kept.contains(&a.id)).collect();
                // As many as the card says, or fewer where the herd has shrunk since: and never under half of it,
                // when most have had it lately, for that is not what is paid for.
                let falls = may.len().min(usize::from(d.many)).min(self.sickens(d.target, d.strength));
                if falls < 3 || falls * 2 < usize::from(d.many) {
                    return Err(Refused::Already);
                }
                let at = self.heart(|a| d.target.covers(a.kind, a.genes.gift)).ok_or(Refused::NoneLeft)?;
                may.sort_by(|a, b| a.at.distance_squared(at).total_cmp(&b.at.distance_squared(at)).then(a.id.cmp(&b.id)));
                may.truncate(falls);
                Ok(Aim { ids: may.into_iter().map(|a| a.id).collect(), at })
            }
            Verb::Burn => {
                if self.sky.has(Force::Rain) {
                    return Err(Refused::Wet);
                }
                if self.fires.len() >= BURNING {
                    return Err(Refused::Already);
                }
                if self.tinder(d.place, 1, d.reach).is_empty() {
                    return Err(Refused::NoLand);
                }
                Ok(Aim { ids: Vec::new(), at: d.place })
            }
            Verb::Strike => {
                let kind = d.target.kind().ok_or(Refused::NoKind)?;
                if self.living(kind) < MANY_ENOUGH {
                    return Err(Refused::Few);
                }
                let herd = self.scratch.groups.values().filter(|(of, _, size)| *of == kind && *size > 2).max_by_key(|(.., size)| *size);
                let at = herd.map(|(_, middle, _)| *middle).ok_or(Refused::NoneLeft)?;
                let ids = self.struck(at, d.reach);
                if !self.animals.iter().any(|a| a.kind == kind && ids.contains(&a.id)) {
                    return Err(Refused::NoneLeft);
                }
                Ok(Aim { ids, at })
            }
            Verb::Awaken => {
                let Target::Breed(kind, _) = d.target else { return Err(Refused::NoKind) };
                let carry = self.meant(d.target).count();
                if carry > 0 && carry as f32 >= CARRIERS * self.living(kind) as f32 {
                    return Err(Refused::Already);
                }
                let mut young: Vec<&Animal> = self.meant(Target::Breed(kind, Gift::Plain)).filter(|a| a.grown()).collect();
                young.sort_by(|a, b| a.age.total_cmp(&b.age).then(a.id.cmp(&b.id)));
                let (females, males): (Vec<&Animal>, Vec<&Animal>) = young.iter().copied().partition(|a| a.female);
                let many = usize::from(d.many);
                if young.len() < many || females.is_empty() || males.is_empty() {
                    return Err(Refused::Few);
                }
                // Half of each sex where there are so many, the rest whoever is next in age.
                let mut ids: Vec<u32> = females.iter().take(many.div_ceil(2)).chain(males.iter().take(many / 2)).map(|a| a.id).collect();
                for a in &young {
                    if ids.len() < many && !ids.contains(&a.id) {
                        ids.push(a.id);
                    }
                }
                self.aim(ids, Refused::Few)
            }
            Verb::Revolt => {
                let kind = d.target.kind().ok_or(Refused::NoKind)?;
                if self.living(kind) < 6 {
                    return Err(Refused::Few);
                }
                if !self.animals.iter().any(|a| a.health > 0.0 && preys(a.kind, a.genes.gift).contains(&kind)) {
                    return Err(Refused::Needless);
                }
                if self.deck.revolts(kind, self.time) {
                    return Err(Refused::Already);
                }
                self.mood_fits(d, Sort::Revolt, half)
            }
        }
    }

    /// Whether a mood can be laid on whoever a deed is for: not while one that lasts past `half` holds them.
    fn mood_fits(&self, d: &Deed, sort: Sort, half: f64) -> Result<Aim, Refused> {
        if self.meant(d.target).next().is_none() {
            return Err(Refused::NoneLeft);
        }
        let on = || self.deck.moods.iter().filter(|mood| mood.until > self.time);
        if on().any(|mood| mood.sort == sort && mood.target.holds(d.target) && mood.until > half) {
            return Err(Refused::Already);
        }
        if on().filter(|mood| mood.sort != sort || mood.target != d.target).count() >= MOODS {
            return Err(Refused::Busy);
        }
        self.aim(self.meant(d.target).map(|a| a.id).collect(), Refused::NoneLeft)
    }

    fn aim(&self, ids: Vec<u32>, none: Refused) -> Result<Aim, Refused> {
        let chosen: BTreeSet<u32> = ids.iter().copied().collect();
        let at = self.heart(|a| chosen.contains(&a.id)).ok_or(none)?;
        Ok(Aim { ids, at })
    }

    fn has_room(&self, target: Target, of_it: f32) -> Result<(), Refused> {
        let kind = target.kind().ok_or(Refused::NoKind)?;
        if self.living(kind) as f32 > of_it * self.room(kind) { Err(Refused::Full) } else { Ok(()) }
    }

    /// Whom a stroke at a place takes: the nearest first, no more of each kind than a quarter of it, never a ward
    /// and never one of the kept.
    fn struck(&self, at: Vec2, reach: f32) -> Vec<u32> {
        let kept = self.kept();
        let mut left = Kind::ALL.map(|kind| self.living(kind) as u32 / STROKE);
        let mut near: Vec<&Animal> = self.animals.iter().filter(|a| a.health > 0.0 && a.at.distance(at) <= reach && a.ward.is_none() && !kept.contains(&a.id)).collect();
        near.sort_by(|a, b| a.at.distance_squared(at).total_cmp(&b.at.distance_squared(at)).then(a.id.cmp(&b.id)));
        near.retain(|a| {
            let left = &mut left[a.kind.index()];
            let taken = *left > 0;
            *left = left.saturating_sub(1);
            taken
        });
        near.into_iter().map(|a| a.id).collect()
    }

    /// Carries a deed out for `by`: exactly what is written in it, or nothing at all. What comes of it is laid to
    /// `by`, and what viewers do comes back, as with the power it is most like.
    ///
    /// # Errors
    /// Why it cannot be done now, by name; nothing is changed then.
    pub fn enact(&mut self, d: &Deed, by: &str) -> Result<(), Refused> {
        let aim = self.fits(d)?;
        let at = self.work(d, &aim, by);
        self.comes_with(d, at);
        let (like, kind) = (d.like(), d.target.kind());
        if let Some(power) = like {
            self.note_cast(power, kind, by, at);
        } else if d.verb == Verb::Come && by != NATURE && by != VOTE {
            self.note_pack(by.to_owned());
        }
        self.events.push(Event::Deed { deed: Box::new(d.clone()), by: by.to_owned(), at });
        if let Some(power) = like {
            self.answered(power, kind, by, at);
        }
        self.stir(d.element());
        self.bought(d, by);
        self.done(d.good, by);
        Ok(())
    }

    /// What a deed does, to whom `fits` chose; where it was done.
    fn work(&mut self, d: &Deed, aim: &Aim, by: &str) -> Vec2 {
        let (time, lasts) = (self.time, self.time + f64::from(d.seconds));
        let chosen: BTreeSet<u32> = aim.ids.iter().copied().collect();
        match d.verb {
            Verb::Shelter | Verb::Revolt => {
                let sort = if d.verb == Verb::Shelter { Sort::Guard } else { Sort::Revolt };
                self.deck.moods.retain(|mood| mood.sort != sort || mood.target != d.target);
                self.deck.moods.push(Mood { sort, target: d.target, until: lasts });
            }
            Verb::Heal => self.heal(by, |a| chosen.contains(&a.id)),
            Verb::Litter => {
                let most = d.target.kind().map_or(1, |kind| kind.life().litter.1.min(3));
                for id in &aim.ids {
                    let young = 1 + self.rng.below(most);
                    self.births.push((*id, young));
                }
            }
            Verb::Come => {
                let Some(kind) = d.target.kind() else { return aim.at };
                if !d.good {
                    return self.hungry_pack(kind, d.many, aim.at);
                }
                let (from, first) = (self.rim(), self.next_id);
                self.settle(kind, usize::from(d.many), Some(from));
                if let Target::Breed(_, gift) = d.target {
                    self.animals.iter_mut().filter(|a| a.id >= first).for_each(|a| a.genes.gift = gift);
                }
                return self.heart(|a| a.id >= first).unwrap_or(from);
            }
            Verb::Quench => {
                let out: Vec<Cell> = self.hot(&self.fires, d.place, d.reach).chain(self.hot(&self.scorched, d.place, d.reach)).collect();
                for cell in out {
                    self.fires.remove(&cell);
                    self.scorched.remove(&cell);
                    self.lift(cell, 0.0, 0.3);
                }
            }
            Verb::Sky => {
                if let Target::Sky(force) = d.target {
                    self.force(force, f64::from(d.seconds));
                }
            }
            Verb::Plague => {
                let kept = self.kept();
                for a in &mut self.animals {
                    if chosen.contains(&a.id) {
                        (a.sick_until, a.immune_until) = (lasts, time + 400.0);
                    } else if kept.contains(&a.id) && d.target.kind() == Some(a.kind) {
                        a.immune_until = a.immune_until.max(time + 120.0);
                    }
                }
            }
            Verb::Burn => {
                for cell in self.tinder(d.place, d.many, d.reach) {
                    self.ignite(Land::middle_of(cell));
                }
            }
            Verb::Strike => {
                for a in self.animals.iter_mut().filter(|a| chosen.contains(&a.id)) {
                    (a.health, a.cause) = (0.0, Cause::Meteor);
                }
                for turn in 0..6 {
                    self.ignite(aim.at + Vec2::from_angle(turn as f32 * std::f32::consts::FRAC_PI_3) * d.reach);
                }
                self.crater(aim.at);
            }
            Verb::Awaken => {
                let gift = d.target.gift();
                self.animals.iter_mut().filter(|a| chosen.contains(&a.id)).for_each(|a| a.genes.gift = gift);
                for id in &aim.ids {
                    self.write_name(*id, 40.0);
                }
            }
        }
        aim.at
    }

    /// Raises a cell's sward by so much, and to at least so much, where grass grows at all.
    fn lift(&mut self, cell: Cell, by: f32, least: f32) {
        let (sector, index) = (Land::sector_of_cell(cell), Self::cell_index(cell));
        let grows = self.scratch.ground.get(&sector).is_some_and(|ground| ground[index].is_some_and(|ground| ground.fertility() > 0.0));
        if let Some(grass) = self.grass.get_mut(&sector).filter(|_| grows) {
            grass[index] = (grass[index] + by).max(least).min(1.0);
        }
    }

    /// What comes with a deed besides what it is for.
    fn comes_with(&mut self, d: &Deed, at: Vec2) {
        if d.twist == Twist::Darkness {
            let shadows = self.shadows();
            self.animals.iter_mut().filter(|a| shadows.contains(&a.id)).for_each(|a| a.genes.gift = Gift::Ghost);
        }
        let within = |reach: f32| move |a: &&mut Animal| a.health > 0.0 && a.at.distance(at) <= reach;
        match d.twist {
            Twist::None => {}
            Twist::Mushroom => {
                let (cell, out) = (Land::cell_of(at), (500.0 / CELL) as i32);
                for (dx, dy) in (-out..=out).flat_map(|dy| (-out..=out).map(move |dx| (dx, dy))) {
                    let near = (cell.0 + dx, cell.1 + dy);
                    if Land::middle_of(near).distance(at) <= 500.0 && !self.fires.contains_key(&near) {
                        self.lift(near, 0.2, 0.0);
                    }
                }
                for a in self.animals.iter_mut().filter(within(500.0)).filter(|a| a.kind.life().prey.is_empty()) {
                    a.hunger = a.hunger.min(30.0);
                }
            }
            Twist::Healing => {
                for a in self.animals.iter_mut().filter(within(600.0)) {
                    (a.sick_until, a.health) = (0.0, a.health.max(70.0));
                }
            }
            Twist::Hardening => {
                let mut near: Vec<&mut Animal> = self.animals.iter_mut().filter(|a| a.health > 0.0).collect();
                near.sort_by(|a, b| a.at.distance_squared(at).total_cmp(&b.at.distance_squared(at)).then(a.id.cmp(&b.id)));
                // What an animal needs is multiplied by its thrift: less of it is hardier.
                for a in near.into_iter().take(12) {
                    a.genes.thrift = (a.genes.thrift - 0.06).max(a.genes.thrift.min(0.7));
                }
            }
            Twist::Spores => self.deck.spores = Some((at, self.time + SPORES_LAST)),
            Twist::Starfall => self.deck.spores = Some((at, self.time + STARFALL_LASTS)),
            Twist::Scaring => {
                let until = self.time + 8.0;
                for a in self.animals.iter_mut().filter(within(700.0)).filter(|a| !a.kind.life().prey.is_empty()) {
                    let away = (a.at - at).normalize_or(Vec2::X);
                    (a.doing, a.goal, a.prey, a.busy_until) = (Doing::Flee, a.at + away * 1200.0, None, until);
                }
            }
            Twist::Hungry | Twist::Darkness => {
                let reach = if d.verb == Verb::Sky { f32::MAX } else { 900.0 };
                for a in self.animals.iter_mut().filter(within(reach)).filter(|a| a.hunger < 80.0) {
                    a.hunger = (a.hunger + 20.0).min(80.0);
                }
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{Stage, DT};

    /// A deed as the deck would make it, for this world and this moment.
    pub(crate) fn deed(world: &World, verb: Verb, target: Target, good: bool, strength: u8) -> Deed {
        let does = measure(verb, target, good, strength).expect("a deed in the table");
        let many = if verb == Verb::Plague { world.sickens(target, strength) as u16 } else { does.many };
        Deed {
            id: "deed-0000test".to_owned(), world: world.number, good, verb, target, strength, twist: Twist::None, many, seconds: does.seconds, reach: does.reach,
            place: world.animals.first().map_or(Vec2::ZERO, |a| a.at), name: "Проба".to_owned(), reason: "Проба".to_owned(), effect: "Проба".to_owned(),
            price: price(verb, target, good, strength, Twist::None, Why::Calm), rarity: 0, why: Why::Calm, dry: false, to: To::Subject,
            made_at: world.time, expires_at: world.time + 180.0, line: 0, born_of: String::new(), by: String::new(),
        }
    }

    pub(crate) fn run(world: &mut World, seconds: f32) {
        for _ in 0..(seconds / DT) as u32 {
            world.step();
        }
    }

    /// Asserts a refusal by name, and that nothing at all was changed by it.
    fn refused(world: &mut World, deed: &Deed, why: Refused) {
        let before = world.save();
        assert_eq!(world.enact(deed, "Вася"), Err(why), "{deed:?}");
        assert!(world.events.is_empty() && world.save() == before, "a refusal changed the world: {deed:?}");
    }

    /// A summer's world with nothing going on in it.
    fn still() -> World {
        let mut world = World::new(21, 1);
        world.time = f64::from(crate::SEASON) * 1.3;
        world.deck.mutant_at = f64::MAX;
        world.events.clear();
        world
    }

    #[test]
    fn what_cannot_be_done_is_refused_by_name_and_changes_nothing() {
        let mut world = still();
        let deer = Target::Kind(Kind::Deer);
        let shelter = deed(&world, Verb::Shelter, deer, true, 1);
        let other = Deed { world: 2, ..shelter.clone() };
        refused(&mut world, &other, Refused::Ended);
        let spoiled = [
            Deed { seconds: 9999.0, ..shelter.clone() },
            Deed { seconds: f32::NAN, ..shelter.clone() },
            Deed { strength: 4, ..shelter.clone() },
            Deed { good: false, ..shelter.clone() },
            Deed { many: 9999, ..deed(&world, Verb::Litter, deer, true, 1) },
            Deed { reach: 9999.0, ..deed(&world, Verb::Strike, deer, false, 3) },
            Deed { target: Target::Breed(Kind::Wolf, Gift::Bold), ..deed(&world, Verb::Awaken, Target::Breed(Kind::Wolf, Gift::Ghost), false, 1) },
        ];
        for spoiled in spoiled {
            assert!(!spoiled.sane());
            refused(&mut world, &spoiled, Refused::NoKind);
        }
        // Nobody needs healing, nothing burns, it does not rain.
        for a in &mut world.animals {
            (a.hunger, a.thirst, a.health) = (10.0, 10.0, 100.0);
        }
        let (heal, quench, burn) = (deed(&world, Verb::Heal, deer, true, 2), deed(&world, Verb::Quench, Target::Place, true, 1), deed(&world, Verb::Burn, Target::Place, false, 2));
        refused(&mut world, &heal, Refused::Already);
        refused(&mut world, &quench, Refused::Already);
        world.sky.bring(Force::Rain, world.time + 40.0);
        refused(&mut world, &burn, Refused::Wet);
        let rain = deed(&world, Verb::Sky, Target::Sky(Force::Rain), true, 1);
        refused(&mut world, &rain, Refused::Already);
        world.sky.forces.clear();
        for n in 0..BURNING as i32 {
            world.fires.insert((n, 900), 9.0);
        }
        refused(&mut world, &burn, Refused::Already);
        world.fires.clear();
        let nowhere = Deed { place: Vec2::splat(9.0e5), ..burn };
        refused(&mut world, &nowhere, Refused::NoLand);
        // A mood that is on, and as many as there may be.
        world.deck.moods.push(Mood { sort: Sort::Guard, target: Target::All, until: world.time + 100.0 });
        refused(&mut world, &shelter, Refused::Already);
        world.deck.moods = [Kind::Fox, Kind::Wolf, Kind::Hare, Kind::Grouse].map(|kind| Mood { sort: Sort::Guard, target: Target::Kind(kind), until: world.time + 100.0 }).to_vec();
        refused(&mut world, &shelter, Refused::Busy);
        world.deck.moods = vec![Mood { sort: Sort::Revolt, target: deer, until: world.time + 5.0 }];
        let revolt = deed(&world, Verb::Revolt, deer, true, 3);
        refused(&mut world, &revolt, Refused::Already);
        world.deck.moods.clear();
        // More than the land bears.
        let at = world.animals[0].at;
        world.settle(Kind::Wolf, (world.room(Kind::Wolf) * 1.6) as usize, Some(at));
        world.look();
        let (come, pack, litter) = (deed(&world, Verb::Come, Target::Kind(Kind::Wolf), true, 1), deed(&world, Verb::Come, Target::Kind(Kind::Wolf), false, 1), deed(&world, Verb::Litter, Target::Kind(Kind::Wolf), true, 1));
        for one in [&come, &pack, &litter] {
            refused(&mut world, one, Refused::Full);
        }
        // Too few, none, and all of them mutants already.
        let mut left = 0;
        world.animals.retain(|a| {
            left += u32::from(a.kind == Kind::Deer);
            a.kind != Kind::Deer || left <= 5
        });
        world.animals.retain(|a| a.kind != Kind::Grouse);
        world.look();
        for one in [deed(&world, Verb::Plague, deer, false, 1), deed(&world, Verb::Strike, deer, false, 1), deed(&world, Verb::Revolt, deer, true, 1)] {
            refused(&mut world, &one, Refused::Few);
        }
        let grouse = Target::Kind(Kind::Grouse);
        for one in [deed(&world, Verb::Heal, grouse, true, 3), deed(&world, Verb::Litter, grouse, true, 1), deed(&world, Verb::Shelter, grouse, true, 1)] {
            refused(&mut world, &one, Refused::NoneLeft);
        }
        let ember = deed(&world, Verb::Awaken, Target::Breed(Kind::Hare, Gift::Ember), true, 1);
        for hare in world.animals.iter_mut().filter(|a| a.kind == Kind::Hare) {
            hare.genes.gift = Gift::Ember;
        }
        refused(&mut world, &ember, Refused::Already);
        for hare in world.animals.iter_mut().filter(|a| a.kind == Kind::Hare) {
            (hare.genes.gift, hare.female) = (Gift::Plain, true);
        }
        refused(&mut world, &ember, Refused::Few);
        world.animals.retain(|a| a.kind.life().prey.is_empty());
        world.look();
        let hares = deed(&world, Verb::Revolt, Target::Kind(Kind::Hare), true, 1);
        refused(&mut world, &hares, Refused::Needless);
        // Wolves with nothing to hunt are not sent.
        world.animals.clear();
        world.look();
        refused(&mut world, &pack, Refused::NoneLeft);
    }

    #[test]
    fn a_stroke_and_a_sickness_keep_to_their_bounds() {
        for seed in 1..=4 {
            let mut world = World::new(seed, 1);
            run(&mut world, 200.0);
            for kind in [Kind::Deer, Kind::Grouse] {
                let strike = deed(&world, Verb::Strike, Target::Kind(kind), false, 3);
                let Ok(aim) = world.fits(&strike) else { continue };
                if aim.ids.len() < 2 {
                    continue;
                }
                // The first it would take is somebody's: it is passed by.
                let ward = aim.ids[0];
                let mut world = world.clone();
                if let Some(a) = world.animals.iter_mut().find(|a| a.id == ward) {
                    a.ward = Some(("tg:1".to_owned(), "Маша".to_owned()));
                }
                let (before, kept) = (world.counts(), world.kept());
                world.enact(&strike, "Петя").expect("a strike");
                let dead: Vec<(u32, Kind)> = world.animals.iter().filter(|a| a.health <= 0.0).map(|a| (a.id, a.kind)).collect();
                assert!(!dead.is_empty() && dead.iter().all(|(id, _)| *id != ward && !kept.contains(id)));
                for kind in Kind::ALL {
                    assert!(dead.iter().filter(|(_, of)| *of == kind).count() as u32 <= before[kind.index()] / 4, "{kind:?} {before:?}");
                }
                assert!(!world.fires.is_empty() && world.tally.bad == 1);
            }
            let plague = deed(&world, Verb::Plague, Target::Kind(Kind::Deer), false, 3);
            for a in &mut world.animals {
                (a.sick_until, a.immune_until) = (0.0, 0.0);
            }
            let kept = world.kept();
            world.enact(&plague, "Петя").expect("a plague");
            let sick: Vec<&Animal> = world.animals.iter().filter(|a| a.sick_until > world.time).collect();
            assert!((3..=60).contains(&sick.len()) && sick.len() <= usize::from(plague.many) && sick.iter().all(|a| a.kind == Kind::Deer && !kept.contains(&a.id) && a.sick_until <= world.time + 55.0));
        }
    }

    #[test]
    fn each_deed_does_what_its_card_says() {
        let base = still();
        let deer = Target::Kind(Kind::Deer);
        let count = |world: &World, target: Target| world.meant(target).count();
        // Newcomers with a gift, and young ones.
        let mut world = base.clone();
        world.animals.retain(|a| a.kind != Kind::Hare);
        world.look();
        world.enact(&deed(&world, Verb::Come, Target::Breed(Kind::Hare, Gift::Healer), true, 3), "Вася").expect("newcomers");
        assert_eq!((count(&world, Target::Breed(Kind::Hare, Gift::Healer)), world.tally.good), (6, 1));
        assert!(matches!(&world.events[..], [Event::Deed { by, .. }, ..] if by == "Вася"));
        let mut world = base.clone();
        let before = world.count(Kind::Deer);
        world.enact(&deed(&world, Verb::Litter, deer, true, 2), "Вася").expect("a litter");
        world.step();
        assert!(world.count(Kind::Deer) >= before + 7);
        // Hungry hunters beside their prey.
        let mut world = base.clone();
        let before = world.count(Kind::Wolf);
        world.enact(&deed(&world, Verb::Come, Target::Kind(Kind::Wolf), false, 3), "Петя").expect("wolves");
        assert_eq!(world.count(Kind::Wolf), before + 5);
        // Fire set in several places, and put out with the ground made green.
        let mut world = base.clone();
        world.enact(&deed(&world, Verb::Burn, Target::Place, false, 3), "Петя").expect("a fire");
        assert_eq!(world.fires.len(), 7);
        let burning: Vec<Cell> = world.fires.keys().copied().collect();
        world.enact(&deed(&world, Verb::Quench, Target::Place, true, 1), "Маша").expect("put out");
        assert!(world.fires.is_empty() && burning.iter().all(|cell| world.grass_at(*cell) >= 0.3));
        // Mutants of both sexes, the youngest grown.
        let mut world = base.clone();
        let venom = Target::Breed(Kind::Grouse, Gift::Venom);
        world.enact(&deed(&world, Verb::Awaken, venom, true, 2), "Маша").expect("mutants");
        assert_eq!((count(&world, venom), world.carriers(Kind::Grouse, Gift::Venom)), (6, 6));
        assert!(world.meant(venom).any(|a| a.female) && world.meant(venom).any(|a| !a.female));
        // Healed, and safe from sickness for a while.
        let mut world = base;
        for a in &mut world.animals {
            (a.hunger, a.health) = (80.0, 40.0);
        }
        world.enact(&deed(&world, Verb::Heal, deer, true, 1), "Маша").expect("healed");
        assert_eq!(world.animals.iter().filter(|a| a.health > 99.0 && a.immune_until >= world.time + 300.0).count(), 12);
    }

    #[test]
    fn a_twist_comes_with_what_it_says() {
        let base = still();
        let with = |twist: Twist, change: &dyn Fn(&mut World)| {
            let mut world = base.clone();
            change(&mut world);
            let heal = Deed { twist, ..deed(&world, Verb::Shelter, Target::Kind(Kind::Deer), true, 1) };
            let at = world.fits(&heal).expect("it fits").at;
            world.enact(&heal, "Маша").expect("done");
            (world, at)
        };
        let hungry = |world: &mut World| world.animals.iter_mut().for_each(|a| (a.hunger, a.health, a.sick_until) = (50.0, 50.0, world.time + 50.0));
        let near = |world: &World, at: Vec2, reach: f32| world.animals.iter().filter(|a| a.at.distance(at) <= reach).cloned().collect::<Vec<Animal>>();
        let (world, at) = with(Twist::Mushroom, &hungry);
        assert!(near(&world, at, 500.0).iter().all(|a| a.hunger <= 30.0 || !a.kind.life().prey.is_empty()));
        let (world, at) = with(Twist::Healing, &hungry);
        assert!(near(&world, at, 600.0).iter().all(|a| a.health >= 70.0 && a.sick_until == 0.0));
        let (world, at) = with(Twist::Hungry, &hungry);
        assert!(near(&world, at, 900.0).iter().all(|a| (a.hunger - 70.0).abs() < 0.01));
        let (world, _) = with(Twist::Hardening, &|_| {});
        let harder = world.animals.iter().zip(&base.animals).filter(|(now, was)| now.genes.thrift < was.genes.thrift).count();
        assert!((1..=12).contains(&harder), "{harder}");
        let (world, at) = with(Twist::Spores, &|_| {});
        assert_eq!(world.deck.spores, Some((at, world.time + 120.0)));
        let (world, at) = with(Twist::Scaring, &|world| {
            let at = world.heart(|a| a.kind == Kind::Deer).unwrap_or_default();
            world.settle(Kind::Wolf, 4, Some(at));
            world.look();
        });
        assert!(near(&world, at, 700.0).iter().filter(|a| !a.kind.life().prey.is_empty()).all(|a| a.doing == Doing::Flee));
    }

    #[test]
    fn no_twist_undoes_the_deed_it_comes_with() {
        let mut base = still();
        base.animals.iter_mut().for_each(|a| a.health = 60.0);
        let deer = Target::Kind(Kind::Deer);
        let sky = |force: Force, good: bool| (Verb::Sky, Target::Sky(force), good);
        let deeds = [
            (Verb::Shelter, deer, true), (Verb::Heal, deer, true), (Verb::Litter, deer, true), (Verb::Come, deer, true), (Verb::Come, Target::Kind(Kind::Wolf), false),
            (Verb::Quench, Target::Place, true), (Verb::Burn, Target::Place, false), (Verb::Plague, deer, false), (Verb::Strike, deer, false),
            sky(Force::Rain, true), sky(Force::Bloom, true), sky(Force::Drought, false), sky(Force::Frost, false),
        ];
        let mut seen = 0;
        for (verb, target, good) in deeds {
            for twist in twists(verb, target, good) {
                let mut world = base.clone();
                let deed = Deed { twist: *twist, ..deed(&world, verb, target, good, 2) };
                if verb == Verb::Quench {
                    assert!(world.ignite(deed.place));
                }
                let (aim, before) = (world.fits(&deed).expect("it fits"), world.counts());
                world.enact(&deed, "Вася").expect("done");
                let every = |is: &dyn Fn(&Animal) -> bool| !aim.ids.is_empty() && world.animals.iter().filter(|a| aim.ids.contains(&a.id)).all(is);
                let holds = match (verb, target) {
                    (Verb::Shelter, _) => world.deck.guards(Kind::Deer, Gift::Plain, world.time + 60.0),
                    (Verb::Heal, _) => every(&|a| a.health > 99.0),
                    (Verb::Litter, _) => world.births.len() == aim.ids.len(),
                    (Verb::Come, _) => target.kind().is_some_and(|kind| world.count(kind) == before[kind.index()] + u32::from(deed.many)),
                    (Verb::Quench, _) => world.fires.is_empty(),
                    (Verb::Burn, _) => world.fires.len() == usize::from(deed.many),
                    (Verb::Plague, _) => aim.ids.len() * 2 >= usize::from(deed.many) && every(&|a| a.sick_until > world.time + 40.0),
                    (Verb::Strike, _) => every(&|a| a.health <= 0.0),
                    (Verb::Sky, Target::Sky(force)) => world.sky.has(force),
                    _ => false,
                };
                assert!(holds, "{verb:?} undone by {twist:?}");
                seen += 1;
            }
        }
        assert!(seen > 20, "{seen}");
    }

    #[test]
    fn nobody_is_sheltered_from_no_one() {
        let base = still();
        for kind in [Kind::Fox, Kind::Wolf] {
            for target in [Target::Kind(kind), Target::Breed(kind, Gift::Ember)] {
                let mut world = base.clone();
                world.animals.iter_mut().filter(|a| a.kind == kind).take(2).for_each(|a| a.genes.gift = Gift::Ember);
                world.look();
                let shelter = deed(&world, Verb::Shelter, target, true, 2);
                refused(&mut world, &shelter, Refused::Needless);
            }
        }
        // Grazers with hunters about are; the bold are not hunted, and with no hunter left nobody is.
        let mut world = base;
        let (deer, all) = (deed(&world, Verb::Shelter, Target::Kind(Kind::Deer), true, 1), deed(&world, Verb::Shelter, Target::All, true, 1));
        assert!(world.fits(&deer).is_ok() && world.fits(&all).is_ok());
        world.animals.iter_mut().filter(|a| a.kind == Kind::Deer).for_each(|a| a.genes.gift = Gift::Bold);
        world.look();
        refused(&mut world, &deer, Refused::Needless);
        world.animals.iter_mut().for_each(|a| a.genes.gift = Gift::Plain);
        world.deck.moods = vec![Mood { sort: Sort::Revolt, target: Target::Kind(Kind::Deer), until: world.time + 60.0 }];
        world.look();
        refused(&mut world, &deer, Refused::Already);
        world.deck.moods.clear();
        world.animals.retain(|a| a.kind.life().prey.is_empty());
        world.look();
        refused(&mut world, &deer, Refused::Needless);
        refused(&mut world, &all, Refused::Needless);
    }

    #[test]
    fn a_plague_takes_as_many_as_it_says_or_is_refused() {
        let deer = Target::Kind(Kind::Deer);
        for many in [12, 40, 150, 320] {
            let mut world = still();
            world.animals.retain(|a| a.kind != Kind::Deer);
            world.settle(Kind::Deer, many, None);
            world.look();
            let takes = [1, 2, 3].map(|strength| world.sickens(deer, strength));
            assert!(takes[0] < takes[1] && takes[1] < takes[2] && takes[2] <= 60, "{many}: {takes:?}");
            let plague = deed(&world, Verb::Plague, deer, false, 3);
            let falls = world.fits(&plague).expect("it fits").ids.len();
            assert!(falls * 2 >= takes[2] && falls <= takes[2], "{many}: {falls} of {takes:?}");
            // Nearly all have had it lately: so few would fall sick that it is not sold.
            let mut left = takes[2] / 2 - 1;
            let kept = world.kept();
            for a in world.animals.iter_mut().filter(|a| a.kind == Kind::Deer && !kept.contains(&a.id)) {
                a.immune_until = if left > 0 { 0.0 } else { f64::MAX };
                left = left.saturating_sub(1);
            }
            refused(&mut world, &plague, Refused::Already);
        }
        // A card made for a large herd takes no more of a small one than its part.
        let mut world = still();
        let plague = Deed { many: 40, ..deed(&world, Verb::Plague, deer, false, 3) };
        world.animals.retain(|a| a.kind != Kind::Deer);
        world.settle(Kind::Deer, 80, None);
        world.look();
        assert_eq!(world.fits(&plague).expect("it fits").ids.len(), 24);
    }

    #[test]
    fn a_full_breed_is_sold_no_litter_and_the_last_few_no_hunters() {
        let mut world = still();
        let fanged = Target::Breed(Kind::Deer, Gift::Fanged);
        let deer = world.count(Kind::Deer) as usize;
        world.animals.iter_mut().filter(|a| a.kind == Kind::Deer).take(deer / 5).for_each(|a| a.genes.gift = Gift::Fanged);
        // Some of them mothers, whoever came first.
        world.animals.iter_mut().filter(|a| a.kind == Kind::Deer && a.genes.gift == Gift::Fanged).take(2).for_each(|a| a.female = true);
        world.look();
        let litter = deed(&world, Verb::Litter, fanged, false, 3);
        assert!(world.fits(&litter).is_ok());
        world.animals.iter_mut().filter(|a| a.kind == Kind::Deer).take(deer / 2).for_each(|a| a.genes.gift = Gift::Fanged);
        world.look();
        refused(&mut world, &litter, Refused::Already);
        // Three deer left: the pack goes to the hares, and with few of them too it is not sent.
        let mut world = still();
        world.animals.retain(|a| a.kind != Kind::Hare);
        world.settle(Kind::Hare, 20, None);
        let few = |world: &mut World, kind: Kind| {
            let mut left = 0;
            world.animals.retain(|a| {
                left += u32::from(a.kind == kind);
                a.kind != kind || left <= 3
            });
            world.look();
        };
        few(&mut world, Kind::Deer);
        let pack = deed(&world, Verb::Come, Target::Kind(Kind::Wolf), false, 1);
        let at = world.fits(&pack).expect("there are hares").at;
        assert!(world.animals.iter().any(|a| a.kind == Kind::Hare && a.at == at));
        few(&mut world, Kind::Hare);
        refused(&mut world, &pack, Refused::Few);
    }

    #[test]
    fn a_legend_does_what_nothing_bred_can_and_keeps_to_its_bounds() {
        let mut world = still();
        run(&mut world, 30.0);
        world.events.clear();
        let deer = Target::Kind(Kind::Deer);
        let star = Deed { why: Why::Feat, twist: Twist::Starfall, reach: 360.0, ..deed(&world, Verb::Strike, deer, false, 3) };
        let bred = Deed { why: Why::Calm, ..star.clone() };
        assert!(star.sane() && !bred.sane(), "so far reaches a legend only");
        let (mut struck, before) = (world.clone(), world.counts());
        struck.enact(&star, "Петя").expect("a star");
        for kind in Kind::ALL {
            assert!(struck.animals.iter().filter(|a| a.kind == kind && a.health <= 0.0).count() as u32 <= before[kind.index()] / 4, "{kind:?}");
        }
        assert!(struck.deck.spores.is_some_and(|(_, until)| until > struck.time + 290.0));
        let winter = Deed { why: Why::Feat, twist: Twist::Darkness, ..deed(&world, Verb::Sky, Target::Sky(Force::Frost), false, 3) };
        let ghosts = |world: &World| world.carriers(Kind::Fox, Gift::Ghost) + world.carriers(Kind::Wolf, Gift::Ghost);
        let mut dark = world.clone();
        dark.enact(&winter, "Петя").expect("a winter");
        assert!((1..=5).contains(&(ghosts(&dark) - ghosts(&world))) && dark.sky.has(Force::Frost));
        world.animals.retain(|a| a.kind.life().prey.is_empty());
        world.look();
        refused(&mut world, &winter, Refused::Few);
    }

    #[test]
    fn no_deed_of_natures_is_counted_for_or_against_anyone() {
        let mut world = still();
        world.stage = Stage::Golden;
        world.enact(&deed(&world, Verb::Sky, Target::Sky(Force::Frost), false, 1), NATURE).expect("frost");
        assert_eq!((world.tally.good, world.tally.bad, world.deck.lines.len()), (0, 0, 0));
        world.sky.forces.clear();
        world.enact(&deed(&world, Verb::Sky, Target::Sky(Force::Frost), false, 1), "Петя").expect("frost");
        assert_eq!((world.tally.good, world.tally.bad, world.deck.lines.len()), (0, 1, 2));
    }
}
