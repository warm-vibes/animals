//! The living deck: cards that the world itself makes from what is happening to it, and takes away when it is over.
//!
//! Every five seconds the world is looked over for what is the matter: a kind on the edge, a blaze, a plague, want,
//! a golden age, a crowd, dry grass, a new breed. Each such reason brings cards to both sides, and with nothing the
//! matter there are quiet ones. A card that is bought founds a line and bears a child, stronger or twisted, which
//! comes to the table when its reason comes again; a line that is shown and not bought dies out. Two powers that
//! meet leave a combined card behind, and a rare feat a legendary one.
//!
//! No chance is taken from the world's own source: the deck throws its own, so that dealing a card moves no animal.

use crate::deed::{self, measure_for, twists, Deed, Target, To, Twist, Verb, Why};
use crate::gift::{preys, Gift};
use crate::sky::{Force, Sky};
use crate::power::Refused;
use crate::{words, Event, Stage, World, NATURE, TICKS, VOTE};
use island_core::{Hex, Kind, Land, Sector, Vec2, HEX_INNER, SECTOR, SECTOR_CELLS};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::time::Instant;

/// The deck is dealt every so many ticks, on a tick when nothing else heavy is done.
pub const DEAL_EVERY: u64 = 5 * TICKS;
pub const DEAL_AT: u64 = 3;
const DEAL_SECONDS: f64 = 5.0;
/// The most living cards a side; how many it has with nothing the matter; and the most about one reason.
const SIDE: usize = 6;
const QUIET: usize = 2;
const OF_A_REASON: usize = 2;
/// Seconds between two cards about one reason; a card's least time on the table once its reason is over; and how
/// much longer a card that has left can still be found, for the finger already on it.
const APART: f64 = 10.0;
const LINGERS: f64 = 25.0;
const GRACE: f64 = 30.0;
/// How long after a card's time an invoice for it may still be paid; and how long a card that there is one of is
/// remembered as spent, which is past the time any invoice for it could be paid.
const PAYING: f64 = 150.0;
const SPENT: f64 = 1800.0;
/// One card of a recipe in so many comes twisted.
const TWISTED: u64 = 8;
/// Lines kept, the most a line's standing can be, what a sale adds to it, and for how many seconds of viewers'
/// eyes a card may lie unsold before its line pays for it.
const LINES: usize = 40;
const FITTEST: f32 = 6.0;
const SOLD: f32 = 2.0;
const EYES: f64 = 300.0;
/// Two elements meet when they come within so many seconds, and a pair does so once in so many.
const MEET: f64 = 90.0;
const MEET_AGAIN: f64 = 240.0;
/// How long a card that is owed waits to be dealt; after that its feat has to be done again.
const OWED: f64 = 300.0;
const NEWS_APART: f64 = 45.0;
/// A breed is told of when so many carry its gift, and is seen from the sky at so many.
const RISEN: u32 = 12;
const STARRED: u32 = 20;
/// A golden age that stood so long under so many blows has earned its ark.
const STOOD: f64 = 600.0;
const BLOWS: u32 = 3;
const BY_AT_MOST: usize = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sort {
    /// Sheltered from hunters.
    Guard,
    Revolt,
}

/// Something that holds some of the living for a while.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Mood {
    pub sort: Sort,
    pub target: Target,
    pub until: f64,
}

/// What a power is made of, for two of them to meet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Element {
    Water,
    Fire,
    Cold,
    Sickness,
    Stone,
    Life,
}

/// A card that is owed to a side for what has happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Due {
    /// Water met fire, cold met sickness, a stone met living grass.
    Steam,
    CleanCold,
    StarSpores,
    /// A golden age stood under blows; a world came back from hell; every third end of a world; a breed so
    /// numerous that it is seen from the sky.
    Ark,
    Dawn,
    Winter,
    Star,
}

impl Due {
    pub(crate) const ALL: [Self; 7] = [Self::Steam, Self::CleanCold, Self::StarSpores, Self::Ark, Self::Dawn, Self::Winter, Self::Star];

    const fn good(self) -> bool {
        matches!(self, Self::Steam | Self::CleanCold | Self::Ark | Self::Dawn)
    }

    const fn legend(self) -> bool {
        matches!(self, Self::Ark | Self::Dawn | Self::Winter | Self::Star)
    }

    const fn price(self) -> u32 {
        match self {
            Self::Steam | Self::CleanCold => 50,
            Self::StarSpores => 200,
            Self::Ark => 400,
            Self::Dawn => 300,
            Self::Winter => 300,
            Self::Star => 400,
        }
    }

    /// Which two make it.
    const fn of(a: Element, b: Element) -> Option<Self> {
        match (a, b) {
            (Element::Water, Element::Fire) | (Element::Fire, Element::Water) => Some(Self::Steam),
            (Element::Cold, Element::Sickness) | (Element::Sickness, Element::Cold) => Some(Self::CleanCold),
            (Element::Stone, Element::Life) | (Element::Life, Element::Stone) => Some(Self::StarSpores),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
struct Owed {
    due: Due,
    /// The breed it is about, for a star.
    kind: Kind,
    gift: Gift,
    until: f64,
}

/// Something that is the matter with the world now, and may bring cards.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Open {
    pub why: Why,
    /// Whom it is about; any kind where it is about none.
    pub kind: Kind,
    pub gift: Gift,
    /// Of a want: it is of water.
    pub dry: bool,
    pub place: Vec2,
    /// How many, and of how many: animals, cells, percent or minutes, as the reason counts.
    pub number: u32,
    pub of: u32,
    /// Of an edge: no pair is left to bear young.
    pub alone: bool,
    pub severe: bool,
    pub since: f64,
    /// When each side, the ill first, last had a card about it.
    dealt: [f64; 2],
}

impl Open {
    /// Whether it is the same matter as another, whatever its numbers are now.
    fn same(&self, why: Why, kind: Kind, gift: Gift, dry: bool) -> bool {
        self.why == why
            && match why {
                Why::Edge | Why::Plague | Why::Crowd => self.kind == kind,
                Why::Breed => self.kind == kind && self.gift == gift,
                Why::Want => self.dry == dry,
                _ => true,
            }
    }
}

/// A card on the table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Dealt {
    pub deed: Deed,
    /// Whom its reason is about.
    kind: Kind,
    gift: Gift,
    /// The viewers' seconds counted when it was dealt.
    eyes_from: f64,
    pub sold: u32,
    /// It could not be done when the deck was last looked over.
    misfit: bool,
}

/// A sort of card that viewers have bought, or a child of one: it comes again when its reason does.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Line {
    pub id: u32,
    pub why: Why,
    pub dry: bool,
    pub good: bool,
    pub verb: Verb,
    pub to: To,
    /// The gift given, of an awakening.
    pub gift: Gift,
    pub strength: u8,
    pub twist: Twist,
    /// How it stands with viewers.
    pub fit: f32,
    /// The words it is called by where they suit whom it is for.
    pub base: String,
    pub by: String,
    pub born_of: String,
}

impl Line {
    fn like(&self, other: &Self) -> bool {
        (self.why, self.dry, self.good, self.verb, self.to, self.gift, self.strength, self.twist)
            == (other.why, other.dry, other.good, other.verb, other.to, other.gift, other.strength, other.twist)
    }
}

/// How the deck has fared, for the log and for whoever tunes it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Fared {
    /// Cards dealt, cards bought by viewers, lines born of a purchase, lines died out.
    pub minted: u32,
    pub bought: u32,
    pub bred: u32,
    pub died: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Deck {
    pub cards: Vec<Dealt>,
    pub lines: Vec<Line>,
    pub moods: Vec<Mood>,
    pub open: Vec<Open>,
    owed: Vec<Owed>,
    recent: Vec<(Element, f64)>,
    /// When each pair of elements last met.
    met: Vec<(Due, f64)>,
    /// Where a star's spores lie, and until when.
    pub spores: Option<(Vec2, f64)>,
    throws: u64,
    next_line: u32,
    /// Viewers' seconds: one for each page open, each second.
    eyes: f64,
    last_names: Vec<String>,
    news_at: f64,
    /// Before then no mutant is born of itself.
    pub(crate) mutant_at: f64,
    /// Seconds the golden age has lasted; seconds of it counted towards an ark, and the ill viewers did in it.
    golden_for: f64,
    stood: f64,
    blows: u32,
    from_hell: bool,
    /// Worlds that have ended with this deck.
    ends: u32,
    /// Breeds seen from the sky already, and breeds told of as risen.
    starred: BTreeSet<(Kind, Gift)>,
    risen: BTreeSet<(Kind, Gift)>,
    /// Legendary and combined cards that were sold, and when: there is one of each, whoever holds an invoice.
    spent: Vec<(String, f64)>,
    pub fared: Fared,
    /// Milliseconds the last dealing took.
    #[serde(skip)]
    pub took: f32,
}

/// The deck in a save: bytes of its own, by its fields' names. What cannot be read is an empty deck.
pub mod kept {
    use super::Deck;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    /// # Errors
    /// Only those of the save itself.
    pub fn serialize<S: Serializer>(deck: &Deck, to: S) -> Result<S::Ok, S::Error> {
        rmp_serde::to_vec_named(deck).unwrap_or_default().serialize(to)
    }

