//! The viewer, for a browser: the same timeline, pictures and music as the server's video, compiled to WASM. The
//! page fetches the feed and hands it here; this draws each frame into its own memory, which the page puts on a
//! canvas, and makes the sound the page plays. A viewer may follow the world's camera or go where they like.

use island_core::feed::{Beat, Patch, Said, FELT, HEARD};
use island_core::{Kind, Land, Mark, Sector, Sort, Vec2, HEX, HEX_INNER, SECTOR};
use island_draw::ground::Paint;
use island_draw::hear::Listener;
use island_draw::scene::{Drawn, FAR};
use island_draw::{Art, Frame, Picture, Scene, Timeline, View};
use island_sound::Sting;
use serde::Serialize;
use wasm_bindgen::prelude::*;

/// How far behind the newest of the feed the picture runs, in seconds: a slow network is not seen.
const BEHIND: f32 = 3.2;
/// A picture that has fallen this many seconds behind the newest (the page was asleep) goes straight to where it
/// should be, and does not hurry through what it missed. The page lays no more once it has nine seconds to show.
const LOST: f32 = 9.0;

#[derive(Serialize)]
struct Label<'a> {
    x: f32,
    y: f32,
    name: &'a str,
    ward: &'a str,
}

#[derive(Serialize, Default)]
struct Told {
    /// Seconds of the feed ahead of the picture.
    ahead: f32,
    labels: Vec<serde_json::Value>,
    /// What is due to be said: `["cap", text, seconds]`, `["news", text, tone]`, or `["line", text, tone]` for news
    /// no phone is shaken for.
    said: Vec<(String, String, String)>,
    /// The camera is the viewer's own.
    free: bool,
    /// So far off that herds are dots: the map.
    far: bool,
    /// How near the camera is: 0 an animal, 1 a herd, 2 a valley, 3 the whole land.
    scale: u8,
}

/// The viewer's camera on its way somewhere: from, to, and how far along, of 1.
struct Flight {
    from: (Vec2, f32),
    to: (Vec2, f32),
    along: f32,
}

/// The nearest a camera goes, and how long a flight takes, in seconds.
const NEAREST: f32 = 2.2;
const FLIGHT: f32 = 0.9;
/// The most tiles of the ground painted in a frame, on the fastest device.
const TILES: usize = 12;
/// How far ahead of a camera that is dragged its land is asked for, in seconds of its way.
const LOOKS_AHEAD: f32 = 0.8;
/// The animals of a view are asked for from a little farther off than they are drawn, so as to be there by then.
const ASKED: f32 = FAR * 0.85;

#[wasm_bindgen]
pub struct Viewer {
    line: Timeline,
    scene: Scene,
    frame: Frame,
    pictures: Vec<(String, Picture)>,
    art: Option<Art>,
    drawn: Drawn,
    view: View,
    /// Where the picture is on the timeline's clock, in seconds: `f64` as the timeline's own, for a page left
    /// open for days.
    head: f64,
    /// The picture has been put near the newest of the feed. The feed is laid before the pictures it is drawn
    /// with are in, and how long they take is not known, so this is done when the drawing begins.
    placed: bool,
    rate: f32,
    /// A beat taken in and its patches so far, until all are in.
    coming: Option<(Beat, Vec<(Sector, Patch)>)>,
    /// The viewer's own camera, when they have left the world's: where, and how near.
    free: Option<(Vec2, f32)>,
    flight: Option<Flight>,
    /// Where the viewer's own camera was at the last frame, and how it has been going: world units a second.
    was: Option<Vec2>,
    going: Vec2,
    listener: Listener,
}

impl Default for Viewer {
    fn default() -> Self {
        Self::new()
    }
}

#[wasm_bindgen]
impl Viewer {
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new() -> Self {
        Self {
            line: Timeline::default(),
            scene: Scene::new(0),
            frame: Frame::new(2, 2),
            pictures: Vec::new(),
            art: None,
            drawn: Drawn::default(),
            view: View { left: 0.0, top: 0.0, k: 1.0 },
            head: 0.0,
            placed: false,
            rate: 1.0,
            coming: None,
            free: None,
            flight: None,
            was: None,
            going: Vec2::ZERO,
            listener: Listener::new(7),
        }
    }

