//! The feed laid end to end on the world's own clock: where the camera and every animal were at each look, and
//! the ground, the sky and the news as last told. The clock is in seconds as `f64`: it runs for months, and an
//! `f32` cannot tell one frame from the next after a day and a half.

use island_core::feed::{Beat, Bout, Opening, Card, Play, Patch, Said, Shot, Sky};
use island_core::rng::mix;
use island_core::{Hex, Sector, Vec2, CELL, SECTOR, SECTOR_CELLS};
use std::collections::{HashMap, HashSet, VecDeque};

#[derive(Debug, Clone, Copy)]
pub struct Spot {
    pub at: Vec2,
    pub doing: i32,
    /// How old it was and what was happening to it, as its card said then: `who` knows only the newest card, which
    /// runs some seconds ahead of the picture.
    pub age: u8,
    pub feel: u8,
}

/// Seconds a card played is shown for; the most of them that wait, and how long one may.
pub const PLAYED: f32 = 2.5;
const PLAYS_AT_MOST: usize = 12;
const PLAYS_LATE: f64 = 40.0;

/// The animals of a patch at one of its looks.
fn spots(patch: &Patch, index: usize) -> impl Iterator<Item = (u32, Spot)> + '_ {
    patch.looks.get(index).map_or(&[][..], Vec::as_slice).as_chunks::<4>().0.iter().map(|a| {
        let id = a[0] as u32;
        let (age, feel) = patch.who.get(&id).map_or((0, 0), |card| (card.age, card.feel));
        (id, Spot { at: Vec2::new(a[1] as f32, a[2] as f32), doing: a[3], age, feel })
    })
}

