//! The lagoon as a series: whom the camera follows, how near and from what side. It keeps to the loved ones, those of
//! players and of those who gave, goes to where something happens to them, and stays with a death for a breath. It
//! follows and does not jump: a cut is only made to another hero.

use crate::body::Body;
use crate::feed::{self, Shape};
use crate::stage::{ROCK, Stage};
use crate::{Dice, P, hue, len, mix, plus, sub, unit};
use serde_json::Value;
use std::collections::HashMap;

/// Steps of the sea a second, and how many seconds late it is shown, so that there is always a next place to go to.
const STEPS: f64 = 8.0;
const LATE: f64 = 0.45;
/// A hero is stayed with for so long at least, and at most while others wait; and a death for so long.
const STAY: f32 = 11.0;
const LONG: f32 = 34.0;
const MOURN: f32 = 3.2;
/// Each shot of one hero lasts so long.
const SHOT: f32 = 8.0;
/// The feed is away when nothing has come for so many seconds.
const GONE: f32 = 4.0;
/// How long an event keeps the scene hot.
const HOT: f32 = 9.0;

struct Mark {
    t: f64,
    at: P,
    head: P,
    right: P,
    phase: f32,
    drive: f32,
}

struct One {
    past: Vec<Mark>,
    body: Option<Body>,
    marks: u8,
    life: f32,
    big: f32,
    age: f32,
    /// Seconds since it went.
    gone: Option<f32>,
    unseen: bool,
    /// How much has happened to it lately.
    heat: f32,
    shown: P,
    head: P,
}

struct Mote {
    at: P,
    v: P,
    life: f32,
    all: f32,
    size: f32,
    tone: P,
    rise: f32,
}

struct Rock {
    at: P,
    r: f32,
    tone: P,
    near: Vec<usize>,
    sway: f32,
    turn: f32,
}

/// Whose name stands over which place of the picture (of 1 across and down).
#[derive(Debug, Clone, PartialEq)]
pub struct Tag {
    pub name: String,
    pub x: f32,
    pub y: f32,
    pub owned: bool,
    pub hero: bool,
}

pub struct Film {
    pub stage: Stage,
    all: HashMap<u16, One>,
    crumbs: HashMap<u16, (P, u8)>,
    motes: Vec<Mote>,
    gardens: HashMap<(i32, i32), Vec<Rock>>,
    dust: Vec<(P, f32, f32)>,
    dice: Dice,
    pub world: Value,
    time: f64,
    /// The feed's newest step, in its seconds, and how long ago it came.
    newest: f64,
    head: f64,
    silent: f32,
    star: Option<u16>,
    held: f32,
    mourned: f32,
    yaw: f32,
    tilt: f32,
    back: f32,
    on: P,
    set: bool,
    told: u64,
    news: Option<String>,
    alarm: f32,
}

fn owned(one: &One) -> bool {
    one.body.as_ref().is_some_and(|b| b.is.whose > 0)
}

impl Film {
    #[must_use]
    pub fn new(w: usize, h: usize) -> Self {
        let mut dice = Dice(0x2545_F491);
        let dust = (0..170).map(|_| ([dice.roll() * 48.0, dice.roll() * 48.0, dice.roll() * 48.0], 0.02 + dice.roll() * 0.035, dice.roll() * 6.3)).collect();
        Self { stage: Stage::new(w, h), all: HashMap::new(), crumbs: HashMap::new(), motes: Vec::new(), gardens: HashMap::new(), dust, dice, world: Value::Null, time: 0.0, newest: 0.0, head: 0.0, silent: f32::MAX, star: None, held: 0.0, mourned: 0.0, yaw: 0.0, tilt: -0.2, back: 10.0, on: [0.0; 3], set: false, told: 0, news: None, alarm: 0.0 }
    }

    /// Whether there is something to show, and it lives.
    #[must_use]
    pub fn ready(&self) -> bool {
        self.silent < GONE && self.all.values().any(|one| one.body.is_some())
    }

    /// Whether something is happening to one that somebody loves.
    #[must_use]
    pub const fn hot(&self) -> bool {
        self.alarm > 0.0
    }

