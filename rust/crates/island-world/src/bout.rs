//! The bout: every few minutes one animal with something to lose meets a real danger of the world, and whoever
//! watches pulls for its life or its end. It goes by the clock on the wall and not by the world's own, which it slows
//! for its last seconds; what it comes to is done in the world for good. A kind is never ended by it.

use crate::animal::{Animal, Cause, Doing};
use crate::lives::Moment;
use crate::saga::Led;
use crate::{Event, World, NATURE};
use island_core::feed;
use island_core::{Kind, Vec2};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};

/// Seconds from one bout's beginning to the next's, before the first of a world, and before another try when there is
/// no one to be in one.
const EVERY: f64 = 240.0;
const FIRST: f64 = 75.0;
const AGAIN: f64 = 5.0;
/// Seconds of its three phases.
pub const OMEN: f64 = 18.0;
pub const STRUGGLE: f64 = 50.0;
pub const OUTCOME: f64 = 9.0;
/// The last seconds of the struggle: the world goes slowly and a push counts for two.
pub const LAST: f64 = 10.0;
/// The last seconds in which its chance is said in a word.
const WORDS: f64 = 25.0;
const SLOW: f32 = 0.45;
/// Seconds between two free pushes of one person.
pub const PUSH_EVERY: f64 = 2.0;
/// What a free push moves the rope by, of the 1 from its middle to an end, while few pull; the more there are, the less
/// each of them does, so that a crowd is not over in a second. And what a Star moves it by, however many there are.
const PUSH: f32 = 0.035;
const FEW: f32 = 3.0;
const PER_STAR: f32 = 0.004;
/// A side no one has pulled for so long is pulled for by nature: a little of itself, and in answer to the other.
const ALONE: f64 = 7.0;
const NATURE_PULLS: f32 = 0.008;
const NATURE_ANSWERS: f32 = 0.05;
/// The most people one bout remembers: past it a new one is not heard, and the world stays its size.
const PEOPLE: usize = 20_000;
/// With fewer of its kind than this, or no other of its sex, an animal that loses is spared.
const KIND_AT_LEAST: usize = 5;
/// How far off a hunter may be to come for it.
const REACH: f32 = 1500.0;
const PACK: usize = 4;
/// The last heroes, who are let be.
const RESTS: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    Omen,
    Struggle,
    Outcome,
}

/// What comes for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Threat {
    Wolves,
    Fox,
    Fire,
    Sickness,
    Cold,
    Heat,
}

impl Threat {
    const fn name(self) -> &'static str {
        match self {
            Self::Wolves => "Волки",
            Self::Fox => "Лиса",
            Self::Fire => "Огонь",
            Self::Sickness => "Мор",
            Self::Cold => "Стужа",
            Self::Heat => "Зной",
        }
    }

    const fn cause(self) -> Cause {
        match self {
            Self::Wolves | Self::Fox => Cause::Killed,
            Self::Fire => Cause::Fire,
            Self::Sickness => Cause::Sickness,
            Self::Cold => Cause::Cold,
            Self::Heat => Cause::Heat,
        }
    }
}

/// What makes an animal worth a bout, the weightiest last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stake {
    Herd,
    Scarred,
    Last,
    Kept,
    Legend,
    Mother,
    Grudge,
}

/// One side of the rope: who pulled and how much in all, how much of late, and when last.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Side {
    by: BTreeMap<String, f32>,
    late: f32,
    last: f64,
}

