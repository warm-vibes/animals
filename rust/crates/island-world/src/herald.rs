//! What is said over the picture and when. There is room for one line at a time, so the news stand in a queue: what
//! a viewer did, and the turns of the world, are each shown their full time, and at once when only the island's own
//! story is on; the story and the news of viewers' animals fill the pauses by turns, and a line of either that has
//! waited long is let go.

use crate::fate::Turn;
use crate::saga::Told;
use crate::tell::{of_a_line, spot, taken, tell};
use crate::{Event, World, NATURE, VOTE};
use island_core::Vec2;
use std::collections::VecDeque;

/// Seconds a line is shown, and while so many wait that the last would be told of long after, each.
const SHOWN: f64 = 6.0;
const SHOWN_IN_A_CROWD: f64 = 3.0;
const CROWD: usize = 5;
/// How long a line of the story waits for its turn, and how long a new breed or a legend does: those are few, and
/// the news to come for.
const STALE: f64 = 10.0;
const GREAT_STALE: f64 = 40.0;
/// The most lines that wait. Past it the lightest of them is let go, the oldest first, and never one of a viewer's deed.
const WAITING_AT_MOST: usize = 40;
/// Seconds between the news of viewers' lines, the most of them taken at one moment, and how long one waits: a hundred
/// keepers have more of it than anyone can read, and a meteor on a herd would have it all in one tick.
const FAMILY_EVERY: f64 = 6.0;
const FAMILY_AT_ONCE: u8 = 3;
const FAMILY_STALE: f64 = 20.0;
/// Seconds between two lines of the story that are heard as well as seen.
const HUSH: f64 = 45.0;

/// How weighty a line is: the island's everyday story; news of the animals viewers care for; the island's marks,
/// breeds and legends; news of the world; its turns, and what viewers brought about together; what one of them did to
/// it, which may have been paid for; and the end of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Weight {
    Story,
    Family,
    Great,
    News,
    Owed,
    Deed,
    End,
}

/// How a line is told: seen, heard as well, or a phone shaken for it too.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Ring {
    Seen,
    Heard,
    Felt,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub text: String,
    pub tone: &'static str,
    pub ring: Ring,
    /// Not for the screen: it goes to the chronicle, for whoever opens it.
    pub log: bool,
    /// Where it happened, and to which animal, as `tell::spot` has it.
    pub spot: (Option<Vec2>, u32),
}

#[derive(Debug, Clone)]
struct Waiting {
    log: bool,
    spot: (Option<Vec2>, u32),
    text: String,
    tone: &'static str,
    weight: Weight,
    legend: bool,
    /// Of animals taken under care: who was the first, and how many have been since the line began to wait.
    took: Option<(String, u32)>,
    since: f64,
}

impl Waiting {
    const fn waits(&self) -> f64 {
        match self.weight {
            Weight::Story => STALE,
            Weight::Family => FAMILY_STALE,
            Weight::Great => GREAT_STALE,
            _ => f64::INFINITY,
        }
    }
}

/// Its clock is its own and runs on when a world ends, so that the end is told too.
#[derive(Debug, Clone, Default)]
pub struct Herald {
    /// Seconds, counted for months: an `f32` would stop telling one tick from the next.
    clock: f64,
    waiting: VecDeque<Waiting>,
    /// What is shown now and until when.
    shown: Option<(Weight, f64)>,
    /// Until when no line of the story is heard.
    hush: f64,
    /// When the news of viewers' lines was last taken, and how many at that moment.
    family: (f64, u8),
    /// Lines shown since the last of them.
    others: u8,
}

impl Herald {
    /// What is shown over the picture: the end of a world, and what was born new to it. All else is for the chronicle.
    const fn loud(event: &Event) -> bool {
        matches!(event, Event::End | Event::Turn(Turn::Epitaph(_)) | Event::Risen { .. } | Event::Saga(Told::Breed { .. } | Told::Legend { .. } | Told::Strain { .. }))
    }

