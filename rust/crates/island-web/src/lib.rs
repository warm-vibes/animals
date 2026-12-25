//! The viewer, for a browser: the same timeline, pictures and music as the server's video, compiled to WASM. The
//! page fetches the feed and hands it here; this draws each frame into its own memory, which the page puts on a
//! canvas, and makes the sound the page plays. A viewer may follow the world's camera or go where they like.

use island_core::feed::{Beat, Patch, Said, FELT, HEARD};
use island_core::{Kind, Land, Mark, Sector, Sort, Vec2, HEX, HEX_INNER};
use island_draw::scene::{Drawn, FAR};
use island_draw::{Art, Frame, Picture, Scene, Timeline, View};
use island_sound::{Mood, Music, Sting};
use serde::Serialize;
use wasm_bindgen::prelude::*;

/// How far behind the newest of the feed the picture runs, in seconds: a slow network is not seen.
const BEHIND: f32 = 3.2;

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

#[wasm_bindgen]
pub struct Viewer {
    line: Timeline,
    scene: Scene,
    frame: Frame,
    pictures: Vec<(String, Picture)>,
    art: Option<Art>,
    drawn: Drawn,
    view: View,
    head: f32,
    rate: f32,
    /// A beat taken in and its patches so far, until all are in.
    coming: Option<(Beat, Vec<(Sector, Patch)>)>,
    /// The viewer's own camera, when they have left the world's: where, and how near.
    free: Option<(Vec2, f32)>,
    flight: Option<Flight>,
    music: Music,
    /// How much the page can draw in a frame: the ground's tiles painted anew.
    tiles: usize,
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
            rate: 1.0,
            coming: None,
            free: None,
            flight: None,
            music: Music::new(7),
            tiles: 2,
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

    /// A stretch's beat, as fetched. Gives back the sectors whose patches are wanted for it, as `x_y` words
    /// with spaces between: the ones alive about where the camera is.
    pub fn beat(&mut self, json: &str) -> String {
        let Ok(beat) = serde_json::from_str::<Beat>(json) else { return String::new() };
        let places: Vec<(Vec2, f32)> = match self.free {
            Some(own) => vec![own],
            None => beat.shots.iter().map(|shot| (Vec2::new(shot.x, shot.y), shot.zoom)).collect(),
        };
        let mut wanted: Vec<Sector> = Vec::new();
        for (at, zoom) in places {
            for sector in self.seen_from(at, zoom) {
                if beat.alive.contains(&sector) && !wanted.contains(&sector) {
                    wanted.push(sector);
                }
            }
        }
        self.coming = Some((beat, Vec::new()));
        wanted.iter().map(|(x, y)| format!("{x}_{y}")).collect::<Vec<_>>().join(" ")
    }

    /// The patches the viewer's own camera lacks of the stretches already laid, as `n/x_y` words: it has moved
    /// since they were asked for. Nothing while the world's camera leads, or from far off.
    #[must_use]
    pub fn missing(&self) -> String {
        let Some((at, zoom)) = self.free else { return String::new() };
        let wanted = self.seen_from(at, zoom);
        self.line.missing(&wanted, 8).iter().map(|(n, (x, y))| format!("{n}/{x}_{y}")).collect::<Vec<_>>().join(" ")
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
        if self.line.lay(&beat, &patches) || self.head == 0.0 {
            self.head = (self.line.laid - beat.long).max(0.0);
            self.free = None;
        }
    }

    /// Seconds of the feed not yet shown.
    #[must_use]
    pub fn ahead(&self) -> f32 {
        self.line.laid - self.head
    }

