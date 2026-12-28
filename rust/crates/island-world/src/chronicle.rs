//! What the world remembers of late: who did what to it, who died and of what, whose hunter took two of one
//! family. All of it is plain lists of bounded length, kept with the world, written by what happens and asked in a
//! few steps; nothing in it is guessed and none of it touches how the world lives or draws on its chance.

use crate::animal::{Animal, Cause};
use crate::fate::Omen;
use crate::lines::Kin;
use crate::lives::{called, doing_of, nothing, when, Grief, Moment, Past, Story};
use crate::sky::Sky;
use crate::tell::{self, capital};
use crate::{Event, Power, Stage, World, NATURE, VOTE};
use island_core::{Kind, Land, Vec2};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

const NOTES: usize = 300;
const GRAVES: usize = 120;
const KILLS: usize = 300;
const CASTS: usize = 40;
/// Seconds after a power within which what it does is laid to it, and how far from its place a fire or a meteor is.
const FIRE_BLAME: f64 = 180.0;
const PLAGUE_BLAME: f64 = 120.0;
const DROUGHT_BLAME: f64 = 130.0;
const FROST_BLAME: f64 = 70.0;
const PACK_BLAME: f64 = 600.0;
const REACH: f32 = 600.0;
/// How far a meteor is felt by those it did not kill.
const FELT: f32 = 540.0;
/// Seconds away from fire after which an animal has come out of it.
const OUT_OF_FIRE: f64 = 12.0;
/// The age by which one has lived a winter that was there with it.
const A_WINTER: f32 = 60.0;
/// Seconds between obituaries of those that no one keeps.
const OBITUARIES: f64 = 90.0;
/// Seconds in which a harm comes to weigh half, what a mere sending of an ill power weighs against one death laid to
/// it, and the least that is told of when the world dies.
const HARM_HALVES: f64 = 240.0;
const SENT: f32 = 4.0;
const HARM_TOLD: f32 = 1.0;
const HARMS: usize = 60;

/// Something worth remembering, of an animal or of the whole world.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Deed {
    Cast(Power),
    Adopted,
    /// A line passed to one of that kin, slept, woke, or waits for its kind to come back.
    Heir(Kin),
    Slept,
    Woke,
    Waits,
    /// Young born to one that a viewer keeps.
    Born,
    /// A death of one kept by a viewer, or the oldest of its kind, or the last.
    Died(Cause),
    Orphaned,
    Oldest,
    Last,
    /// A hunter took the second of one family.
    Feud,
    Gone,
    Back,
    Stage(Stage),
    /// A rare turn of the whole world, or a secret found by a viewer.
    Omen(Omen),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Note {
    pub at: f64,
    pub what: Deed,
    pub place: Vec2,
    #[serde(default, skip_serializing_if = "nothing")]
    pub kind: Option<Kind>,
    /// Whom it is of, by number and name; 0 and nothing for the whole world's.
    #[serde(default, skip_serializing_if = "nothing")]
    pub who: u32,
    #[serde(default, skip_serializing_if = "nothing")]
    pub name: String,
    /// The viewer who did it, or whose animal it is.
    #[serde(default, skip_serializing_if = "nothing")]
    pub by: Option<String>,
}

/// One lately dead.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Grave {
    pub id: u32,
    pub kind: Kind,
    pub female: bool,
    pub name: String,
    pub at: f64,
    pub place: Vec2,
    pub cause: Cause,
    pub grown: bool,
    /// The hunter that took it and its kind.
    #[serde(default, skip_serializing_if = "nothing")]
    pub hunter: Option<(u32, Kind)>,
    /// The viewer it was laid to.
    #[serde(default, skip_serializing_if = "nothing")]
    pub by: Option<String>,
    #[serde(default, skip_serializing_if = "nothing")]
    pub mother: u32,
    #[serde(default, skip_serializing_if = "nothing")]
    pub father: u32,
    /// The weightiest thing in its life.
    pub fact: String,
    #[serde(default, skip_serializing_if = "nothing")]
    pub keepers: String,
}

impl Grave {
    /// How it ended: «не ушла от волков», «умер от старости».
    #[must_use]
    pub fn end(&self) -> String {
        ending(self.female, self.cause, self.hunter.map(|(_, kind)| kind), self.by.as_ref())
    }

    pub(crate) fn story(&self, now: f64) -> Story {
        Story {
            id: self.id,
            name: self.name.clone(),
            kind: self.kind as u8,
            called: called(self.kind, self.female),
            female: self.female,
            alive: false,
            age: String::new(),
            state: 0,
            state_words: "",
            mother: None,
            father: None,
            children: Vec::new(),
            children_alive: 0,
            young: 0,
            lines: vec![format!("{}, {}", capital(&self.end()), when(self.at, now)), self.fact.clone()],
            keeper: self.keepers.clone(),
            generation: 0,
            before: Vec::new(),
            line: Vec::new(),
            free: false,
            breed: String::new(),
            breed_why: "",
            at: Some([self.place.x as i32, self.place.y as i32]),
        }
    }
}