    fn weight(event: &Event) -> Weight {
        match event {
            Event::End | Event::Turn(Turn::Epitaph(_)) => Weight::End,
            Event::Turn(turn) if turn.owed() => Weight::Owed,
            Event::Turn(turn) if turn.closes() => Weight::Great,
            // Care is free, and a hundred may take it up in a minute.
            Event::Adopted { .. } => Weight::Family,
            event if of_a_line(event) => Weight::Family,
            Event::Cast { by, .. } | Event::Deed { by, .. } if by == NATURE => Weight::News,
            Event::Cast { by, .. } | Event::Deed { by, .. } if by != VOTE => Weight::Deed,
            Event::NewLand { by: Some(_), .. } => Weight::Deed,
            Event::Cast { .. } | Event::Deed { .. } | Event::VoteWon(_) | Event::Stage(_) => Weight::Owed,
            Event::Saga(Told::Mutant { .. } | Told::Breed { .. } | Told::Rules { .. } | Told::Legend { .. } | Told::LegendDied { .. } | Told::Last { .. } | Told::Returned { .. } | Told::Strain { .. } | Told::StrainRules { .. } | Told::StrainWon { .. } | Told::StrainGone { .. })
            | Event::Arose { .. }
            | Event::Burnt { .. }
            | Event::Dealt { .. }
            | Event::Bred { .. }
            | Event::Mutant { .. }
            | Event::Risen { .. }
            | Event::Faded { .. } => Weight::Great,
            Event::Saga(_) => Weight::Story,
            _ => Weight::News,
        }
    }

    /// Whether one more piece of news of a line may be taken now: one death and its heir are told together.
    fn room_for_family(&mut self) -> bool {
        let (last, taken) = self.family;
        if taken > 0 && last == self.clock {
            self.family.1 = taken.saturating_add(1);
            return taken < FAMILY_AT_ONCE;
        }
        let free = taken == 0 || self.clock - last >= FAMILY_EVERY;
        if free {
            self.family = (self.clock, 1);
        }
        free
    }

    /// Takes what happened this tick, in the order it happened.
    pub fn hear(&mut self, world: &World, events: &[Event]) {
        for event in events {
            let Some((text, tone)) = tell(event, world) else { continue };
            if of_a_line(event) && !self.room_for_family() {
                continue;
            }
            let took = if let Event::Adopted { by, .. } = event { Some((by.clone(), 1)) } else { None };
            // All who take an animal while one such line waits are told of in it.
            if let Some((by, _)) = &took
                && let Some(line) = self.waiting.iter_mut().find(|w| w.took.is_some())
                && let Some((first, count)) = &mut line.took
            {
                *count += 1;
                line.text = taken(first, by, *count);
                line.since = self.clock;
                continue;
            }
            // A vote won is told of twice, as won and as carried out, in the same words.
            if self.waiting.back().is_some_and(|w| w.text == text && w.since == self.clock) {
                continue;
            }
            let legend = matches!(event, Event::Saga(Told::Legend { .. } | Told::LegendDied { .. }));
            self.waiting.push_back(Waiting { log: !Self::loud(event), spot: spot(event, world), text, tone, weight: Self::weight(event), legend, took, since: self.clock });
        }
        while self.waiting.len() > WAITING_AT_MOST {
            let least = self.waiting.iter().enumerate().filter(|(_, w)| w.weight < Weight::Deed).min_by_key(|(_, w)| w.weight).map(|(index, _)| index);
            let Some(least) = least else { break };
            self.waiting.remove(least);
        }
    }

    /// What weight of those that wait is to be shown next: the heaviest. But the news of viewers' animals never end
    /// where there are many viewers: they take turns with the story, and one turn in three with the breeds and legends.
    fn next(&self) -> Option<Weight> {
        let family = self.waiting.iter().any(|w| w.weight == Weight::Family);
        let heaviest = self.waiting.iter().map(|w| w.weight).filter(|weight| *weight != Weight::Family).max();
        match heaviest {
            Some(Weight::Story) if family && self.others >= 1 => Some(Weight::Family),
            Some(Weight::Great) if family && self.others >= 2 => Some(Weight::Family),
            None if family => Some(Weight::Family),
            heaviest => heaviest,
        }
    }