    /// Draws the next frame, `seconds` after the last; `pace` is the world's own, under 1 when its server is
    /// busy. Gives back, as JSON, the names to write over it and what is due to be said.
    pub fn draw(&mut self, seconds: f32, pace: f32) -> String {
        let Some(art) = &self.art else { return String::new() };
        if self.line.looks.len() < 2 {
            return String::new();
        }
        let ahead = self.line.laid - self.head;
        let wanted = (pace.clamp(0.1, 1.0) * (1.0 + (ahead - BEHIND) * 0.14)).clamp(0.12, 1.25);
        self.rate += (wanted - self.rate) * (seconds * 1.5).min(1.0);
        self.head = (self.head + seconds * self.rate).min((self.line.laid - 0.001).max(0.0));
        let (said, blows) = self.line.advance(self.head);
        let mut told = Told { ahead, free: self.free.is_some(), ..Told::default() };
        for one in said {
            match one {
                Said::Caption { text, seconds, .. } => told.said.push(("cap".to_owned(), text, seconds.to_string())),
                Said::News { text, tone, ring, .. } => {
                    if ring >= HEARD {
                        self.music.sting(match tone.as_str() {
                            "good" => Sting::Good,
                            "gold" => Sting::Gold,
                            "hell" => Sting::Hell,
                            "bad" => Sting::Ill,
                            _ => Sting::Born,
                        });
                    }
                    told.said.push((if ring >= FELT { "news" } else { "line" }.to_owned(), text, tone));
                }
            }
        }
        if !blows.is_empty() {
            self.scene.strike();
            self.music.sting(Sting::Boom);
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
        let (at, zoom) = self.free.or_else(|| self.line.camera(self.head)).unwrap_or_default();
        self.view = View::of(at, zoom, self.frame.w, self.frame.h);
        told.far = self.view.k < FAR;
        told.scale = match self.view.k {
            k if k < FAR => 3,
            k if k < 0.4 => 2,
            k if k < 1.3 => 1,
            _ => 0,
        };
        self.drawn = self.scene.draw(&mut self.frame, &self.line, self.head, seconds, self.view, art, self.tiles);
        // A slow device paints less of the ground a frame, a fast one more.
        self.tiles = if seconds > 0.03 { 1 } else { 3 };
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
    /// is and its state; nothing when none is near. The rest of its life is at `/api/life/<id>`.
    #[must_use]
    pub fn tap(&self, x: f32, y: f32) -> String {
        let reach = (self.frame.w.min(self.frame.h) as f32 * 0.06).max(24.0);
        if self.view.k < FAR {
            return String::new();
        }
        let near = self.drawn.animals.iter().map(|(id, at, half)| (*id, at.distance(Vec2::new(x, y)) - half * 0.5)).filter(|(_, far)| *far < reach).min_by(|a, b| a.1.total_cmp(&b.1));
        let Some((id, _)) = near else { return String::new() };
        let Some(card) = self.line.who.get(&id) else { return String::new() };
        let kind = Kind::of(usize::from(card.kind)).map_or("", |k| k.life().one);
        serde_json::json!({"id": id, "name": card.name, "kind": kind, "ward": card.ward, "line": card.line, "state": card.state}).to_string()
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

    /// The sectors a camera sees, with a margin.
    fn seen_from(&self, at: Vec2, zoom: f32) -> Vec<Sector> {
        let view = View::of(at, zoom, self.frame.w, self.frame.h);
        if view.k < FAR {
            return Vec::new();
        }
        let reach = Vec2::new(self.frame.w as f32, self.frame.h as f32) / view.k;
        let corner = Vec2::new(view.left, view.top);
        let (from, to) = (Land::sector_of(corner - Vec2::splat(300.0)), Land::sector_of(corner + reach + Vec2::splat(300.0)));
        (from.0..=to.0).flat_map(|x| (from.1..=to.1).map(move |y| (x, y))).collect()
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

    /// The next `frames` of the music, left and right by turns.
    pub fn sound(&mut self, frames: usize) -> Vec<f32> {
        let sky = &self.line.sky;
        // What is heard is what is near the camera: a fire far off is silent, and from high up all is fainter.
        let (w, h) = (self.frame.w as f32, self.frame.h as f32);
        let middle = self.view.world(Vec2::new(w / 2.0, h / 2.0));
        let fire = self.line.fire_near(middle, w.max(h) / self.view.k.max(1e-3) * 0.9) * (self.view.k / 0.3).clamp(0.1, 1.0) * 0.3;
        self.music.set(Mood {
            harmony: self.line.mood / 100.0,
            stage: self.line.stage,
            night: ((1.0 - sky.light[0]) / 0.66).clamp(0.0, 1.0),
            rain: sky.rain,
            snow: sky.snow,
            fire,
            season: sky.season,
        });
        let mut out = vec![0.0; frames.min(48_000) * 2];
        self.music.render(&mut out);
        out
    }
}