#[derive(Debug, Clone)]
pub struct Look {
    /// Seconds on the timeline's clock.
    pub at: f64,
    pub shot: Shot,
    pub animals: HashMap<u32, Spot>,
    /// The animal the camera was with.
    pub follow: Option<u32>,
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

/// How far behind the picture the herds of the map are, in seconds: they are told of only every sixth, and with
/// this the next telling is always in before the last has been reached.
const HERDS_BEHIND: f64 = 4.0;
/// The side of the square a herd is counted in, and how far off a herd not told of before may have come from.
const QUARTER: f32 = SECTOR / 4.0;
const CAME: f32 = QUARTER * 1.5;

/// A herd between two tellings: one kind in a quarter of a sector, by its middle and how many it is.
#[derive(Debug, Clone, PartialEq)]
pub struct Herd {
    pub kind: usize,
    pub from: Vec2,
    pub to: Vec2,
    pub many: (f32, f32),
    /// Its own number, the same from one telling to the next.
    pub own: u64,
}

/// The herds from one telling to the next, on the timeline's clock.
#[derive(Debug, Clone)]
struct Way {
    from: f64,
    to: f64,
    herds: Vec<Herd>,
}

/// The herds of one telling on their way to those of the next. One that has crossed into another quarter is
/// told of as fewer here and more there: what is new grows on its way out of the nearest of its kind, and what is
/// gone goes to the nearest and dwindles, so that the dots walk over the border and as many are seen all along.
fn on_their_way(before: &[[i32; 4]], now: &[[i32; 4]]) -> Vec<Herd> {
    let place = |herd: &[i32; 4]| Vec2::new(herd[0] as f32, herd[1] as f32);
    let quarter = |herd: &[i32; 4]| {
        let at = (place(herd) / QUARTER).floor();
        (at.x as i32, at.y as i32, herd[2])
    };
    let index = |herds: &[[i32; 4]]| herds.iter().enumerate().map(|(i, herd)| (quarter(herd), i)).collect::<HashMap<_, _>>();
    let nearest = |of: &[i32; 4], among: &[[i32; 4]]| {
        let near = among.iter().filter(|other| other[2] == of[2]).map(place).min_by(|a, b| a.distance(place(of)).total_cmp(&b.distance(place(of))));
        near.filter(|at| at.distance(place(of)) < CAME).unwrap_or_else(|| place(of))
    };
    let (was, is) = (index(before), index(now));
    let herd = |told: &[i32; 4], from: Vec2, to: Vec2, many: (i32, i32)| {
        let (x, y, kind) = quarter(told);
        let own = mix((((x as u32 as u64) << 32) | y as u32 as u64) ^ mix(kind as u64));
        Herd { kind: usize::try_from(kind).unwrap_or(usize::MAX), from, to, many: (many.0 as f32, many.1 as f32), own }
    };
    let stayed = now.iter().map(|told| match was.get(&quarter(told)) {
        Some(&i) => herd(told, place(&before[i]), place(told), (before[i][3], told[3])),
        None => herd(told, nearest(told, before), place(told), (0, told[3])),
    });
    let gone = before.iter().filter(|told| !is.contains_key(&quarter(told))).map(|told| herd(told, place(told), nearest(told, now), (told[3], 0)));
    stayed.chain(gone).collect()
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
    /// The timeline's count when the grass or the scorched earth here last changed: what is painted of a sector.
    pub revision: u64,
}

impl Field {
    /// A patch's ground as now told; true when what is painted of it is not as it was.
    fn tell(&mut self, patch: &Patch) -> bool {
        let grass: Vec<u8> = patch.grass.bytes().map(|b| (b as char).to_digit(16).unwrap_or(0) as u8).collect();
        let scorched: HashSet<(u8, u8)> = patch.scorched.as_chunks::<2>().0.iter().map(|c| (c[0], c[1])).collect();
        // Grass neither thin nor thick is painted all alike, so a cell that grew within that is not a change.
        let shown = |cell: &u8| if (6..=9).contains(cell) { 6 } else { *cell };
        let changed = !grass.iter().map(shown).eq(self.grass.iter().map(shown)) || scorched != self.scorched;
        (self.grass, self.scorched) = (grass, scorched);
        self.fire = patch.fire.as_chunks::<2>().0.iter().map(|c| (c[0], c[1])).collect();
        self.bodies.clone_from(&patch.bodies);
        // Drawn over the ground at every frame, so a change in them paints nothing anew.
        self.paths = patch.paths.as_chunks::<3>().0.iter().map(|c| (c[0], c[1], c[2])).collect();
        self.sites.clone_from(&patch.sites);
        changed
    }
}

#[derive(Debug, Default)]
pub struct Timeline {
    pub looks: VecDeque<Look>,
    pub who: HashMap<u32, Card>,
    pub fields: HashMap<Sector, Field>,
    pub sky: Sky,
    pub mood: f32,
    pub stage: u8,
    /// Written over a world that has died; empty while it lives.
    pub title: String,
    pub counts: [u32; 5],
    pub open: HashSet<Sector>,
    /// The open hexes, and when on this clock the mist begins to lift off each; long ago for the first told of.
    pub hexes: HashMap<Hex, f64>,
    pub seed: u64,
    pub number: u32,
    pub follow: Option<u32>,
    /// The breeds alive, in words, the largest first.
    pub breeds: Vec<String>,
    /// The herds as last told: `[x, y, kind, how many]`, and their ways from telling to telling.
    told: Vec<[i32; 4]>,
    ways: VecDeque<Way>,
    /// The feed was away since the herds were last told of: they come only with some stretches, and seldom with
    /// the first one after a gap.
    herds_cut: bool,
    stretches: VecDeque<Laid>,
    /// What is to be said and the blows to come, each with its time on the clock.
    said: VecDeque<(f64, Said)>,
    flashes: VecDeque<(f64, Vec2)>,
    /// The bout as each stretch tells of it, by when that is so, with the seconds till the next; and as it is now.
    bouts: VecDeque<(f64, Option<Bout>, f32)>,
    lands: VecDeque<(f64, Opening)>,
    /// New land being shown at this moment.
    pub land: Option<Opening>,
    pub bout: Option<Bout>,
    pub next_bout: f32,
    /// Cards played, by when; and the one being shown, with when that began: one at a time, each its whole time.
    plays: VecDeque<(f64, Play)>,
    playing: Option<(f64, Play)>,
    head: f64,
    /// Where the feed ends.
    pub laid: f64,
    /// A count that moves whenever some sector's painted ground has changed; it goes on through a new world,
    /// so that no two states of the ground ever bear the same number.
    revision: u64,
    /// A stretch has been laid.
    begun: bool,
}

impl Timeline {
    /// Whether a stretch is on the timeline already, or was: a page that goes back to look for the newest of the
    /// feed meets again those it has. Their numbers only grow, over the server's restarts too.
    #[must_use]
    pub fn has(&self, beat: &Beat) -> bool {
        (beat.seed, beat.number) == (self.seed, self.number) && self.stretches.back().is_some_and(|last| beat.n <= last.n)
    }