    /// One of the game's pictures, as the page decoded it: `herbivore_atlas`, `shadow`, `props_atlas` and so on.
    pub fn picture(&mut self, name: &str, w: u32, h: u32, rgba: &[u8]) {
        if let Some(picture) = Picture::new(w as usize, h as usize, rgba) {
            self.pictures.push((name.to_owned(), picture));
        }
        let find = |name: &str| self.pictures.iter().find(|(n, _)| n == name).map(|(_, p)| p.clone());
        let each = |tail: &str| Kind::ALL.iter().map(|k| find(&format!("{}{tail}", k.life().art))).collect::<Option<Vec<_>>>();
        if let (Some(animals), Some(bodies), Some(shadow), Some(props)) = (each("_atlas"), each("_carcass_atlas"), find("shadow"), find("props_atlas")) {
            self.art = Some(Art { animals, bodies, shadow, props });
        }
    }

    pub fn resize(&mut self, w: u32, h: u32) {
        if (w as usize, h as usize) != (self.frame.w, self.frame.h) && w > 0 && h > 0 {
            self.frame = Frame::new(w as usize, h as usize);
        }
    }

    /// Paints up to `tiles` tiles of the ground that the last frame's view lacks, and gives back how many it did.
    /// The page calls this before each `draw`, which then paints none but the few coarse ones that stand in: so
    /// it can time the painting by itself, and let it have what its device can spare.
    pub fn paint(&mut self, tiles: usize) -> usize {
        if !self.placed || self.scene.ground.seed() != self.line.seed {
            return 0;
        }
        let paint = Paint::new(&self.line.fields, &self.line.hexes, &self.line.sky, self.head);
        self.scene.ground.prepare((self.frame.w, self.frame.h), self.view, &paint, tiles.clamp(1, TILES))
    }

    /// A stretch's beat, as fetched. Gives back the sectors whose patches are wanted for it, as `x_y` words
    /// with spaces between: the ones alive about where the camera is.
    pub fn beat(&mut self, json: &str) -> String {
        // One laid already, met again after the page went back for the newest, is let pass.
        let Some(beat) = serde_json::from_str::<Beat>(json).ok().filter(|beat| !self.line.has(beat)) else { return String::new() };
        let mut places = self.bound_for();
        if places.is_empty() {
            places.extend(beat.shots.iter().map(|shot| (Vec2::new(shot.x, shot.y), shot.zoom)));
        }
        let mut wanted = self.seen_from_all(&places);
        wanted.retain(|sector| beat.alive.contains(sector));
        self.coming = Some((beat, Vec::new()));
        wanted.iter().map(|(x, y)| format!("{x}_{y}")).collect::<Vec<_>>().join(" ")
    }

    /// The patches the camera lacks of the stretches already laid, as `n/x_y` words: the viewer's own has moved
    /// since they were asked for, or is on its way, or the viewer has just gone back to the world's. Nothing from
    /// far off.
    #[must_use]
    pub fn missing(&self) -> String {
        let own = self.bound_for();
        let mut lacks = self.line.missing(&self.seen_from_all(&own), 12);
        if own.is_empty() {
            // The world's camera is known for each stretch: of each only what it sees then is wanted.
            for look in &self.line.looks {
                let seen = self.seen_from(Vec2::new(look.shot.x, look.shot.y), look.shot.zoom);
                let of_it = self.line.missing(&seen, usize::MAX).into_iter().filter(|(n, _)| *n == look.n);
                for one in of_it {
                    if !lacks.contains(&one) {
                        lacks.push(one);
                    }
                }
            }
            lacks.truncate(12);
        }
        lacks.iter().map(|(n, (x, y))| format!("{n}/{x}_{y}")).collect::<Vec<_>>().join(" ")
    }

    /// One of them, as fetched; an empty one when it could not be had, so that it is not asked for again.
    pub fn late(&mut self, n: f64, x: i32, y: i32, json: &str) {
        self.line.late(n as u64, (x, y), serde_json::from_str::<Patch>(json).ok().as_ref());
    }

    /// One of the patches asked for.
    pub fn patch(&mut self, x: i32, y: i32, json: &str) {
        if let (Some((_, patches)), Ok(patch)) = (&mut self.coming, serde_json::from_str::<Patch>(json)) {
            patches.push(((x, y), patch));
        }
    }

