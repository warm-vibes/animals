//! The feed laid end to end on the world's own clock: where the camera and every animal were at each look, and
//! the ground, the sky and the news as last told.

use island_core::feed::{Beat, Card, Patch, Said, Shot, Sky};
use island_core::{Hex, Sector, Vec2, CELL, SECTOR_CELLS};
use std::collections::{HashMap, HashSet, VecDeque};

#[derive(Debug, Clone, Copy)]
pub struct Spot {
    pub at: Vec2,
    pub doing: i32,
}

#[derive(Debug, Clone)]
pub struct Look {
    /// Seconds on the timeline's clock.
    pub at: f32,
    pub shot: Shot,
    pub animals: HashMap<u32, Spot>,
    /// The stretch it came in, and which of its looks it is.
    pub n: u64,
    pub index: usize,
}

/// A stretch on the timeline: the sectors that had a patch in it, and those whose patch is in.
#[derive(Debug, Clone)]
struct Laid {
    n: u64,
    alive: Vec<Sector>,
    had: HashSet<Sector>,
}

/// A sector's ground as last told.
#[derive(Debug, Clone, Default)]
pub struct Field {
    /// Each cell's grass, row by row, 0 to 15.
    pub grass: Vec<u8>,
    pub fire: Vec<(u8, u8)>,
    pub scorched: HashSet<(u8, u8)>,
    /// `[x, y, kind, how eaten]` of each body.
    pub bodies: Vec<i32>,
    /// Each cell of path and how trodden it is; `[x, y, sort, how much, whose]` of each thing that stands on it.
    pub paths: Vec<(u8, u8, u8)>,
    pub sites: Vec<i32>,
}

#[derive(Debug, Default)]
pub struct Timeline {
    pub looks: VecDeque<Look>,
    pub who: HashMap<u32, Card>,
    pub fields: HashMap<Sector, Field>,
    pub sky: Sky,
    pub mood: f32,
    pub stage: u8,
    pub counts: [u32; 5],
    pub open: HashSet<Sector>,
    /// The open hexes, and when on this clock the mist begins to lift off each; long ago for the first told of.
    pub hexes: HashMap<Hex, f32>,
    pub seed: u64,
    pub number: u32,
    pub follow: Option<u32>,
    /// The herds as last told: `[x, y, kind, how many]`.
    pub herds: Vec<[i32; 4]>,
    /// The breeds alive, in words, the largest first.
    pub breeds: Vec<String>,
    stretches: VecDeque<Laid>,
    said: VecDeque<Said>,
    flashes: VecDeque<(f32, Vec2)>,
    /// Where the feed ends, and a count that moves whenever the ground may have changed.
    pub laid: f32,
    pub revision: u64,
}

impl Timeline {
    /// One more stretch: its beat and the patches had for it. Another world's beat begins the timeline anew;
    /// true then.
    pub fn lay(&mut self, beat: &Beat, patches: &[(Sector, &Patch)]) -> bool {
        let anew = self.revision > 0 && (beat.seed != self.seed || beat.number != self.number);
        if anew {
            *self = Self { revision: self.revision, ..Self::default() };
        }
        let from = self.laid;
        (self.seed, self.number, self.mood, self.stage, self.counts, self.follow) = (beat.seed, beat.number, beat.mood, beat.stage, beat.counts, beat.follow);
        self.sky = beat.sky.clone();
        self.breeds.clone_from(&beat.breeds);
        self.open = beat.open.iter().copied().collect();
        // A hex opens somewhere within the stretch. Its mist lifts from the stretch's end, when a camera sent to it
        // is there and the ground under it has been painted.
        let opened = if self.hexes.is_empty() { f32::NEG_INFINITY } else { from + beat.long };
        self.hexes = beat.open_hexes().into_iter().map(|hex| (hex, self.hexes.get(&hex).copied().unwrap_or(opened))).collect();
        for (index, shot) in beat.shots.iter().enumerate() {
            let mut animals = HashMap::new();
            for (_, patch) in patches {
                for a in patch.looks.get(index).map_or(&[][..], Vec::as_slice).as_chunks::<4>().0 {
                    animals.insert(a[0] as u32, Spot { at: Vec2::new(a[1] as f32, a[2] as f32), doing: a[3] });
                }
            }
            self.looks.push_back(Look { at: from + shot.at, shot: *shot, animals, n: beat.n, index });
        }
        if let Some(herds) = &beat.herds {
            self.herds.clone_from(herds);
        }
        for (sector, patch) in patches {
            self.who.extend(patch.who.iter().map(|(id, card)| (*id, card.clone())));
            let field = self.fields.entry(*sector).or_default();
            field.grass = patch.grass.bytes().map(|b| (b as char).to_digit(16).unwrap_or(0) as u8).collect();
            field.fire = patch.fire.as_chunks::<2>().0.iter().map(|c| (c[0], c[1])).collect();
            field.scorched = patch.scorched.as_chunks::<2>().0.iter().map(|c| (c[0], c[1])).collect();
            field.bodies.clone_from(&patch.bodies);
            field.paths = patch.paths.as_chunks::<3>().0.iter().map(|c| (c[0], c[1], c[2])).collect();
            field.sites.clone_from(&patch.sites);
        }
        // A sector with no patch this stretch has nothing alive or burning in it.
        let told: HashSet<Sector> = patches.iter().map(|(s, _)| *s).collect();
        self.stretches.push_back(Laid { n: beat.n, alive: beat.alive.clone(), had: told.clone() });
        for (sector, field) in &mut self.fields {
            if !told.contains(sector) && !beat.alive.contains(sector) {
                field.fire.clear();
                field.bodies.clear();
            }
        }
        for said in &beat.said {
            self.said.push_back(match said.clone() {
                Said::Caption { at, text, seconds } => Said::Caption { at: from + at, text, seconds },
                Said::News { at, text, tone, ring } => Said::News { at: from + at, text, tone, ring },
            });
        }
        self.flashes.extend(beat.flashes.iter().map(|(at, x, y)| (from + at, Vec2::new(*x, *y))));
        self.laid += beat.long;
        self.revision += 1;
        anew
    }

