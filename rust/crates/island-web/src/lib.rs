//! The viewer, for a browser: the same timeline, pictures and music as the server's video, compiled to WASM. The
//! page fetches the feed and hands it here; this draws each frame into its own memory, which the page puts on a
//! canvas, and makes the sound the page plays. A viewer may follow the world's camera or go where they like.

use island_core::feed::{Beat, Patch, Said};
use island_core::{Kind, Land, Sector, Vec2, SECTOR};
use island_draw::scene::Drawn;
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
    /// What is due to be said: `["cap", text, seconds]` or `["news", text, tone]`.
    said: Vec<(String, String, String)>,
    /// The camera is the viewer's own.
    free: bool,
}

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
        let (w, h) = (self.frame.w as f32, self.frame.h as f32);
        let mut wanted: Vec<Sector> = Vec::new();
        let places: Vec<(Vec2, f32)> = match self.free {
            Some(own) => vec![own],
            None => beat.shots.iter().map(|shot| (Vec2::new(shot.x, shot.y), shot.zoom)).collect(),
        };
        for (at, zoom) in places {
            let view = View::of(at, zoom, self.frame.w, self.frame.h);
            let reach = Vec2::new(w, h) / view.k;
            let (from, to) = (Land::sector_of(Vec2::new(view.left, view.top) - Vec2::splat(300.0)), Land::sector_of(Vec2::new(view.left, view.top) + reach + Vec2::splat(300.0)));
            for x in from.0..=to.0 {
                for y in from.1..=to.1 {
                    if beat.alive.contains(&(x, y)) && !wanted.contains(&(x, y)) {
                        wanted.push((x, y));
                    }
                }
            }
        }
        self.coming = Some((beat, Vec::new()));
        wanted.iter().map(|(x, y)| format!("{x}_{y}")).collect::<Vec<_>>().join(" ")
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
                Said::News { text, tone, .. } => {
                    self.music.sting(match tone.as_str() {
                        "good" => Sting::Good,
                        "gold" => Sting::Gold,
                        "hell" => Sting::Hell,
                        "bad" => Sting::Ill,
                        _ => Sting::Born,
                    });
                    told.said.push(("news".to_owned(), text, tone));
                }
            }
        }
        if !blows.is_empty() {
            self.scene.strike();
            self.music.sting(Sting::Boom);
        }
        let (at, zoom) = self.free.or_else(|| self.line.camera(self.head)).unwrap_or_default();
        self.view = View::of(at, zoom, self.frame.w, self.frame.h);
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

    /// The animal under a tap, as JSON: its number, name, kind and who cares for it; nothing when none is near.
    #[must_use]
    pub fn tap(&self, x: f32, y: f32) -> String {
        let reach = (self.frame.w.min(self.frame.h) as f32 * 0.06).max(24.0);
        let near = self.drawn.animals.iter().map(|(id, at, half)| (*id, at.distance(Vec2::new(x, y)) - half * 0.5)).filter(|(_, far)| *far < reach).min_by(|a, b| a.1.total_cmp(&b.1));
        let Some((id, _)) = near else { return String::new() };
        let Some(card) = self.line.who.get(&id) else { return String::new() };
        let kind = Kind::of(usize::from(card.kind)).map_or("", |k| k.life().one);
        serde_json::json!({"id": id, "name": card.name, "kind": kind, "ward": card.ward}).to_string()
    }

    /// The viewer drags the world by so many pixels, or draws it nearer by `nearer` (1 for neither): the camera
    /// is theirs from now.
    pub fn roam(&mut self, dx: f32, dy: f32, nearer: f32) {
        let (at, zoom) = self.free.or_else(|| self.line.camera(self.head)).unwrap_or_default();
        let zoom = (zoom * nearer).clamp(0.2, 2.2);
        let open = &self.line.open;
        let mut to = at - Vec2::new(dx, dy) / self.view.k;
        // Not far into the mist: a sector open, or one beside an open one.
        let (sx, sy) = Land::sector_of(to);
        if !open.is_empty() && !(-1..=1).any(|a| (-1..=1).any(|b| open.contains(&(sx + a, sy + b)))) {
            to = at;
        }
        self.free = Some((to, zoom));
    }

    /// Back to the world's own camera.
    pub fn follow(&mut self) {
        self.free = None;
    }

    /// The middle of the open land, for a map: `[x, y, sectors across]`.
    #[must_use]
    pub fn extent(&self) -> Vec<f32> {
        let open = &self.line.open;
        if open.is_empty() {
            return vec![0.0, 0.0, 1.0];
        }
        let (min_x, max_x) = (open.iter().map(|s| s.0).min().unwrap_or(0), open.iter().map(|s| s.0).max().unwrap_or(0));
        let (min_y, max_y) = (open.iter().map(|s| s.1).min().unwrap_or(0), open.iter().map(|s| s.1).max().unwrap_or(0));
        vec![(min_x + max_x + 1) as f32 * SECTOR / 2.0, (min_y + max_y + 1) as f32 * SECTOR / 2.0, (max_x - min_x + 1).max(max_y - min_y + 1) as f32]
    }

    /// The next `frames` of the music, left and right by turns.
    pub fn sound(&mut self, frames: usize) -> Vec<f32> {
        let sky = &self.line.sky;
        let burning: usize = self.line.fields.values().map(|field| field.fire.len()).sum();
        self.music.set(Mood {
            harmony: self.line.mood / 100.0,
            stage: self.line.stage,
            night: ((1.0 - sky.light[0]) / 0.66).clamp(0.0, 1.0),
            rain: sky.rain,
            snow: sky.snow,
            fire: (burning as f32 / 50.0).min(1.0),
            season: sky.season,
        });
        let mut out = vec![0.0; frames.min(48_000) * 2];
        self.music.render(&mut out);
        out
    }
}