    /// The stretch is all in: it is laid on the timeline.
    pub fn lay(&mut self) {
        let Some((beat, patches)) = self.coming.take() else { return };
        let patches: Vec<_> = patches.iter().map(|(sector, patch)| (*sector, patch)).collect();
        if self.line.lay(&beat, &patches) {
            // Another world: its timeline has begun again from nothing.
            (self.head, self.placed) = (0.0, false);
        }
        if !self.placed {
            (self.free, self.flight) = (None, None);
        }
    }

    /// Puts the picture `BEHIND` the newest, when the drawing begins and again should it be `LOST` behind. What the
    /// camera was then on is given back to be said; the news and blows from before that moment are old, and are
    /// dropped.
    fn place(&mut self) -> Option<Said> {
        if self.placed && self.ahead() < LOST {
            return None;
        }
        (self.placed, self.rate) = (true, 1.0);
        self.head = (self.line.laid - f64::from(BEHIND)).max(0.0);
        self.line.advance(self.head).0.into_iter().rev().find(|one| matches!(one, Said::Caption { .. }))
    }

    /// Seconds of the feed not yet shown.
    #[must_use]
    pub fn ahead(&self) -> f32 {
        (self.line.laid - self.head) as f32
    }

    /// Draws the next frame, `seconds` after the last; `pace` is the world's own, under 1 when its server is
    /// busy. Gives back, as JSON, the names to write over it and what is due to be said.
    pub fn draw(&mut self, seconds: f32, pace: f32) -> String {
        if self.art.is_none() || self.line.looks.len() < 2 {
            return String::new();
        }
        let caption = self.place();
        let Some(art) = &self.art else { return String::new() };
        let ahead = self.ahead();
        let wanted = (pace.clamp(0.1, 1.0) * (1.0 + (ahead - BEHIND) * 0.14)).clamp(0.12, 1.25);
        self.rate += (wanted - self.rate) * (seconds * 1.5).min(1.0);
        self.head = (self.head + f64::from(seconds * self.rate)).min((self.line.laid - 0.001).max(0.0));
        let (said, blows) = self.line.advance(self.head);
        let mut told = Told { ahead, free: self.free.is_some(), ..Told::default() };
        for one in caption.into_iter().chain(said) {
            match one {
                Said::Caption { text, seconds, .. } => told.said.push(("cap".to_owned(), text, seconds.to_string())),
                Said::News { text, tone, ring, .. } => {
                    if ring >= HEARD {
                        self.listener.news(&tone);
                    }
                    told.said.push((if ring >= FELT { "news" } else { "line" }.to_owned(), text, tone));
                }
            }
        }
        if !blows.is_empty() {
            self.scene.strike();
            self.listener.sting(Sting::Boom);
        }
        if let Some(flight) = &mut self.flight {
            flight.along = (flight.along + seconds / FLIGHT).min(1.0);
            let eased = flight.along * flight.along * (3.0 - 2.0 * flight.along);
            // The way is covered evenly as it is seen: quickly while far off, slowly at the end.
            let zoom = flight.from.1 * (flight.to.1 / flight.from.1).powf(eased);
            let gone = if (flight.to.1 - flight.from.1).abs() < 1e-4 { eased } else { (1.0 / flight.from.1 - 1.0 / zoom) / (1.0 / flight.from.1 - 1.0 / flight.to.1) };
            self.free = Some((flight.from.0 + (flight.to.0 - flight.from.0) * gone.clamp(0.0, 1.0), zoom));
            if flight.along >= 1.0 {
                self.flight = None;
            }
        }
        // How a dragged camera goes, evened over a few frames: a finger moves by fits. A flight knows its end.
        let gone = match (self.free, self.was) {
            (Some((at, _)), Some(was)) if self.flight.is_none() => (at - was) / seconds.max(0.001),
            _ => Vec2::ZERO,
        };
        self.going += (gone - self.going) * (seconds * 8.0).min(1.0);
        self.was = self.free.map(|(at, _)| at);
        let (at, zoom) = self.free.or_else(|| self.line.camera(self.head)).unwrap_or_default();
        self.view = View::of(at, zoom, self.frame.w, self.frame.h);
        self.listener.pass(&self.line, self.head, self.view, (self.frame.w, self.frame.h), seconds);
        told.far = self.view.k < FAR;
        told.scale = match self.view.k {
            k if k < FAR => 3,
            k if k < 0.4 => 2,
            k if k < 1.3 => 1,
            _ => 0,
        };
        self.drawn = self.scene.draw(&mut self.frame, &self.line, self.head, seconds, self.view, art, 0);
        told.labels = self.drawn.labels.iter().map(|l| serde_json::json!(Label { x: l.at.x, y: l.at.y, name: &l.name, ward: &l.ward })).collect();
        serde_json::to_string(&told).unwrap_or_default()
    }