/// How a life ended, as it is said after the name of whose it was: a hunter by its kind, a viewer's doing by their
/// name. For many it is the most their own line in the game, so it is a sentence and not a word in a form.
#[must_use]
pub fn ending(female: bool, cause: Cause, hunter: Option<Kind>, by: Option<&String>) -> String {
    let she = |her: &'static str, his: &'static str| if female { her } else { his };
    let how = match cause {
        Cause::Age => return she("умерла от старости", "умер от старости").to_owned(),
        Cause::Killed => return format!("{} от {}{}", she("не ушла", "не ушёл"), hunter.map_or("хищника", |hunter| hunter.life().of_many), doing_of(by)),
        Cause::Hunger | Cause::Thirst => tell::end(cause, female),
        Cause::Fire => she("не спаслась от пожара", "не спасся от пожара"),
        Cause::Sickness => she("не пережила мора", "не пережил мора"),
        Cause::Cold => she("не пережила стужи", "не пережил стужи"),
        Cause::Meteor => she("погибла под метеоритом", "погиб под метеоритом"),
        Cause::Heat => she("не пережила зноя", "не пережил зноя"),
    };
    format!("{how}{}", doing_of(by))
}

/// Prey taken by a hunter that still lives.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Kill {
    at: f64,
    hunter: u32,
    prey: u32,
    name: String,
    mother: u32,
    father: u32,
}

/// A power as it was carried out; `by` is no one for the elements and the vote.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Cast {
    at: f64,
    power: Power,
    kind: Option<Kind>,
    by: Option<String>,
    place: Vec2,
}

/// The harm one viewer did in one way: how heavy it weighs, as of when. It is halved with every half a year.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Harm {
    by: String,
    what: String,
    weight: f32,
    at: f64,
}

impl Harm {
    fn now(&self, time: f64) -> f32 {
        self.weight * 0.5_f64.powf((time - self.at).max(0.0) / HARM_HALVES) as f32
    }
}

/// The word for an ill power, as it is said after whoever sent it; None for the good ones.
const fn ill_word(power: Power) -> Option<&'static str> {
    Some(match power {
        Power::Fire => "пожар",
        Power::Meteor => "метеорит",
        Power::Plague => "мор",
        Power::Frost => "стужа",
        Power::Drought => "сушь",
        Power::Wolves => "волки",
        _ => return None,
    })
}

/// A hunter that took two or more of one family, and who of that family still lives.
#[derive(Debug, Clone, PartialEq)]
pub struct Feud {
    pub hunter: u32,
    pub taken: Vec<(u32, String)>,
    pub left: Vec<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Chronicle {
    notes: VecDeque<Note>,
    graves: VecDeque<Grave>,
    kills: VecDeque<Kill>,
    casts: VecDeque<Cast>,
    /// Packs a viewer brought: the pack, who, and when.
    packs: Vec<(u32, String, f64)>,
    /// The oldest of each kind that has grown old, and the last of each that has one left, as already told.
    oldest: BTreeMap<Kind, u32>,
    last: BTreeMap<Kind, u32>,
    gone: BTreeSet<Kind>,
    stage: Option<Stage>,
    season: u8,
    obituary_at: f64,
    /// What viewers did to the world of late, for the day it dies.
    harms: Vec<Harm>,
    /// Mothers with young not grown, as of the last second.
    #[serde(skip)]
    pub(crate) nursing: BTreeSet<u32>,
}

fn push<T>(list: &mut VecDeque<T>, one: T, most: usize) {
    list.push_back(one);
    while list.len() > most {
        list.pop_front();
    }
}

/// Whether two are of one near family: parent and child, or of one mother. Each by its number and its parents'.
const fn related(a: (u32, u32, u32), b: (u32, u32, u32)) -> bool {
    a.0 == b.1 || a.0 == b.2 || b.0 == a.1 || b.0 == a.2 || (a.1 != 0 && a.1 == b.1)
}

impl Chronicle {
    /// The viewer to whom a harm at a place and time is laid, by the powers of late: the latest of those that
    /// could have done it, and no one when that one was the elements'.
    fn blame(&self, time: f64, cause: Cause, kind: Kind, at: Vec2, pack: u32) -> Option<String> {
        let latest = |fits: &dyn Fn(&Cast) -> bool| self.casts.iter().rev().find(|cast| fits(cast)).and_then(|cast| cast.by.clone());
        let since = |cast: &Cast, within: f64| time - cast.at <= within;
        let near = |cast: &Cast| cast.place.distance(at) <= REACH;
        match cause {
            Cause::Age => None,
            Cause::Fire => latest(&|c| matches!(c.power, Power::Fire | Power::Meteor) && since(c, FIRE_BLAME) && near(c)),
            Cause::Meteor => latest(&|c| c.power == Power::Meteor && since(c, FIRE_BLAME) && near(c)),
            Cause::Sickness => latest(&|c| c.power == Power::Plague && c.kind == Some(kind) && since(c, PLAGUE_BLAME)),
            Cause::Cold => latest(&|c| c.power == Power::Frost && since(c, FROST_BLAME)),
            Cause::Thirst | Cause::Heat => latest(&|c| c.power == Power::Drought && since(c, DROUGHT_BLAME)),
            Cause::Hunger => latest(&|c| (c.power == Power::Frost && since(c, FROST_BLAME)) || (c.power == Power::Drought && since(c, DROUGHT_BLAME))),
            Cause::Killed => self.packs.iter().rev().find(|(group, _, since)| pack != 0 && *group == pack && time - since <= PACK_BLAME).map(|(_, by, _)| by.clone()),
        }
    }

    pub(crate) fn grave(&self, id: u32) -> Option<&Grave> {
        self.graves.iter().rev().find(|grave| grave.id == id)
    }