/// What a push came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pushed {
    Done,
    /// The same person has pushed a moment ago.
    Soon,
    /// There is nothing to push now.
    Closed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bout {
    pub n: u32,
    pub hero: u32,
    pub name: String,
    pub female: bool,
    pub kind: Kind,
    pub threat: Threat,
    pub phase: Phase,
    foes: Vec<u32>,
    child: u32,
    /// What is told of it as it begins.
    line: String,
    /// Where the hero was as it began, and where it is.
    ground: Vec2,
    at: Vec2,
    /// When the phase ends, on the bouts' own clock.
    until: f64,
    /// The rope: -1 the end of it, 1 its life.
    pull: f32,
    /// Those for its life, and those against it.
    sides: [Side; 2],
    /// When each person pushed last.
    pushed: BTreeMap<String, f64>,
    /// Who pushed last, and whether for its life.
    by: Option<(String, bool)>,
    /// Whether each person has said that it lives, under the name they show.
    guesses: BTreeMap<String, (String, bool)>,
    pub lives: bool,
    /// It has been decided, and it is dead.
    fell: bool,
    title: String,
    /// How near it was, when chance went against the rope.
    after: String,
    /// Whose hand it was, in words.
    decided: String,
    right: String,
    /// Whom to care for after it, and why.
    next: Option<(u32, String)>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bouts {
    /// Seconds of the wall's clock that this world has been shown for.
    clock: f64,
    next: f64,
    count: u32,
    lately: VecDeque<u32>,
    pub on: Option<Bout>,
}

impl Default for Bouts {
    fn default() -> Self {
        Self { clock: 0.0, next: FIRST, count: 0, lately: VecDeque::new(), on: None }
    }
}

impl Bouts {
    /// Whether an animal is in a bout not decided yet: nothing else kills or scares it.
    pub(crate) fn holds(&self, id: u32) -> bool {
        self.on.as_ref().is_some_and(|bout| bout.phase != Phase::Outcome && (bout.hero == id || bout.foes.contains(&id)))
    }

    pub(crate) fn is_hero(&self, id: u32) -> bool {
        self.on.as_ref().is_some_and(|bout| !bout.fell && bout.hero == id)
    }

    /// Seconds till the next begins; 0 while one is on.
    #[must_use]
    pub fn next_in(&self) -> f32 {
        if self.on.is_some() { 0.0 } else { (self.next - self.clock).max(0.0) as f32 }
    }
}

impl Bout {
    /// How sure the end is, where the rope lies: near the middle anyone's, but who has clearly pulled it over has all
    /// but won (0.6 of the rope is 0.85, 0.65 is 0.93). Else the best pull would be lost to a throw.
    fn sure(&self) -> f32 {
        (1.0 / (1.0 + (-17.3 * (self.chance() - 0.5)).exp())).clamp(0.02, 0.98)
    }

    /// Where the knot is, of 1: what viewers are shown.
    fn chance(&self) -> f32 {
        (0.5 + 0.45 * self.pull).clamp(0.05, 0.95)
    }

    /// The same in a word, for its last seconds.
    fn word(&self) -> &'static str {
        match (self.chance() * 100.0).round() as u32 {
            65.. => by(self.female, "Почти спасена", "Почти спасён"),
            56..65 => "Есть надежда",
            45..56 => "На волоске",
            36..45 => "Силы тают",
            _ => by(self.female, "Почти потеряна", "Почти потерян"),
        }
    }

    /// Moves the rope for one side, and remembers whose hand it was.
    fn moved(&mut self, by: &str, saves: bool, force: f32, now: f64) {
        self.pull = (self.pull + if saves { force } else { -force }).clamp(-1.0, 1.0);
        let side = &mut self.sides[usize::from(!saves)];
        if side.by.len() < PEOPLE || side.by.contains_key(by) {
            *side.by.entry(by.to_owned()).or_default() += force;
        }
        if by != NATURE {
            side.last = now;
            self.by = Some((by.to_owned(), saves));
        }
    }

    fn left(&self, now: f64) -> f64 {
        (self.until - now).max(0.0)
    }

    fn worth(&self, now: f64) -> f32 {
        if self.phase == Phase::Struggle && self.left(now) <= LAST { 2.0 } else { 1.0 }
    }

    /// Those who pulled a side, nature not counted.
    fn people(&self, side: usize) -> u32 {
        self.sides[side].by.keys().filter(|name| *name != NATURE).count() as u32
    }
}

/// Up to three names, and how many more there are.
fn named(names: &[&str]) -> String {
    let first = names.iter().take(3).copied().collect::<Vec<_>>().join(", ");
    if names.len() > 3 { format!("{first} и ещё {}", names.len() - 3) } else { first }
}

const fn by<'a>(female: bool, hers: &'a str, his: &'a str) -> &'a str {
    if female { hers } else { his }
}

impl World {
    /// How fast the world is to go now against the clock on the wall.
    #[must_use]
    pub fn pace(&self) -> f32 {
        match &self.bouts.on {
            Some(bout) if bout.phase == Phase::Struggle && bout.left(self.bouts.clock) <= LAST => SLOW,
            _ => self.openings.pace(),
        }
    }

    /// Where a camera is to look while a bout is on, how near, and at whom.
    #[must_use]
    pub fn bout_view(&self) -> Option<(Vec2, f32, u32)> {
        let bout = self.bouts.on.as_ref()?;
        let wide = match bout.phase {
            Phase::Omen => 1.1,
            Phase::Struggle if bout.left(self.bouts.clock) <= LAST => 1.45,
            Phase::Struggle => 1.0,
            Phase::Outcome => 1.3,
        };
        Some((bout.at, wide, bout.hero))
    }

    /// The bout as it is sent to viewers.
    #[must_use]
    pub fn bout_told(&self) -> Option<feed::Bout> {
        let bout = self.bouts.on.as_ref()?;
        let guessed = |lives: bool| bout.guesses.values().filter(|(_, said)| *said == lives).count() as u32;
        Some(feed::Bout {
            n: bout.n,
            phase: bout.phase as u8 + 1,
            left: bout.left(self.bouts.clock) as f32,
            hero: bout.hero,
            name: bout.name.clone(),
            kind: bout.kind as u8,
            line: bout.line.clone(),
            threat: bout.threat.name().to_owned(),
            odds: (bout.chance() * 100.0).round() as u8,
            word: if bout.phase == Phase::Struggle && bout.left(self.bouts.clock) <= WORDS { bout.word().to_owned() } else { String::new() },
            after: bout.after.clone(),
            next: bout.next.clone(),
            people: [bout.people(0), bout.people(1)],
            guessed: [guessed(true), guessed(false)],
            push: bout.by.clone(),
            lives: bout.lives,
            title: bout.title.clone(),
            decided: bout.decided.clone(),
            right: bout.right.clone(),
        })
    }

