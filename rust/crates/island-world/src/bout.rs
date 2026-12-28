//! The bout: every few minutes one animal meets something it may not live through, and whoever watches decides how it
//! runs. It is a chase of three rounds. In each both sides choose one of three moves, which beat each other in a circle;
//! where the land and the body are lends one of them more weight. What they win or lose is ground: the gap between the
//! hunted and the hunters, a thing that is seen. A side with no one on it is nature's, and nature has habits that can be
//! read. It goes by the clock on the wall and not by the world's own, and what it comes to is done in the world for
//! good. A kind is never ended by it.

use crate::animal::{Animal, Cause, Doing};
use crate::lives::Moment;
use crate::power::{Power, Refused};
use crate::saga::Led;
use crate::{Event, World};
use island_core::feed;
use island_core::{Ground, Kind, Vec2};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};

/// Seconds from one bout's beginning to the next's, before the first of a world, and before another try when there is
/// no one to be in one.
const EVERY: f64 = 240.0;
const FIRST: f64 = 75.0;
const AGAIN: f64 = 5.0;
/// Seconds of its phases.
pub const OMEN: f64 = 9.0;
pub const ROUND: f64 = 12.0;
pub const REVEAL: f64 = 4.0;
pub const LAST: f64 = 10.0;
pub const OUTCOME: f64 = 9.0;
pub const ROUNDS: u8 = 3;
/// How fast the world goes while what was chosen is shown, and in the last chance.
const SLOW: f32 = 0.55;
/// The gap is so many paws at most, and so many at the start: at none it is caught, at one it has a last chance, from
/// `AWAY` on it has got clean away.
pub const PAWS: u8 = 5;
const START: i32 = 2;
const AWAY: i32 = 4;
/// How often nature does what it likes best, beside by chance.
const HABIT: f32 = 0.25;
/// Before the last round it is never caught, nor farther ahead than this but by a card.
const AHEAD: i32 = 3;
/// A card gives the other side so many seconds to answer; all of them together lengthen a round by no more than this.
const ANSWER: f64 = 5.0;
const STRETCHED: f64 = 15.0;
/// What a Star of a card that is not of the chase is worth in paws.
const PER_STAR: f32 = 0.01;
/// In the last chance: what a step moves, how many a person may take at once and how often; and what nature takes.
const STEP: f32 = 0.012;
pub const STEPS_AT_ONCE: u32 = 4;
const STEPS_EVERY: f64 = 0.8;
const NATURE_STEPS: f32 = 0.012;
const NATURE_ANSWERS: f32 = 0.6;
const FEW: f32 = 3.0;
/// The most people one bout remembers, and the most whose record is kept.
const PEOPLE: usize = 20_000;
/// With fewer of its kind than this, or no other of its sex, an animal that loses is spared.
const KIND_AT_LEAST: usize = 5;
/// How far off a hunter may be to come for it.
const REACH: f32 = 1500.0;
const PACK: usize = 4;
/// The last heroes, who are let be.
const RESTS: usize = 6;
/// So many read in a row, and a viewer is named before all.
const SEER: u16 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    Omen,
    /// Both sides choose.
    Round,
    /// What they chose is shown, and what came of it.
    Reveal,
    /// The hunters are at its heels: every step counts.
    Last,
    Outcome,
}

/// What it is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Theme {
    /// Wolves, or a fox, after one that runs in the open; and after a small one that hides.
    Hunt,
    Burrow,
    Fire,
    /// Two males for a herd.
    Duel,
    Flood,
    /// A newborn's first night.
    Night,
    /// An orphan, and a mother that might take it.
    Foster,
}