    /// What is remembered, the latest first.
    pub fn notes(&self) -> impl Iterator<Item = &Note> {
        self.notes.iter().rev()
    }

    /// Those lately dead, the latest first.
    pub fn graves(&self) -> impl Iterator<Item = &Grave> {
        self.graves.iter().rev()
    }
}

impl World {
    /// The young whose mother is dead, not grown yet.
    #[must_use]
    pub fn orphans(&self) -> Vec<&Animal> {
        self.animals.iter().filter(|a| a.past.orphan && !a.grown()).collect()
    }

    #[must_use]
    pub fn oldest(&self, kind: Kind) -> Option<&Animal> {
        self.animals.iter().filter(|a| a.kind == kind).max_by(|a, b| a.age.total_cmp(&b.age).then(b.id.cmp(&a.id)))
    }

    /// Who has lost one of their own within so many seconds, and whom.
    #[must_use]
    pub fn bereaved(&self, within: f64) -> Vec<(&Animal, &Grief)> {
        self.animals.iter().filter_map(|a| a.past.grief.as_ref().filter(|grief| self.time - grief.at <= within).map(|grief| (a, grief))).collect()
    }

    /// The only ones of their kind.
    #[must_use]
    pub fn last_of_a_kind(&self) -> Vec<&Animal> {
        self.animals.iter().filter(|a| self.count(a.kind) == 1).collect()
    }

    /// Hunters that took two or more of one family, each with the most it took of one.
    #[must_use]
    pub fn feuds(&self) -> Vec<Feud> {
        let mut by_hunter: BTreeMap<u32, Vec<&Kill>> = BTreeMap::new();
        for kill in &self.chronicle.kills {
            by_hunter.entry(kill.hunter).or_default().push(kill);
        }
        let ids = |kill: &Kill| (kill.prey, kill.mother, kill.father);
        let mut feuds = Vec::new();
        for (hunter, kills) in by_hunter {
            let families = kills.iter().map(|one| kills.iter().filter(|other| other.prey == one.prey || related(ids(one), ids(other))).collect::<Vec<_>>());
            let Some(most) = families.max_by_key(Vec::len).filter(|family| family.len() > 1) else { continue };
            let left = self.animals.iter().filter(|a| most.iter().any(|kill| related((a.id, a.past.mother, a.past.father), ids(kill)))).map(|a| a.id).collect();
            feuds.push(Feud { hunter, taken: most.iter().map(|kill| (kill.prey, kill.name.clone())).collect(), left });
        }
        feuds
    }

    pub(crate) fn note(&mut self, what: Deed, place: Vec2, kind: Kind, who: u32, name: &str, by: Option<String>) {
        push(&mut self.chronicle.notes, Note { at: self.time, what, place, kind: Some(kind), who, name: name.to_owned(), by }, NOTES);
    }

    pub(crate) fn note_omen(&mut self, omen: Omen, place: Vec2, by: Option<String>) {
        push(&mut self.chronicle.notes, Note { at: self.time, what: Deed::Omen(omen), place, kind: None, who: 0, name: String::new(), by }, NOTES);
    }

    /// A note of the animal at a place in the list.
    pub(crate) fn note_of(&mut self, what: Deed, index: usize, by: Option<String>) {
        let a = &self.animals[index];
        let note = Note { at: self.time, what, place: a.at, kind: Some(a.kind), who: a.id, name: a.name().to_owned(), by };
        push(&mut self.chronicle.notes, note, NOTES);
    }

    /// A power has been carried out: remembered, so that what comes of it can be laid to whoever did it. A healing
    /// is remembered by those it saved, a meteor by those it spared.
    pub(crate) fn note_cast(&mut self, power: Power, kind: Option<Kind>, by: &str, place: Vec2) {
        let (time, by) = (self.time, (by != NATURE && by != VOTE).then(|| by.to_owned()));
        push(&mut self.chronicle.casts, Cast { at: time, power, kind, by: by.clone(), place }, CASTS);
        if let (Some(by), Some(what)) = (&by, ill_word(power)) {
            self.lay_harm(by.clone(), what, SENT);
        }
        if by.is_some() {
            push(&mut self.chronicle.notes, Note { at: time, what: Deed::Cast(power), place, kind, who: 0, name: String::new(), by: by.clone() }, NOTES);
        }
        match (power, by) {
            (Power::Wolves, Some(by)) => self.note_pack(by),
            (Power::Meteor, by) => {
                for a in self.animals.iter_mut().filter(|a| a.health > 0.0 && a.at.distance(place) < FELT) {
                    a.past.mark(time, Moment::Meteor { by: by.clone() });
                }
            }
            _ => {}
        }
    }

    fn lay_harm(&mut self, by: String, what: &str, weight: f32) {
        let time = self.time;
        let harms = &mut self.chronicle.harms;
        if let Some(harm) = harms.iter_mut().find(|harm| harm.by == by && harm.what == what) {
            (harm.weight, harm.at) = (harm.now(time) + weight, time);
        } else {
            harms.push(Harm { by, what: what.to_owned(), weight, at: time });
            if harms.len() > HARMS
                && let Some((least, _)) = harms.iter().enumerate().min_by(|a, b| a.1.now(time).total_cmp(&b.1.now(time)))
            {
                harms.swap_remove(least);
            }
        }
    }