    /// What there is to tell, once.
    pub fn news(&mut self) -> Option<String> {
        self.news.take()
    }

    /// Whom the camera is with: the name, and whether a player's.
    #[must_use]
    pub fn hero(&self) -> Option<(&str, bool)> {
        let body = self.all.get(&self.star?)?.body.as_ref()?;
        Some((body.is.name.as_str(), body.is.whose > 0))
    }

    /// What is told of the whole sea.
    pub fn hear(&mut self, text: &str) {
        let Ok(mut said) = serde_json::from_str::<Value>(text) else { return };
        if !said["world"].is_object() {
            return;
        }
        self.world = said["world"].take();
        if let Some(last) = self.world["news"].as_array().and_then(|all| all.last()) {
            let n = last[0].as_u64().unwrap_or(0);
            if self.told != 0 && n != self.told {
                self.news = last[1].as_str().map(str::to_owned);
            }
            self.told = n;
        }
        self.stage.deep = self.world["deep"].as_f64().unwrap_or(34.0) as f32 + 4.0;
    }

    fn spray(&mut self, at: P, count: usize, tone: P, speed: f32, size: f32, life: f32) {
        if self.motes.len() > 500 {
            return;
        }
        for _ in 0..count {
            let mut roll = || self.dice.roll();
            let v = unit([roll() - 0.5, roll() - 0.5, roll() - 0.5]);
            let all = life * (0.6 + roll() * 0.6);
            let speed = speed * (0.4 + roll());
            self.motes.push(Mote { at, v: v.map(|x| x * speed), life: all, all, size: size * (0.6 + roll() * 0.8), tone, rise: 0.0 });
        }
    }

    /// Takes one frame of the feed. Before a key there is nothing to change.
    pub fn take(&mut self, bytes: &[u8]) {
        let Some(frame) = feed::read(bytes) else { return };
        let t = f64::from(frame.tick) / STEPS;
        if frame.key {
            self.all.values_mut().for_each(|one| one.unseen = true);
            self.crumbs.clear();
        }
        if self.silent > GONE || (t - self.head).abs() > 3.0 {
            self.head = t - LATE;
        }
        (self.newest, self.silent) = (t, 0.0);
        for m in frame.moved {
            let one = self.all.entry(m.id).or_insert_with(|| One { past: Vec::new(), body: None, marks: 0, life: 1.0, big: 1.0, age: 0.0, gone: None, unseen: false, heat: 0.0, shown: m.at, head: m.head });
            if one.past.last().is_some_and(|last| last.t > t || len(sub(last.at, m.at)) > 14.0) {
                one.past.clear();
            }
            one.past.push(Mark { t, at: m.at, head: m.head, right: m.right, phase: m.phase, drive: m.drive });
            if one.past.len() > 12 {
                one.past.remove(0);
            }
            (one.marks, one.life, one.big, one.gone, one.unseen) = (m.marks, m.life, m.big, None, false);
        }
        for one in self.all.values_mut().filter(|one| one.unseen) {
            one.gone.get_or_insert(0.0);
        }
        for id in frame.gone {
            if let Some(one) = self.all.get_mut(&id) {
                one.gone.get_or_insert(0.0);
            }
        }
        for shape in frame.shapes {
            self.wear(shape);
        }
        for (n, at, worth) in frame.crumbs {
            self.crumbs.insert(n, (at, worth));
        }
        for (n, by) in frame.eaten {
            if let Some((at, _)) = self.crumbs.remove(&n)
                && by > 0
            {
                self.spray(at, 3, [1.0, 0.93, 0.6], 2.0, 0.16, 0.4);
            }
        }
        for flash in frame.flashes {
            self.happens(&flash);
        }
    }

    fn wear(&mut self, shape: Shape) {
        let Some(one) = self.all.get_mut(&shape.id) else { return };
        match &mut one.body {
            Some(body) if body.is.line == shape.line => body.shape(shape),
            body => *body = Some(Body::new(shape)),
        }
    }

