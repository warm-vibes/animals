//! What all who walk on the land do together, and what a body is there. The island grows by their deeds; every few
//! minutes something befalls it that can be won or lost; and how one moves and what one can do is said by what grows on
//! the body: suckers are feet, fins on a light body are wings, tails throw it higher, a gland spits, a light calms.

use crate::body::Kind;
use crate::land::{Act, Land, Tribal, WIDE, flat, height_at, nest, night, stand};
use crate::power::{Power, Refused};
use crate::sea::{Creature, Player, SECOND, Sea, What};
use crate::space::{DT, Luck, V, v};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};

/// The island grows this many times, by so much each, and for so many deeds.
pub const GROWS: u8 = 5;
pub const STEP: f32 = 7.0;
const DEEDS: [f32; GROWS as usize] = [30.0, 60.0, 110.0, 180.0, 280.0];
/// From one thing that befalls the land to the next.
const EVERY: u32 = 200 * SECOND;
const POISON: u32 = 6 * SECOND;
/// The water of a flood at its highest, and where one is safe from it.
const FLOOD: f32 = 4.6;
/// The second pond, and how near one is wet by it.
pub const POOL: V = v(59.0, 0.0, 19.0);
const POND: V = v(6.0, 0.0, -4.0);
pub const LONG: u32 = 180 * SECOND;

/// How far one may go on foot when the island has grown so many times.
#[must_use]
pub fn wide(grown: u8) -> f32 {
    f32::from(grown.min(GROWS)).mul_add(STEP, WIDE)
}

/// What a body can do on land.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Can {
    pub feet: u8,
    pub wings: bool,
    /// How fast it leaves the ground in a jump.
    pub jump: f32,
    pub spit: bool,
    pub light: bool,
    pub eyes: u8,
}

/// The page counts feet by the same rule (`feet` in land.js).
#[must_use]
pub fn can(c: &Creature) -> Can {
    let many = |kind: Kind| c.cells.iter().filter(|p| p.kind == kind).count();
    let fins = many(Kind::Fin);
    Can {
        feet: ((if c.cells.len() > 7 { 4 } else { 2 }) + many(Kind::Grip).div_ceil(2) * 2).min(14) as u8,
        wings: fins >= 2 && fins * 7 >= c.cells.len(),
        jump: 8.0 + many(Kind::Tail).min(5) as f32 * 0.9,
        spit: many(Kind::Gland) > 0,
        light: many(Kind::Light) > 0,
        eyes: many(Kind::Eye).min(6) as u8,
    }
}

impl Can {
    /// Many feet are steady and carry much, few are quick.
    #[must_use]
    pub fn quick(self) -> f32 {
        (1.12 - 0.025 * f32::from(self.feet - 2)).max(0.86)
    }
    #[must_use]
    pub fn steady(self) -> f32 {
        1.0 - 0.055 * f32::from(self.feet - 2)
    }
    fn carries(self) -> f32 {
        0.45 + 0.13 * f32::from(self.feet - 2)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kin {
    Fire,
    Drought,
    Raid,
    Flood,
    Lost,
}

impl Kin {
    const ALL: [Self; 5] = [Self::Fire, Self::Lost, Self::Raid, Self::Drought, Self::Flood];
    const fn id(self) -> &'static str {
        ["fire", "drought", "raid", "flood", "lost"][self as usize]
    }
    /// What it is called, what is to be done, how it ended well, and what it cost when not.
    const fn words(self) -> [&'static str; 4] {
        match self {
            Self::Fire => ["Пожар в кустах", "Намокни в пруду или море и беги к огню. Больше ног, больше воды", "Пожар потушен", "Кусты сгорели: три минуты без плодов"],
            Self::Drought => ["Сушь", "Найди скрытый родник: чем больше глаз, тем раньше блеснёт", "Родник найден", "Родник не нашли: четыре минуты без плодов"],
            Self::Raid => ["Гигант идёт к гнезду", "Кусай, рычи, плюй ядом: вместе прогоните", "Гигант прогнан", "Гнездо разорено: племя ушло на четыре минуты"],
            Self::Flood => ["Потоп", "Беги на холм или взлети, пока вода не поднялась", "Потоп пережит", "Вода смыла все плоды: три минуты пусто"],
            Self::Lost => ["Пропал малыш", "Иди по следам и приведи малыша к гнезду", "Малыш дома", "Малыша не нашли: племя в обиде на всех"],
        }
    }
    const fn lasts(self) -> u32 {
        match self {
            Self::Flood => 60 * SECOND,
            Self::Raid => 95 * SECOND,
            _ => 120 * SECOND,
        }
    }
}

/// Something that befalls the land: all who walk there are asked for the same.
#[derive(Debug, Clone)]
pub struct Tale {
    pub kin: Kin,
    pub from: u32,
    pub till: u32,
    pub at: V,
    /// Fires and how much of each still burns; or footprints.
    pub spots: Vec<(V, f32)>,
    pub need: f32,
    pub done: f32,
    pub by: BTreeMap<i64, f32>,
    pub tribe: usize,
    /// Whom the lost child goes after.
    pub leads: i64,
    /// Whether somebody's stars brought it.
    pub paid: bool,
}

/// Ground that rose: by whom.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Ground {
    pub who: Vec<i64>,
    /// Given at once by one alone, for stars.
    pub given: bool,
}