    /// Forgets what is well before `head`; gives back what is due to be said and the blows due by then.
    pub fn advance(&mut self, head: f32) -> (Vec<Said>, Vec<Vec2>) {
        while self.looks.len() > 4 && self.looks[2].at < head {
            self.looks.pop_front();
        }
        let oldest = self.looks.front().map_or(0, |look| look.n);
        while self.stretches.front().is_some_and(|laid| laid.n < oldest) {
            self.stretches.pop_front();
        }
        let mut due = Vec::new();
        while self.said.front().is_some_and(|said| matches!(said, Said::Caption { at, .. } | Said::News { at, .. } if *at <= head)) {
            due.extend(self.said.pop_front());
        }
        let mut blows = Vec::new();
        while self.flashes.front().is_some_and(|(at, _)| *at <= head) {
            blows.extend(self.flashes.pop_front().map(|(_, place)| place));
        }
        if self.who.len() > 6000 {
            let seen: HashSet<u32> = self.looks.iter().flat_map(|look| look.animals.keys().copied()).collect();
            self.who.retain(|id, _| seen.contains(id));
        }
        (due, blows)
    }

    /// The patches a view of these sectors still lacks, of the stretches on the timeline: a camera that has moved
    /// since they were laid asks for them, newest first, `most` at a time.
    #[must_use]
    pub fn missing(&self, wanted: &[Sector], most: usize) -> Vec<(u64, Sector)> {
        let lacks = |laid: &Laid| wanted.iter().filter(|s| laid.alive.contains(s) && !laid.had.contains(s)).map(|s| (laid.n, *s)).collect::<Vec<_>>();
        self.stretches.iter().rev().flat_map(lacks).take(most).collect()
    }

    /// A patch that comes after its stretch was laid, or word that there is none to be had (`None`).
    pub fn late(&mut self, n: u64, sector: Sector, patch: Option<&Patch>) {
        let Some(laid) = self.stretches.iter_mut().find(|laid| laid.n == n) else { return };
        if !laid.had.insert(sector) {
            return;
        }
        let Some(patch) = patch else { return };
        for look in self.looks.iter_mut().filter(|look| look.n == n) {
            for a in patch.looks.get(look.index).map_or(&[][..], Vec::as_slice).as_chunks::<4>().0 {
                look.animals.insert(a[0] as u32, Spot { at: Vec2::new(a[1] as f32, a[2] as f32), doing: a[3] });
            }
        }
        self.who.extend(patch.who.iter().map(|(id, card)| (*id, card.clone())));
        // The ground of a sector never seen before; one already known is newer than this.
        if !self.fields.contains_key(&sector) {
            let field = self.fields.entry(sector).or_default();
            field.grass = patch.grass.bytes().map(|b| (b as char).to_digit(16).unwrap_or(0) as u8).collect();
            field.fire = patch.fire.as_chunks::<2>().0.iter().map(|c| (c[0], c[1])).collect();
            field.scorched = patch.scorched.as_chunks::<2>().0.iter().map(|c| (c[0], c[1])).collect();
            field.bodies.clone_from(&patch.bodies);
            field.paths = patch.paths.as_chunks::<3>().0.iter().map(|c| (c[0], c[1], c[2])).collect();
            field.sites.clone_from(&patch.sites);
            self.revision += 1;
        }
    }

    /// How much burns about a place, 0 to 1: a burning cell counts less the farther off it is, and past `reach`
    /// not at all, so a fire a long way off is not heard.
    #[must_use]
    pub fn fire_near(&self, at: Vec2, reach: f32) -> f32 {
        let mut heard = 0.0;
        for ((sx, sy), field) in &self.fields {
            for &(column, row) in &field.fire {
                let cell = Vec2::new((sx * SECTOR_CELLS + i32::from(column)) as f32 + 0.5, (sy * SECTOR_CELLS + i32::from(row)) as f32 + 0.5) * CELL;
                let near = 1.0 - cell.distance(at) / reach.max(1.0);
                if near > 0.0 {
                    heard += near * near;
                }
            }
        }
        (heard / 10.0_f32).min(1.0)
    }