    fn happens(&mut self, flash: &feed::Flash) {
        let tone = self.all.get(&if flash.what == 2 { flash.a } else { flash.b }).and_then(|one| one.body.as_ref()).map_or([1.0, 0.6, 0.45], |b| b.tint);
        let loved = [flash.a, flash.b].iter().any(|id| self.all.get(id).is_some_and(owned));
        let mut stir = |id: u16, much: f32| {
            if let Some(one) = self.all.get_mut(&id) {
                one.heat = (one.heat + much).min(8.0);
            }
        };
        match flash.what {
            1 => {
                stir(flash.a, 1.6);
                stir(flash.b, 2.2);
                if let Some(body) = self.all.get_mut(&flash.a).and_then(|one| one.body.as_mut()) {
                    body.chew = 1.0;
                }
                if let Some(body) = self.all.get_mut(&flash.b).and_then(|one| one.body.as_mut()) {
                    body.hurt = 1.0;
                }
                self.spray(flash.at, 10, [1.0, 0.35, 0.3], 5.0, 0.16, 0.9);
            }
            2 => {
                stir(flash.a, 4.0);
                stir(flash.b, 3.0);
                self.spray(flash.at, 34, tone, 8.0, 0.26, 1.5);
                self.spray(flash.at, 14, [1.0, 1.0, 0.9], 5.0, 0.16, 1.1);
            }
            3 => {
                stir(flash.a, 2.0);
                self.spray(flash.at, 24, [1.0, 0.75, 0.85], 4.0, 0.2, 1.4);
            }
            4 => {
                stir(flash.a, 2.5);
                self.spray(flash.at, 26, [1.0, 0.85, 0.4], 6.0, 0.2, 1.2);
            }
            6 => {
                stir(flash.a, 0.6);
                self.spray(flash.at, 12, [0.7, 1.0, 1.0], 3.0, 0.14, 1.2);
            }
            7 => self.spray(flash.at, 8, [1.0, 0.95, 0.7], 7.0, 0.16, 0.9),
            _ => return,
        }
        // A bite, a death, a birth or growth of one that is somebody's: this is what the film is for.
        if loved && matches!(flash.what, 1..=4) {
            self.alarm = HOT;
        }
    }

    /// How dear one is to the film just now.
    fn worth(&self, id: u16, one: &One) -> f32 {
        let Some(body) = one.body.as_ref().filter(|_| one.gone.is_none()) else { return -1.0 };
        let is = &body.is;
        let own = if is.whose > 0 { 4.0 + f32::from(is.whose) } else { 0.0 };
        let busy = f32::from((one.marks >> 1 & 1) * 2 + (one.marks >> 6 & 1));
        let near_death = if one.life < 0.4 { 1.0 } else { 0.0 };
        let kept = if self.star == Some(id) { if self.held < STAY { 20.0 } else { 1.5 - (self.held - STAY) / (LONG - STAY) * 6.0 } } else { 0.0 };
        own + one.heat + busy + near_death + (is.cells.len() as f32).sqrt() * 0.6 + one.drive() + kept
    }

    fn choose(&mut self, dt: f32) {
        self.held += dt;
        if let Some(gone) = self.star.and_then(|id| self.all.get(&id)).and_then(|one| one.gone) {
            self.mourned = gone;
            if gone < MOURN {
                return;
            }
        }
        let best = self.all.iter().filter(|(_, one)| one.past.len() > 1).map(|(id, one)| (*id, self.worth(*id, one))).max_by(|a, b| a.1.total_cmp(&b.1)).filter(|b| b.1 > 0.0).map(|b| b.0);
        if best.is_some() && best != self.star {
            (self.star, self.held, self.set) = (best, 0.0, false);
        }
    }