    /// One more stretch: its beat and the patches had for it. Another world's beat begins the timeline anew;
    /// true then.
    pub fn lay(&mut self, beat: &Beat, patches: &[(Sector, &Patch)]) -> bool {
        let anew = self.begun && (beat.seed != self.seed || beat.number != self.number);
        if anew {
            *self = Self { revision: self.revision, ..Self::default() };
        }
        self.begun = true;
        let from = self.laid;
        (self.seed, self.number, self.mood, self.stage, self.counts, self.follow) = (beat.seed, beat.number, beat.mood, beat.stage, beat.counts, beat.follow);
        self.title.clone_from(&beat.title);
        self.sky = beat.sky.clone();
        self.breeds.clone_from(&beat.breeds);
        self.open = beat.open.iter().copied().collect();
        // A stretch that does not follow the last one, for the feed was away in between, begins with a cut: the
        // camera does not fly to it over the land.
        let gap = self.stretches.back().is_some_and(|last| beat.n > last.n + 1);
        self.herds_cut |= gap;
        // A hex opens somewhere within the stretch. Its mist lifts from the stretch's end, when a camera sent to it
        // is there and the ground under it has been painted.
        let opened = if self.hexes.is_empty() { f64::NEG_INFINITY } else { from + f64::from(beat.long) };
        self.hexes = beat.open_hexes().into_iter().map(|hex| (hex, self.hexes.get(&hex).copied().unwrap_or(opened))).collect();
        for (index, shot) in beat.shots.iter().enumerate() {
            let shot = Shot { cut: shot.cut || (gap && index == 0), ..*shot };
            let mut animals = HashMap::new();
            for (_, patch) in patches {
                animals.extend(spots(patch, index));
            }
            self.looks.push_back(Look { at: from + f64::from(shot.at), shot, animals, follow: beat.follow, n: beat.n, index });
        }
        if let Some(herds) = &beat.herds {
            // The first told of, and those after a gap, are where they are: nobody saw them come.
            let from = self.ways.back().filter(|_| !self.herds_cut).map(|way| way.to);
            self.herds_cut = false;
            let to = self.laid + f64::from(beat.long);
            let known = if from.is_some() { &self.told } else { herds };
            self.ways.push_back(Way { from: from.unwrap_or(to), to, herds: on_their_way(known, herds) });
            self.told.clone_from(herds);
        }
        for (sector, patch) in patches {
            self.who.extend(patch.who.iter().map(|(id, card)| (*id, card.clone())));
            let field = self.fields.entry(*sector).or_default();
            if field.tell(patch) {
                self.revision += 1;
                field.revision = self.revision;
            }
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
            let (Said::Caption { at, .. } | Said::News { at, .. }) = said;
            self.said.push_back((from + f64::from(*at), said.clone()));
        }
        self.flashes.extend(beat.flashes.iter().map(|(at, x, y)| (from + f64::from(*at), Vec2::new(*x, *y))));
        self.laid += f64::from(beat.long);
        // Told at the end of the stretch, and so of that moment.
        self.plays.extend(beat.plays.iter().map(|play| (from + f64::from(play.at), play.clone())));
        while self.plays.len() > PLAYS_AT_MOST {
            self.plays.pop_front();
        }
        if let Some(land) = &beat.land {
            self.lands.push_back((self.laid, land.clone()));
        }
        self.bouts.push_back((self.laid, beat.bout.clone(), beat.next_bout));
        anew
    }