    /// # Errors
    /// Only those of the save itself.
    pub fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<Deck, D::Error> {
        let bytes = Vec::<u8>::deserialize(from)?;
        Ok(rmp_serde::from_slice(&bytes).unwrap_or_default())
    }
}

impl Deck {
    /// Whether an animal of this kind and gift is sheltered from hunters.
    #[must_use]
    pub fn guards(&self, kind: Kind, gift: Gift, time: f64) -> bool {
        self.moods.iter().any(|mood| mood.sort == Sort::Guard && mood.until > time && mood.target.covers(kind, gift))
    }

    #[must_use]
    pub fn revolts(&self, kind: Kind, time: f64) -> bool {
        self.moods.iter().any(|mood| mood.sort == Sort::Revolt && mood.until > time && mood.target.kind() == Some(kind))
    }

    /// Lets go of what is over.
    pub(crate) fn calm(&mut self, time: f64) {
        self.moods.retain(|mood| mood.until > time);
        self.spores = self.spores.filter(|(_, until)| *until > time);
    }

    /// An ill deed of a viewer's landed.
    pub(crate) fn struck(&mut self, stage: Stage) {
        self.blows += u32::from(stage == Stage::Golden);
    }

    /// A second has passed with so many pages open: only what is seen and not bought dies out.
    pub fn watched(&mut self, pages: usize) {
        self.eyes += pages as f64;
    }

    /// A card by its name, for a little while after it has left the table too.
    #[must_use]
    pub fn find(&self, id: &str) -> Option<&Deed> {
        self.cards.iter().map(|card| &card.deed).find(|deed| deed.id == id)
    }

    /// Whether a card that there is one of has been sold.
    #[must_use]
    pub fn spent(&self, id: &str) -> bool {
        self.spent.iter().any(|(spent, _)| spent == id)
    }

    /// The deck in the world that follows: the lines go on and the ends are counted, and nothing on the table,
    /// since every card on it was for the island that died.
    #[must_use]
    pub fn outlived(self) -> Self {
        let ends = self.ends + 1;
        let mut next = Self { lines: self.lines, throws: self.throws, next_line: self.next_line, starred: self.starred, fared: self.fared, ends, ..Self::default() };
        if ends.is_multiple_of(3) {
            next.owe(Due::Winter, Kind::Deer, Gift::Plain, 0.0);
        }
        next
    }

    fn owe(&mut self, due: Due, kind: Kind, gift: Gift, time: f64) {
        self.owed.push(Owed { due, kind, gift, until: time + OWED });
    }

    fn on_table(&self, good: bool, time: f64) -> impl Iterator<Item = &Dealt> {
        self.cards.iter().filter(move |card| card.deed.good == good && card.deed.expires_at > time)
    }
}

/// One kind as the world is looked over.
#[derive(Debug, Clone, Copy, Default)]
struct Of {
    n: u32,
    females: u32,
    males: u32,
    sick: u32,
    hungry: u32,
    parched: u32,
}

/// A card thought of and not yet made.
#[derive(Debug, Clone)]
struct Draft {
    why: Why,
    dry: bool,
    good: bool,
    verb: Verb,
    to: To,
    target: Target,
    strength: u8,
    twist: Twist,
    place: Vec2,
    line: u32,
    base: String,
    by: String,
    born_of: String,
}

fn share(part: u32, of: u32) -> f32 {
    if of == 0 { 0.0 } else { part as f32 / of as f32 }
}

impl World {
    /// A throw of the deck's own.
    pub(crate) fn throw(&mut self) -> u64 {
        self.deck.throws += 1;
        island_core::rng::mix(self.land.seed ^ island_core::rng::mix(self.deck.throws))
    }

    /// The cards that can be bought at this moment, each sure to be carried out if it were.
    pub fn offers(&self) -> impl Iterator<Item = &Deed> {
        let cards = &self.deck.cards;
        // Two that read alike are one card to whoever looks: the first of them is shown.
        let twin = move |index: usize, deed: &Deed| cards[..index].iter().any(|other| other.deed.good == deed.good && other.deed.name == deed.name && other.deed.expires_at > self.time && self.fits(&other.deed).is_ok());
        cards.iter().enumerate().filter(move |(index, card)| card.deed.expires_at > self.time && self.fits(&card.deed).is_ok() && !twin(*index, &card.deed)).map(|(_, card)| &card.deed)
    }

    /// Whether a card may be paid for now: it can be carried out, its time was not up long ago, and one made
    /// cheaper for a kind on the edge has not left the table with that kind well again. Asked before stars are
    /// taken only: a card that was let through is carried out if it can be, however late it comes.
    ///
    /// # Errors
    /// Why it may not be, by name.
    pub fn payable(&self, deed: &Deed) -> Result<(), Refused> {
        self.fits(deed)?;
        let late = self.time > deed.expires_at + PAYING;
        let on_edge = || self.deck.open.iter().any(|open| open.why == Why::Edge && Some(open.kind) == deed.target.kind());
        let mended = deed.why == Why::Edge && self.deck.find(&deed.id).is_none() && !on_edge();
        if late || mended { Err(Refused::Gone) } else { Ok(()) }
    }

    /// The breeds of one gift that have grown large and live, by name, with their numbers.
    #[must_use]
    pub fn gifted(&self) -> Vec<(String, u32)> {
        self.deck.risen.iter().map(|(kind, gift)| (words::breed(*kind, *gift), self.carriers(*kind, *gift))).filter(|(_, count)| *count > 0).collect()
    }

    /// Looks the world over and brings the table up to it: at most one card a side.
    pub(crate) fn deal(&mut self) {
        let begun = Instant::now();
        let mut kinds = [Of::default(); 5];
        for a in &self.animals {
            let of = &mut kinds[a.kind.index()];
            of.n += 1;
            of.females += u32::from(a.female && a.grown());
            of.males += u32::from(!a.female && a.grown());
            of.sick += u32::from(a.sick_until > self.time);
            of.hungry += u32::from(a.hunger > 75.0);
            of.parched += u32::from(a.thirst > 70.0);
        }
        self.feats();
        self.reasons(&kinds);
        self.clear_table();
        for good in [true, false] {
            self.deal_side(good);
        }
        self.deck.took = begun.elapsed().as_secs_f32() * 1000.0;
    }

    /// What the world has lived through that a legendary card is owed for, and the breeds that rose or are gone.
    fn feats(&mut self) {
        let time = self.time;
        let deck = &mut self.deck;
        match self.stage {
            Stage::Golden => {
                deck.golden_for += DEAL_SECONDS;
                deck.stood += DEAL_SECONDS;
                if deck.stood >= STOOD && deck.blows >= BLOWS {
                    (deck.stood, deck.blows) = (0.0, 0);
                    deck.owe(Due::Ark, Kind::Deer, Gift::Healer, time);
                }
                if std::mem::take(&mut deck.from_hell) {
                    deck.owe(Due::Dawn, Kind::Deer, Gift::Plain, time);
                }
            }
            stage => {
                (deck.golden_for, deck.stood, deck.blows) = (0.0, 0.0, 0);
                deck.from_hell |= stage == Stage::Hell;
            }
        }
        for kind in Kind::ALL {
            for gift in Gift::ALL.into_iter().filter(|gift| gift.is_for(kind)) {
                let carry = self.carriers(kind, gift);
                if carry >= RISEN && self.deck.risen.insert((kind, gift)) {
                    self.events.push(Event::Risen { kind, gift });
                } else if carry == 0 && self.deck.risen.remove(&(kind, gift)) {
                    self.events.push(Event::Faded { kind, gift });
                }
                if carry >= STARRED && matches!(kind, Kind::Deer | Kind::Grouse) && self.deck.starred.insert((kind, gift)) {
                    self.deck.owe(Due::Star, kind, gift, time);
                }
            }
        }
    }

