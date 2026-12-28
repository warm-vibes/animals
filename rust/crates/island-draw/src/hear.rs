//! What is heard from where the camera is, for the video and a viewer's page alike: the animals nearest the middle
//! of the picture, what burns, laps and rustles about it, each on its own side and as near as it is seen to be.
//! The higher the camera, the fainter and duller all of it, and over a map there is only the music.

use crate::scene::View;
use crate::timeline::{Spot, Timeline};
use island_core::feed::{COURTING, DYING, EATING, FLEEING, HURRYING, HURT, NEWBORN, OLD, LAST_CHANCE, OUTCOME, RESTING, REVEAL, ROUND, YOUNG};
use island_core::{Ground, Kind, Land, Vec2, CELL, SECTOR_CELLS};
use island_sound::{Age, Feel, Mood, Music, Scene, Source, SourceKind, Sting};
use std::collections::BTreeMap;

/// As many sources as the music listens to at once, and how many of them may be fires.
const MOST: usize = 24;
const FIRES: usize = 4;
/// World units across the shorter side of the picture when the camera is right among the animals, and when it is
/// so high that nothing below is heard.
const BESIDE: f32 = 600.0;
const ABOVE: f32 = 9000.0;
/// Nearer than this a grown one is with a young one.
const TOGETHER: f32 = 170.0;
/// From this nearness on a birth or a death can really be heard, and goes before what is nearer.
const AUDIBLE: f32 = 0.16;
/// Farther than this between two looks an animal did not walk.
const LEAP: f32 = 300.0;
/// Fires are heard by squares of so many cells a side: a front of a hundred cells is a few places that burn.
const FRONT: i32 = 4;

/// Where the listener is.
struct Ear {
    middle: Vec2,
    /// Half the picture's width, and how far off a sound is still heard, in world units.
    half: f32,
    reach: f32,
    /// 0 high above to 1 among the animals.
    close: f32,
}

impl Ear {
    fn of(view: View, size: (usize, usize)) -> Self {
        let (w, h, k) = (size.0 as f32, size.1 as f32, view.k.max(1e-4));
        let across = w.min(h).max(1.0) / k;
        Self {
            middle: view.world(Vec2::new(w, h) / 2.0),
            half: (w / k / 2.0).max(1.0),
            // A little past the corners of the picture, so that what comes is heard before it is seen.
            reach: (w.hypot(h) / k * 0.575).clamp(700.0, 6000.0),
            close: (1.0 - (across / BESIDE).log2() / (ABOVE / BESIDE).log2()).clamp(0.0, 1.0),
        }
    }

    /// 0 out of earshot to 1 beside the camera; from high up even what is in the middle is some way off.
    fn near(&self, at: Vec2) -> f32 {
        (1.0 - at.distance(self.middle) / self.reach).max(0.0) * (0.55 + 0.45 * self.close)
    }

    /// The side it is on: what is at the edge of the picture is still heard a little by the other ear.
    fn pan(&self, at: Vec2) -> f32 {
        ((at.x - self.middle.x) / self.half * 0.85).clamp(-1.0, 1.0)
    }
}

/// All that is heard at the moment `head` of the timeline from a view on a screen of this size.
#[must_use]
pub fn around(line: &Timeline, head: f64, view: View, size: (usize, usize)) -> Scene {
    let ear = Ear::of(view, size);
    if ear.close <= 0.0 || line.looks.len() < 2 {
        return Scene::default();
    }
    let mut sources = fires(line, &ear);
    sources.extend(shores_and_woods(line, &ear));
    let room = MOST.saturating_sub(sources.len());
    sources.extend(creatures(line, head, &ear, room));
    Scene { close: ear.close, sources }
}

/// How much burns about the camera, 0 to 1, for the music to be uneasy about: less from high up, but a fire that
/// is only seen from there still tells on it.
#[must_use]
pub fn alarm(line: &Timeline, view: View, size: (usize, usize)) -> f32 {
    let ear = Ear::of(view, size);
    line.fire_near(ear.middle, ear.reach) * (0.25 + 0.75 * ear.close)
}