    /// On by `dt` seconds.
    pub fn pass(&mut self, dt: f32) {
        self.time += f64::from(dt);
        self.silent = (self.silent + dt).min(1e6);
        self.alarm = (self.alarm - dt).max(0.0);
        // It runs a little faster or slower, to stay as late as it should be.
        let behind = self.newest + f64::from(self.silent.min(1.0)) - self.head;
        self.head += f64::from(dt) * (1.0 + (behind - LATE) * 0.5).clamp(0.3, 1.8);
        let head = self.head;
        for one in self.all.values_mut() {
            one.age += dt;
            one.heat *= 1.0 - dt * 0.22;
            if let Some(gone) = &mut one.gone {
                *gone += dt;
            }
            one.stand(head);
        }
        self.all.retain(|_, one| one.gone.is_none_or(|gone| gone < MOURN + 0.5));
        self.choose(dt);
        for m in &mut self.motes {
            m.life -= dt;
            m.at = plus(m.at, m.v, dt);
            m.at[1] += m.rise * dt;
            m.v = m.v.map(|x| x * (1.0 - 2.4 * dt).max(0.0));
        }
        self.motes.retain(|m| m.life > 0.0);
        let on = |id: &str| self.world["mods"].as_array().is_some_and(|all| all.iter().any(|m| m["id"] == id));
        let night = self.world["show"]["on"] == Value::Bool(true) && self.world["show"]["id"] == "night";
        let (blood, murk) = (if on("blood") { 1.0 } else { 0.0 }, if on("murk") { 0.75 } else { 0.0 });
        let air = &mut self.stage.air;
        air.blood += (blood - air.blood) * dt;
        air.murk += (murk - air.murk) * dt;
        air.night += (f32::from(u8::from(night)) - air.night) * dt;
    }

    fn garden(&mut self, i: i32, k: i32) -> &[Rock] {
        let wide = self.world["wide"].as_f64().unwrap_or(80.0) as f32;
        self.gardens.entry((i, k)).or_insert_with(|| garden(i, k, wide))
    }

    /// Draws the moment.
    pub fn draw(&mut self, dt: f32) {
        let Some(star) = self.star.and_then(|id| self.all.get(&id)) else {
            self.stage.begin([0.0, 14.0, 0.0], [0.0, 0.05, 1.0], 0.5);
            self.stage.end(self.time as f32, 45.0);
            return;
        };
        let reach = star.body.as_ref().map_or(1.0, |b| b.reach) * star.big;
        let (at, head) = (star.shown, star.head);
        // Behind it, from its side, near its face, and slowly round it.
        let shot = (self.held / SHOT) as usize;
        let part = self.held / SHOT - shot as f32;
        let (about, near, down): (f32, f32, f32) = match shot % 4 {
            0 => (0.45, 1.25, -0.24),
            1 => (2.35, 0.78, -0.08),
            2 => (1.2 + part * 0.9, 1.0, -0.16),
            _ => (-0.7, 1.7, -0.42),
        };
        let want = head[0].atan2(head[2]) + about;
        let near = if self.alarm > 0.0 { near.max(1.1) } else { near };
        let back = (3.6 + reach * 2.5) * near;
        if !self.set {
            (self.yaw, self.tilt, self.back, self.on, self.set) = (want, down, back * 1.25, at, true);
        }
        let ease = |rate: f32| 1.0 - (-dt * rate).exp();
        let off = want - self.yaw;
        self.yaw += off.sin().atan2(off.cos()) * ease(0.75);
        self.tilt += (down - self.tilt) * ease(0.9);
        self.back += (back - self.back) * ease(0.8);
        self.on = mix(self.on, at, ease(5.0));
        let ahead = [self.yaw.sin() * self.tilt.cos(), self.tilt.sin(), self.yaw.cos() * self.tilt.cos()];
        let mut eye = plus(self.on, ahead, -self.back);
        eye[1] = eye[1].max(1.0);
        // It looks at the creature even where the ground lifts the eye.
        let ahead = unit(sub(self.on, eye));
        self.stage.begin(eye, ahead, 0.5);
        let (time, sight) = (self.time as f32, 42.0 + reach * 3.0);
        self.creatures(eye, at, reach, sight, dt);
        self.things(eye, ahead, sight);
        self.stage.end(time, sight);
    }