    /// What is the matter now. Each matter begins at one mark and is over at a softer one, so that nothing on the
    /// edge of a mark comes and goes.
    fn reasons(&mut self, kinds: &[Of; 5]) {
        let was = std::mem::take(&mut self.deck.open);
        let mut now: Vec<Open> = Vec::new();
        let blank = self.nothing();
        let on = |why: Why, kind: Kind, gift: Gift, dry: bool| was.iter().any(|open| open.same(why, kind, gift, dry));
        let mut see = |begins: bool, goes_on: bool, mut open: Open| {
            let before = was.iter().find(|before| before.same(open.why, open.kind, open.gift, open.dry));
            if begins || (goes_on && before.is_some()) {
                if let Some(before) = before {
                    (open.since, open.dealt) = (before.since, before.dealt);
                }
                now.push(open);
            }
        };
        let all: u32 = kinds.iter().map(|of| of.n).sum();
        for kind in Kind::ALL {
            let (of, room) = (kinds[kind.index()], self.room(kind));
            let alone = of.females == 0 || of.males == 0;
            let few = of.n as f32 <= (0.25 * room).max(4.0);
            see(few || alone, alone || of.n as f32 <= 0.4 * room, Open { why: Why::Edge, kind, number: of.n, alone, severe: of.n <= 2, ..blank.clone() });
            let ill = share(of.sick, of.n);
            see(of.sick >= 5 && ill >= 0.12, of.sick > 0 && ill >= 0.05, Open { why: Why::Plague, kind, number: of.sick, of: of.n, severe: ill >= 0.3, ..blank.clone() });
        }
        let burning = self.fires.len();
        if burning >= 4 {
            let middles = || self.fires.keys().map(|cell| Land::middle_of(*cell));
            let middle = middles().fold(Vec2::ZERO, |sum, at| sum + at) / burning as f32;
            let place = middles().min_by(|a, b| a.distance_squared(middle).total_cmp(&b.distance_squared(middle))).unwrap_or(middle);
            let mut near = [0_u32; 5];
            self.near(place, 900.0, |seen| near[seen.kind.index()] += 1);
            let kind = Kind::ALL.into_iter().rev().filter(|kind| near[kind.index()] > 0).max_by_key(|kind| near[kind.index()]).unwrap_or(Kind::Deer);
            see(burning >= 12, true, Open { why: Why::Blaze, kind, place, number: burning as u32, severe: burning >= 60, ..blank.clone() });
        }
        for dry in [false, true] {
            let of = |kind: Kind| if dry { kinds[kind.index()].parched } else { kinds[kind.index()].hungry };
            let part = share(Kind::ALL.into_iter().map(of).sum(), all);
            let kind = Kind::ALL.into_iter().max_by(|a, b| share(of(*a), kinds[a.index()].n).total_cmp(&share(of(*b), kinds[b.index()].n))).unwrap_or(Kind::Deer);
            let (begins, ends) = if dry { (0.12, 0.05) } else { (0.15, 0.07) };
            see(part >= begins, part >= ends, Open { why: Why::Want, kind, dry, number: (part * 100.0).round() as u32, severe: part >= 0.3, ..blank.clone() });
        }
        // The most numerous breed. The one spoken of gives way only to one clearly larger, and the same below for
        // the fullest kind: the two would else take turns.
        let mut breeds: Vec<(Kind, Gift, u32)> = Vec::new();
        for kind in Kind::ALL {
            breeds.extend(Gift::ALL.into_iter().filter(|gift| gift.is_for(kind)).map(|gift| (kind, gift, self.carriers(kind, gift))));
        }
        let largest = breeds.iter().copied().max_by_key(|(.., n)| *n);
        let spoken = breeds.iter().copied().find(|(kind, gift, n)| *n > 0 && largest.is_some_and(|(.., most)| most <= n * 3 / 2 + 2) && on(Why::Breed, *kind, *gift, false));
        if let Some((kind, gift, n)) = spoken.or(largest) {
            see(n >= 3, n > 0, Open { why: Why::Breed, kind, gift, number: n, severe: n >= RISEN, ..blank.clone() });
        }
        let golden = self.deck.golden_for;
        see(golden >= 60.0, golden > 0.0, Open { why: Why::Golden, number: (golden / 60.0) as u32, severe: golden >= 300.0, ..blank.clone() });
        if let Some((middle, sward)) = self.dry_meadow() {
            let place = self.nearest_land(middle, SECTOR / 2.0).unwrap_or(middle);
            see(sward > 0.7, sward > 0.62, Open { why: Why::Tinder, place, severe: self.sky.has(Force::Drought), ..blank.clone() });
        }
        let full = |kind: Kind| kinds[kind.index()].n as f32 / self.room(kind).max(1.0);
        let fullest = Kind::ALL.into_iter().max_by(|a, b| full(*a).total_cmp(&full(*b))).unwrap_or(Kind::Deer);
        let spoken = Kind::ALL.into_iter().find(|kind| on(Why::Crowd, *kind, Gift::Plain, false) && full(*kind) >= 0.88 && full(fullest) <= full(*kind) * 1.15);
        let kind = spoken.unwrap_or(fullest);
        see(full(kind) > 1.0, full(kind) >= 0.88, Open { why: Why::Crowd, kind, number: kinds[kind.index()].n, severe: full(kind) >= 1.15, ..blank });
        now.sort_by_key(|open| open.why);
        self.deck.open = now;
    }