    /// Where the frame's pixels are in this module's memory, four bytes each, and how many bytes.
    #[must_use]
    pub fn pixels(&self) -> usize {
        self.frame.bytes().as_ptr() as usize
    }

    #[must_use]
    pub fn pixels_len(&self) -> usize {
        self.frame.bytes().len()
    }

    /// The animal under a tap, as JSON: its number, name, kind, who cares for it, which generation of their line it
    /// is and its state; nothing when none is near. The rest of its life is at `/api/life/<id>`. It answers with its own
    /// four notes.
    #[must_use]
    pub fn tap(&mut self, x: f32, y: f32) -> String {
        let reach = (self.frame.w.min(self.frame.h) as f32 * 0.06).max(24.0);
        if self.view.k < FAR {
            return String::new();
        }
        let near = self.drawn.animals.iter().map(|(id, at, half)| (*id, at.distance(Vec2::new(x, y)) - half * 0.5)).filter(|(_, far)| *far < reach).min_by(|a, b| a.1.total_cmp(&b.1));
        let Some((id, _)) = near else { return String::new() };
        let Some(card) = self.line.who.get(&id) else { return String::new() };
        let kind = Kind::of(usize::from(card.kind)).map_or("", |k| k.life().one);
        self.listener.tune(id);
        serde_json::json!({"id": id, "name": card.name, "kind": kind, "ward": card.ward, "line": card.line, "state": card.state}).to_string()
    }

    /// Where an animal is on the screen, for a camera that goes along with it: `[x, y]` of the frame's pixels, `far`
    /// while the map is seen and no animal is drawn, and nothing when it is not on the screen.
    #[must_use]
    pub fn spot(&self, id: u32) -> String {
        if self.view.k < FAR {
            return "far".to_owned();
        }
        self.drawn.animals.iter().find(|(of, ..)| *of == id).map_or_else(String::new, |(_, at, _)| serde_json::json!([at.x, at.y]).to_string())
    }

    /// What hidden thing a place on the screen may be, as the body of the page's `find`: the one that shines on a
    /// winter's night by its number, or the place of the glade. Empty for all the rest: the server is asked only then.
    /// Others may shine too, and nothing here tells them from it: the server knows.
    pub fn secret(&self, x: f32, y: f32) -> String {
        if self.view.k < FAR {
            return String::new();
        }
        let tapped = Vec2::new(x, y);
        let shines = |id: &u32| self.line.who.get(id).is_some_and(|card| card.mark == Mark::Glowing as u8);
        if let Some((id, ..)) = self.drawn.animals.iter().find(|(id, at, half)| at.distance(tapped) < half.max(24.0) && shines(id)) {
            return serde_json::json!({"id": id}).to_string();
        }
        let place = self.view.world(tapped);
        let sites = self.line.fields.values().flat_map(island_draw::sites::told);
        let glade = sites.into_iter().find(|site| site.what == Sort::Glade && site.at.distance(place) < Sort::Glade.reach());
        glade.map_or_else(String::new, |_| serde_json::json!({"x": place.x.round(), "y": place.y.round()}).to_string())
    }

    /// The viewer drags the world by so many pixels, or draws it nearer by `nearer` (1 for neither) about the
    /// point of the screen under their fingers: the camera is theirs from now, from one animal to the whole land.
    pub fn roam(&mut self, dx: f32, dy: f32, nearer: f32, fx: f32, fy: f32) {
        self.flight = None;
        let (at, zoom) = self.free.or_else(|| self.line.camera(self.head)).unwrap_or_default();
        let (w, h) = (self.frame.w, self.frame.h);
        let to_zoom = (zoom * nearer).clamp(self.widest(), NEAREST);
        // What was under the fingers stays under them.
        let held = Vec2::new(fx, fy);
        let slid = View::of(at, zoom, w, h).world(held) - View::of(at, to_zoom, w, h).world(held);
        let to = at + slid - Vec2::new(dx, dy) / self.view.k;
        self.free = Some((if self.in_reach(to) { to } else { at }, to_zoom));
    }