/// What the land remembers of what was done for it.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Grown {
    pub deeds: f32,
    helped: BTreeMap<i64, f32>,
    pub grounds: Vec<Ground>,
}

fn names(players: &HashMap<i64, Player>, who: &[i64]) -> String {
    let some: Vec<&str> = who.iter().take(3).filter_map(|w| players.get(w)).map(|p| p.name.as_str()).collect();
    let more = who.len().saturating_sub(3);
    if some.is_empty() { "все вместе".into() } else if more > 0 { format!("{} и ещё {more}", some.join(", ")) } else { some.join(", ") }
}

impl Land {
    #[must_use]
    pub fn grown(&self) -> u8 {
        self.growth.grounds.len().min(usize::from(GROWS)) as u8
    }

    /// Something was done for the land; of enough such it grows.
    pub(crate) fn deed(&mut self, who: i64, much: f32, players: &HashMap<i64, Player>) {
        if let Some(b) = self.bonds.get_mut(&who) {
            b.deeds += much;
        }
        let grown = usize::from(self.grown());
        if grown >= DEEDS.len() {
            return;
        }
        self.growth.deeds += much;
        *self.growth.helped.entry(who).or_default() += much;
        if self.growth.deeds >= DEEDS[grown] {
            self.growth.deeds -= DEEDS[grown];
            let mut by: Vec<(i64, f32)> = std::mem::take(&mut self.growth.helped).into_iter().collect();
            by.sort_by(|a, b| b.1.total_cmp(&a.1));
            self.grow(by.into_iter().map(|(who, _)| who).take(20).collect(), false, players);
        }
    }

    fn grow(&mut self, who: Vec<i64>, given: bool, players: &HashMap<i64, Player>) {
        let new = ["шире берега", "второй пруд", "горный хребет", "дальние рощи", "край света"][usize::from(self.grown()).min(4)];
        self.loud.push(format!("Суша выросла! Теперь здесь {new}. Подняли: {}", names(players, &who)));
        self.growth.grounds.push(Ground { who, given });
    }

    /// Whether one here gets wet: at a pond, or at the edge of the sea.
    fn wet(&self, at: V) -> bool {
        flat(at, POND) < 11.5 || self.grown() >= 2 && flat(at, POOL) < 8.0 || at.x.hypot(at.z) > wide(self.grown()) - 5.0
    }

    /// How high the water of a flood stands now.
    #[must_use]
    pub fn flood(&self, tick: u32) -> f32 {
        self.tale.as_ref().filter(|t| t.kin == Kin::Flood).map_or(0.0, |t| FLOOD * ((tick - t.from.min(tick)) as f32 / (t.till - t.from) as f32).min(1.0).powi(2))
    }