    /// The middle of the good open ground of the sector where it bears the tallest grass, and how tall, if that grass
    /// could burn now: in a summer or a drought, with no rain and nothing burning yet.
    fn dry_meadow(&self) -> Option<(Vec2, f32)> {
        let season = Sky::season(self.time).0 == 1 || self.sky.has(Force::Drought);
        if !season || self.sky.has(Force::Rain) || !self.fires.is_empty() {
            return None;
        }
        let tall = |sector: &Sector| {
            let (grass, ground) = (self.grass.get(sector)?, self.scratch.ground.get(sector)?);
            let good = grass.iter().zip(ground).enumerate().filter(|(_, (_, ground))| ground.is_some_and(|ground| ground.fertility() >= 0.6));
            // Only what the mist has drawn back from counts: a sector at the rim is open in part.
            let (cells, sum, places) = good.fold((0_u32, 0.0_f32, Vec2::ZERO), |(n, sum, places), (index, (sward, _))| {
                let index = index as i32;
                let cell = (sector.0 * SECTOR_CELLS + index % SECTOR_CELLS, sector.1 * SECTOR_CELLS + index / SECTOR_CELLS);
                (n + 1, sum + *sward, places + Land::middle_of(cell))
            });
            (cells >= 200).then(|| (places / cells as f32, sum / cells as f32))
        };
        self.open.iter().filter_map(tall).max_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// Takes off the table what is over, and lets the lines pay for what was seen and not bought.
    fn clear_table(&mut self) {
        let time = self.time;
        let mut cards = std::mem::take(&mut self.deck.cards);
        for card in cards.iter_mut().filter(|card| card.deed.expires_at > time) {
            let deed = &card.deed;
            let over = deed.why.watched() && !self.deck.open.iter().any(|open| open.same(deed.why, card.kind, card.gift, deed.dry));
            let misfit = self.fits(deed).is_err();
            if misfit && card.misfit {
                card.deed.expires_at = time;
            } else if over {
                card.deed.expires_at = card.deed.expires_at.min((card.deed.made_at + LINGERS).max(time));
            }
            card.misfit = misfit;
        }
        let deck = &mut self.deck;
        cards.retain(|card| {
            if time < card.deed.expires_at + GRACE {
                return true;
            }
            if card.sold == 0
                && deck.eyes - card.eyes_from >= EYES
                && let Some(line) = deck.lines.iter_mut().find(|line| line.id == card.deed.line)
            {
                line.fit -= 1.0;
            }
            false
        });
        let lines = deck.lines.len();
        deck.lines.retain(|line| line.fit >= 0.0);
        deck.fared.died += (lines - deck.lines.len()) as u32;
        deck.owed.retain(|owed| owed.until > time);
        deck.cards = cards;
    }

    fn deal_side(&mut self, good: bool) {
        let time = self.time;
        let living = self.deck.on_table(good, time).count();
        if living >= SIDE {
            return;
        }
        // What is owed first, one legend a side at a time.
        let legend = self.deck.on_table(good, time).any(|card| card.deed.why == Why::Feat);
        for owed in self.deck.owed.clone() {
            if owed.due.good() == good && !(legend && owed.due.legend()) && self.deal_owed(owed) {
                self.deck.owed.retain(|other| *other != owed);
                return;
            }
        }
        let open = self.deck.open.clone();
        let with_cards = open.iter().filter(|open| !self.recipes(open, good).is_empty()).count();
        if living >= SIDE.min(QUIET + with_cards) {
            return;
        }
        for matter in &open {
            let about = self.deck.on_table(good, time).filter(|card| matter.same(card.deed.why, card.kind, card.gift, card.deed.dry)).count();
            if about >= OF_A_REASON || time - matter.dealt[usize::from(good)] < APART {
                continue;
            }
            if self.deal_about(matter, good) {
                if let Some(matter) = self.deck.open.iter_mut().find(|open| open.same(matter.why, matter.kind, matter.gift, matter.dry)) {
                    matter.dealt[usize::from(good)] = time;
                }
                return;
            }
        }
        if living < QUIET {
            // Severe says here that it is not quiet at all: the other side has cards about a crisis, and this one
            // must not be told that nothing is going on.
            let severe = self.stage == Stage::Hell || open.iter().any(|open| open.why.crisis());
            // Anywhere on the open land: where the animals stand may be burnt already.
            let hexes: Vec<Hex> = self.hexes.iter().copied().collect();
            let middle = Land::hex_middle(hexes[(self.throw() % hexes.len().max(1) as u64) as usize]);
            let place = self.nearest_land(middle, HEX_INNER).unwrap_or(middle);
            let quiet = Open { severe, place, ..self.nothing() };
            self.deal_about(&quiet, good);
        }
    }

    /// The sorts of cards a matter brings to a side by themselves: what is done, whom to, and the gift given.
    fn recipes(&self, open: &Open, good: bool) -> Vec<(Verb, To, Gift)> {
        const PLAIN: Gift = Gift::Plain;
        let (kind, grazes) = (open.kind, open.kind.life().prey.is_empty());
        let frost = Sky::season(self.time).0 == 3 || self.sky.has(Force::Frost);
        let sky = |force: Force| (Verb::Sky, To::Sky(force), PLAIN);
        let mut found: Vec<(Verb, To, Gift)> = Vec::new();
        match (open.why, good) {
            (Why::Edge, true) if open.number == 0 => found.push((Verb::Come, To::Subject, PLAIN)),
            (Why::Edge, true) => {
                found.extend([(Verb::Litter, To::Subject, PLAIN), (Verb::Come, To::Subject, PLAIN)]);
                // Nobody hunts a hunter: what helps it is food and health, not shelter.
                if grazes {
                    found.extend([(Verb::Shelter, To::Subject, PLAIN), (Verb::Awaken, To::Subject, Gift::Bold), (Verb::Awaken, To::Subject, Gift::Venom)]);
                } else {
                    found.push((Verb::Heal, To::Subject, PLAIN));
                }
            }
            // The dying are not kicked.
            (Why::Edge, false) => {}
            (Why::Blaze, true) => found.extend([(Verb::Quench, To::Place, PLAIN), sky(Force::Rain), (Verb::Awaken, To::Subject, Gift::Ember)]),
            (Why::Blaze, false) => found.push(sky(Force::Drought)),
            (Why::Plague, true) => {
                found.extend([(Verb::Heal, To::Subject, PLAIN), (Verb::Awaken, To::Subject, Gift::Healer)]);
                if grazes {
                    found.push((Verb::Shelter, To::Subject, PLAIN));
                }
            }
            (Why::Plague, false) => found.push(sky(Force::Frost)),
            (Why::Want, true) => {
                found.extend([(Verb::Heal, To::Subject, PLAIN), sky(if open.dry { Force::Rain } else { Force::Bloom })]);
                if !open.dry && frost {
                    found.push((Verb::Awaken, To::Subject, Gift::Rime));
                }
            }
            (Why::Want, false) => found.push(sky(if open.dry { Force::Drought } else { Force::Frost })),
            (Why::Golden, true) => found.push((Verb::Litter, To::Rarest, PLAIN)),
            (Why::Golden, false) => found.extend([(Verb::Strike, To::Deer, PLAIN), (Verb::Awaken, To::Grazer, Gift::Fanged), sky(Force::Frost), sky(Force::Drought), (Verb::Come, To::Wolf, PLAIN)]),
            (Why::Crowd, true) => {
                found.push((Verb::Awaken, To::Subject, Gift::Healer));
                if !grazes {
                    found.extend([(Verb::Revolt, To::Grazer, PLAIN), (Verb::Shelter, To::Grazer, PLAIN)]);
                }
            }
            (Why::Crowd, false) => {
                found.push((Verb::Plague, To::Subject, PLAIN));
                if grazes {
                    found.extend([(Verb::Come, To::Hunter, PLAIN), (Verb::Awaken, To::Hunter, Gift::Ghost)]);
                }
                if matches!(kind, Kind::Deer | Kind::Grouse) {
                    found.push((Verb::Strike, To::Subject, PLAIN));
                }
                if Gift::Fanged.is_for(kind) {
                    found.push((Verb::Awaken, To::Subject, Gift::Fanged));
                }
            }
            (Why::Tinder, true) => found.push((Verb::Awaken, To::Grazer, Gift::Ember)),
            (Why::Tinder, false) => found.push((Verb::Burn, To::Place, PLAIN)),
            // A breed that hunts is itself the danger, and the more of it the worse.
            (Why::Breed, true) if matches!(open.gift, Gift::Fanged | Gift::Ghost) => found.extend([(Verb::Revolt, To::Grazer, PLAIN), (Verb::Shelter, To::Grazer, PLAIN)]),
            (Why::Breed, false) if matches!(open.gift, Gift::Fanged | Gift::Ghost) => found.push((Verb::Litter, To::Breed, PLAIN)),
            (Why::Breed, true) => {
                found.push((Verb::Litter, To::Breed, PLAIN));
                // No hunter dares touch the bold as it is.
                if grazes && open.gift != Gift::Bold {
                    found.push((Verb::Shelter, To::Breed, PLAIN));
                }
            }
            (Why::Breed, false) => found.push((Verb::Plague, To::Breed, PLAIN)),
            (Why::Calm, true) => {
                found.extend([(Verb::Litter, To::Rarest, PLAIN), sky(Force::Bloom), (Verb::Revolt, To::Grazer, PLAIN)]);
                found.extend([Gift::Bold, Gift::Venom, Gift::Healer].map(|gift| (Verb::Awaken, To::Grazer, gift)));
            }
            (Why::Calm, false) => found.extend([
                (Verb::Come, To::Wolf, PLAIN), (Verb::Come, To::Fox, PLAIN), sky(Force::Frost), sky(Force::Drought),
                (Verb::Awaken, To::Grazer, Gift::Fanged), (Verb::Awaken, To::Wolf, Gift::Ghost),
                // The one that can be done on an island where nearly nothing is left to do harm to.
                (Verb::Burn, To::Place, PLAIN),
            ]),
            (Why::Combo | Why::Feat, _) => {}
        }
        found
    }

    /// Whom exactly a sort of card is for in this matter; None when there is no such.
    fn resolve(&self, verb: Verb, to: To, gift: Gift, open: &Open) -> Option<Target> {
        let most = |among: &[Kind]| among.iter().copied().filter(|kind| gift == Gift::Plain || gift.is_for(*kind)).max_by_key(|kind| (self.count(*kind), u8::MAX - *kind as u8));
        let kind = match to {
            To::All => return Some(Target::All),
            To::Place => return Some(Target::Place),
            To::Sky(force) => return Some(Target::Sky(force)),
            To::Breed => return (open.gift != Gift::Plain).then_some(Target::Breed(open.kind, open.gift)),
            To::Subject => open.kind,
            To::Deer => Kind::Deer,
            To::Fox => Kind::Fox,
            To::Wolf => Kind::Wolf,
            To::Hunter => match open.kind {
                Kind::Deer => Kind::Wolf,
                Kind::Hare | Kind::Grouse => Kind::Fox,
                Kind::Fox | Kind::Wolf => return None,
            },
            To::Grazer => {
                let hunted = preys(open.kind, open.gift);
                most(if hunted.is_empty() { &[Kind::Deer, Kind::Hare, Kind::Grouse] } else { hunted })?
            }
            To::Rarest => self.rarest(),
        };
        Some(if verb == Verb::Awaken { Target::Breed(kind, gift) } else { Target::Kind(kind) })
    }

    /// The kind with the fewest against its room.
    fn rarest(&self) -> Kind {
        let full = |kind: &Kind| self.count(*kind) as f32 / self.room(*kind).max(1.0);
        Kind::ALL.into_iter().min_by(|a, b| full(a).total_cmp(&full(b))).unwrap_or(Kind::Wolf)
    }

    /// One card about a matter for a side, of its recipes and of the lines that viewers have kept alive. False
    /// when none that was tried can be done now.
    fn deal_about(&mut self, open: &Open, good: bool) -> bool {
        let time = self.time;
        let plain = u8::from(open.severe && open.why != Why::Calm) + 1;
        let mut thought: Vec<(f32, Draft)> = Vec::new();
        for (verb, to, gift) in self.recipes(open, good) {
            if let Some(target) = self.resolve(verb, to, gift, open) {
                let draft = Draft { why: open.why, dry: open.dry, good, verb, to, target, strength: plain, twist: Twist::None, place: open.place, line: 0, base: String::new(), by: String::new(), born_of: String::new() };
                thought.push((1.0, draft));
            }
        }
        for line in self.deck.lines.iter().filter(|line| line.why == open.why && line.dry == open.dry && line.good == good) {
            if let Some(target) = self.resolve(line.verb, line.to, line.gift, open) {
                let draft = Draft {
                    why: open.why, dry: open.dry, good, verb: line.verb, to: line.to, target, strength: line.strength, twist: line.twist, place: open.place,
                    line: line.id, base: line.base.clone(), by: line.by.clone(), born_of: line.born_of.clone(),
                };
                thought.push((1.0 + line.fit.clamp(0.0, 4.0), draft));
            }
        }
        for _ in 0..4 {
            let alive: Vec<&Dealt> = self.deck.cards.iter().filter(|card| card.deed.expires_at > time).collect();
            thought.retain(|(_, draft)| {
                !alive.iter().any(|card| {
                    let deed = &card.deed;
                    let about = deed.good == good && deed.verb == draft.verb && open.same(deed.why, card.kind, card.gift, deed.dry);
                    about || (deed.verb, deed.target, deed.twist, deed.good) == (draft.verb, draft.target, draft.twist, good)
                })
            });
            let whole: f32 = thought.iter().map(|(weight, _)| weight).sum();
            if thought.is_empty() {
                return false;
            }
            let mut mark = island_core::rng::unit(self.throw()) * whole;
            let at = thought.iter().position(|(weight, _)| {
                mark -= weight;
                mark < 0.0
            });
            let (_, mut draft) = thought.swap_remove(at.unwrap_or(thought.len() - 1));
            // Now and then a card is born a mutant itself.
            let may = twists(draft.verb, draft.target, good);
            if draft.line == 0 && !may.is_empty() && self.throw().is_multiple_of(TWISTED) {
                draft.twist = may[(self.throw() % may.len() as u64) as usize];
            }
            let reason = words::reason(open, good);
            let lives = if open.why.crisis() { 240.0 } else { 180.0 };
            if self.make_card(&draft, open, None, reason, lives) {
                return true;
            }
        }
        false
    }

    /// The card for a feat or for two powers that met.
    fn deal_owed(&mut self, owed: Owed) -> bool {
        let gift = |gift: Gift| self.resolve(Verb::Awaken, To::Grazer, gift, &self.nothing());
        let sickest = || Kind::ALL.into_iter().max_by_key(|kind| self.scratch.seen.iter().filter(|seen| seen.kind == *kind && seen.sick).count()).unwrap_or(Kind::Deer);
        let (verb, target, strength, twist) = match owed.due {
            Due::Steam => (Verb::Shelter, Some(Target::All), 1, Twist::None),
            Due::CleanCold => (Verb::Heal, Some(Target::Kind(sickest())), 3, Twist::Hardening),
            Due::StarSpores => (Verb::Awaken, gift(Gift::Fanged), 3, Twist::Spores),
            Due::Ark => (Verb::Come, Some(Target::Breed(self.rarest(), Gift::Healer)), 3, Twist::None),
            Due::Dawn => (Verb::Shelter, Some(Target::All), 3, Twist::Healing),
            Due::Winter => (Verb::Sky, Some(Target::Sky(Force::Frost)), 3, Twist::Darkness),
            Due::Star => (Verb::Strike, Some(Target::Kind(owed.kind)), 3, Twist::Starfall),
        };
        let Some(target) = target else { return false };
        let why = if owed.due.legend() { Why::Feat } else { Why::Combo };
        let open = Open { place: self.animals.first().map_or(Vec2::ZERO, |a| a.at), ..self.nothing() };
        let draft = Draft { why, dry: false, good: owed.due.good(), verb, to: To::Subject, target, strength, twist, place: open.place, line: 0, base: String::new(), by: String::new(), born_of: String::new() };
        let reason = words::due_reason(owed.due, owed.kind, owed.gift, self.deck.ends);
        self.make_card(&draft, &open, Some(owed.due), reason, if owed.due.legend() { 600.0 } else { 120.0 })
    }

    /// Nothing the matter: what a reason is made from, and what a quiet card is about.
    fn nothing(&self) -> Open {
        Open { why: Why::Calm, kind: Kind::Deer, gift: Gift::Plain, dry: false, place: Vec2::ZERO, number: 0, of: 0, alone: false, severe: false, since: self.time, dealt: [f64::MIN; 2] }
    }

    /// Makes a card of a draft and lays it on the table, if it can be done now.
    fn make_card(&mut self, draft: &Draft, open: &Open, due: Option<Due>, reason: String, lives: f64) -> bool {
        let Some(does) = measure_for(draft.why, draft.verb, draft.target, draft.good, draft.strength) else { return false };
        let mut deed = Deed {
            id: String::new(),
            world: self.number,
            good: draft.good,
            verb: draft.verb,
            target: draft.target,
            strength: draft.strength,
            twist: draft.twist,
            many: if draft.verb == Verb::Plague { self.sickens(draft.target, draft.strength) as u16 } else { does.many },
            seconds: does.seconds,
            reach: does.reach,
            place: draft.place,
            name: String::new(),
            reason,
            effect: String::new(),
            price: due.map_or_else(|| deed::price(draft.verb, draft.target, draft.good, draft.strength, draft.twist, draft.why), Due::price),
            rarity: deed::rarity(draft.why, draft.strength, draft.twist),
            why: draft.why,
            dry: draft.dry,
            to: draft.to,
            made_at: self.time,
            expires_at: self.time + lives,
            line: draft.line,
            born_of: draft.born_of.clone(),
            by: draft.by.clone(),
        };
        let Ok(aim) = self.fits(&deed) else { return false };
        // Its words say how many would fall sick now, and not how many of a herd that has had it lately.
        if deed.verb == Verb::Plague {
            deed.many = aim.ids.len() as u16;
        }
        deed.id = loop {
            let id = format!("deed-{:08x}", self.throw() as u32);
            if self.deck.find(&id).is_none() {
                break id;
            }
        };
        deed.name = match due {
            Some(due) => words::due_name(due).to_owned(),
            None => {
                let start = self.throw();
                let taken = |name: &str| self.deck.cards.iter().any(|card| card.deed.expires_at > self.time && card.deed.name == name) || self.deck.last_names.iter().any(|last| last == name);
                words::name(&deed, &draft.base, start, taken)
            }
        };
        deed.effect = words::effect(&deed);
        let deck = &mut self.deck;
        deck.last_names.push(deed.name.clone());
        if deck.last_names.len() > 12 {
            deck.last_names.remove(0);
        }
        deck.fared.minted += 1;
        if (deed.why.crisis() || deed.rarity >= 2) && self.time >= deck.news_at {
            deck.news_at = self.time + NEWS_APART;
            self.events.push(Event::Dealt { name: deed.name.clone(), reason: deed.reason.clone(), good: deed.good });
        }
        deck.cards.push(Dealt { deed, kind: open.kind, gift: open.gift, eyes_from: deck.eyes, sold: 0, misfit: false });
        true
    }

    /// Notes what a power or a deed was made of; with one of another sort shortly before it, a card is owed.
    pub(crate) fn stir(&mut self, element: Option<Element>) {
        let (time, deck) = (self.time, &mut self.deck);
        let Some(element) = element else { return };
        for (other, at) in deck.recent.clone() {
            let Some(due) = Due::of(other, element).filter(|_| time - at <= MEET) else { continue };
            if deck.met.iter().any(|(met, at)| *met == due && time - at < MEET_AGAIN) {
                continue;
            }
            deck.met.retain(|(met, _)| *met != due);
            deck.met.push((due, time));
            deck.owe(due, Kind::Deer, Gift::Plain, time);
        }
        deck.recent.push((element, time));
        if deck.recent.len() > 4 {
            deck.recent.remove(0);
        }
    }

    /// A viewer's purchase: the card leaves the table, what it was becomes a line or stands higher as one, and it
    /// bears one child. Done together with the deed itself, so that both are in the same save as the order.
    pub(crate) fn bought(&mut self, deed: &Deed, by: &str) {
        if by == NATURE || by == VOTE {
            return;
        }
        let time = self.time;
        self.deck.fared.bought += 1;
        if let Some(card) = self.deck.cards.iter_mut().find(|card| card.deed.id == deed.id) {
            card.sold += 1;
            card.deed.expires_at = card.deed.expires_at.min(time);
        }
        if matches!(deed.why, Why::Combo | Why::Feat) {
            self.deck.spent.retain(|(_, at)| time - at < SPENT);
            self.deck.spent.push((deed.id.clone(), time));
            return;
        }
        let by: String = by.chars().take(BY_AT_MOST).collect();
        let gift = if deed.verb == Verb::Awaken { deed.target.gift() } else { Gift::Plain };
        let parent = Line {
            id: 0, why: deed.why, dry: deed.dry, good: deed.good, verb: deed.verb, to: deed.to, gift, strength: deed.strength, twist: deed.twist,
            fit: SOLD, base: words::base(&deed.name).to_owned(), by: deed.by.clone(), born_of: deed.born_of.clone(),
        };
        let parent_id = self.raise_line(parent.clone(), SOLD).0;
        let child_id = self.bear(parent, deed, by);
        // The least fit makes room, the oldest of equals; never the two just raised.
        while self.deck.lines.len() > LINES {
            let others = self.deck.lines.iter().enumerate().filter(|(_, line)| line.id != parent_id && Some(line.id) != child_id);
            let Some((at, _)) = others.min_by(|(_, a), (_, b)| a.fit.total_cmp(&b.fit).then(a.id.cmp(&b.id))) else { break };
            self.deck.lines.remove(at);
            self.deck.fared.died += 1;
        }
    }

    /// The child of a card bought: stronger by a step, or with another twist. None for a card that is as strong as
    /// they come and takes no twist.
    fn bear(&mut self, parent: Line, deed: &Deed, by: String) -> Option<u32> {
        let may: Vec<Twist> = twists(deed.verb, deed.target, deed.good).iter().copied().filter(|twist| *twist != deed.twist).collect();
        let stronger = deed.strength < 3 && (may.is_empty() || island_core::rng::unit(self.throw()) < 0.55);
        let mut child = Line { fit: 1.0, by: by.clone(), born_of: deed.id.clone(), ..parent };
        if stronger {
            child.strength += 1;
        } else if may.is_empty() {
            return None;
        } else {
            child.twist = may[(self.throw() % may.len() as u64) as usize];
        }
        let named = Deed { strength: child.strength, twist: child.twist, ..deed.clone() };
        let name = words::name(&named, &child.base, 0, |_| false);
        let (id, new) = self.raise_line(child, 1.0);
        if new {
            self.deck.fared.bred += 1;
            self.events.push(Event::Bred { name, by });
        }
        Some(id)
    }

    /// A line as it is, or raised by so much where one like it lives; its number, and whether it is new.
    fn raise_line(&mut self, line: Line, by: f32) -> (u32, bool) {
        if let Some(known) = self.deck.lines.iter_mut().find(|known| known.like(&line)) {
            known.fit = (known.fit + by).min(FITTEST);
            return (known.id, false);
        }
        self.deck.next_line += 1;
        let id = self.deck.next_line;
        self.deck.lines.push(Line { id, ..line });
        (id, true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::deed::tests::{deed, run};
    use crate::{Power, SEASON, YEAR};

    /// Deals so many times with the world standing still but for its clock.
    fn deals(world: &mut World, times: usize) {
        for _ in 0..times {
            world.time += DEAL_SECONDS;
            world.deck.calm(world.time);
            world.deal();
        }
    }

    fn table(world: &World, good: bool) -> Vec<Deed> {
        world.deck.on_table(good, world.time).map(|card| card.deed.clone()).collect()
    }

    fn whys(world: &World) -> Vec<(Why, Kind)> {
        world.deck.open.iter().map(|open| (open.why, open.kind)).collect()
    }

    /// Keeps so many of a kind, breeders first.
    fn keep(world: &mut World, kind: Kind, many: usize) {
        let mut seen = 0;
        let kept: Vec<u32> = world.kept().into_iter().collect();
        world.animals.sort_by_key(|a| (!kept.contains(&a.id), a.id));
        world.animals.retain(|a| {
            seen += usize::from(a.kind == kind);
            a.kind != kind || seen <= many
        });
        world.look();
    }

    /// A world with nothing the matter with it: every kind at two thirds of its room, in spring.
    fn well(seed: u64) -> World {
        let mut world = World::new(seed, 1);
        for kind in Kind::ALL {
            let wanted = (world.room(kind) * 0.66).ceil().max(6.0) as usize;
            let has = world.count(kind) as usize;
            if has < wanted {
                world.settle(kind, wanted - has, None);
                world.look();
            } else {
                keep(&mut world, kind, wanted);
            }
        }
        world.events.clear();
        world
    }

    #[test]
    fn a_kind_on_the_edge_brings_rescues_and_mended_takes_them_away() {
        let mut world = well(4);
        deals(&mut world, 3);
        assert!(whys(&world).is_empty(), "{:?}", whys(&world));
        assert_eq!((table(&world, true).len(), table(&world, false).len()), (QUIET, QUIET), "a quiet table has two a side");
        let whole = world.animals.clone();
        world.deck.news_at = 0.0;
        keep(&mut world, Kind::Hare, 3);
        deals(&mut world, 2);
        let cards = table(&world, true);
        let rescue = cards.iter().find(|deed| deed.why == Why::Edge).expect("a rescue within ten seconds");
        assert!(rescue.reason.starts_with("Зайцев осталось 3") && rescue.expires_at - rescue.made_at > 200.0, "{rescue:?}");
        assert!(world.events.iter().any(|event| matches!(event, Event::Dealt { good: true, .. })));
        assert!(table(&world, false).iter().all(|deed| deed.why != Why::Edge), "the dying are not kicked");
        // Back to its number: the card goes, and not at once.
        world.animals = whole;
        world.look();
        deals(&mut world, 1);
        assert!(whys(&world).is_empty(), "{:?}", whys(&world));
        assert!(table(&world, true).iter().any(|deed| deed.id == rescue.id), "it stays a little for whoever looks at it");
        deals(&mut world, 5);
        assert!(table(&world, true).iter().all(|deed| deed.why != Why::Edge));
        assert!(world.deck.find(&rescue.id).is_some(), "and is found a while longer");
        deals(&mut world, 7);
        assert!(world.deck.find(&rescue.id).is_none());
        // A kind that is gone is brought back, and by nothing else.
        world.animals.retain(|a| a.kind != Kind::Hare);
        world.look();
        deals(&mut world, 6);
        let edge: Vec<Deed> = table(&world, true).into_iter().filter(|deed| deed.why == Why::Edge).collect();
        assert!(!edge.is_empty() && edge.iter().all(|deed| deed.verb == Verb::Come), "{edge:?}");
    }

    #[test]
    fn each_matter_opens_at_its_mark_and_closes_at_a_softer_one() {
        let mut world = well(4);
        let opened = |world: &mut World, why: Why| {
            deals(world, 1);
            whys(world).iter().any(|(is, _)| *is == why)
        };
        let burn = |world: &mut World, many: i32| world.fires = (0..many).map(|n| ((n, 0), 9.0)).collect();
        for (cells, open) in [(11, false), (12, true), (5, true), (3, false), (11, false)] {
            burn(&mut world, cells);
            assert_eq!(opened(&mut world, Why::Blaze), open, "{cells} cells");
        }
        world.fires.clear();
        let deer = world.count(Kind::Deer) as usize;
        let sicken = |world: &mut World, part: f32| {
            let (many, until) = ((deer as f32 * part).ceil() as usize, world.time + 99.0);
            for (n, a) in world.animals.iter_mut().filter(|a| a.kind == Kind::Deer).enumerate() {
                a.sick_until = if n < many { until } else { 0.0 };
            }
        };
        assert!(deer >= 40, "{deer}");
        for (part, open) in [(0.09, false), (0.14, true), (0.08, true), (0.03, false)] {
            sicken(&mut world, part);
            assert_eq!(opened(&mut world, Why::Plague), open, "{part} sick");
        }
        let starve = |world: &mut World, part: f32| {
            let many = (world.animals.len() as f32 * part) as usize;
            for (n, a) in world.animals.iter_mut().enumerate() {
                a.hunger = if n < many { 90.0 } else { 10.0 };
            }
        };
        for (part, open) in [(0.12, false), (0.2, true), (0.1, true), (0.05, false)] {
            starve(&mut world, part);
            assert_eq!(opened(&mut world, Why::Want), open, "{part} hungry");
        }
        // Grass that is tall enough to burn, in a summer with no rain.
        world.time = f64::from(SEASON) * 1.2;
        for (sward, open) in [(0.6, false), (0.8, true), (0.66, true), (0.5, false)] {
            world.grass.values_mut().flatten().for_each(|cell| *cell = sward);
            assert_eq!(opened(&mut world, Why::Tinder), open, "{sward} tall");
        }
        world.grass.values_mut().flatten().for_each(|cell| *cell = 0.8);
        assert!(opened(&mut world, Why::Tinder));
        world.sky.bring(Force::Rain, world.time + 40.0);
        assert!(!opened(&mut world, Why::Tinder), "not in the rain");
        world.sky.forces.clear();
        world.time = 20.0;
        // A golden age a minute old, a breed of three, a crowd.
        world.stage = Stage::Golden;
        deals(&mut world, 11);
        assert!(!whys(&world).iter().any(|(why, _)| *why == Why::Golden));
        assert!(opened(&mut world, Why::Golden));
        world.stage = Stage::Calm;
        assert!(!opened(&mut world, Why::Golden));
        world.animals.iter_mut().filter(|a| a.kind == Kind::Grouse).take(3).for_each(|a| a.genes.gift = Gift::Rime);
        world.look();
        assert!(opened(&mut world, Why::Breed) && whys(&world).contains(&(Why::Breed, Kind::Grouse)));
        world.settle(Kind::Fox, world.room(Kind::Fox) as usize, None);
        world.look();
        assert!(opened(&mut world, Why::Crowd) && whys(&world).contains(&(Why::Crowd, Kind::Fox)));
    }

    #[test]
    fn a_table_is_two_to_six_cards_a_side_and_no_card_changes_while_it_lives() {
        for seed in [1, 2, 3] {
            let mut world = World::new(seed, 1);
            let mut known: std::collections::BTreeMap<String, Deed> = std::collections::BTreeMap::new();
            let mut most = 0;
            for second in 0..(YEAR * 1.5) as u32 {
                run(&mut world, 1.0);
                for good in [true, false] {
                    let cards = table(&world, good);
                    most = most.max(cards.len());
                    assert!(cards.len() <= SIDE, "{}", cards.len());
                    assert!(cards.iter().filter(|deed| deed.why == Why::Feat).count() <= 1);
                    for open in &world.deck.open {
                        let about = world.deck.on_table(good, world.time).filter(|card| open.same(card.deed.why, card.kind, card.gift, card.deed.dry)).count();
                        assert!(about <= OF_A_REASON);
                    }
                    if second % 40 == 39 && !world.ended {
                        assert!(!cards.is_empty(), "no card on a side at {second} s");
                    }
                }
                for card in &world.deck.cards {
                    let was = known.entry(card.deed.id.clone()).or_insert_with(|| card.deed.clone());
                    assert_eq!(Deed { expires_at: was.expires_at, ..card.deed.clone() }, *was);
                    assert!(card.deed.expires_at <= was.expires_at);
                }
            }
            assert!(known.len() > 20 && most > QUIET, "seed {seed}: {} cards, {most} at most", known.len());
        }
    }

    /// The world in the several states a card may be shown in.
    fn states(seed: u64) -> Vec<(&'static str, World)> {
        let calm = {
            let mut world = World::new(seed, 1);
            run(&mut world, 150.0);
            world.events.clear();
            world
        };
        let changed = |change: &dyn Fn(&mut World)| {
            let mut world = calm.clone();
            change(&mut world);
            world.look();
            world
        };
        vec![
            ("on fire", changed(&|world| (0..40).for_each(|n| { let at = world.animals[n * 3 % world.animals.len()].at; world.ignite(at); }))),
            ("sick", changed(&|world| { let until = world.time + 55.0; world.animals.iter_mut().filter(|a| a.id % 3 != 0).for_each(|a| a.sick_until = until); })),
            ("two left", changed(&|world| keep(world, Kind::Grouse, 2))),
            ("one gone", changed(&|world| world.animals.retain(|a| a.kind != Kind::Wolf))),
            ("golden", changed(&|world| { world.stage = Stage::Golden; world.mood = 100.0; world.deck.golden_for = 90.0; })),
            ("hell", changed(&|world| { world.stage = Stage::Hell; world.mood = 5.0; world.storm_until = world.time + 100.0; })),
            ("a pocket", changed(&|world| Kind::ALL.into_iter().for_each(|kind| keep(world, kind, 4)))),
            ("a breed", changed(&|world| world.animals.iter_mut().filter(|a| a.kind == Kind::Deer).take(9).for_each(|a| a.genes.gift = Gift::Fanged))),
            ("calm", calm.clone()),
        ]
    }

    #[test]
    fn every_card_shown_can_be_done_and_none_ends_a_world_or_a_kind() {
        for seed in 1..=4 {
            for (state, mut world) in states(seed) {
                let mut tried = BTreeSet::new();
                for _ in 0..3 {
                    run(&mut world, 10.0);
                    let shown: Vec<Deed> = world.offers().cloned().collect();
                    for deed in shown {
                        if !tried.insert(deed.id.clone()) {
                            continue;
                        }
                        assert!(world.fits(&deed).is_ok());
                        let mut after = world.clone();
                        let before = after.counts();
                        assert_eq!(after.enact(&deed, "Вася"), Ok(()), "{state}: {deed:?}");
                        run(&mut after, 60.0);
                        assert!(!after.ended, "{state}: ended by {}", deed.name);
                        for kind in Kind::ALL {
                            // A pack may lie down in a summer's own fire at that very time: that is laid to no card.
                            let by_the_card = after.chronicle.graves().any(|grave| grave.kind == kind && grave.by.is_some());
                            assert!(before[kind.index()] < 8 || after.count(kind) > 0 || !by_the_card, "{state}: {kind:?} gone after {}: {before:?}", deed.name);
                        }
                    }
                }
                assert!(tried.len() >= 4, "{state}: {} cards", tried.len());
            }
        }
    }

    #[test]
    fn a_card_bought_bears_one_child_and_one_only_seen_dies_out() {
        let mut world = well(4);
        keep(&mut world, Kind::Hare, 6);
        deals(&mut world, 2);
        let card = world.offers().find(|deed| deed.why == Why::Edge && deed.good).cloned().expect("a rescue");
        world.enact(&card, "Маша с очень длинным именем для карты").expect("done");
        assert!(world.deck.on_table(true, world.time).all(|on| on.deed.id != card.id), "bought, it leaves");
        let [parent, child] = &world.deck.lines[..] else { panic!("{:?}", world.deck.lines) };
        assert_eq!((parent.verb, parent.strength, parent.twist, parent.fit), (card.verb, card.strength, card.twist, SOLD));
        assert_eq!((child.fit, child.born_of.as_str(), child.by.chars().count()), (1.0, card.id.as_str(), BY_AT_MOST));
        assert!((child.strength, child.twist) != (parent.strength, parent.twist) && child.verb == parent.verb);
        assert!(world.events.iter().any(|event| matches!(event, Event::Bred { .. })));
        let saved = World::load(&world.save()).expect("a save");
        assert_eq!(saved.deck.lines, world.deck.lines);
        // Seen by no one for ever so long, a line stays; seen for five viewers' minutes a card, it dies out.
        let child = child.id;
        let lay = |world: &mut World, eyes: usize| {
            let line = world.deck.lines.iter().find(|line| line.id == child).cloned();
            let deed = Deed { id: "deed-lies".to_owned(), line: child, expires_at: world.time, ..card.clone() };
            world.deck.cards = vec![Dealt { deed, kind: Kind::Hare, gift: Gift::Plain, eyes_from: world.deck.eyes, sold: 0, misfit: false }];
            world.deck.watched(eyes);
            world.time += GRACE + 1.0;
            world.clear_table();
            (line.map(|line| line.fit), world.deck.lines.iter().any(|line| line.id == child))
        };
        assert_eq!((lay(&mut world, 0), lay(&mut world, 299)), ((Some(1.0), true), (Some(1.0), true)));
        assert_eq!((lay(&mut world, 300), lay(&mut world, 300)), ((Some(1.0), true), (Some(0.0), false)));
        assert_eq!(world.deck.fared.died, 1);
        // Neither nature nor the vote breeds anything, and however many are bought the lines stay so many.
        let mut world = well(4);
        for by in [NATURE, VOTE] {
            world.enact(&card, by).expect("done");
            world.deck.moods.clear();
        }
        assert!(world.deck.lines.is_empty());
        let verbs = [(Verb::Litter, Target::Kind(Kind::Deer)), (Verb::Shelter, Target::Kind(Kind::Hare)), (Verb::Revolt, Target::Kind(Kind::Deer)), (Verb::Quench, Target::Place)];
        for n in 0..200_usize {
            let (verb, target) = verbs[n % 4];
            let why = [Why::Edge, Why::Blaze, Why::Plague, Why::Want, Why::Crowd, Why::Calm][n % 6];
            let strength = (n % 3) as u8 + 1;
            let bought = Deed { why, dry: n % 5 == 0, twist: if n % 7 == 0 { Twist::Scaring } else { Twist::None }, ..deed(&world, verb, target, true, strength) };
            world.bought(&bought, "Вася");
            assert!(world.deck.lines.len() <= LINES && world.deck.lines.iter().all(|line| line.fit <= FITTEST));
        }
        assert_eq!(world.deck.lines.len(), LINES);
    }

    #[test]
    fn a_line_comes_back_to_the_table_with_its_buyers_name() {
        let mut world = well(4);
        let card = Deed { why: Why::Edge, name: "Большой выводок".to_owned(), ..deed(&world, Verb::Litter, Target::Kind(Kind::Deer), true, 1) };
        world.enact(&card, "Маша").expect("done");
        // The child alone, and well liked, so that it is not long in coming.
        world.deck.lines.retain(|line| line.born_of == card.id);
        world.deck.lines.iter_mut().for_each(|line| line.fit = 4.0);
        keep(&mut world, Kind::Hare, 6);
        let mut came = Vec::new();
        for _ in 0..240 {
            deals(&mut world, 1);
            came.extend(table(&world, true).into_iter().filter(|deed| deed.line != 0));
        }
        let child = came.iter().find(|deed| deed.by == "Маша").expect("the child came to the table");
        assert!(child.born_of == card.id && child.target == Target::Kind(Kind::Hare), "bought for deer, it comes for hares: {child:?}");
        assert!(child.name == "Большой выводок II" || child.twist != Twist::None, "{}", child.name);
    }

    #[test]
    fn two_powers_that_meet_owe_a_card() {
        let mut world = well(4);
        let at = world.animals[0].at;
        world.cast(Power::Fire, None, "Петя", at).expect("a fire");
        assert!(world.deck.owed.is_empty());
        world.time += MEET + 1.0;
        world.cast(Power::Rain, None, "Маша", at).expect("rain");
        assert!(world.deck.owed.is_empty(), "too late to meet");
        world.time += 5.0;
        world.sky.forces.clear();
        world.enact(&deed(&world, Verb::Burn, Target::Place, false, 1), "Петя").expect("a fire");
        assert_eq!(world.deck.owed.iter().map(|owed| owed.due).collect::<Vec<_>>(), [Due::Steam]);
        world.cast(Power::Rain, None, "Маша", at).expect("rain");
        assert_eq!(world.deck.owed.len(), 1, "once in four minutes");
        deals(&mut world, 1);
        let steam = table(&world, true).into_iter().find(|deed| deed.why == Why::Combo).expect("the card");
        assert_eq!((steam.name.as_str(), steam.price, steam.rarity, steam.target, steam.seconds), ("Паровой туман", 50, 2, Target::All, 45.0));
        assert!(world.deck.owed.is_empty());
        world.enact(&steam, "Маша").expect("done");
        assert_eq!(world.deck.lines.iter().filter(|line| line.verb == Verb::Shelter).count(), 0, "it breeds nothing");
        // A star in living grass wakes fangs, and a frost that meets a plague heals.
        for (first, second, name) in [(Power::Meteor, Power::Bloom, "Звёздные споры"), (Power::Plague, Power::Frost, "Чистый холод")] {
            let mut world = well(5);
            let far = world.animals[0].at + Vec2::new(200.0, 0.0);
            world.cast(first, Some(Kind::Deer), "Петя", far).expect("the first");
            run(&mut world, 1.0);
            world.cast(second, None, "Маша", far).expect("the second");
            deals(&mut world, 2);
            assert!(world.deck.cards.iter().any(|card| card.deed.name == name && card.deed.rarity == 2), "{name}: {:?}", world.deck.owed);
        }
    }

    #[test]
    fn a_legend_is_owed_for_its_feat_and_for_nothing_less() {
        let owed = |world: &World| world.deck.owed.iter().map(|owed| owed.due).chain(world.deck.cards.iter().filter(|card| card.deed.why == Why::Feat).map(|card| match card.deed.name.as_str() {
            "Ковчег предков" => Due::Ark,
            "Рассвет" => Due::Dawn,
            "Тёмная зима" => Due::Winter,
            _ => Due::Star,
        })).collect::<Vec<_>>();
        // Ten golden minutes by themselves are nothing; under three blows they are.
        let mut world = well(4);
        world.stage = Stage::Golden;
        deals(&mut world, 122);
        assert!(owed(&world).is_empty(), "{:?}", owed(&world));
        for _ in 0..2 {
            world.done(false, "Петя");
        }
        world.done(false, NATURE);
        deals(&mut world, 1);
        assert!(owed(&world).is_empty(), "two blows and one of nature's");
        world.done(false, "Петя");
        deals(&mut world, 1);
        assert_eq!(owed(&world), [Due::Ark]);
        let ark = table(&world, true).into_iter().find(|deed| deed.rarity == 3).expect("the ark");
        assert_eq!((ark.many, ark.price, ark.target.gift(), ark.good), (6, 400, Gift::Healer, true));
        deals(&mut world, 5);
        assert_eq!(owed(&world), [Due::Ark], "one feat, one card");
        // Out of hell into gold.
        let mut world = well(4);
        for (stage, dawn) in [(Stage::Golden, false), (Stage::Hell, false), (Stage::Calm, false), (Stage::Golden, true)] {
            world.stage = stage;
            deals(&mut world, 1);
            assert_eq!(owed(&world).contains(&Due::Dawn), dawn, "{stage:?}");
        }
        // A breed seen from the sky, once.
        let mut world = well(4);
        world.settle(Kind::Deer, 30, None);
        for (many, star) in [(19, false), (20, true)] {
            world.animals.iter_mut().filter(|a| a.kind == Kind::Deer).take(many).for_each(|a| a.genes.gift = Gift::Rime);
            world.look();
            deals(&mut world, 1);
            assert_eq!(owed(&world).contains(&Due::Star), star, "{many} carriers");
        }
        assert!(world.events.contains(&Event::Risen { kind: Kind::Deer, gift: Gift::Rime }));
        world.deck.cards.clear();
        world.deck.owed.clear();
        deals(&mut world, 3);
        assert!(!owed(&world).contains(&Due::Star));
        world.animals.iter_mut().for_each(|a| a.genes.gift = Gift::Plain);
        world.look();
        deals(&mut world, 1);
        assert!(world.events.contains(&Event::Faded { kind: Kind::Deer, gift: Gift::Rime }));
        // Every third end of a world.
        let mut deck = Deck::default();
        for end in 1..=6 {
            deck = deck.outlived();
            assert_eq!(deck.owed.iter().any(|owed| owed.due == Due::Winter), end % 3 == 0, "end {end}");
        }
    }

    #[test]
    fn a_card_that_there_is_one_of_is_sold_once_and_no_invoice_outlives_its_card() {
        let mut world = well(4);
        world.settle(Kind::Deer, 30, None);
        world.look();
        let gift = Gift::Rime;
        world.deck.owe(Due::Star, Kind::Deer, gift, world.time);
        deals(&mut world, 1);
        let star = table(&world, false).into_iter().find(|deed| deed.why == Why::Feat).expect("a star");
        assert_eq!((star.price, star.twist, star.reach), (400, Twist::Starfall, 360.0));
        assert_eq!(world.payable(&star), Ok(()));
        world.enact(&star, "Петя").expect("done");
        // Whoever else holds an invoice for it: not let through, and given back if let through before.
        assert_eq!((world.payable(&star), world.enact(&star, "Вася")), (Err(Refused::Gone), Err(Refused::Gone)));
        let loaded = World::load(&world.save()).expect("a save");
        assert_eq!(loaded.payable(&star), Err(Refused::Gone), "nor after a restart");
        // An ordinary card may be paid for by several, and for a while after its time; then no more.
        let mut world = well(4);
        let bloom = deed(&world, Verb::Sky, Target::Sky(Force::Bloom), true, 1);
        world.time = bloom.expires_at + PAYING - 1.0;
        assert_eq!(world.payable(&bloom), Ok(()));
        world.time += 2.0;
        assert_eq!((world.payable(&bloom), world.fits(&bloom).is_ok()), (Err(Refused::Gone), true), "paid in time, it is still carried out");
        // A rescue is not to be had at a rescue's price once the kind is well and the card has gone.
        let mut world = well(4);
        let whole = world.animals.clone();
        keep(&mut world, Kind::Hare, 6);
        deals(&mut world, 1);
        let rescue = Deed { why: Why::Edge, ..deed(&world, Verb::Come, Target::Kind(Kind::Hare), true, 1) };
        assert_eq!(world.payable(&rescue), Ok(()));
        world.animals = whole;
        world.look();
        deals(&mut world, 1);
        assert_eq!((world.payable(&rescue), world.fits(&rescue).is_ok()), (Err(Refused::Gone), true));
    }

    #[test]
    fn no_shelter_is_dealt_to_a_hunter_and_no_legend_is_had_as_a_common_card() {
        let world = well(4);
        let whys = [Why::Edge, Why::Blaze, Why::Plague, Why::Want, Why::Breed, Why::Golden, Why::Tinder, Why::Crowd, Why::Calm];
        for why in whys {
            for kind in Kind::ALL {
                for gift in [Gift::Plain].into_iter().chain(Gift::ALL.into_iter().filter(|gift| gift.is_for(kind))) {
                    let open = Open { why, kind, gift, number: 5, ..world.nothing() };
                    for good in [true, false] {
                        for (verb, to, given) in world.recipes(&open, good) {
                            let Some(target) = world.resolve(verb, to, given, &open) else { continue };
                            assert!(verb != Verb::Shelter || target.kind().is_some_and(|kind| kind.life().prey.is_empty()), "{why:?}: a shelter for {target:?}");
                            // An ark's: newcomers with a gift.
                            assert!(verb != Verb::Come || matches!(target, Target::Kind(_)), "{why:?}: {target:?}");
                        }
                    }
                }
            }
        }
        for (verb, target, good, twist) in [
            (Verb::Shelter, Target::All, true, Twist::Healing),
            (Verb::Sky, Target::Sky(Force::Frost), false, Twist::Darkness),
            (Verb::Strike, Target::Kind(Kind::Deer), false, Twist::Starfall),
        ] {
            assert!(!twists(verb, target, good).contains(&twist), "{verb:?} {twist:?}");
        }
        // And on a table: wolves at the edge, and sick foxes.
        let mut world = well(4);
        keep(&mut world, Kind::Wolf, 3);
        let until = world.time + 9000.0;
        world.animals.iter_mut().filter(|a| a.kind == Kind::Fox).for_each(|a| a.sick_until = until);
        let mut seen = 0;
        for _ in 0..200 {
            deals(&mut world, 1);
            for deed in table(&world, true).iter().filter(|deed| matches!(deed.why, Why::Edge | Why::Plague)) {
                seen += 1;
                assert!(deed.verb != Verb::Shelter, "{deed:?}");
            }
        }
        assert!(seen > 0);
    }

    #[test]
    fn a_deck_outlives_its_world_and_its_cards_do_not() {
        let mut world = World::new(6, 1);
        run(&mut world, 60.0);
        let card = world.offers().next().cloned().expect("a card");
        world.enact(&card, "Вася").expect("done");
        let (lines, throws) = (world.deck.lines.clone(), world.deck.throws);
        assert!(!lines.is_empty());
        let mut next = World::new(7, 2);
        next.deck = std::mem::take(&mut world.deck).outlived();
        assert_eq!((&next.deck.lines, next.deck.throws, next.deck.ends), (&lines, throws, 1));
        assert!(next.deck.cards.is_empty() && next.deck.moods.is_empty() && next.deck.open.is_empty() && next.deck.find(&card.id).is_none());
        assert_eq!(next.fits(&card), Err(crate::power::Refused::Ended), "a card of a dead world is worth nothing in the next");
        run(&mut next, 20.0);
        assert!(next.offers().count() >= 2);
    }

    #[test]
    fn a_world_saved_and_loaded_deals_the_same_cards() {
        let mut world = World::new(8, 1);
        run(&mut world, 90.0);
        let card = world.offers().next().cloned().expect("a card");
        world.enact(&card, "Вася").expect("done");
        let mut loaded = World::load(&world.save()).expect("a save");
        for world in [&mut world, &mut loaded] {
            run(world, 120.0);
        }
        assert_eq!(world.deck.cards, loaded.deck.cards);
        assert_eq!(world.save(), loaded.save());
        assert!(rmp_serde::to_vec_named(&world.deck).expect("a deck").len() < 27_000);
    }
}
