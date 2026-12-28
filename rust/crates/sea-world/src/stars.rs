//! The sky all players share: a hundred and fifty stars, each with a nature of its own that never changes, and what
//! lives on them. A spore brings a body told in five numbers. On its star some two dozen such beings live and die by
//! generations: whoever is fitter for the star leaves more young, the young take after their parents with small
//! mistakes, and there is room for only so many. Nothing says who should win; a line that does not fit dies out, and
//! two lines on one star press each other by the same rule.
//!
//! A generation is one roll of dice whose seed is the star's and the generation's number, so it comes out the same
//! whether it is looked at each minute or once a day.

use crate::body::{Edit, Genes, Kind, MOST, build};
use crate::sea::SECOND;
use crate::space::Luck;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const STARS: u8 = 150;
/// Steps from one generation to the next.
pub const AGE: u32 = 45 * SECOND;
/// How many a star has room for, how many a spore brings, and how many lines may be on one star.
pub const ROOM: usize = 24;
pub const BRINGS: usize = 12;
pub const LINES: usize = 4;
/// Generations looked into at once: whoever was away for longer finds what so many have made.
const DEEP: u32 = 400;
/// The young of one that fits its star wholly.
const YOUNG: f32 = 2.4;
/// How far from a star's nature is how bad, and how far a child is from its parent, both in 256ths.
const WIDE: f32 = 42.0;
const SLIP: f32 = 9.0;
/// Rooted is a line of so many after so many generations; a mutant is sent home then, and after so many more.
const ROOTED: (usize, u32) = (8, 6);
const SENDS: u32 = 60;

/// Heat, light, water, weight and poison, from 0 to 255: of a star what it is like, of a being what it is made for.
pub type Five = [u8; 5];

/// What a star is like. It is worked out of its number and kept nowhere.
#[derive(Debug, Clone, PartialEq)]
pub struct Star {
    pub name: String,
    pub at: [f32; 3],
    pub is: Five,
}

const FIRST: [&str; 15] = ["Ал", "Бе", "Ве", "Го", "Да", "Иль", "Ко", "Ла", "Ми", "Но", "Ора", "Се", "Та", "Ур", "Эл"];
const THEN: [&str; 10] = ["ра", "ми", "до", "вен", "ста", "ло", "ни", "тар", "ку", "зе"];
const LAST: [&str; 6] = ["", "н", "", "ль", "с", ""];

#[must_use]
pub fn star(n: u8) -> Star {
    let n = usize::from(n % STARS);
    let mut luck = Luck(9000 + n as u64);
    // The near ones are milder: whoever has only begun has somewhere to go.
    let part = (n as f32 + 0.5) / f32::from(STARS);
    let (out, a) = (5.0 + 19.0 * part.sqrt(), n as f32 * 2.399_963);
    let is = std::array::from_fn(|_| (128.0 + luck.between(-1.0, 1.0) * (62.0 + 62.0 * part)) as u8);
    Star { name: format!("{}{}{}", FIRST[n % 15], THEN[n / 15], LAST[n * 7 % 6]), at: [a.cos() * out, luck.between(-4.0, 4.0), a.sin() * out], is }
}

/// How well one made for `has` lives where it is as `is`: 1 wholly, 0 not at all.
#[must_use]
pub fn fit(has: Five, is: Five) -> f32 {
    let off = has.iter().zip(is).map(|(a, b)| (f32::from(*a) - f32::from(b)).powi(2)).sum::<f32>() / 5.0;
    (-off / (2.0 * WIDE * WIDE)).exp()
}

/// What each of the five is grown from: the organ for much of it, and for little.
const ORGANS: [(Kind, Kind); 5] = [(Kind::Shell, Kind::Belly), (Kind::Fin, Kind::Light), (Kind::Tail, Kind::Grip), (Kind::Spike, Kind::Gas), (Kind::Gland, Kind::Bud)];
const CALLED: [(&str, &str); 5] = [("панцирь от жара", "живот с жиром"), ("плавник ловить свет", "фонарь для темноты"), ("хвост", "присоска"), ("шип", "лёгкий пузырь"), ("железа с ядом", "почка")];

/// The five numbers of a body: what grows on it says where it could live.
#[must_use]
pub fn numbers(genes: &Genes) -> Five {
    let cells = build(genes, MOST);
    let much = |kind: Kind| (cells.iter().filter(|c| c.kind == kind).count() as f32 / 4.0).min(1.0);
    ORGANS.map(|(more, less)| (128.0 + 90.0 * (much(more) - much(less))).clamp(0.0, 255.0) as u8)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Being {
    pub line: u8,
    pub has: Five,
}

/// One player's line on a star.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Line {
    pub who: i64,
    /// Its number among the beings of this star.
    pub id: u8,
    /// The generation it came with, as what, and in whose body.
    pub from: u32,
    pub was: Five,
    pub body: Genes,
    pub rooted: bool,
    /// When it took root, in steps, and the generation its last mutant was sent home by.
    pub since: u32,
    sent: u32,
}