/// The nearest places that burn. A place is as near as its nearest flame, and a lone flame is less than a front.
fn fires(line: &Timeline, ear: &Ear) -> Vec<Source> {
    let mut fronts: BTreeMap<(i32, i32), (Vec2, f32, f32)> = BTreeMap::new();
    for ((sx, sy), field) in &line.fields {
        for &(column, row) in &field.fire {
            let cell = (sx * SECTOR_CELLS + i32::from(column), sy * SECTOR_CELLS + i32::from(row));
            let at = Land::middle_of(cell);
            let near = ear.near(at);
            if near > 0.0 {
                let front = fronts.entry((cell.0.div_euclid(FRONT), cell.1.div_euclid(FRONT))).or_default();
                *front = (front.0 + at, front.1 + 1.0, front.2.max(near));
            }
        }
    }
    let mut out: Vec<Source> = fronts
        .into_iter()
        .map(|((x, y), (sum, cells, near))| Source {
            kind: SourceKind::Fire,
            // Its place is its name, so that a fire goes on being the same fire while the camera moves.
            id: ((x as u32 & 0xFFFF) << 16) | (y as u32 & 0xFFFF),
            pan: ear.pan(sum / cells),
            near: near * (0.7 + 0.3 * (cells / 6.0).min(1.0)),
            ..Source::default()
        })
        .collect();
    out.sort_by(|a, b| b.near.total_cmp(&a.near));
    out.truncate(FIRES);
    out
}

/// The nearest water and the nearest wood on the left, ahead and on the right. The land is asked at points that
/// stand still in the world, so that a shore stays where it is while the camera goes by; the wood is where the
/// scenery puts its trees, on the forest's ground.
fn shores_and_woods(line: &Timeline, ear: &Ear) -> Vec<Source> {
    let land = Land { seed: line.seed };
    let mut step = CELL;
    while ear.reach / step > 7.0 {
        step *= 2.0;
    }
    let mut nearest = [[None::<(f32, f32)>; 3]; 2];
    let (from, to) = ((ear.middle - Vec2::splat(ear.reach)) / step, (ear.middle + Vec2::splat(ear.reach)) / step);
    for row in from.y.floor() as i32..=to.y.floor() as i32 {
        for column in from.x.floor() as i32..=to.x.floor() as i32 {
            let at = Vec2::new(column as f32 + 0.5, row as f32 + 0.5) * step;
            let near = ear.near(at);
            if near <= 0.0 {
                continue;
            }
            let what = match land.ground(at, line.sky.level) {
                ground if ground.water() => 0,
                Ground::Forest => 1,
                _ => continue,
            };
            let pan = ear.pan(at);
            let side = usize::from(pan > -0.33) + usize::from(pan > 0.33);
            if nearest[what][side].is_none_or(|(known, _)| near > known) {
                nearest[what][side] = Some((near, pan));
            }
        }
    }
    let mut out = Vec::new();
    for (kind, sides) in [SourceKind::Water, SourceKind::Trees].into_iter().zip(nearest) {
        for (id, side) in (0..).zip(sides) {
            out.extend(side.map(|(near, pan)| Source { kind, id, pan, near, ..Source::default() }));
        }
    }
    out
}