    /// Forgets what is well before `head`; gives back what is due to be said and the blows due by then.
    pub fn advance(&mut self, head: f64) -> (Vec<Said>, Vec<Vec2>) {
        while self.looks.len() > 4 && self.looks[2].at < head {
            self.looks.pop_front();
        }
        let oldest = self.looks.front().map_or(0, |look| look.n);
        while self.stretches.front().is_some_and(|laid| laid.n < oldest) {
            self.stretches.pop_front();
        }
        while self.ways.len() > 1 && self.ways[0].to < head - HERDS_BEHIND {
            self.ways.pop_front();
        }
        let mut due = Vec::new();
        while self.said.front().is_some_and(|(at, _)| *at <= head) {
            due.extend(self.said.pop_front().map(|(_, said)| said));
        }
        // Of two tellings the later is shown a little before its time rather than the earlier long after its own.
        while self.bouts.len() > 1 && self.bouts[1].0 <= head + 0.05 {
            self.bouts.pop_front();
        }
        if let Some((at, bout, next)) = self.bouts.front().filter(|(at, ..)| *at <= head + 0.05) {
            let gone = (head - at) as f32;
            self.next_bout = (next - gone).max(0.0);
            self.bout = bout.clone().map(|bout| Bout { left: (bout.left - gone).max(0.0), ..bout });
        }
        self.head = head;
        if self.playing.as_ref().is_some_and(|(begun, _)| head - begun >= f64::from(PLAYED)) {
            self.playing = None;
        }
        // One missed while the picture was elsewhere is not shown late.
        while self.plays.front().is_some_and(|(at, _)| head - at > PLAYS_LATE) {
            self.plays.pop_front();
        }
        if self.playing.is_none() && self.plays.front().is_some_and(|(at, _)| *at <= head) {
            self.playing = self.plays.pop_front().map(|(_, play)| (head, play));
        }
        // What is told of a scene at one moment says of every other when it began and ends.
        let gone = |at: f64, land: &Opening| land.gone + (head - at) as f32;
        while self.lands.front().is_some_and(|(at, land)| gone(*at, land) > land.long) {
            self.lands.pop_front();
        }
        self.land = self.lands.front().map(|(at, land)| Opening { gone: gone(*at, land), ..land.clone() }).filter(|land| land.gone >= 0.0);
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

    /// The card being shown, and for how many seconds it has been.
    #[must_use]
    pub fn play(&self) -> Option<(&Play, f32)> {
        self.playing.as_ref().map(|(begun, play)| (play, (self.head - begun) as f32))
    }

    /// The herds on the map at `head`, and how far along their ways they are, of 1.
    #[must_use]
    pub fn herds(&self, head: f64) -> (&[Herd], f32) {
        let at = head - HERDS_BEHIND;
        let Some(way) = self.ways.iter().find(|way| at < way.to).or_else(|| self.ways.back()) else { return (&[], 1.0) };
        (&way.herds, ((at - way.from) / (way.to - way.from).max(0.01)).clamp(0.0, 1.0) as f32)
    }

    /// The patches a view of these sectors still lacks, of the stretches on the timeline: a camera that has moved
    /// since they were laid asks for them, `most` at a time: first those of the stretch being shown, in the order
    /// of `wanted`, then of the next.
    #[must_use]
    pub fn missing(&self, wanted: &[Sector], most: usize) -> Vec<(u64, Sector)> {
        let lacks = |laid: &Laid| wanted.iter().filter(|s| laid.alive.contains(s) && !laid.had.contains(s)).map(|s| (laid.n, *s)).collect::<Vec<_>>();
        self.stretches.iter().flat_map(lacks).take(most).collect()
    }

    /// A patch that comes after its stretch was laid, or word that there is none to be had (`None`).
    pub fn late(&mut self, n: u64, sector: Sector, patch: Option<&Patch>) {
        // Every stretch of that number: were one laid twice, a copy left lacking would be asked for without end.
        let mut new = false;
        for laid in self.stretches.iter_mut().filter(|laid| laid.n == n) {
            new |= laid.had.insert(sector);
        }
        if !new {
            return;
        }
        let Some(patch) = patch else { return };
        for look in self.looks.iter_mut().filter(|look| look.n == n) {
            look.animals.extend(spots(patch, look.index));
        }
        self.who.extend(patch.who.iter().map(|(id, card)| (*id, card.clone())));
        // The ground of a sector never seen before; one already known is newer than this.
        if !self.fields.contains_key(&sector) {
            let field = self.fields.entry(sector).or_default();
            if field.tell(patch) {
                self.revision += 1;
                field.revision = self.revision;
            }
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
    pub fn about(&self, head: f64) -> Option<([&Look; 4], f32)> {
        let m = &self.looks;
        if m.len() < 2 {
            return None;
        }
        let i = (0..m.len() - 1).rev().find(|&i| m[i].at <= head).unwrap_or(0).min(m.len() - 2);
        let (a, b) = (&m[i], &m[i + 1]);
        let part = ((head - a.at) / (b.at - a.at).max(0.01)).clamp(0.0, 1.0) as f32;
        Some(([&m[i.saturating_sub(1)], a, b, &m[(i + 2).min(m.len() - 1)]], part))
    }

    /// Where the camera is at `head`, and how near; it does not glide across a cut.
    #[must_use]
    pub fn camera(&self, head: f64) -> Option<(Vec2, f32)> {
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
            said: vec![Said::News { at: 1.0, text: "Вася: Ливень".into(), tone: "good".into(), ring: 2, log: false, place: None, who: 0, n: 0 }],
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
    fn herds_glide_from_where_they_were_told_to_where_they_are_told_now() {
        let told = |herds: Vec<[i32; 4]>| Beat { herds: Some(herds), ..beat(5, false) };
        let mut line = Timeline::default();
        assert!(line.herds(0.0).0.is_empty());
        // Told at the ends of the first stretch and the third, that is at 2 and at 6.
        line.lay(&told(vec![[100, 100, 0, 10], [700, 100, 1, 4]]), &[]);
        line.lay(&beat(5, false), &[]);
        line.lay(&told(vec![[300, 100, 0, 7], [900, 100, 0, 3], [900, 200, 1, 4]]), &[]);
        let (herds, along) = line.herds(5.0);
        assert_eq!((herds.len(), along, herds[0].from, herds[0].many), (2, 0.0, Vec2::new(100.0, 100.0), (10.0, 10.0)));
        let own = herds[0].own;
        let (herds, along) = line.herds(HERDS_BEHIND + 4.0);
        assert!((along - 0.5).abs() < 1e-6, "{along}");
        assert_eq!((herds[0].from, herds[0].to, herds[0].many, herds[0].own), (Vec2::new(100.0, 100.0), Vec2::new(300.0, 100.0), (10.0, 7.0), own));
        assert_eq!((herds[1].from, herds[1].many), (Vec2::new(100.0, 100.0), (0.0, 3.0)), "those over the border came out of the herd");
        // The foxes have all crossed: they walk out of the one quarter as they come into the other.
        assert_eq!((herds[2].from, herds[2].to, herds[2].many), (Vec2::new(700.0, 100.0), Vec2::new(900.0, 200.0), (0.0, 4.0)));
        assert_eq!((herds[3].to, herds[3].many), (Vec2::new(900.0, 200.0), (4.0, 0.0)));
        for along in [0.0, 0.3, 1.0] {
            let all: f32 = herds.iter().map(|h| h.many.0 + (h.many.1 - h.many.0) * along).sum();
            assert!((all - 14.0).abs() < 1e-4, "as many all along: {all}");
        }
        assert_eq!(line.herds(99.0).1, 1.0, "with no news of them they stand");
        line.advance(HERDS_BEHIND + 4.0);
        assert_eq!(line.ways.len(), 1);
    }

    #[test]
    fn herds_told_of_after_a_gap_stand_where_they_are_though_the_gap_was_a_stretch_before() {
        let told = |n: u64, x: i32| Beat { n, herds: Some(vec![[x, 100, 0, 10]]), ..beat(5, false) };
        let mut line = Timeline::default();
        line.lay(&told(3, 100), &[]);
        // The first stretch after the gap tells nothing of the herds; the next one does.
        line.lay(&Beat { n: 200, ..beat(5, false) }, &[]);
        line.lay(&told(201, 300), &[]);
        let (herds, _) = line.herds(HERDS_BEHIND + 4.0);
        assert_eq!((herds.len(), herds[0].from, herds[0].to), (1, Vec2::new(300.0, 100.0), Vec2::new(300.0, 100.0)));
        // From there on they walk again.
        line.lay(&told(202, 400), &[]);
        let (herds, _) = line.herds(HERDS_BEHIND + 7.0);
        assert_eq!((herds[0].from, herds[0].to), (Vec2::new(300.0, 100.0), Vec2::new(400.0, 100.0)));
    }

    #[test]
    fn a_stretch_laid_twice_is_known_and_lacks_nothing_once_its_patch_is_in() {
        let told = |n: u64, seed: u64| Beat { n, alive: vec![(0, 0)], ..beat(seed, false) };
        let mut line = Timeline::default();
        assert!(!line.has(&told(7, 5)));
        line.lay(&told(7, 5), &[]);
        assert!(line.has(&told(7, 5)) && line.has(&told(6, 5)) && !line.has(&told(8, 5)));
        assert!(!line.has(&told(7, 6)), "of another world");
        line.lay(&told(7, 5), &[]);
        let patch = Patch { looks: vec![vec![7, 10, 20, 2]], ..Patch::default() };
        assert_eq!(line.missing(&[(0, 0)], 9).len(), 2);
        line.late(7, (0, 0), Some(&patch));
        assert!(line.missing(&[(0, 0)], 9).is_empty());
        assert!(line.looks[0].animals.contains_key(&7) && line.looks[2].animals.contains_key(&7), "both show who is there");
    }

    #[test]
    fn a_camera_that_moved_asks_first_for_what_is_being_shown() {
        let mut line = Timeline::default();
        for n in 1..=3 {
            line.lay(&Beat { n, alive: vec![(0, 0), (1, 0), (2, 0)], ..beat(5, false) }, &[]);
        }
        assert_eq!(line.missing(&[(1, 0), (0, 0), (9, 9)], 3), vec![(1, (1, 0)), (1, (0, 0)), (2, (1, 0))]);
        line.late(1, (1, 0), None);
        assert_eq!(line.missing(&[(1, 0), (0, 0)], 2), vec![(1, (0, 0)), (2, (1, 0))]);
    }

    #[test]
    fn the_ground_counts_a_change_only_where_what_is_painted_changed() {
        let mut patch = Patch { grass: "f0a".into(), ..Patch::default() };
        let mut line = Timeline::default();
        line.lay(&beat(5, false), &[((0, 0), &patch), ((1, 0), &patch)]);
        let (here, there) = (line.fields[&(0, 0)].revision, line.fields[&(1, 0)].revision);
        assert!(here > 0 && there > 0 && here != there);
        // The same grass again, and a fire, which is drawn over the ground and not painted into it.
        patch.fire = vec![1, 2];
        line.lay(&beat(5, false), &[((0, 0), &patch), ((1, 0), &patch)]);
        assert_eq!((line.fields[&(0, 0)].revision, line.fields[&(1, 0)].revision), (here, there));
        // Grass in its middle growth looks as it did.
        patch.grass = "f0a6".into();
        line.lay(&beat(5, false), &[((1, 0), &patch)]);
        let there = line.fields[&(1, 0)].revision;
        patch.grass = "f0a9".into();
        line.lay(&beat(5, false), &[((1, 0), &patch)]);
        assert_eq!(line.fields[&(1, 0)].revision, there);
        let burnt = Patch { scorched: vec![1, 2], ..patch.clone() };
        line.lay(&beat(5, false), &[((0, 0), &burnt), ((1, 0), &patch)]);
        assert!(line.fields[&(0, 0)].revision > there, "scorched earth is painted");
        assert_eq!(line.fields[&(1, 0)].revision, there);
        // Another world's first ground bears a number no ground bore before.
        let before = line.revision;
        line.lay(&beat(6, false), &[((0, 0), &patch)]);
        assert!(line.fields[&(0, 0)].revision > before);
    }

    #[test]
    fn the_clock_still_tells_one_frame_from_the_next_after_a_year() {
        // Where a year of stretches would have brought the clock: an `f32` there moves in steps of two seconds.
        let year = 32_000_000.0;
        let mut line = Timeline { laid: year, ..Timeline::default() };
        line.lay(&beat(5, false), &[]);
        line.lay(&beat(5, false), &[]);
        assert_eq!((line.looks[0].at, line.looks[1].at, line.laid), (year, year + 1.0, year + 4.0));
        let (mut head, step) = (year, 1.0 / 30.0);
        for _ in 0..30 {
            let before = line.camera(head).expect("a camera").0.x;
            head += step;
            let gone = line.camera(head).expect("a camera").0.x - before;
            assert!((0.0..6.0).contains(&gone), "the camera goes smoothly, a little every frame: {gone}");
        }
        assert!((head - year - 1.0).abs() < 1e-6);
        assert!((line.camera(head).expect("a camera").0.x - 100.0).abs() < 0.01);
        assert_eq!(line.advance(year + 0.4).1.len(), 0, "a blow is not due before its time");
        let (said, blows) = line.advance(year + 1.0);
        assert_eq!((said.len(), blows.len()), (1, 1), "news and a blow in their time");
    }

    #[test]
    fn the_mist_lifts_off_a_new_hex_and_off_none_known_before() {
        let mut line = Timeline::default();
        let told = |hexes: &[Hex]| Beat { hexes: hexes.to_vec(), ..beat(5, false) };
        line.lay(&told(&[(0, 0), (1, 0)]), &[]);
        line.lay(&told(&[(0, 0), (1, 0), (0, 1)]), &[]);
        line.lay(&told(&[(0, 0), (1, 0), (0, 1)]), &[]);
        assert_eq!(line.hexes, HashMap::from([((0, 0), f64::NEG_INFINITY), ((1, 0), f64::NEG_INFINITY), ((0, 1), 4.0)]));
    }

    #[test]
    fn the_camera_leaps_across_a_cut() {
        let mut line = Timeline::default();
        line.lay(&beat(5, true), &[]);
        assert_eq!(line.camera(0.3).expect("a camera").0.x, 0.0);
        assert_eq!(line.camera(0.8).expect("a camera").0.x, 100.0);
    }
}