    pub(crate) fn begin(&mut self, kin: Kin, paid: bool, many: usize, luck: &mut Luck) {
        let (tick, grown, tribe) = (self.now(), self.grown(), luck.below(5));
        let some = |luck: &mut Luck, from: f32, to: f32| { let (a, out) = (luck.between(0.0, std::f32::consts::TAU), luck.between(from, to)); stand(a.sin() * out, a.cos() * out, grown) };
        let home = nest(tribe);
        let mut t = Tale { kin, from: tick, till: tick + kin.lasts(), at: V::default(), spots: Vec::new(), need: 1.0, done: 0.0, by: BTreeMap::new(), tribe, leads: 0, paid };
        match kin {
            Kin::Fire => {
                t.at = some(luck, 24.0, 40.0);
                let each = 0.5 + 0.35 * many.saturating_sub(1) as f32;
                t.spots = (0..5).map(|n| { let a = n as f32 * 1.257; (stand(t.at.x + a.sin() * 5.5, t.at.z + a.cos() * 5.5, grown), each) }).collect();
                t.need = each * 5.0;
            }
            Kin::Drought => {
                t.at = some(luck, 26.0, 60.0);
                for _ in 0..20 {
                    if (0..5).all(|n| flat(nest(n), t.at) > 13.0) {
                        break;
                    }
                    t.at = some(luck, 26.0, 60.0);
                }
            }
            Kin::Raid => {
                let k = (wide(grown) - 2.0) / 46.0;
                (t.at, t.need) = (stand(home.x * k, home.z * k, grown), 14.0 + 9.0 * many.saturating_sub(1) as f32);
            }
            Kin::Flood => {}
            Kin::Lost => {
                let turn = luck.between(0.7, 1.4) * if luck.part() < 0.5 { -1.0 } else { 1.0 };
                let a = home.x.atan2(home.z) + turn;
                let out = luck.between(52.0, 64.0);
                (t.at, t.need) = (stand(a.sin() * out, a.cos() * out, grown), 2.0);
                t.spots = (1..12).map(|n| { let to = home + (t.at - home) * (n as f32 / 12.0); (stand(to.x + luck.between(-2.0, 2.0), to.z + luck.between(-2.0, 2.0), grown), 1.0) }).collect();
            }
        }
        self.tale = Some(t);
    }

    /// Who helped is remembered.
    fn helps(&mut self, who: i64, much: f32) {
        if let Some(t) = &mut self.tale {
            t.done += much;
            *t.by.entry(who).or_default() += much;
        }
    }

    /// Strikes the giant, if it is near enough and before one.
    pub(crate) fn strike(&mut self, who: i64, at: V, far: f32, hard: f32) -> bool {
        let near = self.tale.as_ref().is_some_and(|t| t.kin == Kin::Raid && flat(t.at, at) < far + 3.5);
        if near {
            self.helps(who, hard);
        }
        near
    }

    /// What befalls the land, a step on.
    pub(crate) fn befall(&mut self, players: &mut HashMap<i64, Player>, luck: &mut Luck) {
        let tick = self.now();
        let here: Vec<(i64, V, f32, Can)> = self.walkers.iter().filter(|(who, w)| !w.away() && players.get(who).is_some_and(|p| p.open > 0)).map(|(who, w)| (*who, w.body.go.at, w.lifted(), can(&w.body))).collect();
        if self.next == 0 {
            self.next = tick + 70 * SECOND;
        }
        let Some(mut t) = self.tale.take() else {
            if tick >= self.next && !here.is_empty() {
                let kin = Kin::ALL[(self.told_tales as usize) % 5];
                self.told_tales += 1;
                self.begin(kin, false, here.len(), luck);
            }
            return;
        };
        let mut hurt = Vec::new();
        let mut won = t.done >= t.need;
        for (who, at, lift, can) in &here {
            match t.kin {
                Kin::Fire => {
                    let wet = self.wet(*at) && *lift < 1.0;
                    let Some(w) = self.walkers.get_mut(who) else { continue };
                    if wet {
                        w.wet = tick + 40 * SECOND;
                    } else if w.wet > tick
                        && let Some(spot) = t.spots.iter_mut().filter(|s| s.1 > 0.0 && flat(s.0, *at) < 5.0).min_by(|a, b| flat(a.0, *at).total_cmp(&flat(b.0, *at)))
                    {
                        let much = can.carries().min(spot.1);
                        (w.wet, spot.1) = (0, if spot.1 - much < 0.01 { 0.0 } else { spot.1 - much });
                        t.done += much + 1e-4;
                        *t.by.entry(*who).or_default() += much;
                        self.flash(What::Light, spot.0, w_id(players, *who), 0);
                        won = t.spots.iter().all(|s| s.1 <= 0.0);
                    }
                }
                Kin::Drought if flat(*at, t.at) < 4.0 => {
                    t.by.insert(*who, 1.0);
                    (t.done, won) = (1.0, true);
                }
                Kin::Raid => {
                    if flat(*at, t.at) < 7.0 && *lift < 2.5 && tick.wrapping_add((*who).unsigned_abs() as u32).is_multiple_of(2 * SECOND) {
                        hurt.push(*who);
                    }
                }
                Kin::Lost if t.leads == 0 && flat(*at, t.at) < 4.0 => {
                    (t.leads, t.done) = (*who, 1.0);
                    t.by.insert(*who, 1.0);
                }
                Kin::Lost if t.leads == *who => {
                    let to = *at - t.at;
                    if flat(*at, t.at) > 2.6 {
                        t.at = t.at + v(to.x, 0.0, to.z) * (2.2 * DT).min(1.0);
                    }
                    won = flat(t.at, nest(t.tribe)) < 9.0;
                }
                _ => {}
            }
        }
        if t.leads > 0 && !here.iter().any(|h| h.0 == t.leads) {
            // Whoever led it is gone: it waits where it was left.
            t.leads = 0;
        }
        if t.kin == Kin::Raid {
            let to = nest(t.tribe) - t.at;
            let left = (t.till.saturating_sub(tick)).max(1) as f32;
            t.at = t.at + v(to.x, 0.0, to.z) * (1.0 / left);
        }
        let over = tick >= t.till;
        if over && t.kin == Kin::Flood {
            for (who, at, lift, _) in &here {
                if *lift > 0.8 || height_at(at.x, at.z, self.grown()) > FLOOD + 0.4 {
                    t.by.insert(*who, 1.0);
                }
            }
            won = !t.by.is_empty();
        }
        for who in hurt {
            self.hurt(who, 0, players);
        }
        if won || over {
            self.end(&t, won, players, luck);
        } else {
            self.tale = Some(t);
        }
    }