/// The animals nearest the camera, at most `room` of them; one that is just born or dying is heard before others.
fn creatures(line: &Timeline, head: f64, ear: &Ear, room: usize) -> Vec<Source> {
    let Some(([_, a, b, _], part)) = line.about(head) else { return Vec::new() };
    let mut heard: Vec<(f32, Vec2, Source)> = Vec::new();
    for (&id, to) in &b.animals {
        let from = a.animals.get(&id).unwrap_or(to);
        let at = if from.at.distance(to.at) > LEAP { to.at } else { from.at.lerp(to.at, part) };
        let near = ear.near(at);
        if near <= 0.0 {
            continue;
        }
        let Some(card) = line.who.get(&id) else { continue };
        let Some(kind) = Kind::of(usize::from(card.kind)) else { continue };
        let feel = feel_of(to, kind);
        let age = match to.age {
            YOUNG => Age::Young,
            OLD => Age::Old,
            _ => Age::Grown,
        };
        let size = f32::from(card.size) / 100.0;
        // A young one's voice is high for its age already: its smallness counts for half.
        let size = if age == Age::Young { size.sqrt() } else { size };
        let first = if near > AUDIBLE && matches!(feel, Feel::Newborn | Feel::Dying) { 0.4 } else { 0.0 };
        heard.push((near + first, at, Source { kind: voice_of(kind), id, pan: ear.pan(at), near, size, age, feel }));
    }
    heard.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.2.id.cmp(&b.2.id)));
    heard.truncate(room);
    // The grown one nearest each young one is with it: it has a lullaby where others have small talk.
    for young in 0..heard.len() {
        let (_, at, child) = heard[young];
        if child.age != Age::Young {
            continue;
        }
        let grown = heard.iter_mut().filter(|(_, _, s)| s.kind == child.kind && s.age != Age::Young).min_by(|x, y| x.1.distance_squared(at).total_cmp(&y.1.distance_squared(at)));
        if let Some((_, by, parent)) = grown
            && by.distance(at) < TOGETHER
            && matches!(parent.feel, Feel::Calm | Feel::Resting | Feel::Courting)
        {
            parent.feel = Feel::WithYoung;
        }
    }
    heard.into_iter().map(|(_, _, source)| source).collect()
}

const fn voice_of(kind: Kind) -> SourceKind {
    match kind {
        Kind::Deer => SourceKind::Deer,
        Kind::Fox => SourceKind::Fox,
        Kind::Wolf => SourceKind::Wolf,
        Kind::Hare => SourceKind::Hare,
        Kind::Grouse => SourceKind::Grouse,
    }
}

/// What an animal sounds like it feels: the gravest thing first. One that hurries is afraid, unless it is a hunter
/// after its prey.
fn feel_of(spot: &Spot, kind: Kind) -> Feel {
    match (spot.feel, spot.doing) {
        (DYING, _) => Feel::Dying,
        (told, HURRYING) if told != FLEEING && !kind.life().prey.is_empty() => Feel::Hunting,
        (_, HURRYING) => Feel::Afraid,
        (NEWBORN, _) => Feel::Newborn,
        (HURT, _) => Feel::Hurt,
        (_, EATING) => Feel::Grazing,
        (COURTING, _) => Feel::Courting,
        (_, RESTING) => Feel::Resting,
        _ => Feel::Calm,
    }
}

/// What the music should know of the world just now; what is about the camera it is told apart, by `around`.
fn mood_of(line: &Timeline, view: View, size: (usize, usize)) -> Mood {
    let sky = &line.sky;
    Mood {
        harmony: line.mood / 100.0,
        stage: line.stage,
        night: ((1.0 - sky.light[0]) / 0.66).clamp(0.0, 1.0),
        rain: sky.rain,
        snow: sky.snow,
        fire: alarm(line, view, size),
        season: sky.season,
    }
}

/// So many seconds of the picture after sound was last asked for nobody is listening, and after so many the music
/// they come back to begins anew.
const DEAF: f32 = 1.0;
const FORGOTTEN: f32 = 15.0;
/// The camera is with an animal when it has stayed so long with it; then its tune is played, if none was for so
/// long, and the same one's only after so long.
const SETTLED: f32 = 1.2;
const TUNES_APART: f32 = 20.0;
const SAME_TUNE: f32 = 90.0;
/// Frames of sound between two looks around, a tenth of a second.
const LOOK: usize = island_sound::RATE as usize / 10;

/// The island's music and voices for one listener: the video, or a viewer's page. It is silent until there is a
/// world to play, so that the music begins in the temper the world is in; and what happens while nobody listens is
/// never heard, not even later.
pub struct Listener {
    seed: u64,
    music: Music,
    /// Seconds of the picture since sound was last asked for; endless before the first.
    unheard: f32,
    /// Frames of sound since the music was last told what is around: looking about costs more than it is worth at
    /// every small piece, and the music moves smoothly between two looks.
    unlooked: usize,
    /// The animal the camera is with, and for how long; the last whose tune was played, and how long ago.
    with: Option<(u32, f32)>,
    tuned: (Option<u32>, f32),
    /// The bout heard of last, its phase and its round.
    bout: (u32, u8, u8),
}

