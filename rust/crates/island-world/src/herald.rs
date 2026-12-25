//! What is said over the picture and when. There is room for one line at a time, so the news stand in a queue: what
//! a viewer did or cares for, and the turns of the world, are each shown their full time, and at once when only the
//! island's own story is on; the story fills the pauses, and a line of it that has waited long is let go.

use crate::fate::Turn;
use crate::saga::Told;
use crate::tell::{of_a_line, tell};
use crate::{Event, World, NATURE};
use std::collections::VecDeque;

/// Seconds a line is shown, and while so many wait that the last would be told of long after, each.
const SHOWN: f64 = 6.0;
const SHOWN_IN_A_CROWD: f64 = 3.0;
const CROWD: usize = 5;
/// How long a line of the story waits for its turn.
const STALE: f64 = 10.0;
/// Seconds between the news of viewers' lines, the most of them taken at one moment, and how long one waits: a hundred
/// keepers have more of it than anyone can read, and a meteor on a herd would have it all in one tick.
const FAMILY_EVERY: f64 = 6.0;
const FAMILY_AT_ONCE: u8 = 3;
const FAMILY_STALE: f64 = 20.0;
/// Seconds between two lines of the story that are heard as well as seen.
const HUSH: f64 = 45.0;

/// How weighty a line is: the island's everyday story; its marks, breeds and legends; news of the world; what a
/// viewer did or cares for, and the turns of the world; and the end of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Weight {
    Story,
    Great,
    News,
    Owed,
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
}

#[derive(Debug, Clone)]
struct Waiting {
    text: String,
    tone: &'static str,
    weight: Weight,
    legend: bool,
    /// Of a viewer's line: worth more than the story, and yet let go when it has waited long.
    family: bool,
    since: f64,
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
}

impl Herald {
    fn weight(event: &Event) -> Weight {
        match event {
            Event::End | Event::Turn(Turn::Epitaph(_)) => Weight::End,
            Event::Turn(turn) if turn.owed() => Weight::Owed,
            Event::Turn(turn) if turn.closes() => Weight::Great,
            Event::Cast { by, .. } if by == NATURE => Weight::News,
            Event::Cast { .. } | Event::Adopted { .. } | Event::VoteWon(_) | Event::Stage(_) | Event::NewLand { by: Some(_), .. } => Weight::Owed,
            Event::Saga(Told::Mutant { .. } | Told::Breed { .. } | Told::Rules { .. } | Told::Legend { .. } | Told::LegendDied { .. } | Told::Last { .. } | Told::Returned { .. } | Told::Strain { .. } | Told::StrainRules { .. } | Told::StrainWon { .. } | Told::StrainGone { .. })
            | Event::Arose { .. }
            | Event::Burnt { .. } => Weight::Great,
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
            let family = of_a_line(event);
            if family && !self.room_for_family() {
                continue;
            }
            // A vote won is told of twice, as won and as carried out, in the same words.
            if self.waiting.back().is_some_and(|w| w.text == text && w.since == self.clock) {
                continue;
            }
            let legend = matches!(event, Event::Saga(Told::Legend { .. } | Told::LegendDied { .. }));
            self.waiting.push_back(Waiting { text, tone, weight: Self::weight(event), legend, family, since: self.clock });
        }
    }

    /// `seconds` later: the next line, if one may be shown now.
    pub fn say(&mut self, seconds: f32) -> Option<Line> {
        self.clock += f64::from(seconds);
        let clock = self.clock;
        self.waiting.retain(|w| clock - w.since < if w.family { FAMILY_STALE } else if w.weight > Weight::Great { f64::INFINITY } else { STALE });
        let next = self.waiting.iter().map(|w| w.weight).max()?;
        let busy = self.shown.is_some_and(|(weight, until)| clock < until && !(next >= Weight::Owed && weight <= Weight::Great));
        if busy {
            return None;
        }
        let first = self.waiting.iter().position(|w| w.weight == next)?;
        let line = self.waiting.remove(first)?;
        let long = if self.waiting.iter().filter(|w| w.weight > Weight::Great).count() >= CROWD { SHOWN_IN_A_CROWD } else { SHOWN };
        self.shown = Some((next, clock + long));
        let ring = if next > Weight::Great || line.legend {
            Ring::Felt
        } else if clock >= self.hush {
            self.hush = clock + HUSH;
            Ring::Heard
        } else {
            Ring::Seen
        };
        Some(Line { text: line.text, tone: line.tone, ring })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Power;
    use island_core::Vec2;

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
}