    /// `seconds` of the wall's clock have passed. Whoever keeps the world running calls this beside `step`.
    pub fn bouts_step(&mut self, seconds: f32) {
        if self.ended {
            self.bouts.on = None;
            return;
        }
        let was = self.bouts.clock;
        self.bouts.clock += f64::from(seconds);
        let now = self.bouts.clock;
        if self.bouts.on.is_none() {
            if now >= self.bouts.next && self.openings.idle() && !self.bout_begins() {
                self.bouts.next = now + AGAIN;
            }
            return;
        }
        self.keep_hero();
        let Some(mut bout) = self.bouts.on.take() else { return };
        let hero = self.animals.iter().find(|a| a.id == bout.hero && a.health > 0.0).map(|a| a.at);
        if let Some(at) = hero {
            bout.at = at;
        } else if bout.phase != Phase::Outcome {
            // It is no longer in the world, whatever took it: there is nothing left to pull for.
            self.bouts.next = now + 60.0;
            return;
        }
        if now.floor() > was.floor() {
            self.bout_second(&mut bout, now);
        }
        if now >= bout.until {
            match bout.phase {
                Phase::Omen => {
                    (bout.phase, bout.until) = (Phase::Struggle, now + STRUGGLE);
                    if bout.threat == Threat::Fire {
                        self.ignite(bout.at + Vec2::new(330.0, 60.0));
                    }
                }
                Phase::Struggle => {
                    (bout.phase, bout.until) = (Phase::Outcome, now + OUTCOME);
                    self.bout_ends(&mut bout);
                }
                Phase::Outcome => return,
            }
        }
        self.bouts.on = Some(bout);
    }

    /// Till it is decided nothing else ends the hero, not hunger and not a meteor; nor, if it is saved, while that is
    /// being told. Those in it want for nothing meanwhile.
    pub(crate) fn keep_hero(&mut self) {
        let Some(bout) = self.bouts.on.as_ref().filter(|bout| !bout.fell) else { return };
        for a in self.animals.iter_mut().filter(|a| a.id == bout.hero || bout.foes.contains(&a.id)) {
            (a.hunger, a.thirst) = (a.hunger.min(50.0), a.thirst.min(50.0));
            a.stamina = a.stamina.max(40.0);
            // Its hunters too: were they to burn on the way, there would be no one to be saved from.
            a.health = a.health.max(25.0);
        }
    }

    /// One second of it: where each runs, and what nature pulls.
    fn bout_second(&mut self, bout: &mut Bout, now: f64) {
        if bout.phase == Phase::Outcome {
            return;
        }
        let until = self.time + 2.5;
        let hunted = !bout.foes.is_empty();
        if bout.phase == Phase::Struggle {
            // Round and about the place it was found at, and never far from it.
            let turn = Vec2::from_angle(now as f32 * 0.45) * if hunted { 300.0 } else { 150.0 };
            let to = self.nearest_land(bout.ground + turn, 240.0).unwrap_or(bout.ground);
            self.sent(bout.hero, to, hunted || bout.threat == Threat::Fire, until);
        } else {
            let to = self.nearest_land(bout.ground, 240.0).unwrap_or(bout.ground);
            self.sent(bout.hero, to, false, until);
        }
        if bout.phase == Phase::Struggle && (now as u64).is_multiple_of(4) || (8.0..9.0).contains(&bout.left(now)) {
            self.bring_foes(bout);
        }
        // The nearer to its end, the nearer they are.
        let gap = if bout.phase == Phase::Omen { 270.0 } else { 80.0 + 85.0 * (bout.pull + 1.0) };
        for (n, id) in bout.foes.clone().into_iter().enumerate() {
            let Some(from) = self.animals.iter().find(|a| a.id == id).map(|a| a.at) else { continue };
            let side = (from - bout.at).normalize_or(Vec2::X).rotate(Vec2::from_angle([0.0, 0.5, -0.5, 0.9][n % 4]));
            let to = bout.at + side * (gap + 26.0 * n as f32);
            self.sent(id, to, bout.phase == Phase::Struggle || from.distance(to) > 500.0, until);
        }
        self.write_name(bout.hero, 3.0);
        if bout.phase == Phase::Struggle {
            let late = [bout.sides[0].late, bout.sides[1].late];
            for side in 0..2 {
                bout.sides[side].late *= 0.9;
                if now - bout.sides[side].last > ALONE {
                    let force = (NATURE_PULLS + NATURE_ANSWERS * late[1 - side]) * self.rng.between(0.5, 1.5) * bout.worth(now);
                    bout.moved(NATURE, side == 0, force, now);
                }
            }
        }
    }