    fn creatures(&mut self, eye: P, at: P, reach: f32, sight: f32, dt: f32) {
        let time = self.time as f32;
        let mut live: Vec<(u16, f32)> = self.all.iter().filter(|(_, one)| one.body.is_some() && !one.past.is_empty()).map(|(id, one)| (*id, len(sub(one.shown, eye)))).collect();
        live.sort_by(|a, b| a.1.total_cmp(&b.1));
        let places: Vec<(u16, P, f32)> = live.iter().filter_map(|(id, _)| self.all.get(id).and_then(|one| one.body.as_ref().map(|b| (*id, one.shown, b.reach * one.big)))).collect();
        let to = sub(at, eye);
        let whole = len(to).max(0.1);
        for (id, away) in live {
            let lead = self.star == Some(id);
            let Some(one) = self.all.get_mut(&id) else { continue };
            let Some(body) = &mut one.body else { continue };
            let left = one.gone.map_or(1.0, |gone| (1.0 - gone / 0.5).max(0.0));
            body.big = one.big * left * (one.age / 0.4 + 0.05).min(1.0);
            let r = body.reach * one.big;
            // What would stand between the eye and the hero is not there.
            let d = sub(one.shown, eye);
            let along = crate::dot(d, to) / whole;
            let hides = !lead && (along < whole && along > -r && len(sub(d, to.map(|x| x / whole * along))) < r + reach * 0.4 || away - r < self.back * 0.3);
            if left <= 0.0 || hides || away - r > sight * 1.4 || along < -r {
                body.forget();
                continue;
            }
            body.gaze = places.iter().filter(|p| p.0 != id).map(|p| (len(sub(p.1, one.shown)) - p.2, p.1)).filter(|p| p.0 < 12.0).min_by(|a, b| a.0.total_cmp(&b.0)).map(|p| p.1);
            let (head, right, phase, drive) = one.past.last().map_or(([0.0, 0.0, 1.0], [1.0, 0.0, 0.0], 0.0, 0.0), |m| (one.head, m.right, m.phase, m.drive));
            body.go(one.shown, head, right, phase, drive, dt, &mut self.dice);
            let size = r / away.max(0.1);
            body.draw(&mut self.stage, if lead || size > 0.13 { 2 } else if size > 0.05 { 1 } else { 0 }, time);
            // Whose creature this is must never be a question: a warm light goes with a player's.
            if body.is.whose > 0 {
                let tone = if body.is.whose > 1 { [1.0, 0.8, 0.35] } else { [1.0, 0.9, 0.6] };
                self.stage.spark(one.shown, -(r * 2.0 + 1.6), tone, 0.15 + 0.05 * f32::from(body.is.whose), 0.0);
            }
            if body.is.cells.is_empty() {
                let tint = body.tint;
                self.stage.spark(one.shown, -3.2, tint, 0.3 + 0.08 * (time * 4.0).sin(), 0.0);
            }
        }
    }