    /// Not far into the mist: a hex open, or one beside an open one.
    fn in_reach(&self, at: Vec2) -> bool {
        let (open, hex) = (&self.line.hexes, Land::hex_of(at));
        open.is_empty() || open.contains_key(&hex) || Land::hexes_beside(hex).iter().any(|next| open.contains_key(next))
    }

    /// Where the viewer's own camera will be, first of all, and where it is: the end of its flight, or a little
    /// ahead of the drag. Nothing while the world's camera leads.
    fn bound_for(&self) -> Vec<(Vec2, f32)> {
        let Some((at, zoom)) = self.free else { return Vec::new() };
        if let Some(flight) = &self.flight {
            return vec![flight.to, (at, zoom)];
        }
        // No farther ahead than a screen: a throw across the whole land asks for none of what it flies over.
        let screen = Vec2::new(self.frame.w as f32, self.frame.h as f32) / self.view.k.max(1e-3);
        let ahead = (self.going * LOOKS_AHEAD).clamp(-screen, screen);
        if ahead.length() < 40.0 { vec![(at, zoom)] } else { vec![(at, zoom), (at + ahead, zoom)] }
    }

    /// The sectors cameras see, each once, those of the first camera first.
    fn seen_from_all(&self, places: &[(Vec2, f32)]) -> Vec<Sector> {
        let mut all: Vec<Sector> = Vec::new();
        for (at, zoom) in places {
            for sector in self.seen_from(*at, *zoom) {
                if !all.contains(&sector) {
                    all.push(sector);
                }
            }
        }
        all
    }

    /// The sectors a camera sees, with a margin, from the middle of the view outwards.
    fn seen_from(&self, at: Vec2, zoom: f32) -> Vec<Sector> {
        let view = View::of(at, zoom, self.frame.w, self.frame.h);
        if view.k < ASKED {
            return Vec::new();
        }
        let reach = Vec2::new(self.frame.w as f32, self.frame.h as f32) / view.k;
        let corner = Vec2::new(view.left, view.top);
        let (from, to) = (Land::sector_of(corner - Vec2::splat(300.0)), Land::sector_of(corner + reach + Vec2::splat(300.0)));
        let mut seen: Vec<Sector> = (from.0..=to.0).flat_map(|x| (from.1..=to.1).map(move |y| (x, y))).collect();
        let far = |(x, y): &Sector| (Vec2::new(*x as f32 + 0.5, *y as f32 + 0.5) * SECTOR).distance_squared(at);
        seen.sort_by(|a, b| far(a).total_cmp(&far(b)));
        seen
    }

    /// How near a camera is when all the open land is on the screen.
    fn widest(&self) -> f32 {
        let (w, h) = (self.frame.w as f32, self.frame.h as f32);
        let across = if w > h { 1600.0 } else { 780.0 };
        let (_, size) = self.spread();
        let fit = (across / (size.x * 1.12)).min(across * h / (w * size.y * 1.12));
        fit.clamp(0.012, 0.2)
    }

    /// The middle of the open land, and how far it is across and down, in world units.
    fn spread(&self) -> (Vec2, Vec2) {
        let mut middles = self.line.hexes.keys().map(|hex| Land::hex_middle(*hex));
        let first = middles.next().unwrap_or_default();
        let (least, most) = middles.fold((first, first), |(least, most), middle| (least.min(middle), most.max(middle)));
        ((least + most) / 2.0, most - least + 2.0 * Vec2::new(HEX_INNER, HEX))
    }

    fn fly(&mut self, to: Vec2, zoom: f32) {
        let from = self.free.or_else(|| self.line.camera(self.head)).unwrap_or_default();
        self.free = Some(from);
        self.flight = Some(Flight { from, to: (to, zoom.clamp(self.widest(), NEAREST)), along: 0.0 });
    }

    /// Up to where the whole land is seen at once, its herds as dots.
    pub fn map(&mut self) {
        let (middle, _) = self.spread();
        self.fly(middle, self.widest());
    }