    fn sent(&mut self, id: u32, to: Vec2, run: bool, until: f64) {
        if let Some(a) = self.animals.iter_mut().find(|a| a.id == id && a.health > 0.0) {
            a.tale.led = Some(Led { to, run, until });
        }
    }

    /// A free push. One a person in `PUSH_EVERY` seconds, and only while the rope is out.
    pub fn push(&mut self, viewer: &str, shown: &str, saves: bool) -> Pushed {
        let now = self.bouts.clock;
        let Some(bout) = self.bouts.on.as_mut().filter(|bout| bout.phase == Phase::Struggle) else { return Pushed::Closed };
        if bout.pushed.get(viewer).is_some_and(|last| now - last < PUSH_EVERY) {
            return Pushed::Soon;
        }
        if bout.pushed.len() >= PEOPLE && !bout.pushed.contains_key(viewer) {
            return Pushed::Closed;
        }
        bout.pushed.insert(viewer.to_owned(), now);
        let crowd = bout.people(usize::from(!saves)) as f32 / FEW;
        let force = PUSH / crowd.max(1.0) * bout.worth(now);
        bout.moved(shown, saves, force, now);
        bout.sides[usize::from(!saves)].late += force;
        Pushed::Done
    }

    /// What was paid for has been carried out: it pulls for its side too, by what it costs. Called once an order, by
    /// whoever carries orders out.
    pub fn paid_push(&mut self, shown: &str, good: bool, stars: u32) {
        let now = self.bouts.clock;
        if let Some(bout) = self.bouts.on.as_mut().filter(|bout| bout.phase != Phase::Outcome) {
            let force = stars as f32 * PER_STAR * bout.worth(now);
            bout.moved(shown, good, force, now);
        }
    }

    /// Whether it lives, by a viewer's guess: one a person, changed as they like till the rope is out.
    pub fn guess(&mut self, viewer: &str, shown: &str, lives: bool) -> bool {
        let Some(bout) = self.bouts.on.as_mut().filter(|bout| bout.phase == Phase::Omen) else { return false };
        if bout.guesses.len() >= PEOPLE && !bout.guesses.contains_key(viewer) {
            return false;
        }
        bout.guesses.insert(viewer.to_owned(), (shown.to_owned(), lives));
        true
    }

    /// The rope as it lies, and chance; then it is done.
    fn bout_ends(&mut self, bout: &mut Bout) {
        // Where no one pulled there is no pull to be true to: then it lives as often as not.
        let unwatched = bout.people(0) + bout.people(1) == 0;
        bout.lives = self.rng.chance(if unwatched { bout.chance().max(0.55) } else { bout.sure() });
        let same = || self.animals.iter().filter(|a| a.kind == bout.kind && a.health > 0.0);
        let spared = !bout.lives && (same().count() < KIND_AT_LEAST || same().filter(|a| a.female == bout.female && a.grown()).count() < 2);
        let strongest = |side: usize| bout.sides[side].by.iter().max_by(|a, b| a.1.total_cmp(b.1)).map_or(NATURE, |(name, _)| name.as_str()).to_owned();
        // Chance has gone against the rope: that is told, and so is who had nearly done it.
        let robbed = (bout.chance() - 0.5) * if bout.lives { -1.0 } else { 1.0 } > 0.02;
        let (hand, nearly) = (strongest(usize::from(!bout.lives)), strongest(usize::from(bout.lives)));
        (bout.decided, bout.after) = match (robbed, bout.lives) {
            (false, _) if hand == NATURE => ("Так решила природа".to_owned(), String::new()),
            (false, _) => (format!("Решающая рука: {hand}"), String::new()),
            (true, _) if nearly == NATURE => ("Решил случай".to_owned(), String::new()),
            (true, false) => (format!("До конца рядом: {nearly}"), "Не хватило чуть-чуть".to_owned()),
            (true, true) => (format!("Огонь почти победил: {nearly}"), "Чудом".to_owned()),
        };
        let right: Vec<&str> = bout.guesses.values().filter(|(_, said)| *said == bout.lives).map(|(name, _)| name.as_str()).collect();
        bout.right = named(&right);
        bout.title = match (bout.lives, spared) {
            (true, _) => format!("{} {}", bout.name, by(bout.female, "спасена", "спасён")),
            (false, true) => format!("{} едва {}", bout.name, by(bout.female, "жива", "жив")),
            (false, false) => format!("{} {}", bout.name, by(bout.female, "погибла", "погиб")),
        };
        let (time, foe) = (self.time, bout.foes.first().copied().unwrap_or(0));
        let away = self.nearest_land(bout.ground + Vec2::from_angle(bout.n as f32) * 500.0, 300.0).unwrap_or(bout.ground);
        if let Some(hero) = self.animals.iter_mut().find(|a| a.id == bout.hero) {
            if bout.lives || spared {
                hero.tale.scars = hero.tale.scars.saturating_add(1);
                hero.past.mark(time, Moment::Stood { from: bout.threat.name().to_owned() });
            }
            if bout.lives {
                // What it came through makes it stronger, and its young after it.
                hero.health = 100.0;
                hero.genes.speed = (hero.genes.speed * 1.05).min(1.4);
                hero.genes.sense = (hero.genes.sense * 1.05).min(1.4);
                if !bout.foes.is_empty() {
                    hero.tale.escapes = hero.tale.escapes.saturating_add(1);
                }
            } else if spared {
                hero.health = 25.0;
            } else {
                (hero.health, hero.cause) = (0.0, bout.threat.cause());
                hero.past.slain_by = foe;
                self.tally.kills += u64::from(foe != 0);
            }
            hero.tale.noted_until = time + 40.0;
        }
        self.sent(bout.hero, away, true, time + 5.0);
        let fell = !bout.lives && !spared;
        bout.fell = fell;
        for (n, id) in bout.foes.clone().into_iter().enumerate() {
            if let Some(a) = self.animals.iter_mut().find(|a| a.id == id) {
                if fell {
                    (a.doing, a.goal, a.tale.led) = (Doing::Eat, bout.at, None);
                    a.tale.kills = a.tale.kills.saturating_add(u16::from(n == 0));
                } else {
                    // It has not forgotten, and comes for the same one again.
                    a.tale.grudge = bout.hero;
                }
            }
            if !fell {
                let to = self.nearest_land(bout.at + (bout.at - away).normalize_or(Vec2::X) * 650.0, 300.0).unwrap_or(bout.at);
                self.sent(id, to, true, time + 7.0);
            }
        }
        if fell && let Some(child) = self.animals.iter_mut().find(|a| a.id == bout.child && a.health > 0.0) {
            (child.tale.orphan, child.tale.grudge) = (true, foe);
        }
        bout.next = self.whom_next(bout, fell);
        self.events.push(Event::Bout { title: bout.title.clone(), by: bout.decided.clone(), lives: bout.lives || spared, hero: bout.hero, at: bout.at });
    }