impl Listener {
    #[must_use]
    pub fn new(seed: u64) -> Self {
        Self { seed, music: Music::new(seed), unheard: f32::INFINITY, unlooked: LOOK, with: None, tuned: (None, f32::INFINITY), bout: (0, 0, 0) }
    }

    /// A line of the news in its tone.
    pub fn news(&mut self, tone: &str) {
        self.sting(Sting::of(tone));
    }

    pub fn sting(&mut self, sting: Sting) {
        if self.unheard <= DEAF {
            self.music.sting(sting);
        }
    }

    /// An animal's own four notes: it has been touched, or the camera has come to it.
    pub fn tune(&mut self, id: u32) {
        if self.unheard <= DEAF && self.tuned.1 > 1.0 {
            self.music.motif(id);
            self.tuned = (Some(id), 0.0);
        }
    }

    /// A bout is heard to begin, to close its rounds well or ill, to come to its last chance, and to end.
    fn bout(&mut self, line: &Timeline) {
        let Some(bout) = &line.bout else { return };
        let now = (bout.n, bout.phase, bout.round);
        if now == self.bout {
            return;
        }
        self.bout = now;
        self.sting(match bout.phase {
            OUTCOME if bout.lives => Sting::Gold,
            OUTCOME => Sting::Loss,
            REVEAL if bout.delta > 0 => Sting::Good,
            REVEAL if bout.delta < 0 => Sting::Ill,
            LAST_CHANCE => Sting::Hell,
            ROUND | REVEAL => Sting::Born,
            _ => Sting::Ill,
        });
    }

    /// The picture has gone on by so many seconds.
    pub fn pass(&mut self, line: &Timeline, head: f64, view: View, size: (usize, usize), seconds: f32) {
        self.unheard += seconds;
        self.tuned.1 += seconds;
        self.bout(line);
        let met = met(line, head, &Ear::of(view, size));
        self.with = met.map(|id| (id, self.with.filter(|(known, _)| *known == id).map_or(0.0, |(_, long)| long + seconds)));
        let Some((id, long)) = self.with else { return };
        let apart = if self.tuned.0 == Some(id) { SAME_TUNE } else { TUNES_APART };
        // In hell nobody has a tune.
        if long >= SETTLED && self.tuned.1 > apart && line.stage != 2 {
            self.tune(id);
        }
    }

    /// The next of the sound, left and right by turns: the music, and all that is heard from a view.
    pub fn play(&mut self, line: &Timeline, head: f64, view: View, size: (usize, usize), out: &mut [f32]) {
        if line.looks.len() < 2 {
            out.fill(0.0);
            return;
        }
        if self.unheard.is_finite() && self.unheard > FORGOTTEN {
            // The world has gone on without the music: it is not told of all that at once.
            self.seed = self.seed.wrapping_add(1);
            self.music = Music::new(self.seed);
            self.unlooked = LOOK;
        }
        self.unheard = 0.0;
        if self.unlooked >= LOOK {
            self.unlooked = 0;
            self.music.set(mood_of(line, view, size));
            self.music.hear(&around(line, head, view, size));
        }
        self.music.render(out);
        self.unlooked += out.len() / 2;
    }
}