/// The words of a theme. Move `n` of the hero's beats move `n` of the other side, which beats the hero's `n + 1`.
struct Words {
    hero: [&'static str; 3],
    foe: [&'static str; 3],
    /// What the other side did, and what she did, or he.
    foe_did: [&'static str; 3],
    hero_did: [[&'static str; 2]; 3],
    /// The pictures of both, by the names the page has them under.
    pics: [[&'static str; 3]; 2],
    /// What it is called by for the way it got away, she or he.
    nick: [[&'static str; 2]; 3],
}

const NONE: [[&str; 2]; 3] = [["", ""]; 3];

impl Theme {
    const fn words(self) -> Words {
        match self {
            Self::Hunt => Words {
                hero: ["К реке", "В чащу", "К стаду"],
                foe: ["Окружить", "Гнать", "Засада"],
                foe_did: ["Окружали", "Гнали", "Ждали в засаде"],
                hero_did: [["свернула к воде", "свернул к воде"], ["нырнула в чащу", "нырнул в чащу"], ["рванула к стаду", "рванул к стаду"]],
                pics: [["wave", "tree", "herd"], ["ring", "chase", "eyes"]],
                nick: [["Речная", "Речной"], ["Лесная", "Лесной"], ["Храбрая", "Храбрый"]],
            },
            Self::Burrow => Words {
                hero: ["В нору", "Петлять", "Замереть"],
                foe: ["Гнать", "Засада", "Копать"],
                foe_did: ["Гнали", "Ждали в засаде", "Копали"],
                hero_did: [["юркнула в нору", "юркнул в нору"], ["пошла петлять", "пошёл петлять"], ["замерла в траве", "замер в траве"]],
                pics: [["hole", "zig", "eye"], ["chase", "eyes", "hole"]],
                nick: [["Хитрая", "Хитрый"], ["Быстрая", "Быстрый"], ["Тихая", "Тихий"]],
            },
            Self::Fire => Words {
                hero: ["К воде", "В дым", "На гарь"],
                foe: ["Жар", "Дым", "Ветер"],
                foe_did: ["Ударил жар", "Встал дым", "Поднялся ветер"],
                hero_did: [["бежала к воде", "бежал к воде"], ["пошла сквозь дым", "пошёл сквозь дым"], ["вышла на гарь", "вышел на гарь"]],
                pics: [["wave", "rainc", "hole"], ["flame", "rainc", "zig"]],
                nick: [["Огненная", "Огненный"]; 3],
            },
            Self::Duel => Words {
                hero: ["Рога", "Обойти", "Выждать"],
                foe: ["Напор", "Обман", "Стойка"],
                foe_did: ["Соперник напирал", "Соперник хитрил", "Соперник стоял крепко"],
                hero_did: [["ударила в лоб", "ударил в лоб"], ["зашла сбоку", "зашёл сбоку"], ["выждала", "выждал"]],
                pics: [["horn", "zig", "eye"], ["chase", "eyes", "horn"]],
                nick: [["Гордая", "Гордый"]; 3],
            },
            Self::Flood => Words {
                hero: ["Вплавь", "Камнями", "Выше"],
                foe: ["Волна", "Коряга", "Течение"],
                foe_did: ["Накрыла волна", "Понесло корягу", "Рвануло течение"],
                hero_did: [["поплыла", "поплыл"], ["прыгала по камням", "прыгал по камням"], ["ушла выше", "ушёл выше"]],
                pics: [["wave", "hole", "tree"], ["wave", "tree", "chase"]],
                nick: [["Речная", "Речной"]; 3],
            },
            Self::Night => Words {
                hero: ["К маме", "В траву", "Позвать"],
                foe: ["Стужа", "Сова", "Туман"],
                foe_did: ["Ударила стужа", "Кружила сова", "Лёг туман"],
                hero_did: [["прижалась к маме", "прижался к маме"], ["спряталась в траве", "спрятался в траве"], ["позвала своих", "позвал своих"]],
                pics: [["herd", "tree", "snd"], ["snow", "eyes", "rainc"]],
                nick: [["Полуночная", "Полуночный"]; 3],
            },
            Self::Foster => Words {
                hero: ["Ласка", "Игра", "Ждать"],
                foe: ["Холод", "Сон", "Страх"],
                foe_did: ["Мать была холодна", "Мать клонило в сон", "Мать боялась чужого"],
                hero_did: [["прижалась", "прижался"], ["звала играть", "звал играть"], ["тихо ждала", "тихо ждал"]],
                pics: [["heal", "sun", "eye"], ["snow", "rainc", "eyes"]],
                nick: NONE,
            },
        }
    }

    /// Whether one that loses is dead: a duel is lost by leaving, and an orphan not taken in is one still.
    const fn deadly(self) -> bool {
        !matches!(self, Self::Duel | Self::Foster)
    }

    /// Whether they run.
    const fn runs(self) -> bool {
        matches!(self, Self::Hunt | Self::Burrow | Self::Fire)
    }

    const fn cause(self) -> Cause {
        match self {
            Self::Fire => Cause::Fire,
            Self::Night | Self::Flood => Cause::Cold,
            _ => Cause::Killed,
        }
    }
}

/// What makes an animal worth a hunt, the weightiest last.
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

/// The side for the hero, and the side against it.
pub const SAVES: usize = 0;
pub const HUNTS: usize = 1;

/// What one person has chosen for this round.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Pick {
    side: u8,
    what: u8,
    name: String,
}

/// How well a person reads the other side: how often they chose what beat it, of how many rounds, and how many in a row.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reader {
    pub name: String,
    pub read: u16,
    pub seen: u16,
    pub streak: u16,
    pub best: u16,
    /// Whether they read the last round they were in.
    pub hit: bool,
}

/// What a person is told of their own side and of themselves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Peek {
    pub side: u8,
    pub what: u8,
    /// How many of their side chose each move.
    pub marks: [u32; 3],
    pub reader: Reader,
}

/// What a card of the chase has done to the round that is on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
struct Laid {
    fog: bool,
    bone: bool,
    aid: bool,
    /// Other cards, in paws.
    tilt: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bout {
    pub n: u32,
    pub hero: u32,
    pub name: String,
    pub female: bool,
    pub kind: Kind,
    pub theme: Theme,
    pub phase: Phase,
    pub round: u8,
    foes: Vec<u32>,
    foe: String,
    child: u32,
    line: String,
    /// Where the hero was as it began, where it is, and where each of its moves would take it.
    ground: Vec2,
    at: Vec2,
    ways: [Vec2; 3],
    /// Which way it goes now: one of those, or away from what comes.
    way: Vec2,
    until: f64,
    stretched: f64,
    gap: i32,
    /// The hero's move that the place and its body favour, and the one they are against.
    best: u8,
    worst: u8,
    habits: [u8; 2],
    picks: BTreeMap<String, Pick>,
    /// Who chose last, and for which side.
    by: Option<(String, u8)>,
    laid: Laid,
    /// The last card laid: whose, what, and what it does.
    card: Option<(String, String, String)>,
    /// What was chosen in the round just over, how many chose what, what came of it in paws and in words.
    chosen: Option<[u8; 2]>,
    marks: [[u32; 3]; 2],
    delta: i32,
    told: String,
    /// In the last chance, how far it is along, of 1; who stepped last, and what each side has stepped of late.
    steps: f32,
    stepped: BTreeMap<String, f64>,
    late: [f32; 2],
    /// What each has done for either side.
    hands: [BTreeMap<String, f32>; 2],
    /// The hero's move that won it ground last.
    won: Option<u8>,
    pub lives: bool,
    fell: bool,
    title: String,
    after: String,
    decided: String,
    next: Option<(u32, String)>,
    seer: Option<(String, u16)>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bouts {
    /// Seconds of the wall's clock that this world has been shown for.
    clock: f64,
    next: f64,
    count: u32,
    lately: VecDeque<u32>,
    theme: Option<Theme>,
    pub on: Option<Bout>,
    pub readers: BTreeMap<String, Reader>,
}

impl Default for Bouts {
    fn default() -> Self {
        Self { clock: 0.0, next: FIRST, count: 0, lately: VecDeque::new(), theme: None, on: None, readers: BTreeMap::new() }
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

    /// Whether a card may be laid now: of the chase only while one is on, and a bone, a trap or more hunters only where
    /// there are hunters.
    #[must_use]
    pub fn takes(&self, power: Power) -> bool {
        let hunted = self.on.as_ref().is_some_and(|bout| matches!(bout.theme, Theme::Hunt | Theme::Burrow));
        !power.of_chase() || self.open() && (hunted || matches!(power, Power::Breath | Power::Fog))
    }

    /// Whether a round is on, or is still to come.
    #[must_use]
    pub fn open(&self) -> bool {
        self.on.as_ref().is_some_and(|bout| match bout.phase {
            Phase::Omen | Phase::Round => true,
            Phase::Reveal => !bout.over(),
            Phase::Last | Phase::Outcome => false,
        })
    }
}

/// What two moves come to: 0 the hero's wins, 1 the other side's, 2 neither.
const fn meets(hero: u8, foe: u8) -> u8 {
    (hero + 3 - foe) % 3
}

/// A word for a female or for a male.
const fn by<'a>(female: bool, hers: &'a str, his: &'a str) -> &'a str {
    if female { hers } else { his }
}

impl Bout {
    fn left(&self, now: f64) -> f64 {
        (self.until - now).max(0.0)
    }

    /// No round is to come.
    const fn over(&self) -> bool {
        self.round >= ROUNDS
    }

    fn hand(&mut self, side: usize, by: &str, worth: f32) {
        let hands = &mut self.hands[side];
        if hands.len() < PEOPLE || hands.contains_key(by) {
            *hands.entry(by.to_owned()).or_default() += worth;
        }
    }

    fn people(&self, side: usize) -> u32 {
        self.picks.values().filter(|pick| usize::from(pick.side) == side).count() as u32
    }

    /// How many of a side chose each move.
    fn marks_of(&self, side: usize) -> [u32; 3] {
        let mut marks = [0; 3];
        for pick in self.picks.values().filter(|pick| usize::from(pick.side) == side) {
            marks[usize::from(pick.what.min(2))] += 1;
        }
        marks
    }
}

impl World {
    /// How fast the world is to go now against the clock on the wall.
    #[must_use]
    pub fn pace(&self) -> f32 {
        match &self.bouts.on {
            Some(bout) if matches!(bout.phase, Phase::Reveal | Phase::Last) => SLOW,
            _ => self.openings.pace(),
        }
    }

    /// Where a camera is to look while a bout is on, how near, and at whom.
    #[must_use]
    pub fn bout_view(&self) -> Option<(Vec2, f32, u32)> {
        let bout = self.bouts.on.as_ref()?;
        let wide = match bout.phase {
            Phase::Omen => 1.1,
            Phase::Round => 0.95,
            Phase::Reveal | Phase::Outcome => 1.25,
            Phase::Last => 1.45,
        };
        Some((bout.at, wide, bout.hero))
    }

    /// The bout as it is sent to viewers. What a side is choosing is not in it, only how many have.
    #[must_use]
    pub fn bout_told(&self) -> Option<feed::Bout> {
        let bout = self.bouts.on.as_ref()?;
        let (words, shown) = (bout.theme.words(), bout.phase == Phase::Reveal);
        Some(feed::Bout {
            n: bout.n,
            phase: bout.phase as u8 + 1,
            round: bout.round,
            left: bout.left(self.bouts.clock) as f32,
            hero: bout.hero,
            name: bout.name.clone(),
            kind: bout.kind as u8,
            foe: bout.foe.clone(),
            line: bout.line.clone(),
            moves: [words.hero.map(str::to_owned), words.foe.map(str::to_owned)],
            pics: words.pics.map(|side| side.map(str::to_owned)),
            best: bout.best,
            habits: bout.habits,
            gap: bout.gap.clamp(0, i32::from(PAWS)) as u8,
            people: [bout.people(SAVES), bout.people(HUNTS)],
            push: bout.by.clone(),
            chosen: bout.chosen.filter(|_| shown),
            marks: if shown { bout.marks } else { [[0; 3]; 2] },
            delta: if shown { bout.delta as i8 } else { 0 },
            told: if shown { bout.told.clone() } else { String::new() },
            card: bout.card.clone(),
            steps: (bout.steps * 100.0) as u8,
            lives: bout.lives,
            title: bout.title.clone(),
            after: bout.after.clone(),
            decided: bout.decided.clone(),
            next: bout.next.clone(),
            seer: bout.seer.clone(),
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
        } else if !bout.fell {
            // It is no longer in the world, whatever took it: there is nothing left to choose for.
            self.bouts.next = now + 60.0;
            return;
        }
        if now.floor() > was.floor() {
            self.bout_second(&mut bout, now);
        }
        let settled = bout.phase == Phase::Last && !(0.0..1.0).contains(&bout.steps);
        if now >= bout.until || settled {
            match bout.phase {
                Phase::Omen => {
                    (bout.phase, bout.round, bout.until) = (Phase::Round, 1, now + ROUND);
                }
                Phase::Round => {
                    self.settle_round(&mut bout);
                    (bout.phase, bout.until) = (Phase::Reveal, now + REVEAL);
                }
                Phase::Reveal if !bout.over() => {
                    (bout.phase, bout.round, bout.until) = (Phase::Round, bout.round + 1, now + ROUND);
                    (bout.stretched, bout.by, bout.card) = (0.0, None, None);
                    bout.picks.clear();
                }
                Phase::Reveal if bout.gap == 1 => (bout.phase, bout.until, bout.by) = (Phase::Last, now + LAST, None),
                Phase::Reveal | Phase::Last => {
                    let lives = if bout.phase == Phase::Last { bout.steps > 0.5 } else { bout.gap > 0 };
                    self.bout_ends(&mut bout, lives);
                    (bout.phase, bout.until) = (Phase::Outcome, now + OUTCOME);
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

    // ------------------------------------------------------------------------------------------- what people do

    /// A person's choice for the round that is on, for the side they are on: one, and theirs to change till it closes.
    pub fn choose(&mut self, viewer: &str, shown: &str, side: usize, what: u8) -> bool {
        let Some(bout) = self.bouts.on.as_mut().filter(|bout| bout.phase == Phase::Round) else { return false };
        if side > HUNTS || what > 2 || bout.picks.len() >= PEOPLE && !bout.picks.contains_key(viewer) {
            return false;
        }
        bout.picks.insert(viewer.to_owned(), Pick { side: side as u8, what, name: shown.to_owned() });
        bout.by = Some((shown.to_owned(), side as u8));
        true
    }

    /// What a person may know of the round: what their own side chooses; and how well they have read the other so far.
    #[must_use]
    pub fn peek(&self, viewer: &str) -> Peek {
        let reader = self.bouts.readers.get(viewer).cloned().unwrap_or_default();
        let pick = self.bouts.on.as_ref().and_then(|bout| bout.picks.get(viewer).map(|pick| (pick, bout.marks_of(usize::from(pick.side)))));
        pick.map_or(Peek { side: u8::MAX, what: u8::MAX, marks: [0; 3], reader: reader.clone() }, |(pick, marks)| Peek { side: pick.side, what: pick.what, marks, reader })
    }

    /// Steps in the last chance, a few at a time. The more are on a side the less each of them does.
    pub fn step_on(&mut self, viewer: &str, shown: &str, side: usize, steps: u32) -> bool {
        let now = self.bouts.clock;
        let Some(bout) = self.bouts.on.as_mut().filter(|bout| bout.phase == Phase::Last && side <= HUNTS) else { return false };
        if bout.stepped.get(viewer).is_some_and(|last| now - last < STEPS_EVERY) || bout.stepped.len() >= PEOPLE && !bout.stepped.contains_key(viewer) {
            return false;
        }
        bout.stepped.insert(viewer.to_owned(), now);
        let crowd = (bout.stepped.len() as f32 / FEW).max(1.0);
        let force = STEP * steps.clamp(1, STEPS_AT_ONCE) as f32 / crowd;
        bout.steps += if side == SAVES { force } else { -force };
        bout.late[side] += force;
        bout.hand(side, shown, 0.1);
        bout.by = Some((shown.to_owned(), side as u8));
        true
    }

    /// What was paid for has been carried out: whatever it did to the world, it weighs in the round by what it costs.
    /// Called once an order, by whoever carries orders out; a card of the chase has done its own already.
    pub fn paid_push(&mut self, shown: &str, good: bool, stars: u32) {
        let now = self.bouts.clock;
        let Some(bout) = self.bouts.on.as_mut().filter(|bout| bout.phase != Phase::Outcome) else { return };
        let side = if good { SAVES } else { HUNTS };
        let paws = stars as f32 * PER_STAR * if good { 1.0 } else { -1.0 };
        if bout.phase == Phase::Last {
            bout.steps += paws * 0.2;
        } else {
            bout.laid.tilt = (bout.laid.tilt + paws).clamp(-2.0, 2.0);
        }
        bout.hand(side, shown, stars as f32 / 50.0);
        Self::answered_to(bout, now);
    }

    /// The other side has time to answer a card.
    fn answered_to(bout: &mut Bout, now: f64) {
        if bout.phase != Phase::Round {
            return;
        }
        let more = (ANSWER - bout.left(now)).min(STRETCHED - bout.stretched).max(0.0);
        (bout.until, bout.stretched) = (bout.until + more, bout.stretched + more);
    }

    /// A card of the chase, laid by `by`: it acts in the round that is on, or in the one to come.
    pub(crate) fn chase_card(&mut self, power: Power, by: &str) -> Result<(), Refused> {
        if !self.bouts.takes(power) {
            return Err(Refused::NoChase);
        }
        let now = self.bouts.clock;
        let Some(bout) = self.bouts.on.as_mut() else { return Err(Refused::NoChase) };
        match power {
            Power::Breath => bout.gap = (bout.gap + 1).min(AWAY),
            // It never catches by itself: the hunters have still to run it down.
            Power::Trap => bout.gap = (bout.gap - 1).max(1),
            Power::Fog => bout.laid.fog = true,
            Power::Bone => bout.laid.bone = true,
            Power::Aid => bout.laid.aid = true,
            _ => return Err(Refused::NoKind),
        }
        let (name, note) = power.words();
        bout.card = Some((by.to_owned(), name.to_owned(), note.to_owned()));
        bout.hand(if power.good() { SAVES } else { HUNTS }, by, power.stars() as f32 / 25.0);
        Self::answered_to(bout, now);
        let at = bout.at;
        self.events.push(Event::Cast { power, kind: None, by: by.to_owned(), at });
        self.done(power.good(), by);
        Ok(())
    }

    // ------------------------------------------------------------------------------------------- a round

    /// The move of a side: what most of its people chose, or with none what nature does.
    fn move_of(&mut self, bout: &Bout, side: usize) -> u8 {
        let marks = bout.marks_of(side);
        let most = marks.iter().copied().max().unwrap_or(0);
        if most == 0 {
            return if self.rng.chance(HABIT) { bout.habits[side] } else { self.rng.below(3) as u8 };
        }
        let led: Vec<u8> = (0..3).filter(|what| marks[usize::from(*what)] == most).collect();
        led[self.rng.below(led.len())]
    }

    /// The round is over: the moves meet, and the gap grows or shrinks.
    fn settle_round(&mut self, bout: &mut Bout) {
        let (hero, foe) = (self.move_of(bout, SAVES), self.move_of(bout, HUNTS));
        let laid = std::mem::take(&mut bout.laid);
        let met = meets(hero, foe);
        let mut delta: i32 = match met {
            0 => 1 + i32::from(hero == bout.best),
            1 => -1 - i32::from(hero == bout.worst),
            // Neither has won: whoever hunts comes a step nearer all the same.
            _ => -1,
        };
        if laid.aid && delta <= 0 {
            delta -= 1;
        }
        if laid.fog {
            delta = delta.max(0);
        }
        if laid.bone {
            delta = delta.max(1);
        }
        delta += laid.tilt as i32 + if self.rng.chance(laid.tilt.fract().abs()) { laid.tilt.signum() as i32 } else { 0 };
        let was = bout.gap;
        // It is decided in the last round and not before: till then it is neither caught nor clean away.
        let (least, most) = if bout.over() { (0, i32::from(PAWS)) } else { (1, AHEAD.max(bout.gap)) };
        bout.gap = (bout.gap + delta).clamp(least, most);
        (bout.delta, bout.chosen, bout.marks) = (bout.gap - was, Some([hero, foe]), [bout.marks_of(SAVES), bout.marks_of(HUNTS)]);
        if met == 0 {
            bout.won = Some(hero);
        }
        bout.way = bout.ways[usize::from(hero)];
        let words = bout.theme.words();
        let did = words.hero_did[usize::from(hero)][usize::from(!bout.female)];
        let paws = match bout.delta {
            0 => "вровень".to_owned(),
            n => format!("отрыв {}{}", if n > 0 { "+" } else { "−" }, n.abs()),
        };
        bout.told = format!("{}, а {} {did}: {paws}", words.foe_did[usize::from(foe)], bout.name);
        // Whoever chose what beat the other side has read it.
        let picks = std::mem::take(&mut bout.picks);
        bout.seer = None;
        for (viewer, pick) in &picks {
            let hit = if usize::from(pick.side) == SAVES { meets(pick.what, foe) == 0 } else { meets(hero, pick.what) == 1 };
            if hit {
                bout.hand(usize::from(pick.side), &pick.name, 1.0);
            }
            let readers = &mut self.bouts.readers;
            if readers.len() >= PEOPLE && !readers.contains_key(viewer) {
                continue;
            }
            let reader = readers.entry(viewer.clone()).or_default();
            reader.name.clone_from(&pick.name);
            (reader.hit, reader.seen) = (hit, reader.seen.saturating_add(1));
            if hit {
                (reader.read, reader.streak) = (reader.read.saturating_add(1), reader.streak.saturating_add(1));
                reader.best = reader.best.max(reader.streak);
            } else {
                reader.streak = 0;
            }
            if reader.streak >= SEER && bout.seer.as_ref().is_none_or(|(_, most)| reader.streak > *most) {
                bout.seer = Some((reader.name.clone(), reader.streak));
            }
        }
        // Kept till the next round begins, so that each may still be told of theirs.
        bout.picks = picks;
    }

    /// One second of it: where each runs, and what nature does in the last chance.
    fn bout_second(&mut self, bout: &mut Bout, now: f64) {
        if bout.phase == Phase::Outcome {
            return;
        }
        let until = self.time + 2.5;
        let runs = bout.theme.runs() && bout.phase != Phase::Omen;
        // On the way it has chosen, and about the place once it is there; and never far from where it began.
        let ahead = bout.way - bout.at;
        let to = if ahead.length() > 160.0 && bout.at.distance(bout.ground) < 1400.0 {
            bout.at + ahead.normalize_or(Vec2::X) * 320.0
        } else {
            bout.way = bout.ground + Vec2::from_angle(now as f32 * 0.45) * 320.0;
            bout.way
        };
        let to = self.nearest_land(if bout.phase == Phase::Omen { bout.ground } else { to }, 260.0).unwrap_or(bout.ground);
        self.sent(bout.hero, to, runs, until);
        if (now as u64).is_multiple_of(4) || (4.0..5.0).contains(&bout.left(now)) && bout.phase == Phase::Omen {
            self.bring_foes(bout);
        }
        // What the paws say is what is seen: each is a stretch of ground between them.
        let gap = if bout.phase == Phase::Omen { 330.0 } else { 62.0 + 74.0 * bout.gap as f32 };
        for (n, id) in bout.foes.clone().into_iter().enumerate() {
            let Some(from) = self.animals.iter().find(|a| a.id == id).map(|a| a.at) else { continue };
            let gap = if bout.theme == Theme::Duel { if (now as u64).is_multiple_of(2) { 24.0 } else { 110.0 } } else { gap };
            let side = (from - bout.at).normalize_or(Vec2::X).rotate(Vec2::from_angle([0.0, 0.5, -0.5, 0.9][n % 4]));
            let to = bout.at + side * (gap + 26.0 * n as f32);
            self.sent(id, to, bout.theme != Theme::Foster && (runs || from.distance(to) > 420.0 || bout.theme == Theme::Duel), until);
        }
        self.write_name(bout.hero, 3.0);
        if bout.phase == Phase::Last {
            let late = bout.late;
            for side in [SAVES, HUNTS] {
                bout.late[side] *= 0.6;
                let people = bout.by.is_some() && late[side] > 0.004;
                if !people {
                    let force = (NATURE_STEPS + NATURE_ANSWERS * late[1 - side] * 0.4) * self.rng.between(0.3, 1.7);
                    bout.steps += if side == SAVES { force } else { -force };
                }
            }
        }
    }

    fn sent(&mut self, id: u32, to: Vec2, run: bool, until: f64) {
        if let Some(a) = self.animals.iter_mut().find(|a| a.id == id && a.health > 0.0) {
            a.tale.led = Some(Led { to, run, until });
        }
    }

    // ------------------------------------------------------------------------------------------- how it ends

    /// It is decided, and done in the world for good.
    fn bout_ends(&mut self, bout: &mut Bout, lives: bool) {
        let same = || self.animals.iter().filter(|a| a.kind == bout.kind && a.health > 0.0);
        let scarce = same().count() < KIND_AT_LEAST || same().filter(|a| a.female == bout.female && a.grown()).count() < 2;
        // A pack with young of its own is sometimes stayed by them.
        let pack = bout.foes.first().and_then(|id| self.animals.iter().find(|a| a.id == *id)).map(|a| (a.kind, a.group));
        let cub = pack.is_some_and(|(kind, group)| kind == Kind::Wolf && group != 0 && self.animals.iter().any(|a| a.group == group && !a.grown() && a.health > 0.0));
        let mercy = !lives && bout.theme == Theme::Hunt && cub && self.rng.chance(0.3);
        let away = lives && bout.gap >= AWAY;
        bout.lives = lives || mercy || scarce && bout.theme.deadly() || !bout.theme.deadly();
        bout.fell = !bout.lives;
        let (she, name) = (bout.female, bout.name.clone());
        let herd = self.animals.iter().find(|a| a.id == bout.hero).map_or(0, |a| self.scratch.groups.get(&a.group).map_or(0, |group| group.2));
        let hunted = matches!(bout.theme, Theme::Hunt | Theme::Burrow);
        let mut hurt_foe = 0;
        let (title, after) = match bout.theme {
            Theme::Duel if lives => (format!("{name} {} верх", by(she, "взяла", "взял")), format!("{} уходит", bout.foe)),
            Theme::Duel => (format!("{name} отступает"), format!("Стадо за соперником: {}", bout.foe)),
            Theme::Foster if lives => (format!("{name} больше не {}", by(she, "одна", "один")), format!("{} принимает чужого малыша", bout.foe)),
            Theme::Foster => (format!("{name} снова {}", by(she, "одна", "один")), "Мать ушла к своим".to_owned()),
            _ if mercy => (format!("{name} {}", by(she, "отпущена", "отпущен")), "Волчонок встал между ними".to_owned()),
            _ if bout.fell => (format!("{name} {}", by(she, "погибла", "погиб")), if bout.gap == 1 { "Не хватило одного шага".to_owned() } else { String::new() }),
            _ if !lives => (format!("{name} едва {}", by(she, "жива", "жив")), "Из последних: остров сберёг".to_owned()),
            Theme::Hunt if away && bout.won == Some(2) && herd >= 4 => {
                hurt_foe = bout.foes.first().copied().unwrap_or(0);
                (format!("{name} {}", by(she, "спасена", "спасён")), "Стадо обернулось на охотников".to_owned())
            }
            Theme::Hunt if away && bout.won == Some(0) => {
                hurt_foe = bout.foes.first().copied().unwrap_or(0);
                (format!("{name} {}", by(she, "ушла", "ушёл")), "Охотник сорвался в воду".to_owned())
            }
            Theme::Hunt if !away && bout.child != 0 && she => (format!("{name} ранена, но жива"), "Мать увела охотников от малыша".to_owned()),
            Theme::Hunt if !away && self.season == 1 => (format!("{name} {}", by(she, "ранена, но жива", "ранен, но жив")), "Перемирие у воды: охотники отступили".to_owned()),
            _ if away => (format!("{name} {}", by(she, "ушла", "ушёл")), "И следа не осталось".to_owned()),
            _ => (format!("{name} {}", by(she, "ранена, но жива", "ранен, но жив")), if bout.gap == 1 { "Спас последний шаг".to_owned() } else { String::new() }),
        };
        (bout.title, bout.after) = (title, after);
        let side = if lives { SAVES } else { HUNTS };
        let hand = bout.hands[side].iter().max_by(|a, b| a.1.total_cmp(b.1)).map(|(name, _)| name.clone());
        bout.decided = hand.map_or_else(|| "Так решила природа".to_owned(), |hand| format!("Решающая рука: {hand}"));
        self.carry_out(bout, [lives, away], hurt_foe, hunted);
        bout.next = self.whom_next(bout);
        self.events.push(Event::Bout { title: bout.title.clone(), by: bout.decided.clone(), lives: bout.lives, hero: bout.hero, at: bout.at });
    }

    /// What has been decided, in the world itself.
    fn carry_out(&mut self, bout: &Bout, [won, away]: [bool; 2], hurt_foe: u32, hunted: bool) {
        let (time, foe, lost) = (self.time, bout.foes.first().copied().unwrap_or(0), bout.fell);
        let nick = bout.won.map_or("", |what| bout.theme.words().nick[usize::from(what)][usize::from(!bout.female)]);
        if let Some(hero) = self.animals.iter_mut().find(|a| a.id == bout.hero) {
            if lost {
                (hero.health, hero.cause, hero.past.slain_by) = (0.0, bout.theme.cause(), if hunted { foe } else { 0 });
                self.tally.kills += u64::from(hunted && foe != 0);
            } else {
                hero.tale.scars = hero.tale.scars.saturating_add(u16::from(bout.theme.deadly()));
                if bout.theme.deadly() {
                    hero.past.mark(time, Moment::Stood { from: bout.foe.clone() });
                }
                hero.health = if won && away { 100.0 } else { hero.health.min(48.0) };
                if won && away {
                    // What it came through makes it stronger, and its young after it; and it has a name for it.
                    hero.genes.speed = (hero.genes.speed * 1.05).min(1.4);
                    hero.genes.sense = (hero.genes.sense * 1.05).min(1.4);
                    if !nick.is_empty() && hero.tale.nick.is_empty() && hero.tale.title.is_empty() {
                        hero.tale.nick = format!("{} {nick}", hero.name());
                    }
                }
                if hunted {
                    hero.tale.escapes = hero.tale.escapes.saturating_add(1);
                }
            }
            hero.tale.noted_until = time + 40.0;
        }
        let far = self.nearest_land(bout.at + (bout.way - bout.at).normalize_or(Vec2::X) * 500.0, 300.0).unwrap_or(bout.ground);
        match bout.theme {
            Theme::Duel => self.duel_done(bout, won, far),
            Theme::Foster if won => {
                let mother = self.animals.iter().find(|a| a.id == foe).map(|a| (a.group, a.at));
                if let (Some((group, at)), Some(child)) = (mother, self.animals.iter_mut().find(|a| a.id == bout.hero)) {
                    (child.tale.orphan, child.tale.mother, child.group, child.health) = (false, foe, group, 100.0);
                    child.tale.led = Some(Led { to: at, run: false, until: time + 8.0 });
                }
            }
            Theme::Foster => {}
            _ => {
                self.sent(bout.hero, far, true, time + 5.0);
                for (n, id) in bout.foes.clone().into_iter().enumerate() {
                    if let Some(a) = self.animals.iter_mut().find(|a| a.id == id) {
                        if lost {
                            (a.doing, a.goal, a.tale.led) = (Doing::Eat, bout.at, None);
                            a.tale.kills = a.tale.kills.saturating_add(u16::from(n == 0));
                        } else {
                            // It has not forgotten, and comes for the same one again.
                            a.tale.grudge = bout.hero;
                            if id == hurt_foe {
                                a.health = a.health.min(40.0);
                            }
                        }
                    }
                    if !lost {
                        let to = self.nearest_land(bout.at - (far - bout.at).normalize_or(Vec2::X) * 650.0, 300.0).unwrap_or(bout.at);
                        self.sent(id, to, true, time + 7.0);
                    }
                }
                if lost && let Some(child) = self.animals.iter_mut().find(|a| a.id == bout.child && a.health > 0.0) {
                    (child.tale.orphan, child.tale.grudge) = (true, foe);
                }
            }
        }
    }

    /// The winner of a duel has the herd's young for a year; the beaten one leaves, and lives.
    fn duel_done(&mut self, bout: &Bout, won: bool, far: Vec2) {
        let (time, rival) = (self.time, bout.foes.first().copied().unwrap_or(0));
        let (winner, loser) = if won { (bout.hero, rival) } else { (rival, bout.hero) };
        if let Some(a) = self.animals.iter_mut().find(|a| a.id == winner) {
            a.tale.wins = a.tale.wins.saturating_add(1);
            (a.tale.champion_until, a.health) = (time + f64::from(crate::YEAR), a.health.max(70.0));
        }
        if let Some(a) = self.animals.iter_mut().find(|a| a.id == loser) {
            (a.health, a.tale.grudge) = (a.health.min(45.0), winner);
        }
        self.sent(loser, far, true, time + 7.0);
    }

    /// Whom those who chose may take under their care now: the orphan, or the one that won; and the hero that lives.
    fn whom_next(&self, bout: &Bout) -> Option<(u32, String)> {
        let free = |id: u32| self.animals.iter().find(|a| a.id == id && a.health > 0.0 && a.ward.is_none());
        if !bout.fell {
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

    // ------------------------------------------------------------------------------------------- how it begins

    /// Finds something for a bout to be about: of another sort than the last, if the world has it. False when there is
    /// nothing.
    fn bout_begins(&mut self) -> bool {
        let last = self.bouts.theme;
        let mut others = [Theme::Duel, Theme::Flood, Theme::Night, Theme::Foster];
        for n in (1..others.len()).rev() {
            others.swap(n, self.rng.below(n + 1));
        }
        // A hunt is every other one of them, and any time when there is nothing else.
        if matches!(last, Some(Theme::Hunt | Theme::Burrow | Theme::Fire)) || self.rng.chance(0.35) {
            for theme in others.into_iter().filter(|theme| Some(*theme) != last) {
                let found = match theme {
                    Theme::Duel => self.duel_for(),
                    Theme::Flood => self.flood_for(),
                    Theme::Night => self.night_for(),
                    _ => self.foster_for(),
                };
                if let Some((hero, foes, line)) = found {
                    return self.begins(theme, hero, foes, line);
                }
            }
        }
        self.hunt_begins()
    }

    fn may_star(&self, a: &Animal) -> bool {
        a.health > 0.0 && a.age < 0.92 * a.kind.life().dies_by && !self.riddle(a) && !self.passing(a) && !self.bouts.lately.contains(&a.id) && !self.veiled(island_core::Land::hex_of(a.at))
    }

    fn duel_for(&mut self) -> Option<(u32, Vec<u32>, String)> {
        let males: Vec<&Animal> = self.animals.iter().filter(|a| matches!(a.kind, Kind::Deer | Kind::Wolf) && !a.female && a.grown() && a.health > 50.0 && self.may_star(a)).collect();
        let pairs: Vec<(&Animal, &Animal)> = males
            .iter()
            .flat_map(|a| males.iter().map(move |b| (*a, *b)))
            .filter(|(a, b)| a.id != b.id && a.kind == b.kind && a.name() != b.name() && a.at.distance(b.at) < 900.0 && self.isle_at(a.at) == self.isle_at(b.at))
            .take(60)
            .collect();
        let found = pairs.iter().max_by_key(|(a, _)| u32::from(a.ward.is_some()) * 2 + u32::from(!a.tale.title.is_empty()))?;
        let (a, b) = found;
        Some((a.id, vec![b.id], format!("{} и {} сошлись за {}", a.name(), b.name(), if a.kind == Kind::Wolf { "стаю" } else { "стадо" })))
    }

    fn flood_for(&mut self) -> Option<(u32, Vec<u32>, String)> {
        // Only where there is water to rise, and not in a drought.
        if self.sky.level < -0.3 {
            return None;
        }
        let near: Vec<&Animal> = self.animals.iter().filter(|a| matches!(a.kind, Kind::Deer | Kind::Fox | Kind::Wolf) && self.may_star(a) && self.water_within(a.at, 420.0)).collect();
        let a = near.get(self.rng.below(near.len().max(1)))?;
        Some((a.id, Vec::new(), format!("Вода поднялась. На том берегу {}", a.name())))
    }

    fn night_for(&mut self) -> Option<(u32, Vec<u32>, String)> {
        if !self.sky.night(self.time) {
            return None;
        }
        let young = self.animals.iter().filter(|a| a.age < 60.0 && !a.grown() && !a.tale.orphan && matches!(a.kind, Kind::Deer | Kind::Wolf | Kind::Fox) && self.may_star(a));
        let a = young.min_by(|a, b| a.age.total_cmp(&b.age))?;
        Some((a.id, Vec::new(), format!("Первая ночь. {} не спит", a.name())))
    }

    fn foster_for(&mut self) -> Option<(u32, Vec<u32>, String)> {
        let orphan = self.animals.iter().find(|a| a.tale.orphan && !a.grown() && self.may_star(a))?;
        let kin = self.animals.iter().filter(|b| b.kind == orphan.kind && b.female && b.grown() && b.health > 40.0 && b.id != orphan.id && self.isle_at(b.at) == self.isle_at(orphan.at));
        let mother = kin.min_by(|a, b| a.at.distance_squared(orphan.at).total_cmp(&b.at.distance_squared(orphan.at))).filter(|b| b.at.distance(orphan.at) < REACH)?;
        Some((orphan.id, vec![mother.id], format!("{} без матери. Рядом {}", orphan.name(), mother.name())))
    }

    /// One with something to lose, and what comes for it.
    fn hunt_begins(&mut self) -> bool {
        let mut best: Option<(f32, u32, Stake, Vec<u32>)> = None;
        for index in 0..self.animals.len() {
            let a = &self.animals[index];
            if !self.may_star(a) {
                continue;
            }
            let Some(stake) = self.stake(a) else { continue };
            let foes = self.foes_of(a);
            let ready = match foes.len() {
                0 => 0.0,
                1 => 5.0,
                _ => 6.0,
            };
            let worth = 2.0 * stake as u8 as f32 + ready;
            let worth = worth + self.rng.between(0.0, 6.0);
            if best.as_ref().is_none_or(|(most, ..)| worth > *most) {
                best = Some((worth, self.animals[index].id, stake, foes));
            }
        }
        let Some((_, id, stake, foes)) = best else { return false };
        let Some(hero) = self.animals.iter().find(|a| a.id == id) else { return false };
        let theme = match (foes.is_empty(), hero.kind) {
            (true, _) => Theme::Fire,
            (false, Kind::Hare | Kind::Grouse) => Theme::Burrow,
            _ => Theme::Hunt,
        };
        let child = self.child_of(hero);
        let foe = foes.first().and_then(|id| self.animals.iter().find(|a| a.id == *id));
        let line = Self::hunt_line(hero, stake, foe, child);
        self.begins(theme, id, foes, line)
    }

    fn child_of(&self, a: &Animal) -> Option<&Animal> {
        let young = self.animals.iter().filter(|c| c.tale.mother == a.id && !c.grown() && c.health > 0.0);
        young.min_by(|x, y| x.at.distance_squared(a.at).total_cmp(&y.at.distance_squared(a.at)))
    }

    fn begins(&mut self, theme: Theme, id: u32, foes: Vec<u32>, line: String) -> bool {
        let Some(hero) = self.animals.iter().find(|a| a.id == id) else { return false };
        let (name, female, kind, at) = (hero.name().to_owned(), hero.female, hero.kind, hero.at);
        let child = if theme.runs() { self.child_of(hero).map_or(0, |c| c.id) } else { 0 };
        let first = foes.first().and_then(|id| self.animals.iter().find(|a| a.id == *id));
        let foe = match (theme, first) {
            (Theme::Duel | Theme::Foster, Some(foe)) => foe.name().to_owned(),
            (Theme::Hunt | Theme::Burrow, Some(foe)) if foe.kind == Kind::Wolf => "Волки".to_owned(),
            (Theme::Hunt | Theme::Burrow, _) => "Лиса".to_owned(),
            (Theme::Flood, _) => "Река".to_owned(),
            (Theme::Night, _) => "Ночь".to_owned(),
            _ => "Огонь".to_owned(),
        };
        // A pack, and whoever is hunted, has a liking of its own, the same each time they are met.
        let liking = first.map_or(self.bouts.count, |a| if a.group == 0 { a.id } else { a.group }) % 3;
        let from = first.map_or(at + Vec2::from_angle(id as f32) * 300.0, |foe| foe.at);
        let straight = at + (at - from).normalize_or(Vec2::X) * 600.0;
        // Where each move leads, and which of them the place makes the better.
        let water = self.water_near(at, id, &[]).filter(|p| p.distance(at) < 1100.0);
        let wood = (0..32).map(|n| at + Vec2::from_angle(n as f32 * 0.79) * (240.0 + 110.0 * (n / 8) as f32)).find(|p| self.walkable(*p) && self.ground(*p) == Ground::Forest);
        let herd = self.scratch.groups.iter().filter(|(_, (herd, _, many))| *herd == kind && *many >= 4).map(|(_, (_, middle, _))| *middle).min_by(|a, b| a.distance_squared(at).total_cmp(&b.distance_squared(at))).filter(|p| p.distance(at) < 1200.0);
        let ways = [water.unwrap_or(straight), wood.unwrap_or(straight + Vec2::new(0.0, 300.0)), herd.unwrap_or(straight - Vec2::new(0.0, 300.0))];
        let near = [water, wood, herd].map(|way| way.map_or(f32::MAX, |p| p.distance(at)));
        let best = if theme == Theme::Hunt && near.iter().any(|far| *far < 900.0) {
            near.iter().enumerate().min_by(|a, b| a.1.total_cmp(b.1)).map_or(0, |(what, _)| what as u8)
        } else {
            self.rng.below(3) as u8
        };
        let worst = (best + 1 + self.rng.below(2) as u8) % 3;
        if theme == Theme::Fire {
            self.ignite(at + Vec2::new(420.0, 60.0));
        }
        let now = self.bouts.clock;
        let bouts = &mut self.bouts;
        bouts.count += 1;
        (bouts.next, bouts.theme) = (now + EVERY, Some(theme));
        bouts.lately.push_back(id);
        if bouts.lately.len() > RESTS {
            bouts.lately.pop_front();
        }
        bouts.on = Some(Bout {
            n: bouts.count, hero: id, name, female, kind, theme, phase: Phase::Omen, round: 0, foes, foe, child, line, ground: at, at, ways, way: straight, until: now + OMEN, stretched: 0.0,
            gap: START, best, worst, habits: [(id % 3) as u8, liking as u8], picks: BTreeMap::new(), by: None, laid: Laid::default(), card: None, chosen: None, marks: [[0; 3]; 2], delta: 0,
            told: String::new(), steps: 0.5, stepped: BTreeMap::new(), late: [0.0; 2], hands: [BTreeMap::new(), BTreeMap::new()], won: None, lives: false, fell: false, title: String::new(),
            after: String::new(), decided: String::new(), next: None, seer: None,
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

    /// What is told as a hunt begins. Names are never declined: who comes, and then who is in its way.
    fn hunt_line(hero: &Animal, stake: Stake, foe: Option<&Animal>, child: Option<&Animal>) -> String {
        let name = hero.name();
        let comes = match foe.map(|foe| foe.kind) {
            Some(Kind::Wolf) => "Волки взяли след",
            Some(_) => "Лиса вышла на охоту",
            None => "Огонь подходит всё ближе",
        };
        let whom = match stake {
            Stake::Grudge => {
                return match foe {
                    Some(foe) => format!("Старая вражда. {} и {name} встретились снова", foe.name()),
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

    fn bout(world: &World) -> &Bout {
        world.bouts.on.as_ref().expect("a bout")
    }

    #[test]
    fn each_move_beats_one_loses_to_one_and_is_even_with_one() {
        for hero in 0..3 {
            let mut met = [0, 1, 2].map(|foe| meets(hero, foe));
            met.sort_unstable();
            assert_eq!(met, [0, 1, 2]);
            assert_eq!((meets(hero, hero), meets((hero + 1) % 3, hero)), (0, 1), "as the words of every theme are written");
        }
        for theme in [Theme::Hunt, Theme::Burrow, Theme::Fire, Theme::Duel, Theme::Flood, Theme::Night, Theme::Foster] {
            let words = theme.words();
            assert!(words.hero.iter().chain(&words.foe).all(|word| word.chars().count() <= 8 && word.split(' ').count() <= 2), "{theme:?}: one glance is enough");
        }
    }

    /// How often it lives of so many bouts settled with no world about them: `plays` tells which sides are played well,
    /// that is, against what the other likes best.
    fn alive(plays: [bool; 2]) -> f32 {
        let mut world = at(Phase::Omen, 7);
        let begun = bout(&world).clone();
        let mut lived = 0;
        const BOUTS: u32 = 4000;
        for n in 0..BOUTS {
            let mut one = begun.clone();
            (one.theme, one.best) = (Theme::Hunt, (n % 3) as u8);
            one.worst = (one.best + 1 + (n / 3 % 2) as u8) % 3;
            one.habits = [(n / 6 % 3) as u8, (n / 18 % 3) as u8];
            for round in 1..=ROUNDS {
                one.round = round;
                one.picks.clear();
                if plays[SAVES] {
                    one.picks.insert("a".to_owned(), Pick { side: 0, what: one.habits[HUNTS], name: "Аня".to_owned() });
                }
                if plays[HUNTS] {
                    one.picks.insert("b".to_owned(), Pick { side: 1, what: (one.habits[SAVES] + 2) % 3, name: "Боря".to_owned() });
                }
                world.settle_round(&mut one);
                if one.over() {
                    break;
                }
            }
            if one.gap == 1 {
                // The last chance, with the tapping of one hand: three steps a second.
                (one.phase, one.by) = (Phase::Last, Some((String::new(), 0)));
                for _ in 0..LAST as u32 {
                    for side in [SAVES, HUNTS] {
                        if plays[side] {
                            one.steps += STEP * 3.0 * if side == SAVES { 1.0 } else { -1.0 };
                            one.late[side] += STEP * 3.0;
                        }
                    }
                    world.bout_second(&mut one, 1.0);
                }
                lived += u32::from(one.steps > 0.5);
            } else {
                lived += u32::from(one.gap > 0);
            }
        }
        lived as f32 / BOUTS as f32
    }

    #[test]
    fn it_lives_a_little_oftener_than_not_and_playing_well_tells() {
        let (none, saved, hunted) = (alive([false, false]), alive([true, false]), alive([false, true]));
        assert!((0.5..0.62).contains(&none), "no one plays: {none}");
        assert!((0.7..0.82).contains(&saved), "only those who save: {saved}");
        assert!((0.28..0.42).contains(&hunted), "only those who hunt: {hunted}");
    }

    #[test]
    fn the_first_comes_within_two_minutes_and_one_always_ends_and_another_comes() {
        for seed in [7, 300] {
            let mut world = World::new(seed, 1);
            live(&mut world, FIRST + OMEN + 6.0);
            let first = bout(&world).clone();
            assert_eq!((first.n, first.phase, first.round), (1, Phase::Round, 1), "seed {seed}");
            for id in &first.foes {
                let foe = world.animals.iter().find(|a| a.id == *id).expect("a hunter");
                assert!(foe.at.distance(first.at) < 700.0, "seed {seed}: it is near its prey by now");
            }
            live(&mut world, 3.0 * (ROUND + REVEAL) + LAST + OUTCOME);
            assert!(world.bouts.on.is_none() && world.bouts.next_in() > 60.0, "seed {seed}");
            live(&mut world, EVERY);
            assert_eq!(world.bouts.count, 2);
        }
    }

    #[test]
    fn a_person_has_one_choice_a_round_and_may_change_it_till_it_closes() {
        let mut world = at(Phase::Omen, 7);
        assert!(!world.choose("a", "Аня", SAVES, 0), "not before the round");
        live(&mut world, OMEN + 1.0);
        for what in [0, 1, 2, 2, 1] {
            assert!(world.choose("a", "Аня", SAVES, what));
        }
        assert!(world.choose("b", "Боря", HUNTS, 2) && !world.choose("c", "Вова", 2, 0) && !world.choose("c", "Вова", SAVES, 3));
        assert_eq!((bout(&world).people(SAVES), bout(&world).marks_of(SAVES)), (1, [0, 1, 0]), "one, the last of them");
        let told = world.bout_told().expect("told");
        assert_eq!((told.people, told.marks, told.chosen), ([1, 1], [[0; 3]; 2], None), "how many chose is told, and not what");
        assert_eq!((world.peek("a").marks, world.peek("b").marks, world.peek("d").side), ([0, 1, 0], [0, 0, 1], u8::MAX), "each knows of their own side");
        // On the other side they are not on the first.
        assert!(world.choose("a", "Аня", HUNTS, 0) && bout(&world).people(SAVES) == 0);
        world.choose("a", "Аня", SAVES, 1);
        live(&mut world, ROUND);
        let told = world.bout_told().expect("told");
        assert_eq!((told.phase, told.chosen, told.marks), (3, Some([1, 2]), [[0, 1, 0], [0, 0, 1]]));
        assert_eq!(meets(1, 2), 2);
        assert!(!world.choose("a", "Аня", SAVES, 0), "it is closed");
        assert_eq!((world.peek("a").reader.seen, world.peek("a").reader.read), (1, 0));
    }

    #[test]
    fn a_card_acts_in_its_round_and_leaves_time_to_answer() {
        let mut world = at(Phase::Round, 7);
        world.bouts.on.as_mut().expect("a bout").theme = Theme::Flood;
        assert_eq!(world.cast(Power::Bone, None, "Аня", Vec2::ZERO), Err(Refused::NoChase), "a river does not gnaw");
        world.bouts.on.as_mut().expect("a bout").theme = Theme::Hunt;
        let (gap, at) = (bout(&world).gap, Vec2::ZERO);
        world.cast(Power::Breath, None, "Аня", at).expect("a card");
        assert_eq!(bout(&world).gap, gap + 1);
        world.cast(Power::Trap, None, "Вася", at).expect("a card");
        world.cast(Power::Trap, None, "Вася", at).expect("a card");
        world.cast(Power::Trap, None, "Вася", at).expect("a card");
        assert_eq!(bout(&world).gap, 1, "it never catches by itself");
        while bout(&world).left(world.bouts.clock) > 1.0 {
            live(&mut world, 0.5);
        }
        world.cast(Power::Bone, None, "Аня", at).expect("a card");
        assert!((bout(&world).left(world.bouts.clock) - ANSWER).abs() < 0.2);
        for _ in 0..20 {
            world.paid_push("Вася", false, 5);
            live(&mut world, 1.0);
            if bout(&world).phase != Phase::Round {
                break;
            }
        }
        assert_eq!(bout(&world).phase, Phase::Reveal, "it is not put off for ever");
        while world.bouts.open() {
            live(&mut world, 1.0);
        }
        assert_eq!(world.cast(Power::Breath, None, "Аня", at), Err(Refused::NoChase), "nothing to lay it into: it is paid back");
    }

    #[test]
    fn a_bone_wins_the_round_and_what_is_paid_weighs_by_its_price() {
        let mut world = at(Phase::Round, 7);
        for foe in 0..3 {
            let mut one = bout(&world).clone();
            one.picks.insert("b".to_owned(), Pick { side: 1, what: foe, name: "Боря".to_owned() });
            one.laid = Laid { bone: true, aid: true, ..Laid::default() };
            world.settle_round(&mut one);
            assert!(one.delta >= 1, "{}", one.told);
        }
        world.paid_push("Вася", false, 100);
        world.paid_push("Аня", true, 50);
        assert!((bout(&world).laid.tilt + 0.5).abs() < 1e-5);
    }

    #[test]
    fn a_bout_never_ends_a_kind() {
        for seed in [7, 8, 9] {
            let mut world = at(Phase::Round, seed);
            let hero = bout(&world).clone();
            let mut left = 3;
            world.animals.retain(|a| {
                a.kind != hero.kind || a.id == hero.hero || {
                    left -= 1;
                    left >= 0
                }
            });
            world.look();
            for _ in 0..30 {
                let mut lost = hero.clone();
                lost.gap = 0;
                world.bout_ends(&mut lost, false);
                assert!(world.animals.iter().any(|a| a.id == hero.hero && a.health > 0.0), "seed {seed}: {}", lost.title);
            }
        }
    }

    #[test]
    fn one_that_is_caught_is_dead_and_nothing_else_ends_it_before() {
        let mut world = at(Phase::Round, 7);
        let id = bout(&world).hero;
        world.animals.iter_mut().find(|a| a.id == id).expect("the hero").health = 0.0;
        world.step();
        assert!(world.animals.iter().any(|a| a.id == id), "a blow from elsewhere does not decide it");
        let mut lost = bout(&world).clone();
        (lost.theme, lost.gap) = (Theme::Burrow, 0);
        world.bout_ends(&mut lost, false);
        assert!(lost.fell && !lost.lives);
        lost.phase = Phase::Outcome;
        world.bouts.on = Some(lost);
        world.step();
        assert!(!world.animals.iter().any(|a| a.id == id));
    }

    #[test]
    fn every_theme_ends_both_ways_in_words_that_read() {
        let mut world = at(Phase::Round, 7);
        let begun = bout(&world).clone();
        for theme in [Theme::Hunt, Theme::Burrow, Theme::Fire, Theme::Duel, Theme::Flood, Theme::Night, Theme::Foster] {
            for (gap, lives) in [(5, true), (3, true), (1, true), (1, false)] {
                for won in [None, Some(0), Some(1), Some(2)] {
                    let mut end = Bout { theme, gap, won, foe: "Гром".to_owned(), child: 0, ..begun.clone() };
                    end.hero = world.animals.iter().find(|a| a.kind == begun.kind && a.health > 0.0 && !end.foes.contains(&a.id)).expect("one more").id;
                    world.bout_ends(&mut end, lives);
                    assert!(end.title.starts_with(&end.name) && end.title.chars().count() <= 60, "{}", end.title);
                    assert!(!end.after.contains("  ") && !end.decided.is_empty());
                    assert!(end.lives || theme.deadly() && !lives, "{theme:?}: {}", end.title);
                    world.animals.iter_mut().for_each(|a| a.health = a.health.max(60.0));
                }
            }
        }
    }

    #[test]
    fn a_bout_goes_on_after_a_restart_and_one_with_no_hero_is_dropped() {
        let mut world = at(Phase::Round, 7);
        world.choose("a", "Аня", SAVES, 1);
        let mut back = World::load(&world.save()).expect("a save");
        assert_eq!(back.bouts, world.bouts);
        live(&mut back, 3.0 * (ROUND + REVEAL) + LAST + OUTCOME);
        assert!(back.bouts.on.is_none());
        let hero = bout(&world).hero;
        world.animals.retain(|a| a.id != hero);
        world.look();
        live(&mut world, 1.0);
        assert!(world.bouts.on.is_none() && world.bouts.next_in() > 30.0);
    }

    #[test]
    fn whoever_reads_the_other_side_has_it_on_their_record() {
        let mut world = at(Phase::Round, 7);
        let mut one = bout(&world).clone();
        for n in 1..=4 {
            // The hunters' one hand does the same each time, and is read.
            one.picks = BTreeMap::from([("a".to_owned(), Pick { side: 0, what: 1, name: "Аня".to_owned() }), ("b".to_owned(), Pick { side: 1, what: 1, name: "Боря".to_owned() })]);
            world.settle_round(&mut one);
            let reader = &world.bouts.readers["a"];
            assert_eq!((reader.read, reader.seen, reader.streak, reader.hit), (n, n, n, true));
        }
        assert_eq!(one.seer, Some(("Аня".to_owned(), 4)));
        assert_eq!((world.bouts.readers["b"].read, world.bouts.readers["b"].seen), (0, 4));
    }
}