/// A star somebody has come to.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Held {
    pub lines: Vec<Line>,
    pub all: Vec<Being>,
    pub age: u32,
    seed: u64,
    /// When the last generation was.
    at: u32,
    next: u8,
    /// Whose name it bears for all.
    pub named: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Flight {
    pub who: i64,
    pub star: u8,
    pub from: u32,
    pub till: u32,
    pub has: Five,
    pub body: Genes,
}

/// What came of the time that has passed.
#[derive(Debug, Clone)]
pub enum Fate {
    /// Landed, and had no room there: the star is full of others.
    Full(i64, u8),
    Landed(i64, u8),
    Rooted(i64, u8),
    Lost(i64, u8),
    /// A body sent home, and the organ the star has grown on it.
    Mutant(i64, u8, Box<Genes>, &'static str),
}

/// One generation of whoever lives where it is as `is`. With `choosing` off all leave as many young whatever they are:
/// for the tests, to see what is due to selection and what to chance.
pub fn generation(all: &mut Vec<Being>, is: Five, luck: &mut Luck, choosing: bool) {
    let mut young = Vec::with_capacity(ROOM * 2);
    for one in all.iter() {
        let hope = YOUNG * if choosing { fit(one.has, is) } else { 0.6 };
        let many = hope as usize + usize::from(luck.part() < hope.fract());
        for _ in 0..many {
            let has = one.has.map(|x| (f32::from(x) + (luck.part() + luck.part() + luck.part() - 1.5) * 2.0 * SLIP).round().clamp(0.0, 255.0) as u8);
            young.push(Being { line: one.line, has });
        }
    }
    // For the room there is, chance alone decides: who is fitter has more young in the draw.
    while young.len() > ROOM {
        young.swap_remove(luck.below(young.len()));
    }
    *all = young;
}

impl Held {
    #[must_use]
    pub fn count(&self, line: &Line) -> usize {
        self.all.iter().filter(|b| b.line == line.id).count()
    }

    /// What the beings of a line are on the average.
    #[must_use]
    pub fn mean(&self, line: &Line) -> Five {
        let many = self.count(line).max(1) as f32;
        std::array::from_fn(|n| (self.all.iter().filter(|b| b.line == line.id).map(|b| f32::from(b.has[n])).sum::<f32>() / many) as u8)
    }

    /// How much DNA a line gives its player in an hour.
    #[must_use]
    pub fn gives(&self, line: &Line) -> f32 {
        if line.rooted { 0.3 + 0.7 * self.count(line) as f32 / ROOM as f32 } else { 0.0 }
    }