    /// Whom those who pulled may take under their care now: the orphan, or the one that won; and the hero that lives.
    fn whom_next(&self, bout: &Bout, fell: bool) -> Option<(u32, String)> {
        let free = |id: u32| self.animals.iter().find(|a| a.id == id && a.health > 0.0 && a.ward.is_none());
        if !fell {
            return free(bout.hero).map(|a| (a.id, format!("{} ещё {}", a.name(), by(a.female, "слаба", "слаб"))));
        }
        let orphan = free(bout.child).map(|a| (a.id, format!("{} {}", a.name(), by(a.female, "осталась одна", "остался один"))));
        orphan.or_else(|| bout.foes.first().and_then(|id| free(*id)).map(|a| (a.id, format!("{} {} верх", a.name(), by(a.female, "взяла", "взял")))))
    }

    /// Hunters that a lake or a long way keeps from their prey are brought to where they can come at it, out of sight.
    fn bring_foes(&mut self, bout: &Bout) {
        let isle = self.isle_at(bout.at);
        for id in &bout.foes {
            let Some(from) = self.animals.iter().find(|a| a.id == *id).map(|a| a.at) else { continue };
            if from.distance(bout.at) < 700.0 {
                continue;
            }
            let turned = (from - bout.at).to_angle();
            let place = (0..16).map(|n| bout.at + Vec2::from_angle(turned + n as f32 * 0.39) * 950.0).find(|p| self.isle_at(*p) == isle && (0..6).all(|n| self.walkable(p.lerp(bout.at, n as f32 / 6.0))));
            if let (Some(place), Some(a)) = (place, self.animals.iter_mut().find(|a| a.id == *id)) {
                (a.at, a.goal, a.velocity) = (place, bout.at, Vec2::ZERO);
            }
        }
    }