    /// What is written over a world that has died: by whose hand, the heaviest three first and each with what they did
    /// most of; or what the elements took it with.
    pub(crate) fn verdict(&self) -> String {
        let time = self.time;
        let mut hands: BTreeMap<&str, (f32, f32, &str)> = BTreeMap::new();
        for harm in &self.chronicle.harms {
            let (weight, hand) = (harm.now(time), hands.entry(&harm.by).or_insert((0.0, 0.0, "")));
            hand.0 += weight;
            if weight > hand.1 {
                (hand.1, hand.2) = (weight, &harm.what);
            }
        }
        let mut hands: Vec<(&str, (f32, f32, &str))> = hands.into_iter().filter(|(_, hand)| hand.0 >= HARM_TOLD).collect();
        hands.sort_by(|a, b| b.1.0.total_cmp(&a.1.0));
        hands.truncate(3);
        if let Some((_, (.., worst))) = hands.first() {
            let did = if matches!(*worst, "пожар" | "метеорит") { "сожгли" } else { "погубили" };
            let all: Vec<String> = hands.iter().map(|(by, (.., what))| format!("{by} — {what}")).collect();
            return format!("Остров погиб. Его {did}: {}", all.join(", "));
        }
        let mut causes: BTreeMap<&str, u32> = BTreeMap::new();
        for grave in self.chronicle.graves.iter().filter(|grave| grave.cause != Cause::Age) {
            *causes.entry(tell::cause(grave.cause)).or_default() += 1;
        }
        causes.into_iter().max_by_key(|(_, count)| *count).map_or_else(|| "Остров погиб. Его забрала природа".to_owned(), |(cause, _)| format!("Остров погиб. Его забрала природа: {cause}"))
    }

    /// The pack put down last is a viewer's: whom it takes is laid to them for a while.
    pub(crate) fn note_pack(&mut self, by: String) {
        let time = self.time;
        self.chronicle.packs.retain(|(.., since)| time - since <= PACK_BLAME);
        self.chronicle.packs.push((self.next_group, by, time));
    }

    /// The young born this tick, numbered from `first`, learn whose they are; and if a viewer keeps their mother or
    /// their father, it is told.
    pub(crate) fn welcome(&mut self, mother: u32, father: u32, first: u32) {
        let index = |world: &Self, id: u32| world.scratch.by_id.get(&id).map(|index| *index as usize);
        let Some(m) = index(self, mother) else { return };
        let f = index(self, father);
        let born = self.animals.iter().rev().take_while(|a| a.id >= first).count() as u16;
        self.animals[m].past.young = self.animals[m].past.young.saturating_add(born);
        if let Some(f) = f {
            self.animals[f].past.young = self.animals[f].past.young.saturating_add(born);
        }
        let (clan, depth, mother_name) = (self.animals[m].past.clan, self.animals[m].past.depth, self.animals[m].name().to_owned());
        let father_name = f.map_or_else(String::new, |f| self.animals[f].name().to_owned());
        let mut names = Vec::new();
        for child in self.animals.iter_mut().rev().take_while(|a| a.id >= first) {
            names.push(child.name().to_owned());
            child.past = Past {
                mother,
                father: if f.is_some() { father } else { 0 },
                mother_name: mother_name.clone(),
                father_name: father_name.clone(),
                clan,
                depth: depth.saturating_add(1),
                ..std::mem::take(&mut child.past)
            };
        }
        names.reverse();
        let Some(parent) = [Some(m), f].into_iter().flatten().find(|parent| self.animals[*parent].ward.is_some()) else { return };
        let a = &self.animals[parent];
        let here = a.ward.as_ref().and_then(|(key, _)| self.lines.get(key)).is_some_and(|line| !line.sleeps(self.time));
        let shown = self.keepers(a);
        if here {
            self.events.push(Event::LineBorn { parent: a.id, name: a.name().to_owned(), shown: shown.clone(), young: names });
        }
        self.note_of(Deed::Born, parent, Some(shown));
    }

    fn grave_of(&self, a: &Animal, dead: &[Animal]) -> Grave {
        let hunter = self.animals.iter().chain(dead).find(|h| h.id == a.past.slain_by && a.cause == Cause::Killed);
        Grave {
            id: a.id,
            kind: a.kind,
            female: a.female,
            name: a.name().to_owned(),
            at: self.time,
            place: a.at,
            cause: a.cause,
            grown: a.grown(),
            hunter: hunter.map(|h| (h.id, h.kind)),
            by: self.chronicle.blame(self.time, a.cause, a.kind, a.at, hunter.map_or(0, |h| h.group)),
            mother: a.past.mother,
            father: a.past.father,
            fact: self.life_lines(a, true, 2).swap_remove(0),
            keepers: self.keepers(a),
        }
    }