    /// `seconds` later: the next line, if one may be shown now.
    pub fn say(&mut self, seconds: f32) -> Option<Line> {
        self.clock += f64::from(seconds);
        let clock = self.clock;
        self.waiting.retain(|w| clock - w.since < w.waits());
        let next = self.next()?;
        let busy = self.shown.is_some_and(|(weight, until)| clock < until && !(next >= Weight::Owed && weight <= Weight::Great));
        if busy {
            return None;
        }
        let first = self.waiting.iter().position(|w| w.weight == next)?;
        let line = self.waiting.remove(first)?;
        let long = if self.waiting.iter().filter(|w| w.weight > Weight::Great).count() >= CROWD { SHOWN_IN_A_CROWD } else { SHOWN };
        self.shown = Some((next, clock + long));
        self.others = if next == Weight::Family { 0 } else { self.others.saturating_add(1) };
        let ring = if next > Weight::Great || line.legend {
            Ring::Felt
        } else if clock >= self.hush {
            self.hush = clock + HUSH;
            Ring::Heard
        } else {
            Ring::Seen
        };
        Some(Line { text: line.text, tone: line.tone, ring, log: line.log, spot: line.spot })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animal::Cause;
    use crate::chronicle::Grave;
    use crate::lines::Kin;
    use crate::Power;
    use island_core::{Kind, Sort};

    fn cast(by: &str) -> Event {
        Event::Cast { power: Power::Rain, kind: None, by: by.to_owned(), at: Vec2::ZERO }
    }

    fn orphan(name: &str) -> Event {
        Event::Saga(Told::Orphan { id: 1, name: name.to_owned(), female: true, mother: "Мята".to_owned() })
    }

    /// What is said in so many seconds, each line with when.
    fn said(herald: &mut Herald, seconds: u32) -> Vec<(f32, Line)> {
        (0..seconds * 10).filter_map(|tick| herald.say(0.1).map(|line| (tick as f32 / 10.0, line))).collect()
    }

    #[test]
    fn what_is_owed_to_a_viewer_is_shown_its_whole_time_whatever_the_story_has_to_tell() {
        let world = World::new(7, 1);
        let mut herald = Herald::default();
        let land = Event::NewLand { hex: (0, 0), by: Some("Маша".to_owned()) };
        herald.hear(&world, &[cast("Вася"), land, orphan("Ива")]);
        let mut lines = said(&mut herald, 3);
        // More of the story while the first is on.
        herald.hear(&world, &[orphan("Липа")]);
        lines.extend(said(&mut herald, 20).into_iter().map(|(at, line)| (at + 3.0, line)));
        let texts: Vec<&str> = lines.iter().map(|(_, line)| line.text.as_str()).collect();
        assert!(lines[0].1.text.starts_with("Вася") && lines[1].1.text.contains("Маша"), "{texts:?}");
        assert!(lines[1].0 - lines[0].0 >= 5.9 && lines.get(2).is_none_or(|next| next.0 - lines[1].0 >= 5.9), "{lines:?}");
        assert!(lines[..2].iter().all(|(_, line)| line.ring == Ring::Felt));
        assert!(!texts.iter().any(|text| text.contains("Ива")), "stale by then: {texts:?}");
    }

    #[test]
    fn a_viewers_deed_takes_the_place_of_a_story_at_once_and_the_story_is_seldom_heard() {
        let world = World::new(7, 1);
        let mut herald = Herald::default();
        herald.hear(&world, &[orphan("Ива")]);
        assert_eq!(said(&mut herald, 1)[0].1.ring, Ring::Heard);
        herald.hear(&world, &[cast("Вася")]);
        let (at, line) = said(&mut herald, 7).remove(0);
        assert!(at < 0.2 && line.text.starts_with("Вася"));
        herald.hear(&world, &[orphan("Липа")]);
        assert_eq!(said(&mut herald, 7)[0].1.ring, Ring::Seen, "a sound rests between the lines of a story");
        let legend = Told::Legend { id: 1, was: "Янтарь".to_owned(), title: "Золотой Рог".to_owned(), deed: "взял верх в бою за стадо" };
        herald.hear(&world, &[Event::Saga(legend)]);
        assert_eq!(said(&mut herald, 7)[0].1.ring, Ring::Felt);
    }

    #[test]
    fn a_vote_carried_out_is_told_once_and_a_crowd_of_deeds_goes_by_quicker() {
        let world = World::new(7, 1);
        let mut herald = Herald::default();
        herald.hear(&world, &[Event::VoteWon(Power::Rain), cast(crate::VOTE)]);
        assert_eq!(said(&mut herald, 15).len(), 1);
        let deeds: Vec<Event> = (0..9).map(|n| cast(&format!("Вася {n}"))).collect();
        herald.hear(&world, &deeds);
        let lines = said(&mut herald, 60);
        assert_eq!(lines.len(), 9, "none is passed over");
        assert!(lines[1].0 - lines[0].0 < 3.2 && lines[8].0 - lines[7].0 > 5.9, "{lines:?}");
    }

    #[test]
    fn of_the_news_of_many_lines_only_some_is_told() {
        let world = World::new(7, 1);
        let mut herald = Herald::default();
        let woke = |n: usize| Event::Woke { to: 1, key: format!("tg:{n}"), shown: format!("Аня {n}"), name: "Ива".to_owned(), generation: 2 };
        // A herd under a meteor.
        herald.hear(&world, &(0..100).map(woke).collect::<Vec<_>>());
        assert_eq!(herald.waiting.len(), usize::from(FAMILY_AT_ONCE));
        herald.clock += 1.0;
        herald.hear(&world, &[woke(200)]);
        assert_eq!(herald.waiting.len(), usize::from(FAMILY_AT_ONCE), "too soon after");
        herald.clock += FAMILY_EVERY;
        herald.hear(&world, &[woke(201), woke(202)]);
        assert_eq!(herald.waiting.len(), usize::from(FAMILY_AT_ONCE) + 2, "a death and its heir");
        assert!(said(&mut herald, 60).len() < 5 && herald.waiting.is_empty(), "the rest is let go");
    }

    /// Of the lines `said`, those whose text has `part` in it.
    fn with<'a>(lines: &'a [(f32, Line)], part: &str) -> Vec<&'a (f32, Line)> {
        lines.iter().filter(|(_, line)| line.text.contains(part)).collect()
    }

    #[test]
    fn however_many_lines_there_are_a_new_breed_is_shown_and_no_phone_shakes_for_the_lines() {
        let world = World::new(7, 1);
        let mut herald = Herald::default();
        let grave = |n: u32| Event::Obituary(Grave {
            id: n, kind: Kind::Hare, female: true, name: "Кнопка".to_owned(), at: 0.0, place: Vec2::ZERO, cause: Cause::Age, grown: true, hunter: None, by: None,
            mother: 0, father: 0, fact: "Пережила 2 зимы".to_owned(), keepers: format!("Аня {n}"),
        });
        let heir = |n: u32| Event::Heir { from: n, to: n + 1, key: format!("tg:{n}"), shown: format!("Аня {n}"), kin: Kin::Child, name: "Искра".to_owned(), female: true, generation: 2 };
        let strain = |name: &str| Event::Saga(Told::Strain { id: 1, name: name.to_owned(), why: "они быстрее", count: 12 });
        let mut lines = Vec::new();
        for ten in 0..60 {
            let mut events = vec![grave(ten), heir(ten)];
            match ten {
                20 => events.push(strain("быстрые зайцы")),
                40 => events.extend([strain("рослые олени"), Event::Burnt { what: Sort::GreatTree, at: Vec2::ZERO }, strain("чуткие лисы")]),
                _ => events.push(orphan("Ива")),
            }
            herald.hear(&world, &events);
            lines.extend(said(&mut herald, 10));
        }
        for told in ["быстрые зайцы", "рослые олени", "чуткие лисы", "Великое дерево"] {
            assert_eq!(with(&lines, told).len(), 1, "{told}");
        }
        let family = with(&lines, "Аня");
        assert!(family.len() > 25 && family.iter().all(|(_, line)| line.ring < Ring::Felt), "{} of {}", family.len(), lines.len());
        assert!(with(&lines, "Ива").len() > 10, "and the island's own story goes on");
    }

    #[test]
    fn a_crowd_that_takes_animals_is_told_of_together_and_keeps_no_paid_deed_waiting() {
        let world = World::new(7, 1);
        let mut herald = Herald::default();
        let mut lines = Vec::new();
        for n in 0..300 {
            herald.hear(&world, &[Event::Adopted { id: world.animals[0].id, by: format!("Аня {n}") }]);
            lines.extend(said(&mut herald, 1));
            assert!(herald.waiting.len() <= 1);
        }
        assert!(lines[0].1.text.contains("берёт под опеку") && with(&lines, "и ещё 5 взяли").len() > 30, "{lines:?}");
        assert!(lines.iter().all(|(_, line)| line.ring < Ring::Felt));
        herald.hear(&world, &[cast("Вася")]);
        let (at, line) = said(&mut herald, 7).remove(0);
        assert!(at < 0.2 && line.text.starts_with("Вася") && line.ring == Ring::Felt);
    }

    #[test]
    fn only_so_many_lines_wait_and_no_viewers_deed_is_let_go() {
        let world = World::new(7, 1);
        let mut herald = Herald::default();
        herald.hear(&world, &[cast("Вася"), Event::Stage(crate::Stage::Golden)]);
        for _ in 0..100 {
            herald.hear(&world, &[Event::Gone(Kind::Fox), Event::Back(Kind::Fox), orphan("Ива")]);
        }
        herald.hear(&world, &[cast("Маша")]);
        assert_eq!(herald.waiting.len(), WAITING_AT_MOST);
        let lines = said(&mut herald, 13);
        assert!(lines[0].1.text.starts_with("Вася") && lines[1].1.text.starts_with("Маша") && lines[2].1.text.starts_with("Золотой век"), "{lines:?}");
    }
}