    /// Finds one with something to lose and what comes for it. False when there is no one.
    fn bout_begins(&mut self) -> bool {
        let mut best: Option<(f32, u32, Stake, Vec<u32>)> = None;
        for index in 0..self.animals.len() {
            let a = &self.animals[index];
            if a.health <= 0.0 || a.age > 0.92 * a.kind.life().dies_by || self.riddle(a) || self.passing(a) || self.bouts.lately.contains(&a.id) {
                continue;
            }
            let Some(stake) = self.stake(a) else { continue };
            let foes = self.foes_of(a);
            let ready = match foes.len() {
                0 => 0.0,
                1 => 3.0,
                _ => 4.0,
            };
            let worth = 2.0 * stake as u8 as f32 + ready;
            let worth = worth + self.rng.between(0.0, 6.0);
            if best.as_ref().is_none_or(|(most, ..)| worth > *most) {
                best = Some((worth, self.animals[index].id, stake, foes));
            }
        }
        let Some((_, id, stake, foes)) = best else { return false };
        let Some(hero) = self.animals.iter().find(|a| a.id == id) else { return false };
        let threat = match foes.first().and_then(|id| self.animals.iter().find(|a| a.id == *id)).map(|a| a.kind) {
            Some(Kind::Wolf) => Threat::Wolves,
            Some(_) => Threat::Fox,
            None => match self.season {
                3 => Threat::Cold,
                1 if self.fires.is_empty() => Threat::Heat,
                1 | 2 => Threat::Fire,
                _ => Threat::Sickness,
            },
        };
        let child = self.animals.iter().filter(|c| c.tale.mother == id && !c.grown() && c.health > 0.0).min_by(|a, b| a.at.distance_squared(hero.at).total_cmp(&b.at.distance_squared(hero.at)));
        let foe = foes.first().and_then(|id| self.animals.iter().find(|a| a.id == *id));
        let line = Self::bout_line(hero, stake, threat, foe, child);
        let foes_might: f32 = foes.iter().filter_map(|id| self.animals.iter().find(|a| a.id == *id)).map(Self::might).sum();
        // The strong, and those who have come through one before, begin with more of the rope.
        let start = 0.12 * Self::might(hero) - 0.06 * foes_might + 0.08 * f32::from(hero.tale.scars.min(3));
        let (name, female, kind, at, child) = (hero.name().to_owned(), hero.female, hero.kind, hero.at, child.map_or(0, |c| c.id));
        // The strong side leads a little and no more: a hunt that is lost before it begins is not worth watching.
        let pull = (0.4 * start + self.rng.between(-0.2, 0.25)).clamp(-0.25, 0.3);
        let now = self.bouts.clock;
        let bouts = &mut self.bouts;
        bouts.count += 1;
        bouts.next = now + EVERY;
        bouts.lately.push_back(id);
        if bouts.lately.len() > RESTS {
            bouts.lately.pop_front();
        }
        bouts.on = Some(Bout {
            n: bouts.count, hero: id, name, female, kind, threat, phase: Phase::Omen, foes, child, line, ground: at, at, until: now + OMEN, pull,
            sides: [Side { last: f64::MIN, ..Side::default() }, Side { last: f64::MIN, ..Side::default() }],
            pushed: BTreeMap::new(), by: None, guesses: BTreeMap::new(), lives: false, fell: false, title: String::new(), after: String::new(), decided: String::new(), right: String::new(), next: None,
        });
        true
    }

    fn stake(&self, a: &Animal) -> Option<Stake> {
        if a.tale.scars > 0 && self.animals.iter().any(|b| b.tale.grudge == a.id) || a.tale.grudge != 0 && a.grown() && self.animals.iter().any(|b| b.id == a.tale.grudge && b.kind.life().prey.contains(&a.kind)) {
            return Some(Stake::Grudge);
        }
        if !a.grown() {
            return None;
        }
        if a.female && matches!(a.kind, Kind::Deer | Kind::Fox | Kind::Wolf) && self.animals.iter().any(|c| c.tale.mother == a.id && !c.grown() && c.at.distance(a.at) < 700.0) {
            return Some(Stake::Mother);
        }
        if !a.tale.title.is_empty() {
            return Some(Stake::Legend);
        }
        if a.ward.is_some() {
            return Some(Stake::Kept);
        }
        if self.count(a.kind) <= 3 {
            return Some(Stake::Last);
        }
        if a.tale.scars > 0 {
            return Some(Stake::Scarred);
        }
        let herd = self.scratch.groups.get(&a.group).map_or(0, |group| group.2);
        (a.kind == Kind::Deer && herd >= 4 || a.kind == Kind::Hare && a.past.winters > 0).then_some(Stake::Herd)
    }

    /// The hunters that may come for an animal: one with a grudge and those with it, or the nearest pack or fox.
    fn foes_of(&self, a: &Animal) -> Vec<u32> {
        let isle = self.isle_at(a.at);
        let of = |b: &&Animal| b.grown() && b.health > 0.0 && b.tale.led.is_none() && b.at.distance(a.at) < REACH && b.kind.life().prey.contains(&a.kind) && self.isle_at(b.at) == isle;
        let far = |b: &&Animal| if b.tale.grudge == a.id || b.id == a.tale.grudge { 0.0 } else { b.at.distance_squared(a.at) };
        let Some(first) = self.animals.iter().filter(of).min_by(|x, y| far(x).total_cmp(&far(y))) else { return Vec::new() };
        let mut pack = vec![first.id];
        if first.kind == Kind::Wolf {
            pack.extend(self.animals.iter().filter(of).filter(|b| b.id != first.id && b.group == first.group && first.group != 0).take(PACK - 1).map(|b| b.id));
        }
        pack
    }