/// The animal the world's camera is with, when it is this listener's camera that is beside it.
fn met(line: &Timeline, head: f64, ear: &Ear) -> Option<u32> {
    let ([_, _, look, _], _) = line.about(head)?;
    let id = look.follow?;
    let spot = look.animals.get(&id)?;
    (ear.close > 0.5 && spot.at.distance(ear.middle) < ear.reach * 0.35).then_some(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use island_core::feed::{Beat, Card, Patch, Shot, Sky, STANDING};
    use island_sound::{Chord, Note};

    const SIZE: (usize, usize) = (1280, 720);

    fn card(kind: Kind) -> Card {
        Card { kind: kind as u8, size: 100, coat: [100; 3], ..Card::default() }
    }

    /// Two looks a second apart at animals that stand still, and cells on fire in the sector (0, 0).
    fn line(animals: &[(u32, Vec2, i32, Card)], fire: &[u8]) -> Timeline {
        let mut line = Timeline::default();
        lay(&mut line, animals, fire, &Beat::default());
        line
    }

    /// One more such stretch, with the temper and the sky of `like`.
    fn lay(line: &mut Timeline, animals: &[(u32, Vec2, i32, Card)], fire: &[u8], like: &Beat) {
        let look: Vec<i32> = animals.iter().flat_map(|(id, at, doing, _)| [*id as i32, at.x as i32, at.y as i32, *doing]).collect();
        let patch = Patch { looks: vec![look.clone(), look], who: animals.iter().map(|(id, _, _, card)| (*id, card.clone())).collect(), fire: fire.to_vec(), ..Patch::default() };
        let shot = |at: f32| Shot { at, x: 0.0, y: 0.0, zoom: 1.0, cut: false };
        line.lay(&Beat { long: 2.0, seed: 5, number: 1, shots: vec![shot(0.0), shot(1.0)], alive: vec![(0, 0)], ..like.clone() }, &[((0, 0), &patch)]);
    }

    fn view(at: Vec2, zoom: f32) -> View {
        View::of(at, zoom, SIZE.0, SIZE.1)
    }

    fn find(scene: &Scene, kind: SourceKind, id: u32) -> Option<Source> {
        scene.sources.iter().copied().find(|s| s.kind == kind && s.id == id)
    }

    #[test]
    fn an_animal_is_heard_on_its_side_and_as_near_as_it_is() {
        let at = Vec2::new(1500.0, 1500.0);
        let deer = |id: u32, dx: f32| (id, at + Vec2::new(dx, 0.0), STANDING, card(Kind::Deer));
        let line = line(&[deer(1, 0.0), deer(2, 500.0), deer(3, -500.0), deer(4, 3000.0)], &[]);
        let scene = around(&line, 0.5, view(at, 1.0), SIZE);
        let of = |id| find(&scene, SourceKind::Deer, id);
        let (middle, right, left) = (of(1).expect("in the middle"), of(2).expect("on the right"), of(3).expect("on the left"));
        assert!(middle.pan.abs() < 0.05 && right.pan > 0.4 && left.pan < -0.4, "{middle:?} {right:?} {left:?}");
        assert!(middle.near > 0.8 && right.near < middle.near && right.near > 0.2);
        assert!(of(4).is_none(), "out of earshot");
        let higher = around(&line, 0.5, view(at, 0.4), SIZE);
        assert!(higher.close < scene.close && find(&higher, SourceKind::Deer, 1).is_some_and(|s| s.near < middle.near));
        assert_eq!(around(&line, 0.5, view(at, 0.05), SIZE), Scene::default(), "a map is silent");
        // A phone held upright, with twice the pixels or not, hears the same.
        let phone = |w: usize, h: usize| around(&line, 0.5, View::of(at, 1.0, w, h), (w, h));
        assert!((phone(390, 844).close - phone(780, 1688).close).abs() < 1e-3);
        assert_eq!(around(&Timeline::default(), 0.0, view(at, 1.0), SIZE), Scene::default(), "nothing before there is a world");
    }

    #[test]
    fn what_an_animal_does_and_is_becomes_what_it_feels() {
        let at = Vec2::new(1500.0, 1500.0);
        let feel = |kind: Kind, doing: i32, told: u8| {
            let line = line(&[(7, at, doing, Card { feel: told, ..card(kind) })], &[]);
            find(&around(&line, 0.5, view(at, 1.0), SIZE), voice_of(kind), 7).expect("heard").feel
        };
        assert_eq!(feel(Kind::Deer, STANDING, 0), Feel::Calm);
        assert_eq!(feel(Kind::Deer, EATING, 0), Feel::Grazing);
        assert_eq!(feel(Kind::Deer, RESTING, 0), Feel::Resting);
        assert_eq!(feel(Kind::Hare, HURRYING, 0), Feel::Afraid);
        assert_eq!(feel(Kind::Wolf, HURRYING, 0), Feel::Hunting);
        assert_eq!(feel(Kind::Wolf, HURRYING, FLEEING), Feel::Afraid, "a wolf that runs for its life");
        assert_eq!(feel(Kind::Deer, HURRYING, NEWBORN), Feel::Afraid);
        assert_eq!(feel(Kind::Deer, STANDING, NEWBORN), Feel::Newborn);
        assert_eq!(feel(Kind::Deer, EATING, HURT), Feel::Hurt);
        assert_eq!(feel(Kind::Fox, STANDING, COURTING), Feel::Courting);
        assert_eq!(feel(Kind::Deer, HURRYING, DYING), Feel::Dying);
        // The grown one beside a young one has it with it; another of its kind farther off has not.
        let fawn = Card { age: YOUNG, size: 64, ..card(Kind::Deer) };
        let line = line(&[(1, at, STANDING, card(Kind::Deer)), (2, at + Vec2::new(60.0, 0.0), STANDING, fawn), (3, at + Vec2::new(-90.0, 0.0), RESTING, card(Kind::Deer))], &[]);
        let scene = around(&line, 0.5, view(at, 1.0), SIZE);
        let of = |id| find(&scene, SourceKind::Deer, id).expect("heard");
        assert_eq!((of(1).feel, of(3).feel, of(2).age), (Feel::WithYoung, Feel::Resting, Age::Young));
    }

    #[test]
    fn of_a_crowd_the_nearest_are_heard_and_the_dying_before_them() {
        let at = Vec2::new(1500.0, 1500.0);
        let mut herd: Vec<_> = (0..80).map(|i| (i, at + Vec2::from_angle(i as f32) * (i as f32 * 5.0), STANDING, card(Kind::Deer))).collect();
        herd[60].3.feel = DYING;
        let scene = around(&line(&herd, &[1, 1, 2, 1, 14, 14, 15, 14, 15, 15, 16, 15]), 0.5, view(at, 1.0), SIZE);
        assert!(scene.sources.len() <= MOST, "{}", scene.sources.len());
        assert!((0..8).all(|id| find(&scene, SourceKind::Deer, id).is_some()));
        assert!(find(&scene, SourceKind::Deer, 60).is_some_and(|s| s.feel == Feel::Dying));
        assert!(find(&scene, SourceKind::Deer, 79).is_none());
        let fires = scene.sources.iter().filter(|s| s.kind == SourceKind::Fire).count();
        assert!((1..=FIRES).contains(&fires), "{fires}");
    }

    #[test]
    fn a_fire_is_heard_where_it_burns_and_a_far_one_is_not() {
        // The cells about (15, 15) of the first sector, which are about (1488, 1488).
        let line = line(&[], &[15, 15, 16, 15, 15, 16, 16, 16]);
        let heard = |at: Vec2, zoom: f32| {
            let scene = around(&line, 0.5, view(at, zoom), SIZE);
            scene.sources.iter().filter(|s| s.kind == SourceKind::Fire).copied().max_by(|a, b| a.near.total_cmp(&b.near))
        };
        let here = heard(Vec2::new(1500.0, 1500.0), 1.0).expect("beside it");
        let aside = heard(Vec2::new(1000.0, 1500.0), 1.0).expect("on the right");
        assert!(here.near > 0.6 && aside.near < here.near && aside.pan > 0.3, "{here:?} {aside:?}");
        assert!(heard(Vec2::new(4500.0, 1500.0), 1.0).is_none());
        let alarmed = |at: Vec2, zoom: f32| alarm(&line, view(at, zoom), SIZE);
        assert!(alarmed(Vec2::new(1500.0, 1500.0), 1.0) > 0.2);
        assert_eq!(alarmed(Vec2::new(4500.0, 1500.0), 1.0), 0.0);
    }

    #[test]
    fn a_lake_laps_and_a_wood_rustles_beside_the_camera() {
        let (line, land) = (line(&[], &[]), Land { seed: 5 });
        let place = |wanted: Ground| {
            let points = (0..40_000).map(|i| Vec2::new((i % 200) as f32, (i / 200) as f32) * CELL * 2.0 + CELL);
            points.into_iter().find(|p| [Vec2::ZERO, Vec2::X, Vec2::Y].iter().all(|by| land.ground(*p + *by * CELL, 0.0) == wanted)).expect("such a place")
        };
        for (ground, kind) in [(Ground::Lake, SourceKind::Water), (Ground::Forest, SourceKind::Trees)] {
            let scene = around(&line, 0.5, view(place(ground), 1.0), SIZE);
            let near = scene.sources.iter().filter(|s| s.kind == kind).map(|s| s.near).fold(0.0, f32::max);
            assert!(near > 0.6, "{ground:?} {near}");
        }
    }

    #[test]
    fn the_music_lets_a_herd_speak_beside_the_camera_and_not_from_afar() {
        let at = Vec2::new(1500.0, 1500.0);
        let herd: Vec<_> = (0..8).map(|i| (i, at + Vec2::from_angle(i as f32) * 120.0, STANDING, card(Kind::Hare))).collect();
        let line = line(&herd, &[]);
        let speeches = |at: Vec2| {
            let (mut music, mut spoken) = (Music::new(3), 0);
            let (mut piece, mut notes) = (vec![0.0; 8820 * 2], [Note::default(); 512]);
            for _ in 0..100 {
                music.hear(&around(&line, 0.5, view(at, 1.0), SIZE));
                music.render(&mut piece);
                let n = music.trace(&mut notes);
                spoken += notes[..n].iter().filter(|note| note.voice == 18).count();
            }
            spoken
        };
        assert!(speeches(at) > 0, "twenty seconds beside eight hares and not a word");
        assert_eq!(speeches(at + Vec2::new(4000.0, 0.0)), 0);
    }

    #[test]
    fn what_an_animal_feels_is_heard_when_it_is_seen() {
        let at = Vec2::new(1500.0, 1500.0);
        let herd = |feel: u8| [(1, at, STANDING, Card { feel, ..card(Kind::Deer) })];
        let mut line = line(&herd(0), &[]);
        lay(&mut line, &herd(HURT), &[], &Beat::default());
        let feel = |head: f64| find(&around(&line, head, view(at, 1.0), SIZE), SourceKind::Deer, 1).expect("heard").feel;
        assert_eq!((feel(0.5), feel(2.5)), (Feel::Calm, Feel::Hurt), "the newest stretch is laid some seconds before it is shown");
    }

    #[test]
    fn a_birth_out_of_earshot_does_not_go_before_what_is_near() {
        let at = Vec2::new(1500.0, 1500.0);
        let mut herd: Vec<_> = (0..40).map(|i| (i, at + Vec2::from_angle(i as f32) * 150.0, STANDING, card(Kind::Deer))).collect();
        let far = Ear::of(view(at, 1.0), SIZE).reach * 0.92;
        herd.push((99, at + Vec2::new(far, 0.0), STANDING, Card { feel: NEWBORN, ..card(Kind::Deer) }));
        assert!(find(&around(&line(&herd, &[]), 0.5, view(at, 1.0), SIZE), SourceKind::Deer, 99).is_none());
    }

    fn sky(light: f32) -> Sky {
        Sky { light: [light; 3], ..Sky::default() }
    }

    fn played(listener: &mut Listener, line: &Timeline, seconds: f32) -> Vec<f32> {
        let mut out = vec![0.0; (seconds * island_sound::RATE as f32) as usize * 2];
        listener.play(line, 0.5, view(Vec2::new(1500.0, 1500.0), 1.0), SIZE, &mut out);
        out
    }

    #[test]
    fn who_listens_before_there_is_a_world_hears_it_begin_as_the_world_is() {
        let brightest = |mood: f32, stage: u8, light: f32| {
            let mut listener = Listener::new(7);
            for _ in 0..10 {
                assert!(played(&mut listener, &Timeline::default(), 0.2).iter().all(|s| *s == 0.0));
                // What was told of before is not heard either, and does not begin the music.
                listener.news("hell");
            }
            let mut line = Timeline::default();
            lay(&mut line, &[], &[], &Beat { mood, stage, sky: sky(light), ..Beat::default() });
            assert!(played(&mut listener, &line, 1.0).iter().any(|s| s.abs() > 0.001));
            let mut chords = [Chord::default(); 64];
            let n = listener.music.chords(&mut chords);
            assert!(n > 0);
            chords[0]
        };
        let day = brightest(80.0, 0, 1.0);
        assert!(day.stage == 0 && day.rung <= 1, "a healthy island begins bright: {day:?}");
        let sad = brightest(20.0, 0, 0.34);
        assert!(sad.stage == 0 && sad.rung >= 3, "{sad:?}");
        assert_eq!((brightest(95.0, 1, 1.0).stage, brightest(5.0, 2, 1.0).stage), (1, 2));
    }

    #[test]
    fn each_tone_of_the_news_has_its_sound() {
        let line = line(&[], &[]);
        let tones = [("good", Sting::Good), ("bad", Sting::Ill), ("gold", Sting::Gold), ("hell", Sting::Hell), ("plain", Sting::Born), ("evolve", Sting::Evolve), ("wonder", Sting::Wonder), ("loss", Sting::Loss)];
        let mut all: Vec<Vec<f32>> = Vec::new();
        for (tone, sting) in tones {
            let after = |tell: &dyn Fn(&mut Listener)| {
                let mut listener = Listener::new(3);
                played(&mut listener, &line, 0.5);
                tell(&mut listener);
                played(&mut listener, &line, 1.5)
            };
            let heard = after(&|listener| listener.news(tone));
            assert!(heard == after(&|listener| listener.music.sting(sting)), "{tone} is not {sting:?}");
            assert!(!all.contains(&heard), "{tone} sounds like another");
            all.push(heard);
        }
    }

    #[test]
    fn what_happens_while_nobody_listens_is_never_heard() {
        let (line, at) = (line(&[], &[]), view(Vec2::new(1500.0, 1500.0), 1.0));
        let muted = |news: bool, seconds: usize| {
            let mut listener = Listener::new(3);
            played(&mut listener, &line, 0.5);
            for n in 0..seconds * 10 {
                listener.pass(&line, 0.5, at, SIZE, 0.1);
                if news && n > 12 {
                    listener.news(["good", "bad", "plain", "wonder"][n % 4]);
                    listener.sting(Sting::Boom);
                    listener.tune(n as u32);
                }
            }
            played(&mut listener, &line, 1.0)
        };
        assert!(muted(true, 10) == muted(false, 10));
        assert!(muted(true, 60) == muted(false, 60));
    }

    #[test]
    fn an_animal_the_camera_comes_to_has_its_tune_once() {
        let at = Vec2::new(1500.0, 1500.0);
        let mut line = Timeline::default();
        lay(&mut line, &[(4, at, STANDING, card(Kind::Deer))], &[], &Beat { follow: Some(4), sky: sky(1.0), mood: 70.0, ..Beat::default() });
        let tunes = |from: Vec2| {
            let (mut listener, mut notes, mut played) = (Listener::new(3), [Note::default(); 512], 0);
            let mut out = vec![0.0; 8820 * 2];
            for _ in 0..50 {
                listener.play(&line, 0.5, view(from, 1.0), SIZE, &mut out);
                listener.pass(&line, 0.5, view(from, 1.0), SIZE, 0.2);
                let n = listener.music.trace(&mut notes);
                played += notes[..n].iter().filter(|note| note.voice == 17).count();
            }
            played
        };
        assert_eq!(tunes(at), 4, "four notes, once in ten seconds");
        assert_eq!(tunes(at + Vec2::new(900.0, 0.0)), 0, "whoever looks elsewhere does not hear it");
    }
}