    /// The dead have left the living: their kin know it, it is remembered, and their keepers' lines go on.
    pub(crate) fn farewell(&mut self, dead: &[Animal]) {
        if dead.is_empty() {
            return;
        }
        let graves: Vec<Grave> = dead.iter().map(|a| self.grave_of(a, dead)).collect();
        for grave in &graves {
            let what = match grave.cause {
                Cause::Age => continue,
                Cause::Hunger => "голод",
                Cause::Thirst | Cause::Heat => "сушь",
                Cause::Killed => "волки",
                Cause::Fire => "пожар",
                Cause::Sickness => "мор",
                Cause::Cold => "стужа",
                Cause::Meteor => "метеорит",
            };
            if let Some(by) = grave.by.clone() {
                self.lay_harm(by, what, 1.0);
            }
        }
        self.grieve(&graves);
        self.hold_against(&graves);
        for (a, grave) in dead.iter().zip(&graves) {
            let known = self.chronicle.oldest.get(&a.kind) == Some(&a.id) || self.chronicle.last.get(&a.kind) == Some(&a.id);
            let kept = a.ward.is_some();
            // The end of a legend is told in its own words.
            let known = known && a.tale.title.is_empty();
            if kept || known {
                self.note(Deed::Died(a.cause), a.at, a.kind, a.id, &grave.name, grave.by.clone());
            }
            if kept || (known && self.time >= self.chronicle.obituary_at) {
                if !kept {
                    self.chronicle.obituary_at = self.time + OBITUARIES;
                }
                self.events.push(Event::Obituary(grave.clone()));
            }
            self.pass_on(a, grave.by.as_ref());
        }
        for grave in graves {
            push(&mut self.chronicle.graves, grave, GRAVES);
        }
    }

    /// Those that live learn of their dead.
    fn grieve(&mut self, graves: &[Grave]) {
        let time = self.time;
        let by_id: BTreeMap<u32, &Grave> = graves.iter().map(|grave| (grave.id, grave)).collect();
        let mut by_parent: BTreeMap<u32, Vec<&Grave>> = BTreeMap::new();
        for grave in graves {
            for parent in [grave.mother, grave.father].into_iter().filter(|parent| *parent != 0) {
                by_parent.entry(parent).or_default().push(grave);
            }
        }
        // One note for the young of one mother.
        let mut orphaned: BTreeMap<u32, usize> = BTreeMap::new();
        for (index, a) in self.animals.iter_mut().enumerate() {
            let (small, mother, father) = (!a.grown(), a.past.mother, a.past.father);
            let lose = |past: &mut Past, kin: Kin, grave: &Grave| past.grief = Some(Grief { at: time, kin, id: grave.id, name: grave.name.clone(), cause: grave.cause });
            // The nearest loss is written last and is the one that stays.
            if mother != 0 {
                for grave in by_parent.get(&mother).into_iter().flatten().filter(|grave| grave.mother == mother) {
                    lose(&mut a.past, Kin::Sibling, grave);
                }
            }
            for grave in by_parent.get(&a.id).into_iter().flatten() {
                lose(&mut a.past, Kin::Child, grave);
                if !grave.grown {
                    a.past.mark(time, Moment::LostYoung { name: grave.name.clone() });
                }
            }
            if let Some(grave) = by_id.get(&father) {
                lose(&mut a.past, Kin::Father, grave);
            }
            if let Some(grave) = by_id.get(&mother) {
                lose(&mut a.past, Kin::Mother, grave);
                if small {
                    a.past.orphan = true;
                    a.past.mark(time, Moment::LostMother { cause: grave.cause, hunter: grave.hunter.map(|(_, kind)| kind), by: grave.by.clone() });
                    orphaned.entry(grave.id).or_insert(index);
                }
            }
        }
        for (mother, index) in orphaned {
            self.note_of(Deed::Orphaned, index, by_id.get(&mother).and_then(|grave| grave.by.clone()));
        }
    }

    /// What the hunters took is held against them while they live.
    fn hold_against(&mut self, graves: &[Grave]) {
        for grave in graves {
            let Some((hunter, _)) = grave.hunter else { continue };
            let one = (grave.id, grave.mother, grave.father);
            let feud = self.chronicle.kills.iter().any(|kill| kill.hunter == hunter && related(one, (kill.prey, kill.mother, kill.father)));
            let kill = Kill { at: self.time, hunter, prey: grave.id, name: grave.name.clone(), mother: grave.mother, father: grave.father };
            push(&mut self.chronicle.kills, kill, KILLS);
            if feud && let Some(index) = self.animals.iter().position(|a| a.id == hunter) {
                self.note_of(Deed::Feud, index, None);
            }
        }
        self.chronicle.kills.retain(|kill| graves.iter().all(|grave| grave.id != kill.hunter));
    }