    /// Twice as near, to the point of the screen that was tapped twice.
    pub fn nearer(&mut self, x: f32, y: f32) {
        let (_, zoom) = self.free.or_else(|| self.line.camera(self.head)).unwrap_or_default();
        let to = self.view.world(Vec2::new(x, y));
        if self.in_reach(to) {
            self.fly(to, zoom * 2.2);
        }
    }

    /// Back to the world's own camera.
    pub fn follow(&mut self) {
        self.free = None;
        self.flight = None;
    }

    /// From far off, a tap flies down to the herd nearest it, or to the place itself: true when the map took it.
    pub fn descend(&mut self, x: f32, y: f32) -> bool {
        if self.view.k >= FAR {
            return false;
        }
        let tapped = Vec2::new(x, y);
        let herd = self.drawn.herds.iter().map(|(on, place)| (on.distance(tapped), *place)).filter(|(far, _)| *far < 70.0).min_by(|a, b| a.0.total_cmp(&b.0));
        let to = herd.map_or_else(|| self.view.world(tapped), |(_, place)| place);
        if self.in_reach(to) {
            self.fly(to, 0.85);
        }
        true
    }

    /// The next `frames` of the music, left and right by turns, and of all that is heard from where the camera is;
    /// silence while there is no world yet.
    pub fn sound(&mut self, frames: usize) -> Vec<f32> {
        let mut out = vec![0.0; frames.min(48_000) * 2];
        self.listener.play(&self.line, self.head, self.view, (self.frame.w, self.frame.h), &mut out);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use island_core::feed::Shot;

    /// A viewer with four stretches of a small land laid, every sector of it alive and none of its patches had
    /// but those the world's camera asked for.
    fn viewer() -> Viewer {
        let mut viewer = Viewer::new();
        viewer.resize(780, 1600);
        let land: Vec<Sector> = (-4..=4).flat_map(|x| (-4..=4).map(move |y| (x, y))).collect();
        for n in 1..=4 {
            let shot = |at: f32| Shot { at, x: 1500.0, y: 1500.0, zoom: 1.0, cut: false };
            let beat = Beat { n, long: 2.0, seed: 5, number: 1, shots: vec![shot(0.0), shot(1.0)], open: land.clone(), alive: land.clone(), ..Beat::default() };
            let wanted = viewer.beat(&serde_json::to_string(&beat).expect("a beat"));
            for name in wanted.split(' ') {
                let (x, y) = name.split_once('_').expect("a sector");
                viewer.patch(x.parse().expect("x"), y.parse().expect("y"), "{\"looks\":[],\"who\":{},\"bodies\":[],\"grass\":\"\",\"fire\":[],\"scorched\":[]}");
            }
            viewer.lay();
        }
        viewer
    }

    #[test]
    fn a_flight_asks_for_where_it_will_land_as_it_starts() {
        let mut viewer = viewer();
        assert_eq!(viewer.missing(), "", "the world's camera has all it needs");
        viewer.fly(Vec2::new(-7000.0, 7600.0), 1.0);
        assert!(viewer.missing().starts_with("1/-3_2 "), "{}", viewer.missing());
        assert!(viewer.beat(r#"{"n":5,"long":2.0,"seed":5,"number":1,"shots":[],"sky":{"season":0,"through":0.0,"year":1,"light":[1.0,1.0,1.0],"rain":0.0,"snow":0.0,"fog":0.0,"heat":0.0,"level":0.0},"said":[],"follow":null,"mood":50.0,"open":[[-3,2]],"alive":[[-3,2],[4,4]],"counts":[0,0,0,0,0],"stage":0,"flashes":[]}"#) == "-3_2");
        viewer.follow();
        assert_eq!(viewer.missing(), "");
        viewer.map();
        assert_eq!(viewer.missing(), "", "the map is drawn without them");
    }

    #[test]
    fn a_drag_asks_ahead_the_way_it_goes() {
        let mut viewer = viewer();
        let at = Vec2::new(2300.0, 1500.0);
        viewer.view = View::of(at, 1.0, 780, 1600);
        viewer.free = Some((at, 1.0));
        assert_eq!(viewer.missing(), "");
        viewer.going = Vec2::new(3000.0, 0.0);
        assert!(viewer.missing().starts_with("1/1_0"), "{}", viewer.missing());
        viewer.going = Vec2::new(900_000.0, 0.0);
        assert!(!viewer.missing().contains("/2_0"), "but no farther than a screen: {}", viewer.missing());
    }

    #[test]
    fn the_page_says_how_much_is_painted_within_bounds() {
        let mut viewer = viewer();
        assert_eq!(viewer.paint(5), 0, "nothing before the first frame");
        viewer.place();
        viewer.scene = Scene::new(viewer.line.seed);
        viewer.view = View::of(Vec2::new(1500.0, 1500.0), 1.0, 780, 1600);
        assert_eq!([viewer.paint(0), viewer.paint(5), viewer.paint(900)], [1, 5, TILES]);
    }

    #[test]
    fn a_camera_going_along_is_told_where_its_animal_is() {
        let mut viewer = Viewer::new();
        viewer.view = View { left: 0.0, top: 0.0, k: 1.0 };
        viewer.drawn.animals = vec![(7, Vec2::new(120.0, 340.0), 16.0)];
        assert_eq!(viewer.spot(7), "[120.0,340.0]");
        assert_eq!(viewer.spot(8), "", "not on the screen");
        viewer.view.k = FAR * 0.5;
        assert_eq!(viewer.spot(7), "far", "the map draws no animals");
    }

    fn stretch(n: u64) -> String {
        let shot = |at: f32| Shot { at, x: 1500.0, y: 1500.0, zoom: 1.0, cut: false };
        let said = vec![Said::News { at: 0.5, text: format!("news {n}"), tone: "good".into(), ring: 2 }, Said::Caption { at: 0.6, text: format!("caption {n}"), seconds: 4.0 }];
        serde_json::to_string(&Beat { n, long: 2.0, seed: 5, number: 1, shots: vec![shot(0.0), shot(1.0)], said, ..Beat::default() }).expect("a beat")
    }

    #[test]
    fn the_picture_begins_near_the_newest_however_long_the_pictures_took() {
        let mut viewer = Viewer::new();
        for n in 1..=5 {
            viewer.beat(&stretch(n));
            viewer.lay();
        }
        assert_eq!(viewer.ahead(), 10.0, "all of it is still to be shown");
        assert!(matches!(viewer.place(), Some(Said::Caption { text, .. }) if text == "caption 4"), "what the camera is on, and no old news");
        assert!((viewer.ahead() - BEHIND).abs() < 1e-4);
        // While it keeps near it is let be; when the page has slept it is put there again.
        viewer.beat(&stretch(6));
        viewer.lay();
        assert!(viewer.place().is_none() && viewer.ahead() > BEHIND + 1.0);
        for n in 40..=43 {
            viewer.beat(&stretch(n));
            viewer.lay();
        }
        assert!(viewer.place().is_some() && (viewer.ahead() - BEHIND).abs() < 1e-4);
    }

    #[test]
    fn a_stretch_met_again_is_not_laid_again() {
        let mut viewer = viewer();
        let laid = viewer.line.laid;
        for n in 3..=5 {
            viewer.beat(&stretch(n));
            viewer.lay();
        }
        assert_eq!((viewer.line.laid, viewer.line.looks.iter().filter(|look| look.n == 3).count()), (laid + 2.0, 2));
    }

    #[test]
    fn a_page_is_silent_until_the_first_stretch_is_laid() {
        let mut viewer = Viewer::new();
        viewer.resize(390, 844);
        assert!(viewer.sound(8820).iter().all(|s| *s == 0.0));
        let shot = |at: f32| Shot { at, x: 0.0, y: 0.0, zoom: 1.0, cut: false };
        let beat = Beat { n: 1, long: 2.0, seed: 5, number: 1, mood: 80.0, shots: vec![shot(0.0), shot(1.0)], sky: island_core::feed::Sky { light: [1.0; 3], ..Default::default() }, ..Beat::default() };
        let _ = viewer.beat(&serde_json::to_string(&beat).expect("json"));
        assert!(viewer.sound(8820).iter().all(|s| *s == 0.0), "not all of it is in");
        viewer.lay();
        viewer.place();
        assert!(viewer.sound(44_100).iter().any(|s| s.abs() > 0.001));
    }
}