    /// The four looks about `head` and how far it is between the middle two; None with fewer than two.
    #[must_use]
    pub fn about(&self, head: f32) -> Option<([&Look; 4], f32)> {
        let m = &self.looks;
        if m.len() < 2 {
            return None;
        }
        let i = (0..m.len() - 1).rev().find(|&i| m[i].at <= head).unwrap_or(0).min(m.len() - 2);
        let (a, b) = (&m[i], &m[i + 1]);
        let part = ((head - a.at) / (b.at - a.at).max(0.01)).clamp(0.0, 1.0);
        Some(([&m[i.saturating_sub(1)], a, b, &m[(i + 2).min(m.len() - 1)]], part))
    }

    /// Where the camera is at `head`, and how near; it does not glide across a cut.
    #[must_use]
    pub fn camera(&self, head: f32) -> Option<(Vec2, f32)> {
        let ([p, a, b, n], t) = self.about(head)?;
        if b.shot.cut {
            let on = if t < 0.5 { a } else { b };
            return Some((Vec2::new(on.shot.x, on.shot.y), on.shot.zoom));
        }
        let (p, n) = (if a.shot.cut { a } else { p }, if n.shot.cut { b } else { n });
        let at = |f: fn(&Shot) -> f32| curve(f(&p.shot), f(&a.shot), f(&b.shot), f(&n.shot), t);
        Some((Vec2::new(at(|s| s.x), at(|s| s.y)), a.shot.zoom + (b.shot.zoom - a.shot.zoom) * t))
    }
}

/// A smooth way through four points, between the middle two.
#[must_use]
pub fn curve(a: f32, b: f32, c: f32, d: f32, t: f32) -> f32 {
    let (u, w) = (t * t, t * t * t);
    0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * u + (3.0 * b - a - 3.0 * c + d) * w)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn beat(seed: u64, cut: bool) -> Beat {
        let shot = |at: f32, x: f32| Shot { at, x, y: 0.0, zoom: 1.0, cut: cut && at > 0.5 };
        Beat {
            long: 2.0,
            seed,
            number: 1,
            shots: vec![shot(0.0, 0.0), shot(1.0, 100.0)],
            said: vec![Said::News { at: 1.0, text: "Вася: Ливень".into(), tone: "good".into(), ring: 2 }],
            flashes: vec![(0.5, 7.0, 8.0)],
            ..Beat::default()
        }
    }

    #[test]
    fn stretches_lie_end_to_end_and_news_comes_in_its_time() {
        let mut patch = Patch { looks: vec![vec![7, 10, 20, 2], vec![7, 30, 20, 2]], grass: "f0a".into(), fire: vec![1, 2], ..Patch::default() };
        patch.who.insert(7, Card { kind: 1, size: 98, name: "Шалун".into(), coat: [100; 3], ..Card::default() });
        let mut line = Timeline::default();
        assert!(!line.lay(&beat(5, false), &[((0, 0), &patch)]));
        assert!(!line.lay(&beat(5, false), &[((0, 0), &patch)]));
        assert_eq!((line.laid, line.looks.len(), line.looks[3].at), (4.0, 4, 3.0));
        assert_eq!(line.fields[&(0, 0)].grass, vec![15, 0, 10]);
        assert_eq!(line.fields[&(0, 0)].fire, vec![(1, 2)]);
        assert_eq!(line.looks[1].animals[&7].at, Vec2::new(30.0, 20.0));
        let (said, blows) = line.advance(1.0);
        assert_eq!((said.len(), blows), (1, vec![Vec2::new(7.0, 8.0)]));
        let (at, _) = line.camera(0.5).expect("a camera");
        assert!((at.x - 50.0).abs() < 12.0, "{at}");
        assert!(line.lay(&beat(6, false), &[]), "another world begins anew");
        assert!(line.hexes.is_empty());
        assert_eq!((line.laid, line.looks.len()), (2.0, 2));
    }

    #[test]
    fn the_mist_lifts_off_a_new_hex_and_off_none_known_before() {
        let mut line = Timeline::default();
        let told = |hexes: &[Hex]| Beat { hexes: hexes.to_vec(), ..beat(5, false) };
        line.lay(&told(&[(0, 0), (1, 0)]), &[]);
        line.lay(&told(&[(0, 0), (1, 0), (0, 1)]), &[]);
        line.lay(&told(&[(0, 0), (1, 0), (0, 1)]), &[]);
        assert_eq!(line.hexes, HashMap::from([((0, 0), f32::NEG_INFINITY), ((1, 0), f32::NEG_INFINITY), ((0, 1), 4.0)]));
    }

    #[test]
    fn the_camera_leaps_across_a_cut() {
        let mut line = Timeline::default();
        line.lay(&beat(5, true), &[]);
        assert_eq!(line.camera(0.3).expect("a camera").0.x, 0.0);
        assert_eq!(line.camera(0.8).expect("a camera").0.x, 100.0);
    }
}