    /// Once a second: what each has come through, who is the oldest and who the last, and what has changed in the
    /// whole world.
    pub(crate) fn remember(&mut self) {
        let time = self.time;
        let season = Sky::season(time).0;
        let winter_over = self.chronicle.season == 3 && season == 0;
        self.chronicle.season = season;
        let (fires, chronicle) = (&self.fires, &self.chronicle);
        let mut counts = BTreeMap::from(Kind::ALL.map(|kind| (kind, 0_u32)));
        let mut oldest: BTreeMap<Kind, (f32, usize)> = BTreeMap::new();
        for (index, a) in self.animals.iter_mut().enumerate() {
            *counts.entry(a.kind).or_default() += 1;
            if oldest.get(&a.kind).is_none_or(|(age, _)| a.age > *age) {
                oldest.insert(a.kind, (a.age, index));
            }
            if winter_over && a.age >= A_WINTER {
                a.past.winters = a.past.winters.saturating_add(1);
            }
            if !fires.is_empty() {
                let (x, y) = Land::cell_of(a.at);
                if [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(dx, dy)| fires.contains_key(&(x + dx, y + dy))) {
                    a.past.fire_at = time;
                }
            }
            if a.past.fire_at > 0.0 && time - a.past.fire_at > OUT_OF_FIRE {
                a.past.fire_at = 0.0;
                a.past.mark(time, Moment::Fire { by: chronicle.blame(time, Cause::Fire, a.kind, a.at, 0) });
            }
            let sick = a.sick_until > time;
            if a.past.ill && !sick {
                a.past.mark(time, Moment::Sickness { by: chronicle.blame(time, Cause::Sickness, a.kind, a.at, 0) });
            }
            a.past.ill = sick;
        }
        for (kind, (age, index)) in oldest {
            let id = self.animals[index].id;
            if age > kind.life().old_at && self.chronicle.oldest.get(&kind) != Some(&id) {
                self.chronicle.oldest.insert(kind, id);
                self.animals[index].past.mark(time, Moment::Oldest);
                self.note_of(Deed::Oldest, index, None);
            }
            if counts[&kind] > 1 {
                self.chronicle.last.remove(&kind);
            } else if self.chronicle.last.get(&kind) != Some(&id) {
                self.chronicle.last.insert(kind, id);
                self.animals[index].past.mark(time, Moment::Last);
                self.note_of(Deed::Last, index, None);
            }
        }
        for (kind, count) in counts {
            let gone = count == 0;
            if gone != self.chronicle.gone.contains(&kind) {
                if gone { self.chronicle.gone.insert(kind) } else { self.chronicle.gone.remove(&kind) };
                self.note(if gone { Deed::Gone } else { Deed::Back }, Vec2::ZERO, kind, 0, "", None);
            }
        }
        if self.chronicle.stage != Some(self.stage) && self.chronicle.stage.replace(self.stage).is_some() {
            push(&mut self.chronicle.notes, Note { at: time, what: Deed::Stage(self.stage), place: Vec2::ZERO, kind: None, who: 0, name: String::new(), by: None }, NOTES);
        }
        self.nurse();
        self.forget_lines();
    }

    /// Who has young that are not grown.
    fn nurse(&mut self) {
        self.chronicle.nursing = self.animals.iter().filter(|a| a.past.mother != 0 && !a.grown()).map(|a| a.past.mother).collect();
    }

    /// A world as it is loaded: one from before the lives gives each animal the past it can be sure of, and each
    /// keeper a line.
    pub(crate) fn mend_lives(&mut self) {
        for a in self.animals.iter_mut().filter(|a| a.past.clan == 0) {
            (a.past.clan, a.past.depth, a.past.born) = (a.id, 1, self.time - f64::from(a.age));
        }
        self.mend_lines();
        self.nurse();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DT, YEAR};

    fn seconds(world: &mut World, seconds: f32) {
        for _ in 0..(seconds / DT) as u32 {
            world.step();
        }
    }

    /// A family of deer among the rest: a mother with three small ones, and a wolf.
    fn family() -> (World, u32, Vec<u32>, u32) {
        let mut world = World::new(11, 1);
        let mother = world.animals.iter().find(|a| a.kind == Kind::Deer && a.female).expect("a doe").id;
        world.births.push((mother, 3));
        let first = world.next_id;
        world.settle_births();
        world.look();
        let wolf = world.animals.iter().find(|a| a.kind == Kind::Wolf).expect("a wolf").id;
        (world, mother, vec![first, first + 1, first + 2], wolf)
    }

    fn at(world: &World, id: u32) -> usize {
        world.animals.iter().position(|a| a.id == id).expect("alive")
    }

    fn slay(world: &mut World, id: u32, wolf: u32) {
        world.scratch.strikes.push((wolf, id));
        world.settle_strikes();
        world.bury();
        world.look();
    }

    #[test]
    fn the_young_know_their_parents_and_the_orphans_are_known() {
        let (mut world, mother, young, wolf) = family();
        let m = world.animals[at(&world, mother)].clone();
        for id in &young {
            let a = &world.animals[at(&world, *id)];
            assert_eq!((a.past.mother, a.past.mother_name.as_str(), a.past.clan, a.past.depth), (mother, m.name(), m.past.clan, 2));
            let father = world.animals.iter().find(|f| f.id == a.past.father).expect("a father");
            assert_eq!((father.kind, father.female, father.name()), (Kind::Deer, false, a.past.father_name.as_str()));
            assert_eq!((a.past.born, a.past.came), (world.time, 0.0));
        }
        world.remember();
        assert_eq!(world.state(&world.animals[at(&world, mother)]), island_core::feed::MOTHER);
        assert!(world.orphans().is_empty() && world.bereaved(3600.0).is_empty() && world.feuds().is_empty());
        let story = world.life(mother).expect("a life");
        assert_eq!((story.children_alive, story.young, story.alive), (3, 3, true));

        slay(&mut world, mother, wolf);
        let orphans: BTreeSet<u32> = world.orphans().iter().map(|a| a.id).collect();
        assert_eq!(orphans, young.iter().copied().collect());
        assert_eq!(world.state(&world.animals[at(&world, young[0])]), island_core::feed::ORPHAN);
        let bereaved = world.bereaved(3600.0);
        assert!(young.iter().all(|id| bereaved.iter().any(|(a, grief)| a.id == *id && grief.kin == Kin::Mother && grief.id == mother)));
        assert!(world.chronicle.notes().any(|note| note.what == Deed::Orphaned && young.contains(&note.who)));
        let story = world.life(young[0]).expect("a life");
        assert!(story.lines[0].contains("без матери совсем") && story.lines[0].contains("волки, этой весной"), "{:?}", story.lines);
        assert_eq!(story.state_words, "сирота");
        assert!(story.mother.as_ref().is_some_and(|m| !m.alive && !m.name.is_empty()) && story.father.is_some_and(|f| f.alive));
        assert!(story.lines.last().is_some_and(|line| line.contains("весной 1-го года")), "{:?}", story.lines);
        // The dead are remembered a while, for whoever taps them on a picture some seconds old.
        let gone = world.life(mother).expect("a grave");
        assert!(!gone.alive && gone.lines[0].starts_with("Не ушла от волков"), "{:?}", gone.lines);
        // Seconds later the loss is no longer of that short a while.
        world.time += 100.0;
        assert!(world.bereaved(50.0).is_empty() && !world.bereaved(150.0).is_empty());

        // The same wolf takes one of the young: a feud, with the two that are left.
        slay(&mut world, young[0], wolf);
        let feuds = world.feuds();
        assert_eq!(feuds.len(), 1);
        assert_eq!((feuds[0].hunter, feuds[0].taken.iter().map(|(id, _)| *id).collect::<Vec<_>>()), (wolf, vec![mother, young[0]]));
        assert!(young[1..].iter().all(|id| feuds[0].left.contains(id)));
        assert!(world.chronicle.notes().any(|note| note.what == Deed::Feud && note.who == wolf));
        // It ends with the wolf.
        slay(&mut world, wolf, 0);
        assert!(world.feuds().is_empty());
        let grown = at(&world, young[1]);
        world.animals[grown].age = 200.0;
        assert_eq!(world.orphans().len(), 1, "one that is grown is an orphan no more");
    }