    fn end(&mut self, t: &Tale, won: bool, players: &mut HashMap<i64, Player>, luck: &mut Luck) {
        let tick = self.now();
        self.next = tick + EVERY;
        let [_, _, good, bad] = t.kin.words();
        if won {
            let mut by: Vec<(i64, f32)> = t.by.iter().map(|(who, much)| (*who, *much)).collect();
            by.sort_by(|a, b| b.1.total_cmp(&a.1));
            let who: Vec<i64> = by.iter().map(|b| b.0).collect();
            self.loud.push(format!("{good}! {}", names(players, &who)));
            for who in who {
                if let Some(p) = players.get_mut(&who) {
                    p.gems += 8;
                    p.note(format!("{good}! {} благодарны, +8 ДНК, и суша растёт", Tribal::name(t.tribe)));
                }
                self.pleased(who, t.tribe, 14.0, players, luck);
                self.deed(who, 14.0, players);
            }
            return;
        }
        self.loud.push(bad.into());
        match t.kin {
            Kin::Fire | Kin::Flood => self.bare(tick + 180 * SECOND),
            Kin::Drought => self.bare(tick + 240 * SECOND),
            Kin::Raid => self.flee(t.tribe, tick + 240 * SECOND),
            Kin::Lost => {
                let all: Vec<i64> = self.walkers.keys().copied().collect();
                all.into_iter().for_each(|who| self.pleased(who, t.tribe, -8.0, players, luck));
            }
        }
    }

    /// A gland spits at whoever is before it, and a light calms: neither is a word to be answered.
    pub(crate) fn organ(&mut self, who: i64, act: Act, players: &mut HashMap<i64, Player>, luck: &mut Luck) {
        let tick = self.now();
        let Some(w) = self.walkers.get_mut(&who) else { return };
        let (at, front, id, can) = (w.body.go.at, w.body.go.turn.z, w.body.id, can(&w.body));
        if act == Act::Spit && !can.spit || act == Act::Lull && !can.light {
            if let Some(p) = players.get_mut(&who) {
                p.note(if act == Act::Spit { "Нужна железа: отрасти её в редакторе" } else { "Нужен фонарь: отрасти его в редакторе" }.into());
            }
            return w.rests(tick + SECOND);
        }
        w.rests(tick + if act == Act::Spit { 2 } else { 6 } * SECOND);
        if act == Act::Spit {
            self.flash(What::Spit, at + v(front.x, 0.0, front.z) * 12.0, id, 0);
            if !self.strike(who, at + v(front.x, 0.0, front.z) * 5.0, 9.0, 2.2) {
                self.poison(who, (at, front, id), tick + POISON, players);
            }
        } else {
            self.flash(What::Lull, at, id, 0);
            self.calm(who, at, night(tick), players, luck);
        }
    }