    fn things(&mut self, eye: P, ahead: P, sight: f32) {
        let time = self.time as f32;
        let (i0, k0) = ((eye[0] / 17.0).floor() as i32, (eye[2] / 17.0).floor() as i32);
        if eye[1] < sight {
            for i in -3..=3 {
                for k in -3..=3 {
                    let (x, z) = ((i0 + i) as f32 * 17.0 + 8.5 - eye[0], (k0 + k) as f32 * 17.0 + 8.5 - eye[2]);
                    if x * ahead[0] + z * ahead[2] - eye[1] * ahead[1] < -8.0 {
                        continue;
                    }
                    let back = self.back;
                    let rocks: Vec<(P, f32, P, [i32; 4])> = self
                        .garden(i0 + i, k0 + k)
                        .iter()
                        .map(|s| {
                            let mut near = [-1; 4];
                            for (to, n) in near.iter_mut().zip(&s.near) {
                                *to = *n as i32;
                            }
                            let bend = [(time * 0.7 + s.turn + s.at[1] * 0.25).sin() * s.sway, 0.0, (time * 0.5 + s.turn).cos() * s.sway * 0.6];
                            (plus(s.at, bend, 1.0), s.r, s.tone, near)
                        })
                        .collect();
                    if rocks.first().is_none_or(|r| (r.0[0] - eye[0]).hypot(r.0[2] - eye[2]) < back * 0.85 && eye[1] < 14.0) {
                        continue;
                    }
                    let first = self.stage.balls.len() as i32;
                    for (at, r, tone, near) in rocks {
                        self.stage.add(at, r, tone, ROCK, near.map(|n| if n < 0 { -1 } else { n + first }), [0.0, 1.0, 0.0], 0.0);
                    }
                }
            }
        }
        for (n, (at, worth)) in &self.crumbs {
            let far = len(sub(*at, eye));
            if far > sight * 1.4 {
                continue;
            }
            let k = f32::from(*n);
            let at = plus(*at, [0.0, 1.0, 0.0], (time * 1.6 + k).sin() * 0.16);
            let beat = 0.85 + 0.15 * (time * 3.0 + k * 1.7).sin();
            let (tone, size) = if *worth > 1 { ([1.0, 0.5, 0.38], 0.58) } else { ([1.0, 0.88, 0.42], (far * 0.0085).max(0.3)) };
            self.stage.spark(at, size, tone, beat, 0.8);
            if far < 30.0 {
                self.stage.spark(at, -1.2, tone, 0.2, 0.0);
            }
        }
        for vent in self.world["vents"].as_array().map(Vec::as_slice).unwrap_or_default() {
            let (x, z) = (vent[0].as_f64().unwrap_or(0.0) as f32, vent[1].as_f64().unwrap_or(0.0) as f32);
            if (x - eye[0]).hypot(z - eye[2]) > sight * 1.4 {
                continue;
            }
            for k in 0..12 {
                let k = k as f32;
                let up = (time * 0.16 + k / 12.0).fract();
                let (turn, w) = (k * 2.4 + time * 0.4, 0.5 + up * 3.2);
                self.stage.spark([x + turn.cos() * w, 0.6 + up * 15.0, z + turn.sin() * w], -(1.2 + up * 3.4), [0.09, 0.05, 0.08], (1.0 - up) * 0.75, 1.0);
            }
            self.stage.spark([x, 1.0, z], -6.0, [1.0, 0.32, 0.1], 0.5 + 0.1 * (time * 5.0).sin(), 0.0);
            for k in 0..5 {
                let t = k as f32 * 1.257;
                self.stage.add([x + t.cos() * 2.1, 0.5 + (k % 2) as f32 * 0.8, z + t.sin() * 2.1], 1.5 - (k % 3) as f32 * 0.2, [0.2, 0.15, 0.18], ROCK, [-1; 4], [0.0, 1.0, 0.0], 0.0);
            }
        }
        for ([x, y, z], r, t) in &self.dust {
            let near = |a: f32, b: f32| b + (a - b).rem_euclid(48.0) - 24.0;
            let at = [near(x + time * 0.25, eye[0]), near(y + (time * 0.3 + t).sin() * 0.8, eye[1]), near(*z, eye[2])];
            self.stage.spark(at, *r, [0.7, 0.95, 0.9], 0.55, 0.0);
        }
        for m in &self.motes {
            self.stage.spark(m.at, m.size, m.tone, (m.life / m.all * 1.6).min(1.0), 0.0);
        }
    }

    /// The names over the picture: the hero's, and those of players' creatures near it.
    #[must_use]
    pub fn tags(&self) -> Vec<Tag> {
        let mut all: Vec<(f32, Tag)> = self
            .all
            .iter()
            .filter(|(id, one)| one.gone.is_none() && (owned(one) || self.star == Some(**id)))
            .filter_map(|(id, one)| {
                let body = one.body.as_ref().filter(|b| !b.is.name.is_empty())?;
                let top = plus(one.shown, [0.0, 1.0, 0.0], body.reach * one.big + 0.5);
                let (x, y, z) = self.stage.place(top);
                let inside = z > 1.0 && z < 45.0 && (0.08..0.92).contains(&x) && (0.12..0.85).contains(&y);
                inside.then(|| (z, Tag { name: body.is.name.clone(), x, y, owned: body.is.whose > 0, hero: self.star == Some(*id) }))
            })
            .collect();
        all.sort_by(|a, b| b.1.hero.cmp(&a.1.hero).then(a.0.total_cmp(&b.0)));
        // One name never lies over another: the hero's stands, and of the rest the nearer.
        let mut kept: Vec<Tag> = Vec::new();
        for (_, tag) in all {
            if kept.len() < 4 && kept.iter().all(|one| (one.y - tag.y).abs() > 0.05 || (one.x - tag.x).abs() > 0.34) {
                kept.push(tag);
            }
        }
        kept
    }
}

