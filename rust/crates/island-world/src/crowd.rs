//! What every viewer may do for nothing: vote on the weather, cheer a kind on, take an animal under their care.

use crate::{Event, Power, World};
use island_core::{Kind, Vec2};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const VOTE_EVERY: f64 = 240.0;
const VOTE_OPEN: f64 = 60.0;
const GIFT_EVERY: f64 = 300.0;
const CHOICES: [Power; 4] = [Power::Rain, Power::Bloom, Power::Drought, Power::Frost];

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Vote {
    pub choices: Vec<Power>,
    pub closes: f64,
    /// Each viewer's choice, by its place among them.
    pub ballots: BTreeMap<String, usize>,
}

impl Vote {
    #[must_use]
    pub fn tally(&self) -> Vec<usize> {
        (0..self.choices.len()).map(|n| self.ballots.values().filter(|b| **b == n).count()).collect()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Crowd {
    pub vote: Option<Vote>,
    pub next_vote: f64,
    rounds: usize,
    /// Whom each viewer cheers on.
    pub cheers: BTreeMap<String, Kind>,
    pub next_gift: f64,
}

impl World {
    /// A viewer's vote for the `choice`-th of what is on offer, from 0; false when no vote is open or no such.
    pub fn vote(&mut self, viewer: &str, choice: usize) -> bool {
        match &mut self.crowd.vote {
            Some(vote) if choice < vote.choices.len() => {
                vote.ballots.insert(viewer.to_owned(), choice);
                true
            }
            _ => false,
        }
    }

    pub fn cheer(&mut self, viewer: &str, kind: Kind) {
        self.crowd.cheers.insert(viewer.to_owned(), kind);
    }

    /// Takes the animal under a viewer's care; false when it is gone, is someone's already, or they have one.
    pub fn adopt(&mut self, viewer: &str, shown: &str, id: u32) -> bool {
        if self.animals.iter().any(|a| a.ward.as_ref().is_some_and(|w| w.0 == viewer)) {
            return false;
        }
        let Some(animal) = self.animals.iter_mut().find(|a| a.id == id && a.ward.is_none()) else { return false };
        animal.ward = Some((viewer.to_owned(), shown.to_owned()));
        self.events.push(Event::Adopted { id, by: shown.to_owned() });
        true
    }

    /// Once a second: a vote opens or closes, and the most cheered kind has its gift.
    pub(crate) fn crowd_step(&mut self) {
        let time = self.time;
        if self.crowd.next_vote == 0.0 {
            (self.crowd.next_vote, self.crowd.next_gift) = (time + VOTE_EVERY, time + GIFT_EVERY);
        }
        if self.crowd.vote.as_ref().is_some_and(|vote| time >= vote.closes) {
            let vote = self.crowd.vote.take().unwrap_or_default();
            let tally = vote.tally();
            let most = tally.iter().copied().max().unwrap_or(0);
            if most > 0 {
                let won = vote.choices[tally.iter().position(|n| *n == most).unwrap_or(0)];
                self.events.push(Event::VoteWon(won));
                let at = self.animals.first().map_or(Vec2::ZERO, |a| a.at);
                let _ = self.cast(won, None, crate::VOTE, at);
            }
            self.crowd.next_vote = time + VOTE_EVERY;
        } else if self.crowd.vote.is_none() && time >= self.crowd.next_vote {
            let from = self.crowd.rounds;
            self.crowd.rounds += 1;
            let choices = (0..3).map(|n| CHOICES[(from + n) % CHOICES.len()]).collect();
            self.crowd.vote = Some(Vote { choices, closes: time + VOTE_OPEN, ballots: BTreeMap::new() });
            self.events.push(Event::VoteOpen);
        }
        if time >= self.crowd.next_gift {
            self.crowd.next_gift = time + GIFT_EVERY;
            let mut backers = [0_usize; 5];
            for kind in self.crowd.cheers.values() {
                backers[kind.index()] += 1;
            }
            self.crowd.cheers.clear();
            let most = backers.iter().copied().max().unwrap_or(0);
            if let Some(kind) = Kind::of(backers.iter().position(|n| *n == most).unwrap_or(0)).filter(|_| most > 0) {
                let mothers: Vec<u32> = self.animals.iter().filter(|a| a.kind == kind && a.female && a.grown()).map(|a| a.id).take(4).collect();
                if !mothers.is_empty() {
                    self.births.extend(mothers.into_iter().map(|id| (id, 1)));
                    self.events.push(Event::Gift(kind));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DT;

    #[test]
    fn a_vote_is_won_by_the_most_and_a_ward_is_one_to_a_viewer() {
        let mut world = World::new(31, 1);
        let step = |world: &mut World, seconds: f64| (0..(seconds / f64::from(DT)) as u32).for_each(|_| world.step());
        assert!(!world.vote("a", 0));
        step(&mut world, VOTE_EVERY + 2.0);
        assert!(world.events.contains(&Event::VoteOpen));
        assert!(world.vote("a", 1) && world.vote("b", 1) && world.vote("c", 0) && !world.vote("d", 3));
        world.cheer("a", Kind::Hare);
        let hares = world.count(Kind::Hare);
        world.events.clear();
        step(&mut world, VOTE_OPEN + 2.0);
        assert!(world.events.contains(&Event::VoteWon(Power::Bloom)), "{:?}", world.events);
        step(&mut world, 10.0);
        assert!(world.events.contains(&Event::Gift(Kind::Hare)) && world.count(Kind::Hare) > hares.saturating_sub(4));
        let (first, second) = (world.animals[0].id, world.animals[1].id);
        assert!(world.adopt("a", "Аня", first));
        assert!(!world.adopt("a", "Аня", second) && !world.adopt("b", "Боря", first) && world.adopt("b", "Боря", second));
    }
}