    #[test]
    fn the_oldest_and_the_last_are_known_and_mourned() {
        let mut world = World::new(11, 1);
        world.remember();
        let fox = world.animals.iter().find(|a| a.kind == Kind::Fox).expect("a fox").id;
        world.animals.retain(|a| a.kind != Kind::Fox || a.id == fox);
        let index = at(&world, fox);
        world.animals[index].age = 1300.0;
        world.look();
        world.remember();
        world.remember();
        assert_eq!(world.oldest(Kind::Fox).map(|a| a.id), Some(fox));
        assert_eq!(world.last_of_a_kind().iter().map(|a| a.id).collect::<Vec<_>>(), [fox]);
        for deed in [Deed::Oldest, Deed::Last] {
            assert_eq!(world.chronicle.notes().filter(|note| note.what == deed && note.who == fox).count(), 1, "{deed:?}, once");
        }
        let story = world.life(fox).expect("a life");
        assert!(story.lines[0].starts_with("Последн") && story.lines[0].ends_with("на острове") && story.age == "2 года", "{story:?}");
        world.events.clear();
        let index = at(&world, fox);
        (world.animals[index].health, world.animals[index].cause) = (0.0, Cause::Age);
        world.bury();
        world.look();
        world.remember();
        let told: Vec<_> = world.events.iter().filter_map(|event| crate::tell::tell(event, &world)).collect();
        assert!(told.iter().any(|(text, _)| text.contains("от старости") && text.contains("всех лис своего времени")), "{told:?}");
        assert!(world.chronicle.notes().any(|note| note.what == Deed::Gone && note.kind == Some(Kind::Fox)));
    }

    #[test]
    fn harm_is_laid_to_whoever_did_it_and_to_no_one_else() {
        let mut world = World::new(11, 1);
        world.time = 5000.0;
        let place = Vec2::ZERO;
        let near = Vec2::new(500.0, 0.0);
        world.note_cast(Power::Fire, None, "Вася", place);
        world.note_cast(Power::Plague, Some(Kind::Fox), "Петя", place);
        world.note_cast(Power::Frost, None, VOTE, place);
        world.next_group = 77;
        world.note_cast(Power::Wolves, None, "Зина", place);
        let blame = |world: &World, after: f64, cause: Cause, kind: Kind, at: Vec2, pack: u32| world.chronicle.blame(world.time + after, cause, kind, at, pack);
        let by = |name: &str| Some(name.to_owned());
        assert_eq!(blame(&world, 100.0, Cause::Fire, Kind::Deer, near, 0), by("Вася"));
        assert_eq!(blame(&world, 200.0, Cause::Fire, Kind::Deer, near, 0), None, "too late");
        assert_eq!(blame(&world, 10.0, Cause::Fire, Kind::Deer, near * 2.0, 0), None, "too far");
        assert_eq!(blame(&world, 100.0, Cause::Sickness, Kind::Fox, near * 9.0, 0), by("Петя"));
        assert_eq!(blame(&world, 100.0, Cause::Sickness, Kind::Deer, near, 0), None, "another kind");
        assert_eq!(blame(&world, 10.0, Cause::Cold, Kind::Deer, near, 0), None, "a vote is no one's doing");
        assert_eq!((blame(&world, 9.0, Cause::Killed, Kind::Deer, near, 77), blame(&world, 9.0, Cause::Killed, Kind::Deer, near, 5)), (by("Зина"), None));
        assert_eq!(blame(&world, 1.0, Cause::Age, Kind::Deer, near, 77), None);
        // Of two fires the later, and when that was the elements' no one's.
        world.note_cast(Power::Fire, None, "Маша", place);
        assert_eq!(blame(&world, 10.0, Cause::Fire, Kind::Deer, near, 0), by("Маша"));
        world.note_cast(Power::Fire, None, NATURE, place);
        assert_eq!(blame(&world, 10.0, Cause::Fire, Kind::Deer, near, 0), None);
    }