impl One {
    fn drive(&self) -> f32 {
        self.past.last().map_or(0.0, |m| m.drive)
    }

    /// Where it is at a moment: between the two places known about it, and a little on past the last.
    fn stand(&mut self, head: f64) {
        let Some(k) = self.past.iter().rposition(|m| m.t <= head).or(if self.past.is_empty() { None } else { Some(0) }) else { return };
        let a = &self.past[k];
        if let Some(b) = self.past.get(k + 1) {
            let part = ((head - a.t) / (b.t - a.t).max(1e-6)).clamp(0.0, 1.0) as f32;
            self.shown = mix(a.at, b.at, part);
            self.head = unit(mix(a.head, b.head, part));
        } else {
            let v = k.checked_sub(1).map_or([0.0; 3], |k| { let p = &self.past[k]; sub(a.at, p.at).map(|x| x / (a.t - p.t).max(0.1) as f32) });
            self.shown = plus(a.at, v, (head - a.t).clamp(0.0, 0.25) as f32);
            self.head = a.head;
        }
    }
}

fn garden(i: i32, k: i32, wide: f32) -> Vec<Rock> {
    let mut s = u64::from((i.wrapping_mul(73_856_093) ^ k.wrapping_mul(19_349_663)) as u32).max(1);
    let mut r = || {
        s = s * 16807 % 2_147_483_647;
        s as f32 / 2_147_483_647.0
    };
    r();
    let (x, z, sort) = ((i as f32 + r()) * 17.0, (k as f32 + r()) * 17.0, r());
    let mut all: Vec<Rock> = Vec::new();
    if x.hypot(z) > wide + 12.0 {
        return all;
    }
    let link = |all: &mut Vec<Rock>, a: usize, b: usize| {
        all[a].near.push(b);
        all[b].near.push(a);
    };
    if sort < 0.34 {
        for n in 0..4 {
            let at = [x + (r() - 0.5) * 3.4, r() * 0.7, z + (r() - 0.5) * 3.4];
            all.push(Rock { at, r: 1.0 + r() * 1.7, tone: mix([0.3, 0.36, 0.42], [0.42, 0.38, 0.36], r()), near: Vec::new(), sway: 0.0, turn: 0.0 });
            if n > 0 {
                link(&mut all, n, n - 1);
            }
        }
    } else if sort < 0.62 {
        let tone = hue(r() * 256.0, 0.6, 0.6);
        let arms = 3 + (r() * 3.0) as usize;
        all.push(Rock { at: [x, 0.3, z], r: 1.1, tone, near: Vec::new(), sway: 0.0, turn: 0.0 });
        for a in 0..arms {
            let (t, lean) = (a as f32 / arms as f32 * std::f32::consts::TAU + r(), 0.35 + r() * 0.4);
            let mut last = 0;
            for n in 1..5 {
                let n = n as f32;
                all.push(Rock { at: [x + t.cos() * lean * n, 0.4 + n * 0.85, z + t.sin() * lean * n], r: 0.55 - n * 0.05, tone: mix(tone, [1.0, 0.95, 0.85], n * 0.13), near: Vec::new(), sway: 0.0, turn: 0.0 });
                let new = all.len() - 1;
                link(&mut all, last, new);
                last = new;
            }
        }
    } else if sort < 0.85 {
        for a in 0..3 {
            let (bx, bz) = (x + (r() - 0.5) * 3.0, z + (r() - 0.5) * 3.0);
            let tall = 10 + (r() * 8.0) as usize;
            let tone = mix([0.12, 0.5, 0.3], [0.5, 0.62, 0.2], r());
            for n in 0..tall {
                let k = n as f32;
                all.push(Rock { at: [bx, k * 0.66, bz], r: 0.5 - k * 0.02, tone: mix(tone, [0.75, 0.9, 0.4], k / tall as f32 * 0.6), near: Vec::new(), sway: k * k * 0.008, turn: a as f32 * 2.0 + x });
                if n > 0 {
                    let new = all.len() - 1;
                    link(&mut all, new, new - 1);
                }
            }
        }
    }
    all
}
