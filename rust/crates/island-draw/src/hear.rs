//! What is heard from where the camera is, for the video and a viewer's page alike: the animals nearest the middle
//! of the picture, what burns, laps and rustles about it, each on its own side and as near as it is seen to be.
//! The higher the camera, the fainter and duller all of it, and over a map there is only the music.

use crate::scene::View;
use crate::timeline::Timeline;
use island_core::feed::{Card, COURTING, DYING, EATING, HURRYING, HURT, NEWBORN, OLD, RESTING, YOUNG};
use island_core::{Ground, Kind, Land, Vec2, CELL, SECTOR_CELLS};
use island_sound::{Age, Feel, Scene, Source, SourceKind};
use std::collections::BTreeMap;

/// As many sources as the music listens to at once, and how many of them may be fires.
const MOST: usize = 24;
const FIRES: usize = 4;
/// World units across the shorter side of the picture when the camera is right among the animals, and when it is
/// so high that nothing below is heard.
const BESIDE: f32 = 600.0;
const ABOVE: f32 = 9000.0;
/// Nearer than this a grown one is with a young one, and a hunter that runs does so from a fire and not to its prey.
const TOGETHER: f32 = 170.0;
const SCORCHING: f32 = CELL * 3.0;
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
pub fn around(line: &Timeline, head: f32, view: View, size: (usize, usize)) -> Scene {
    let ear = Ear::of(view, size);
    if ear.close <= 0.0 || line.looks.len() < 2 {
        return Scene::default();
    }
    let burning = burning_cells(line, &ear);
    let mut sources = fires(&burning, &ear);
    sources.extend(shores_and_woods(line, &ear));
    let room = MOST.saturating_sub(sources.len());
    sources.extend(creatures(line, head, &ear, &burning, room));
    Scene { close: ear.close, sources }
}

/// How much burns about the camera, 0 to 1, for the music to be uneasy about: less from high up, but a fire that
/// is only seen from there still tells on it.
#[must_use]
pub fn alarm(line: &Timeline, view: View, size: (usize, usize)) -> f32 {
    let ear = Ear::of(view, size);
    line.fire_near(ear.middle, ear.reach) * (0.25 + 0.75 * ear.close)
}

fn burning_cells(line: &Timeline, ear: &Ear) -> Vec<((i32, i32), Vec2, f32)> {
    let mut out = Vec::new();
    for ((sx, sy), field) in &line.fields {
        for &(column, row) in &field.fire {
            let cell = (sx * SECTOR_CELLS + i32::from(column), sy * SECTOR_CELLS + i32::from(row));
            let at = Land::middle_of(cell);
            let near = ear.near(at);
            if near > 0.0 {
                out.push((cell, at, near));
            }
        }
    }
    out
}

/// The nearest places that burn. A place is as near as its nearest flame, and a lone flame is less than a front.
fn fires(burning: &[((i32, i32), Vec2, f32)], ear: &Ear) -> Vec<Source> {
    let mut fronts: BTreeMap<(i32, i32), (Vec2, f32, f32)> = BTreeMap::new();
    for &((column, row), at, near) in burning {
        let front = fronts.entry((column.div_euclid(FRONT), row.div_euclid(FRONT))).or_default();
        *front = (front.0 + at, front.1 + 1.0, front.2.max(near));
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
fn creatures(line: &Timeline, head: f32, ear: &Ear, burning: &[((i32, i32), Vec2, f32)], room: usize) -> Vec<Source> {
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
        let feel = feel_of(card, kind, to.doing, || burning.iter().any(|(_, fire, _)| fire.distance(at) < SCORCHING));
        let age = match card.age {
            YOUNG => Age::Young,
            OLD => Age::Old,
            _ => Age::Grown,
        };
        let size = f32::from(card.size) / 100.0;
        // A young one's voice is high for its age already: its smallness counts for half.
        let size = if age == Age::Young { size.sqrt() } else { size };
        let first = if matches!(feel, Feel::Newborn | Feel::Dying) { 0.4 } else { 0.0 };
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

/// What an animal sounds like it feels: the gravest thing first. One that hurries is afraid, unless it is a hunter,
/// which hurries after its prey, or away from a fire that is `scorching` it.
fn feel_of(card: &Card, kind: Kind, doing: i32, scorching: impl Fn() -> bool) -> Feel {
    match (card.feel, doing) {
        (DYING, _) => Feel::Dying,
        (_, HURRYING) if !kind.life().prey.is_empty() && !scorching() => Feel::Hunting,
        (_, HURRYING) => Feel::Afraid,
        (NEWBORN, _) => Feel::Newborn,
        (HURT, _) => Feel::Hurt,
        _ if card.sick => Feel::Hurt,
        (_, EATING) => Feel::Grazing,
        (COURTING, _) => Feel::Courting,
        (_, RESTING) => Feel::Resting,
        _ => Feel::Calm,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use island_core::feed::{Beat, Patch, Shot, STANDING};
    use island_sound::{Music, Note};

    const SIZE: (usize, usize) = (1280, 720);

    fn card(kind: Kind) -> Card {
        Card { kind: kind as u8, size: 100, coat: [100; 3], ..Card::default() }
    }

    /// Two looks a second apart at animals that stand still, and cells on fire in the sector (0, 0).
    fn line(animals: &[(u32, Vec2, i32, Card)], fire: &[u8]) -> Timeline {
        let look: Vec<i32> = animals.iter().flat_map(|(id, at, doing, _)| [*id as i32, at.x as i32, at.y as i32, *doing]).collect();
        let patch = Patch { looks: vec![look.clone(), look], who: animals.iter().map(|(id, _, _, card)| (*id, card.clone())).collect(), fire: fire.to_vec(), ..Patch::default() };
        let shot = |at: f32| Shot { at, x: 0.0, y: 0.0, zoom: 1.0, cut: false };
        let mut line = Timeline::default();
        line.lay(&Beat { long: 2.0, seed: 5, number: 1, shots: vec![shot(0.0), shot(1.0)], alive: vec![(0, 0)], ..Beat::default() }, &[((0, 0), &patch)]);
        line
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
        let feel = |kind: Kind, doing: i32, told: u8, fire: &[u8]| {
            let line = line(&[(7, at, doing, Card { feel: told, ..card(kind) })], fire);
            find(&around(&line, 0.5, view(at, 1.0), SIZE), voice_of(kind), 7).expect("heard").feel
        };
        assert_eq!(feel(Kind::Deer, STANDING, 0, &[]), Feel::Calm);
        assert_eq!(feel(Kind::Deer, EATING, 0, &[]), Feel::Grazing);
        assert_eq!(feel(Kind::Deer, RESTING, 0, &[]), Feel::Resting);
        assert_eq!(feel(Kind::Hare, HURRYING, 0, &[]), Feel::Afraid);
        assert_eq!(feel(Kind::Wolf, HURRYING, 0, &[]), Feel::Hunting);
        assert_eq!(feel(Kind::Wolf, HURRYING, 0, &[15, 16]), Feel::Afraid, "a wolf that runs from a fire");
        assert_eq!(feel(Kind::Deer, HURRYING, NEWBORN, &[]), Feel::Afraid);
        assert_eq!(feel(Kind::Deer, STANDING, NEWBORN, &[]), Feel::Newborn);
        assert_eq!(feel(Kind::Deer, EATING, HURT, &[]), Feel::Hurt);
        assert_eq!(feel(Kind::Fox, STANDING, COURTING, &[]), Feel::Courting);
        assert_eq!(feel(Kind::Deer, HURRYING, DYING, &[]), Feel::Dying);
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
}