    /// Lets the generations that are due pass.
    fn pass(&mut self, n: u8, tick: u32, fates: &mut Vec<Fate>) {
        let due = tick.saturating_sub(self.at) / AGE;
        self.at += due * AGE;
        let is = star(n).is;
        for _ in 0..due.min(DEEP) {
            if self.all.is_empty() {
                break;
            }
            self.age += 1;
            let mut luck = Luck(self.seed ^ u64::from(self.age).wrapping_mul(0x9e37_79b9));
            generation(&mut self.all, is, &mut luck, true);
            let counts: Vec<usize> = self.lines.iter().map(|l| self.count(l)).collect();
            let means: Vec<Five> = self.lines.iter().map(|l| self.mean(l)).collect();
            let now = self.age;
            for ((line, many), mean) in self.lines.iter_mut().zip(&counts).zip(means) {
                if *many == 0 {
                    fates.push(Fate::Lost(line.who, n));
                } else if !line.rooted && *many >= ROOTED.0 && now - line.from >= ROOTED.1 {
                    (line.rooted, line.since) = (true, tick.max(1));
                    fates.push(Fate::Rooted(line.who, n));
                }
                if *many > 0 && line.rooted && (line.sent == 0 || now - line.sent >= SENDS) {
                    line.sent = now;
                    let (genes, organ) = mutant(&line.body, line.was, mean, &mut luck);
                    fates.push(Fate::Mutant(line.who, n, Box::new(genes), organ));
                }
            }
            let mut counts = counts.into_iter();
            self.lines.retain(|_| counts.next().is_some_and(|many| many > 0));
        }
    }
}

/// The body of one sent home: the one that flew, with an organ for what the star has changed the most.
fn mutant(body: &Genes, was: Five, is: Five, luck: &mut Luck) -> (Genes, &'static str) {
    let far = |n: usize| i32::from(is[n]) - i32::from(was[n]);
    let mut order = [0, 1, 2, 3, 4];
    order.sort_by_key(|n| std::cmp::Reverse(far(*n).abs()));
    let mut to = body.clone();
    let organ = |n: usize| if far(n) >= 0 { (ORGANS[n].0, CALLED[n].0) } else { (ORGANS[n].1, CALLED[n].1) };
    for n in order.into_iter().take(2) {
        let kind = organ(n).0;
        // A body with no room gives up a part it has the most of.
        if to.parts.len() + 2 > crate::body::PARTS && to.parts.len() > 2 {
            to.parts.pop();
        }
        to.edit(Edit::Add(kind, kind.best()), luck);
    }
    // It wears the colour of its star: hot ones redden, cold ones turn blue.
    to.hue = (170 - i32::from(is[0]) * 2 / 3).rem_euclid(256) as u8;
    to.other = to.other.wrapping_add(30 + luck.below(60) as u8);
    (to, organ(order[0]).1)
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Sky {
    pub held: BTreeMap<u8, Held>,
    pub flights: Vec<Flight>,
    /// Another each time there is something new to see.
    #[serde(skip)]
    pub rev: u32,
}

/// How long a spore flies there, in steps: from two minutes to eight.
#[must_use]
pub fn flies(n: u8) -> u32 {
    let at = star(n).at;
    (100.0 + 15.0 * at[0].hypot(at[2])) as u32 * SECOND
}

impl Sky {
    /// A step: spores that have come land, and one star after another is looked at.
    pub fn step(&mut self, tick: u32) -> Vec<Fate> {
        let mut fates = Vec::new();
        if self.flights.iter().any(|f| f.till <= tick) {
            let (come, fly): (Vec<Flight>, Vec<Flight>) = std::mem::take(&mut self.flights).into_iter().partition(|f| f.till <= tick);
            self.flights = fly;
            for f in come {
                self.land(f, tick, &mut fates);
            }
        }
        let n = (tick % u32::from(STARS)) as u8;
        self.look(n, tick, &mut fates);
        if !fates.is_empty() || tick.is_multiple_of(10 * SECOND) {
            self.rev = self.rev.wrapping_add(1).max(1);
        }
        fates
    }

    /// Brings one star up to now.
    pub fn look(&mut self, n: u8, tick: u32, fates: &mut Vec<Fate>) {
        if let Some(held) = self.held.get_mut(&n) {
            held.pass(n, tick, fates);
            if held.lines.is_empty() && held.named == 0 {
                self.held.remove(&n);
            }
        }
    }

    fn land(&mut self, f: Flight, tick: u32, fates: &mut Vec<Fate>) {
        self.look(f.star, tick, fates);
        let held = self.held.entry(f.star).or_default();
        if held.all.is_empty() {
            (held.seed, held.at) = (u64::from(f.star) << 32 | u64::from(f.till), tick);
        }
        let old = held.lines.iter().find(|l| l.who == f.who).map(|l| l.id);
        if old.is_none() && held.lines.len() >= LINES {
            return fates.push(Fate::Full(f.who, f.star));
        }
        let id = old.unwrap_or_else(|| {
            held.next = held.next.wrapping_add(1);
            held.lines.push(Line { who: f.who, id: held.next, from: held.age, was: f.has, body: f.body, ..Line::default() });
            held.next
        });
        let mut luck = Luck(held.seed ^ 77 ^ u64::from(tick));
        for _ in 0..BRINGS {
            held.all.push(Being { line: id, has: f.has.map(|x| (f32::from(x) + luck.between(-1.5, 1.5) * SLIP).clamp(0.0, 255.0) as u8) });
        }
        fates.push(Fate::Landed(f.who, f.star));
    }

    /// The stars where a player's line has taken root, the oldest first.
    #[must_use]
    pub fn of(&self, who: i64) -> Vec<(u8, &Held, &Line)> {
        let mut all: Vec<_> = self.held.iter().filter_map(|(n, held)| held.lines.iter().find(|l| l.who == who && l.rooted).map(|line| (*n, held, line))).collect();
        all.sort_by_key(|(n, _, line)| (line.since, *n));
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn herd(has: Five) -> Vec<Being> {
        vec![Being { line: 1, has }; BRINGS]
    }
    fn mean(all: &[Being], is: Five) -> f32 {
        all.iter().map(|b| fit(b.has, is)).sum::<f32>() / all.len().max(1) as f32
    }
    const HOT: Five = [225, 150, 70, 128, 110];

    #[test]
    fn a_genome_fit_for_a_hot_star_lives_there_more_often_than_a_random_one() {
        let lives = |of: &dyn Fn(&mut Luck) -> Five| (0..400u64).filter(|seed| {
            let mut luck = Luck(*seed);
            let mut all = herd(of(&mut luck));
            (0..20).for_each(|_| generation(&mut all, HOT, &mut luck, true));
            !all.is_empty()
        }).count();
        let near = lives(&|luck| HOT.map(|x| (f32::from(x) + luck.between(-30.0, 30.0)).clamp(0.0, 255.0) as u8));
        let any = lives(&|luck| std::array::from_fn(|_| luck.below(256) as u8));
        println!("of 400: fit {near} live, random {any}");
        assert!(near > 380 && any < 200, "{near} {any}");
    }

    #[test]
    fn selection_makes_them_fitter_and_chance_alone_does_not() {
        let grows = |choosing: bool| {
            let (mut was, mut is, mut runs) = (0.0, 0.0, 0);
            for seed in 0..60 {
                let mut luck = Luck(seed);
                let mut all = herd(HOT.map(|x| x.saturating_sub(38)));
                let from = mean(&all, HOT);
                (0..40).for_each(|_| generation(&mut all, HOT, &mut luck, choosing));
                if !all.is_empty() {
                    (was, is, runs) = (was + from, is + mean(&all, HOT), runs + 1);
                }
            }
            assert!(runs > 20, "{runs}");
            (was / runs as f32, is / runs as f32)
        };
        let (with, without) = (grows(true), grows(false));
        println!("mean fitness after 40 generations: chosen {with:?}, not chosen {without:?}");
        assert!(with.1 > with.0 + 0.15 && without.1 < without.0 + 0.05, "{with:?} {without:?}");
    }

    #[test]
    fn a_star_comes_out_the_same_however_often_it_is_looked_at() {
        let run = |every: u32| {
            let mut sky = Sky::default();
            for (who, off) in [(1, 6), (2, 14)] {
                let has = star(3).is.map(|x| x.saturating_add(off));
                sky.flights.push(Flight { who, star: 3, till: 10, has, ..Flight::default() });
            }
            let mut fates = sky.step(10);
            for tick in (10 + every..=10 + 60 * AGE).step_by(every as usize) {
                sky.look(3, tick, &mut fates);
            }
            (sky.held[&3].all.clone(), sky.held[&3].age, fates.len())
        };
        assert_eq!(run(AGE), run(30 * AGE));
        assert_eq!(run(AGE).1, 60);
    }

    #[test]
    fn of_two_on_one_star_the_fitter_line_is_left() {
        let mut won = 0;
        for seed in 0..60u32 {
            let mut sky = Sky::default();
            let is = star(9).is;
            for (who, off) in [(1, 4), (2, 50)] {
                sky.flights.push(Flight { who, star: 9, till: 1 + seed, has: is.map(|x| if x > 128 { x - off } else { x + off }), ..Flight::default() });
            }
            let mut fates = sky.step(1 + seed);
            sky.look(9, 1 + seed + 40 * AGE, &mut fates);
            won += i32::from(sky.held.get(&9).is_some_and(|h| h.lines.iter().any(|l| l.who == 1) && h.lines.iter().all(|l| l.who != 2)));
        }
        println!("the fitter line alone is left in {won} of 60");
        assert!(won > 45, "{won}");
    }

    #[test]
    fn stars_are_a_hundred_and_fifty_all_with_names_and_some_are_kind() {
        let names: std::collections::HashSet<String> = (0..STARS).map(|n| star(n).name).collect();
        assert_eq!(names.len(), usize::from(STARS));
        let mild = (0..STARS).filter(|n| fit([128, 128, 170, 128, 128], star(*n).is) > 0.55).count();
        println!("{mild} of 150 take a plain body gladly; flights of {} to {} s", (0..STARS).map(flies).min().unwrap() / SECOND, (0..STARS).map(flies).max().unwrap() / SECOND);
        assert!((8..70).contains(&mild), "{mild}");
    }

    #[test]
    fn a_mutant_has_the_organ_its_star_has_chosen() {
        let genes = Genes::first(&mut Luck(4));
        let was = numbers(&genes);
        let (to, organ) = mutant(&genes, [128; 5], [230, 128, 128, 128, 128], &mut Luck(1));
        assert_eq!(organ, "панцирь от жара");
        assert!(numbers(&to)[0] > was[0], "worn and thrown again it fits such stars better");
    }
}