    /// What is told as it begins. Names are never declined: who comes, and then who is in its way.
    fn bout_line(hero: &Animal, stake: Stake, threat: Threat, foe: Option<&Animal>, child: Option<&Animal>) -> String {
        let name = hero.name();
        let comes = match threat {
            Threat::Wolves => "Волки взяли след",
            Threat::Fox => "Лиса вышла на охоту",
            Threat::Fire => "Огонь подходит всё ближе",
            Threat::Sickness => "Мор подбирается",
            Threat::Cold => "Стужа крепчает",
            Threat::Heat => "Зной не отступает",
        };
        let whom = match stake {
            Stake::Grudge => {
                return match foe {
                    Some(foe) => format!("Старая вражда: {} и {name} встретились снова", foe.name()),
                    None => format!("{comes}. На пути снова {name}"),
                };
            }
            Stake::Mother => child.map_or_else(|| format!("мать {name}"), |c| format!("{name} и {} {}", by(c.female, "малышка", "малыш"), c.name())),
            Stake::Legend => format!("легенда острова, {name}"),
            Stake::Kept => format!("{name}, опекун: {}", hero.ward.as_ref().map_or("", |ward| ward.1.as_str())),
            Stake::Last => format!("{name}, из последних"),
            Stake::Scarred => format!("{name}, со шрамом прошлой схватки"),
            Stake::Herd if hero.kind == Kind::Deer => format!("стадо, впереди {name}"),
            Stake::Herd => name.to_owned(),
        };
        format!("{comes}. На пути {whom}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DT, TICKS};

    /// So many seconds of the wall's clock, as a server lives them.
    fn live(world: &mut World, seconds: f64) {
        let mut due = 0.0;
        for _ in 0..(seconds * TICKS as f64) as u64 {
            world.openings_step(DT);
            world.bouts_step(DT);
            due += world.pace();
            if due >= 1.0 {
                due -= 1.0;
                world.step();
            }
            world.events.clear();
        }
    }

    /// A world with a bout on, in the phase asked for.
    fn at(phase: Phase, seed: u64) -> World {
        let mut world = World::new(seed, 1);
        for _ in 0..400 {
            if world.bouts.on.as_ref().is_some_and(|bout| bout.phase == phase) {
                return world;
            }
            live(&mut world, 1.0);
        }
        panic!("no bout came to {phase:?}");
    }

    #[test]
    fn the_first_comes_within_two_minutes_and_one_always_ends_and_another_comes() {
        for seed in [7, 300] {
            let mut world = World::new(seed, 1);
            live(&mut world, FIRST + OMEN - 1.0);
            let first = world.bouts.on.as_ref().map(|bout| bout.n);
            assert_eq!(first, Some(1), "seed {seed}");
            live(&mut world, 26.0);
            assert_eq!(world.bouts.on.as_ref().map(|bout| bout.phase), Some(Phase::Struggle));
            let bout = world.bouts.on.clone().expect("a bout");
            for id in &bout.foes {
                let foe = world.animals.iter().find(|a| a.id == *id).expect("a hunter");
                assert!(foe.at.distance(bout.at) < 600.0, "seed {seed}: it is beside its prey by now");
            }
            live(&mut world, STRUGGLE + OUTCOME - 20.0);
            assert!(world.bouts.on.is_none() && world.bouts.next_in() > 60.0, "seed {seed}");
            live(&mut world, EVERY);
            assert_eq!(world.bouts.count, 2);
        }
    }

    #[test]
    fn a_person_pushes_once_in_a_while_and_only_the_rope_that_is_out() {
        let mut world = at(Phase::Omen, 7);
        assert_eq!(world.push("a", "Аня", true), Pushed::Closed);
        assert!(world.guess("a", "Аня", true) && world.guess("a", "Аня", false) && world.guess("b", "Боря", false));
        assert_eq!(world.bout_told().expect("a bout").guessed, [0, 2]);
        live(&mut world, OMEN + 1.0);
        assert!(!world.guess("a", "Аня", true), "too late to guess");
        let pull = |world: &World| world.bouts.on.as_ref().expect("a bout").pull;
        let before = pull(&world);
        assert_eq!(world.push("a", "Аня", true), Pushed::Done);
        let once = pull(&world);
        assert!(once > before);
        for _ in 0..50 {
            assert_eq!(world.push("a", "Аня", true), Pushed::Soon);
            assert_eq!(world.push("a", "Аня", false), Pushed::Soon, "nor for the other side");
        }
        assert_eq!(pull(&world), once);
        assert_eq!(world.push("b", "Боря", false), Pushed::Done);
        live(&mut world, PUSH_EVERY + 0.2);
        assert_eq!(world.push("a", "Аня", true), Pushed::Done);
        assert_eq!(world.bout_told().expect("a bout").push, Some(("Аня".to_owned(), true)));
    }

    #[test]
    fn what_is_paid_pulls_by_its_price() {
        let mut world = at(Phase::Struggle, 7);
        world.bouts.on.as_mut().expect("a bout").pull = 0.0;
        world.paid_push("Вася", false, 50);
        let small = -world.bouts.on.as_ref().expect("a bout").pull;
        world.paid_push("Аня", true, 150);
        let after = world.bouts.on.as_ref().expect("a bout").pull;
        assert!((small - 0.2).abs() < 1e-4 && (after - 0.4).abs() < 1e-4, "{small} {after}");
    }

    #[test]
    fn the_side_that_pulls_all_the_way_nearly_always_wins_and_its_hand_is_named() {
        let mut won = 0;
        for seed in 1..=6 {
            let mut world = at(Phase::Struggle, seed);
            world.paid_push("Аня", true, 500);
            for _ in 0..200 {
                if world.bouts.on.as_ref().is_some_and(|bout| bout.phase == Phase::Outcome) {
                    break;
                }
                world.paid_push("Аня", true, 20);
                live(&mut world, 1.0);
            }
            let told = world.bout_told().expect("an outcome");
            if told.lives {
                won += 1;
                assert_eq!(told.decided, "Решающая рука: Аня");
                let hero = world.animals.iter().find(|a| a.id == told.hero).expect("it lives");
                assert_eq!(hero.tale.scars, 1);
            }
        }
        assert!(won >= 4, "{won} of 6");
    }

    #[test]
    fn who_has_pulled_the_rope_well_over_is_seldom_robbed_and_a_near_thing_is_told() {
        let mut bout = at(Phase::Struggle, 7).bouts.on.expect("a bout");
        let mut chance = |rope: f32| {
            bout.pull = (rope - 0.5) / 0.45;
            bout.sure()
        };
        assert!((chance(0.5) - 0.5).abs() < 0.01 && chance(0.52) < 0.6 && chance(0.48) > 0.4);
        assert!((chance(0.6) - 0.85).abs() < 0.01 && (chance(0.4) - 0.15).abs() < 0.01);
        assert!(chance(0.65) > 0.92 && chance(0.35) < 0.08 && chance(0.95) <= 1.0);
        let mut world = at(Phase::Struggle, 7);
        world.paid_push("Аня", true, 1);
        for _ in 0..400 {
            let mut end = world.bouts.on.clone().expect("a bout");
            end.pull = 0.1;
            world.bout_ends(&mut end);
            if !end.lives {
                assert_eq!((end.after.as_str(), end.decided.as_str()), ("Не хватило чуть-чуть", "До конца рядом: Аня"));
                return;
            }
        }
        panic!("it never lost");
    }

    #[test]
    fn a_bout_never_ends_a_kind() {
        for (seed, few) in [(7, 1), (8, 2), (9, 4), (10, 4)] {
            let mut world = at(Phase::Struggle, seed);
            let hero = world.bouts.on.as_ref().expect("a bout").clone();
            let mut left = few - 1;
            world.animals.retain(|a| a.kind != hero.kind || a.id == hero.hero || { left -= 1; left >= 0 });
            world.look();
            world.bouts.on.as_mut().expect("a bout").pull = -1.0;
            for _ in 0..40 {
                // Whatever chance says, it lives.
                let mut lost = world.bouts.on.clone().expect("a bout");
                world.bout_ends(&mut lost);
                assert!(world.animals.iter().any(|a| a.id == hero.hero && a.health > 0.0));
            }
            world.step();
            assert!(world.count(hero.kind) > 0);
        }
    }

    #[test]
    fn one_that_loses_is_dead_and_nothing_else_ends_it_before() {
        let mut world = at(Phase::Struggle, 7);
        let id = world.bouts.on.as_ref().expect("a bout").hero;
        world.animals.iter_mut().find(|a| a.id == id).expect("the hero").health = 0.0;
        world.step();
        assert!(world.animals.iter().any(|a| a.id == id), "a blow from elsewhere does not decide it");
        let mut bout = world.bouts.on.clone().expect("a bout");
        for _ in 0..200 {
            bout.pull = -1.0;
            world.bout_ends(&mut bout);
            if !bout.lives {
                break;
            }
        }
        bout.phase = Phase::Outcome;
        world.bouts.on = Some(bout);
        world.step();
        assert!(!world.animals.iter().any(|a| a.id == id));
        live(&mut world, STRUGGLE + 20.0);
        assert!(world.bouts.on.is_none());
    }

    #[test]
    fn a_bout_goes_on_after_a_restart_and_one_with_no_hero_is_dropped() {
        let mut world = at(Phase::Struggle, 7);
        world.push("a", "Аня", true);
        let mut back = World::load(&world.save()).expect("a save");
        assert_eq!(back.bouts, world.bouts);
        assert_eq!(back.push("a", "Аня", true), Pushed::Soon, "a restart gives no one a second push");
        live(&mut back, STRUGGLE + OUTCOME + 1.0);
        assert!(back.bouts.on.is_none());
        let hero = world.bouts.on.as_ref().expect("a bout").hero;
        world.animals.retain(|a| a.id != hero);
        world.look();
        live(&mut world, 1.0);
        assert!(world.bouts.on.is_none() && world.bouts.next_in() > 30.0);
    }
}