    /// What the page is told of what befalls, of the ground, and of what this body can do.
    pub(crate) fn told_shore(&self, who: i64, players: &HashMap<i64, Player>) -> Value {
        let Some(w) = self.walkers.get(&who) else { return Value::Null };
        let (tick, at, can) = (self.now(), w.body.go.at, can(&w.body));
        let r = |x: f32| (x * 10.0).round() / 10.0;
        let tale = self.tale.as_ref().map(|t| {
            let [name, task, ..] = t.kin.words();
            let far = flat(at, t.at);
            // Of a spring or a trail one sees as much as one has eyes for.
            let eyes = f32::from(can.eyes);
            let seen = match t.kin { Kin::Drought => far < 9.0 + 5.0 * eyes, Kin::Lost => t.leads > 0 || far < 12.0 + 5.0 * eyes, _ => true };
            let hint = match t.kin {
                Kin::Fire if w.wet > tick => "Ты мокрый: беги к огню!",
                Kin::Drought if seen => "Вон он блестит!",
                Kin::Drought if far < 26.0 => "Уже тепло, вода рядом",
                Kin::Drought if far < 44.0 => "Земля чуть влажная",
                Kin::Drought => "Здесь совсем сухо, ищи дальше",
                Kin::Lost if t.leads == who => "Он идёт за тобой: веди к гнезду",
                Kin::Lost if t.leads > 0 => "Малыша уже ведут домой",
                Kin::Flood if w.lifted() > 0.8 || height_at(at.x, at.z, self.grown()) > FLOOD + 0.4 => "Здесь не достанет: держись",
                _ => task,
            };
            json!({"id": t.kin.id(), "name": name, "hint": hint, "left": t.till.saturating_sub(tick) / SECOND, "part": r((t.done / t.need).min(1.0)), "at": seen.then(|| [r(t.at.x), r(t.at.z)]),
                "to": (t.kin == Kin::Lost && t.leads == who).then(|| { let to = nest(t.tribe); [r(to.x), r(to.z)] }), "many": t.by.len(),
                "spots": t.spots.iter().take(if t.kin == Kin::Lost { 3 + 2 * usize::from(can.eyes) } else { 5 }).map(|(at, much)| [r(at.x), r(at.z), r(*much)]).collect::<Vec<_>>()})
        });
        json!({
            "tale": tale, "flood": r(self.flood(tick)), "grown": self.grown(), "grows": DEEDS.get(usize::from(self.grown())).map(|need| r((self.growth.deeds / need).min(1.0))),
            "grounds": self.growth.grounds.iter().map(|g| json!([names(players, &g.who), g.given])).collect::<Vec<_>>(),
            "feet": can.feet, "wings": can.wings || w.wings > tick, "lent": w.wings.saturating_sub(tick) / SECOND, "jump": can.jump, "spit": can.spit, "light": can.light, "wet": w.wet > tick,
        })
    }
}

fn w_id(players: &HashMap<i64, Player>, who: i64) -> u16 {
    players.get(&who).map_or(0, |p| p.creature)
}

impl Sea {
    pub(crate) fn land_fits(&self, power: Power, who: i64) -> Result<(), Refused> {
        if !self.land.has(who) {
            return Err(Refused::Dry);
        }
        let free = match power {
            Power::Raise => self.land.grown() < GROWS,
            Power::Invade => self.land.tale.is_none(),
            Power::Wings => self.land.walkers.get(&who).is_some_and(|w| w.wings <= self.tick),
            Power::Flock => !self.land.flocks(who),
            _ => true,
        };
        if free { Ok(()) } else { Err(Refused::Full) }
    }

    /// `land_fits` has said that it can be done.
    pub(crate) fn land_cast(&mut self, power: Power, who: i64) {
        let (tick, mut luck) = (self.tick, Luck(u64::from(self.tick) ^ who.unsigned_abs() ^ 5));
        match power {
            Power::Raise => self.land.grow(vec![who], true, &self.players),
            Power::Invade => {
                let many = self.land.walkers.keys().filter(|w| self.players.get(w).is_some_and(|p| p.open > 0)).count();
                self.land.begin(Kin::Raid, true, many, &mut luck);
            }
            Power::Wings => {
                if let Some(w) = self.land.walkers.get_mut(&who) {
                    (w.wings, w.body.nitro) = (tick + LONG, 1.0);
                }
            }
            Power::Flock => self.land.flock(who, tick + LONG, &mut luck),
            _ => {
                self.land.pour();
                if let Some(t) = self.land.tale.as_mut().filter(|t| matches!(t.kin, Kin::Fire | Kin::Drought)) {
                    // The rain puts a fire out and wakes the spring.
                    t.spots.clear();
                    t.done = t.need + 1.0;
                    t.by.insert(who, 1.0);
                }
            }
        }
        // Stars given on land are deeds for it as well.
        if power != Power::Raise {
            self.land.deed(who, power.stars() as f32 / 4.0, &self.players);
        }
    }
}