    #[test]
    fn what_an_animal_came_through_is_in_its_life() {
        let mut world = World::new(11, 1);
        let index = world.animals.iter().position(|a| a.kind == Kind::Deer).expect("a deer");
        let (id, place) = (world.animals[index].id, world.animals[index].at);
        // Sick, and mended by a viewer.
        world.animals[index].sick_until = world.time + 100.0;
        world.remember();
        world.cast(Power::Heal, None, "Маша", place).expect("a healing");
        world.remember();
        // Beside a fire someone lit, and out of it.
        world.cast(Power::Fire, None, "Вася", place).expect("a fire");
        world.remember();
        world.fires.clear();
        world.time += OUT_OF_FIRE + 1.0;
        world.remember();
        // Through a winter.
        world.time = f64::from(YEAR) - 0.5;
        world.remember();
        world.time += 1.0;
        world.remember();
        let past = &world.animals[at(&world, id)].past;
        assert_eq!(past.winters, 1);
        for what in [Moment::Healed { by: "Маша".to_owned() }, Moment::Sickness { by: None }, Moment::Fire { by: Some("Вася".to_owned()) }] {
            assert!(past.moments.iter().any(|passed| passed.what == what && passed.times == 1), "{what:?} of {:?}", past.moments);
        }
        let healthy = world.animals.iter().filter(|a| a.id != id && a.past.times(&Moment::Healed { by: String::new() }) > 0).count();
        assert!(healthy < world.animals.len() / 4, "a healing is thanked for by those who needed it: {healthy}");
        // A meteor: those under it are laid to its thrower, those beside it remember.
        let under = world.animals.iter().filter(|a| a.at.distance(place) < 270.0).count();
        assert!(world.adopt("tg:1", "Аня", id));
        world.events.clear();
        world.cast(Power::Meteor, None, "Петя", place).expect("a meteor");
        seconds(&mut world, 0.1);
        assert!(under > 0 && world.chronicle.graves().filter(|grave| grave.cause == Cause::Meteor && grave.by.as_deref() == Some("Петя")).count() >= under);
        let told: Vec<String> = world.events.iter().filter_map(|event| crate::tell::tell(event, &world)).map(|(text, _)| text).collect();
        assert!(told.iter().any(|text| text.contains("(Аня)") && text.contains("под метеоритом (Петя)")), "{told:?}");
        assert!(told.iter().any(|text| text.starts_with("Род продолжает")), "{told:?}");
        assert!(world.lines["tg:1"].bearer.is_some_and(|heir| heir != id) && world.lines["tg:1"].generation >= 1);
    }

    #[test]
    fn memory_stays_its_size_however_long_the_world_lives() {
        let mut world = World::new(3, 1);
        for round in 0..40 {
            let place = world.animals[0].at;
            let _ = world.cast(Power::Wolves, None, "Вася", place);
            let _ = world.cast(Power::Litter, Some(Kind::ALL[round % 5]), "Маша", place);
            if let Some(free) = world.animals.iter().find(|a| a.ward.is_none()).map(|a| a.id) {
                assert!(world.adopt(&format!("tg:{round}"), "Аня", free));
            }
            seconds(&mut world, 30.0);
            world.events.clear();
            let c = &world.chronicle;
            assert!(c.notes.len() <= NOTES && c.graves.len() <= GRAVES && c.kills.len() <= KILLS && c.casts.len() <= CASTS && c.packs.len() <= 40);
            assert!(c.kills.iter().all(|kill| world.animals.iter().any(|a| a.id == kill.hunter)), "only the living hunt");
        }
        assert!(world.chronicle.graves.len() == GRAVES && world.lines.len() == 40);
        let whole = world.save().len();
        let without = {
            let mut bare = world.clone();
            (bare.chronicle, bare.lines) = (Chronicle::default(), BTreeMap::new());
            bare.animals.iter_mut().for_each(|a| a.past = Past::default());
            bare.save().len()
        };
        println!("{} animals: {whole} bytes, {without} without the memory", world.animals.len());
        assert!(whole < without * 2 + 120_000, "{whole} bytes, {without} without the memory");
    }

    #[test]
    fn a_dead_world_names_who_killed_it() {
        let mut world = World::new(7, 1);
        assert_eq!(world.verdict(), "Остров погиб. Его забрала природа");
        for (by, power, times) in [("Старый", Power::Frost, 2), (NATURE, Power::Fire, 9)] {
            (0..times).for_each(|_| world.note_cast(power, None, by, Vec2::ZERO));
        }
        world.time += 20.0 * f64::from(crate::YEAR);
        world.note_cast(Power::Rain, None, "Добрый", Vec2::ZERO);
        world.note_cast(Power::Meteor, None, "Лена", Vec2::ZERO);
        (0..3).for_each(|_| world.note_cast(Power::Fire, None, "Вася", Vec2::ZERO));
        world.note_cast(Power::Drought, None, "Вася", Vec2::ZERO);
        assert_eq!(world.verdict(), "Остров погиб. Его сожгли: Вася — пожар, Лена — метеорит");
        world.animals.clear();
        (0..20).for_each(|_| world.step());
        assert!(world.ended && world.title == world.verdict());
        assert_eq!(crate::tell::tell(&Event::End, &world).map(|(text, _)| text), Some(world.title.clone()));
    }
}
