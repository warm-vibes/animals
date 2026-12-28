//! What is above the land. Many of the smaller become one of the larger: a herd with three organs grows together into a
//! mountain that walks; a mountain that has greened four valleys, or has grown together with others, closes into a
//! world that breathes; and a living world throws spores of its own genome to the stars, see `stars`. Nothing here is
//! moved each step: a mountain is a few numbers looked at when it has done what it does, a world four numbers looked at
//! every ten seconds, so a thousand of each cost next to nothing.
//!
//! The four tides of a world pull each other. Ice throws the warmth back, so cold makes more cold; a thick air keeps
//! warmth; life eats the air, so where there is much of it it grows cooler; too much life burns, and the smoke is air
//! again; what is too hot boils its seas away. So a world can tip over, and can be brought back.

use crate::body::Genes;
use crate::power::{Power, Refused};
use crate::sea::{Player, SECOND, Sea};
use crate::space::Luck;
use crate::stars::{self, Fate, Five, Flight, STARS, Sky, star};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};

pub const VALLEYS: usize = 12;
/// The valleys in the order they lie round the middle: each borders the ones before and after it.
const VALLEY: [&str; VALLEYS] = ["Тихая", "Сырая", "Медная", "Долгая", "Ветреная", "Глухая", "Звонкая", "Белая", "Косая", "Тёплая", "Дальняя", "Спящая"];
/// Mountains that are nobody's.
const WILD: [&str; 5] = ["Старый Гул", "Дрёма", "Мшара", "Кривой Горб", "Седая"];
/// What each tribe is to a herd grown together, by the tribe's number.
pub const ORGANS: [&str; 5] = ["Сердце", "Голос", "Зубы", "Глаза", "Уши"];
/// So many organs and so much done for the land, and the herd can grow together; so many valleys, and the mountain can close into a world.
pub const NEED: usize = 3;
pub const DEEDS: f32 = 100.0;
const GREEN: usize = 4;
/// How long a choice waits for its player, and after how long without a look their mountain chooses by itself at once.
const WAITS: u32 = 40 * SECOND;
const AWAY: u32 = 20 * SECOND;
/// What is done with nobody looking on is worth so much of what a hand does.
const ALONE: f32 = 0.3;
const RIDERS: usize = 5;
/// The rain goes on over other valleys.
const RAIN: u32 = 150 * SECOND;
/// A world is looked at so often; its touches: how many there are at most, and how soon one comes back.
const BREATH: u32 = 10 * SECOND;
const TOUCHES: f32 = 3.0;
const TOUCH: u32 = 45 * SECOND;
/// Spores ripen while there is this much life, one in so many minutes; so many wait of themselves, and with bought ones.
const LIVELY: f32 = 0.55;
const RIPENS: f32 = 12.0;
const READY: u8 = 3;
const FULL: u8 = 6;
const FLYING: usize = 6;
/// Stars that give, and for how many hours what they give waits to be gathered.
const GIVING: usize = 12;
const HOURS: f32 = 12.0;
const MUTANTS: usize = 3;

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * 2.0f32.mul_add(-x, 3.0)
}
fn whole(x: f32) -> u32 {
    (x * 100.0).round().max(0.0) as u32
}

/// The two valleys it rains over now.
#[must_use]
pub fn rain(tick: u32) -> [usize; 2] {
    let first = Luck(u64::from(tick / RAIN) + 41).below(VALLEYS);
    [first, (first + VALLEYS / 2 + (tick / RAIN) as usize % 2) % VALLEYS]
}

fn apart(a: usize, b: usize) -> usize {
    let d = a.abs_diff(b);
    d.min(VALLEYS - d)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum What {
    /// Looks about, and has nothing chosen.
    #[default]
    Stand,
    /// Goes to where it rains, and drinks.
    Rain,
    /// Lies down, and the forest grows on it and about it.
    Sleep,
    Go,
    Join,
    Butt,
    Douse,
    Burn,
    Host,
    Shake,
}

impl What {
    const fn id(self) -> &'static str {
        match self {
            Self::Stand => "stand",
            Self::Rain => "rain",
            Self::Sleep => "sleep",
            Self::Go => "go",
            Self::Join => "join",
            Self::Butt => "butt",
            Self::Douse => "douse",
            Self::Burn => "burn",
            Self::Host => "host",
            Self::Shake => "shake",
        }
    }
    /// Its button, and what it brings.
    const fn words(self) -> (&'static str, &'static str) {
        match self {
            Self::Stand => ("Стоять", ""),
            Self::Rain => ("К дождю", "мох напьётся"),
            Self::Sleep => ("Спать", "вырастет лес"),
            Self::Go => ("Дальше", "в новую долину"),
            Self::Join => ("Корни", "срастись боками"),
            Self::Butt => ("Бодать", "отнять мох"),
            Self::Douse => ("Тушить", "мхом, лес цел"),
            Self::Burn => ("Терпеть", "часть леса сгорит"),
            Self::Host => ("Пустить", "жизни на спине"),
            Self::Shake => ("Стряхнуть", "мох останется"),
        }
    }
    const fn walks(self) -> bool {
        matches!(self, Self::Rain | Self::Go)
    }
}

/// One thing that may be done now: where, and with whom.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Way {
    pub what: What,
    pub to: u8,
    /// A player, or a wild mountain below nought; 0 is nobody.
    pub with: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Mount {
    pub size: f32,
    /// Food in hand, and how many beasts live on its back besides whose herds.
    pub moss: f32,
    pub small: u8,
    pub scars: u8,
    pub at: u8,
    pub doing: What,
    to: u8,
    with: i64,
    from: u32,
    till: u32,
    /// What may be chosen; empty while it is busy.
    pub ways: Vec<Way>,
    /// What has just come of it, and what is before it now.
    said: String,
    ask: String,
    /// How much of each valley it has greened itself, and how far it has grown together with others.
    pub share: [f32; VALLEYS],
    pub roots: f32,
    /// The players whose herds live on it.
    pub riders: Vec<i64>,
    /// Whether what it does was chosen by a hand.
    led: bool,
}

impl Mount {
    /// How near it is to closing into a world, from 0 to 1.
    #[must_use]
    pub fn near(&self) -> f32 {
        let mut best = self.share;
        best.sort_by(|a, b| b.total_cmp(a));
        let green = best.iter().take(GREEN).map(|s| s.min(1.0)).sum::<f32>() / GREEN as f32;
        green.max(self.roots).min(1.0)
    }
    fn green(&self) -> usize {
        self.share.iter().filter(|s| **s >= 1.0).count()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tide {
    Warm,
    Cool,
    Wet,
    Sow,
}

/// A world: its four tides from 0 to 1.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct World {
    pub warm: f32,
    pub water: f32,
    pub air: f32,
    pub life: f32,
    /// Where its sun was when it began: no two have the same seasons.
    sun: f32,
    born: u32,
    /// Touches left, and how ripe the next spore is.
    pub touches: f32,
    pub ripe: f32,
}

/// What ails a world.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ill {
    None,
    Ice,
    Fire,
    Dry,
    Bare,
}

impl World {
    fn new(tick: u32, luck: &mut Luck) -> Self {
        Self { warm: 0.5, water: 0.5, air: 0.5, life: 0.22, sun: luck.between(0.0, std::f32::consts::TAU), born: tick, touches: TOUCHES, ripe: 0.45 }
    }

    /// How much of its water is ice.
    #[must_use]
    pub fn ice(&self) -> f32 {
        smooth((0.42 - self.warm) / 0.26)
    }

    /// How good it is there for what lives: warm enough and not too much, with open water, under some air.
    #[must_use]
    pub fn mild(&self) -> f32 {
        let off = (self.warm - 0.5) / 0.2;
        (-off * off / 2.0).exp() * smooth(self.water * (1.0 - self.ice()) / 0.35) * smooth(self.air / 0.18)
    }

    /// The sun is now nearer, now farther: some hours, and some more quickly.
    fn sun(&self, tick: u32) -> f32 {
        let minutes = (tick.saturating_sub(self.born) / SECOND) as f32 / 60.0;
        0.10f32.mul_add((minutes * 0.0338 + self.sun).sin(), 0.06 * (minutes * 0.0795 + self.sun * 2.3).sin())
    }

    /// A part of a minute goes by.
    fn pass(&mut self, tick: u32, dt: f32) {
        let (sun, ice, mild, life) = (self.sun(tick), self.ice() * self.water, self.mild(), self.life);
        let fire = (life - 0.82).max(0.0);
        let to = 0.68f32.mul_add(self.air, 0.17) + sun - 0.42 * ice - 0.13 * life;
        self.warm += (to - self.warm) * 0.06 * dt;
        self.air += (0.0095 + 0.25 * fire - 0.018 * life * mild - 0.004 * self.air) * dt;
        self.water += (0.004 * (0.7 - self.water) - 0.06 * (self.warm - 0.7).max(0.0)) * dt;
        self.life += (life * (0.10 * mild * (1.0 - life) - 0.045 * (1.0 - mild)) - 0.5 * fire) * dt;
        self.bound();
        self.touches = (self.touches + dt * 60.0 * SECOND as f32 / TOUCH as f32).min(TOUCHES);
    }

    fn bound(&mut self) {
        for tide in [&mut self.warm, &mut self.water, &mut self.air] {
            *tide = if tide.is_finite() { tide.clamp(0.0, 1.0) } else { 0.5 };
        }
        // Some spore always sleeps under the ice: no world is lost for good.
        self.life = if self.life.is_finite() { self.life.clamp(0.02, 1.0) } else { 0.02 };
    }

    fn touch(&mut self, tide: Tide) {
        match tide {
            Tide::Warm => (self.warm, self.air) = (self.warm + 0.06, self.air + 0.07),
            Tide::Cool => (self.warm, self.air) = (self.warm - 0.07, self.air - 0.05),
            Tide::Wet => (self.water, self.air) = (self.water + 0.09, self.air - 0.02),
            Tide::Sow => self.life += 0.02 + 0.09 * self.mild(),
        }
        self.bound();
    }

    #[must_use]
    pub fn ill(&self) -> Ill {
        if self.ice() > 0.45 {
            Ill::Ice
        } else if self.warm > 0.7 {
            Ill::Fire
        } else if self.water < 0.22 {
            Ill::Dry
        } else if self.life < 0.2 {
            Ill::Bare
        } else {
            Ill::None
        }
    }

    /// It is about to tip over, or has.
    #[must_use]
    pub fn tips(&self) -> bool {
        !matches!(self.ill(), Ill::None | Ill::Bare)
    }

    /// What happens there, and why.
    fn words(&self) -> &'static str {
        match self.ill() {
            Ill::Ice => "Лёд отражает тепло, и от этого всё холоднее. Согрей его",
            Ill::Fire if self.life < 0.25 => "Пекло: моря выкипают, живым не спрятаться. Нагони туч",
            Ill::Fire => "Жарко: воздух держит тепло, моря уходят паром. Нагони туч",
            Ill::Dry => "Воды почти нет, корни сохнут. Нужен дождь",
            Ill::Bare => "Здесь почти пусто. Посей жизнь, пока тепло",
            Ill::None if self.air < 0.25 => "Зелень съела воздух: одеяло тонкое, скоро похолодает",
            Ill::None if self.life > 0.84 => "Жизни через край: леса горят, и дым греет мир",
            Ill::None if self.warm < 0.4 => "Холодает: у полюсов растёт лёд",
            Ill::None if self.warm > 0.62 => "Теплеет: зелень слабеет, моря парят",
            Ill::None if self.life >= LIVELY => "Мир дышит ровно, споры зреют",
            Ill::None => "Жизнь расходится по берегам",
        }
    }
}

/// A body sent home by a star.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Mutant {
    pub star: u8,
    pub genes: Genes,
    pub organ: String,
    /// When it came.
    pub at: u32,
}

/// All that a player has above the land.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Climb {
    pub mount: Option<Mount>,
    pub world: Option<World>,
    pub spores: u8,
    pub thrown: u32,
    /// DNA of the stars that waits to be gathered.
    pub owed: f32,
    pub mutants: Vec<Mutant>,
    /// Where a spore last took root, and when: for a letter.
    pub rooted: (u8, u32),
    /// When its page last looked at the heights.
    #[serde(skip)]
    looked: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Heights {
    pub all: BTreeMap<i64, Climb>,
    /// How green each valley is: it is everybody's, and it fades.
    pub green: [f32; VALLEYS],
    pub sky: Sky,
}

/// What a page may do above the land.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    See,
    /// To the next scale, once it is earned.
    Rise,
    Choose(usize),
    Touch(Tide),
    Throw(u8),
    Gather,
    Wear(usize),
}

impl Act {
    /// What a page asks, if it is anything: {"height": "throw", "n": 12}.
    #[must_use]
    pub fn read(ask: &Value) -> Option<Self> {
        let n = || ask["n"].as_u64().and_then(|n| u8::try_from(n).ok());
        Some(match ask["height"].as_str()? {
            "see" => Self::See,
            "rise" => Self::Rise,
            "choose" => Self::Choose(usize::from(n()?)),
            "warm" => Self::Touch(Tide::Warm),
            "cool" => Self::Touch(Tide::Cool),
            "wet" => Self::Touch(Tide::Wet),
            "sow" => Self::Touch(Tide::Sow),
            "throw" => Self::Throw(n().filter(|n| *n < STARS)?),
            "gather" => Self::Gather,
            "wear" => Self::Wear(usize::from(n()?)),
            _ => return None,
        })
    }
}

fn name(players: &HashMap<i64, Player>, who: i64) -> String {
    if who < 0 { WILD[(-1 - who).unsigned_abs() as usize % WILD.len()].to_owned() } else { players.get(&who).map_or_else(|| "Кто-то".into(), |p| p.name.clone()) }
}

fn note(players: &mut HashMap<i64, Player>, who: i64, text: String) {
    if let Some(p) = players.get_mut(&who) {
        p.note(text);
    }
}

impl Heights {
    /// What is written of others by name, for when a name changes.
    pub(crate) fn words_mut(&mut self) -> impl Iterator<Item = &mut String> {
        self.all.values_mut().filter_map(|c| c.mount.as_mut()).flat_map(|m| [&mut m.said, &mut m.ask])
    }

    /// Lets a herd grow together, in the emptiest valley.
    fn gather_up(&mut self, who: i64, tick: u32, small: u8) {
        let at = (0..VALLEYS).min_by_key(|v| (self.all.values().filter(|c| c.mount.as_ref().is_some_and(|m| usize::from(m.at) == *v)).count(), (v + who.unsigned_abs() as usize) % VALLEYS)).unwrap_or(0);
        self.all.entry(who).or_default().mount = Some(Mount { size: 1.0, moss: 0.6, small, at: at as u8, from: tick, till: tick + 3 * SECOND, said: "Стадо срослось: теперь это одна гора, и она идёт".into(), ..Mount::default() });
    }

    /// Who is met in this valley or the next: another player's mountain, or a wild one.
    fn met(&self, who: i64, at: usize, luck: &mut Luck) -> i64 {
        let near: Vec<i64> = self.all.iter().filter(|(k, c)| **k != who && c.mount.as_ref().is_some_and(|m| apart(usize::from(m.at), at) <= 1)).map(|(k, _)| *k).collect();
        if near.is_empty() || luck.part() < 0.25 { -1 - luck.below(WILD.len()) as i64 } else { near[luck.below(near.len())] }
    }

    /// What has been done is done, and what there is to choose next is thought of.
    fn finish(&mut self, who: i64, tick: u32, organs: [bool; 5], players: &mut HashMap<i64, Player>, luck: &mut Luck) {
        let Some(mut m) = self.all.get_mut(&who).and_then(|c| c.mount.take()) else { return };
        let k = if m.led { 1.0 } else { ALONE };
        let at = usize::from(m.at);
        let [heart, voice, teeth, eyes, ears] = organs;
        let blood = 1.0 + 0.05 * m.riders.len() as f32 + 0.01 * f32::from(m.small.min(10)) + if heart { 0.12 } else { 0.0 };
        match m.doing {
            What::Stand => {}
            What::Rain => {
                m.at = m.to;
                m.moss = (m.moss + if eyes { 1.4 } else { 1.15 } * k * blood).min(3.0);
                m.said = format!("{} долина: дождь напоил мох", VALLEY[usize::from(m.at)]);
            }
            What::Go => {
                m.at = m.to;
                m.said = format!("Пришла в новую долину: {}", VALLEY[usize::from(m.at)]);
            }
            What::Sleep => {
                let ate = m.moss.min(1.0);
                m.moss -= ate;
                let grew = 0.072 * (0.35 + 0.65 * ate) * blood * k;
                m.share[at] = (m.share[at] + grew).min(1.0);
                m.size = (m.size + 0.09 * ate * k).min(6.0);
                self.green[at] = (self.green[at] + grew * 0.7).min(1.0);
                m.scars = m.scars.saturating_sub(1);
                m.said = if m.share[at] >= 1.0 { format!("{} долина вся зелёная: это твой лес!", VALLEY[at]) } else { "Пока гора спала, лес на ней вырос".into() };
            }
            What::Join => {
                let with = m.with;
                m.roots = (m.roots + 0.04 * k * if voice { 1.25 } else { 1.0 }).min(1.0);
                m.size = (m.size + 0.04 * k).min(6.0);
                m.said = format!("{}: корни сплелись, сок теперь общий", name(players, with));
                if with > 0 {
                    let mine = name(players, who);
                    if !m.riders.contains(&with) {
                        m.riders.push(with);
                    }
                    if let Some(o) = self.all.get_mut(&with).and_then(|c| c.mount.as_mut()) {
                        o.roots = (o.roots + 0.015).min(1.0);
                        if !o.riders.contains(&who) {
                            o.riders.push(who);
                            note(players, with, format!("{mine}: ваши горы срослись корнями, его стадо живёт на твоей спине"));
                        }
                        let over = o.riders.len().saturating_sub(RIDERS);
                        o.riders.drain(..over);
                    }
                    let over = m.riders.len().saturating_sub(RIDERS);
                    m.riders.drain(..over);
                }
            }
            What::Butt => {
                let with = name(players, m.with);
                if luck.part() < if teeth { 0.85 } else { 0.55 } {
                    m.moss = (m.moss + 1.3 * k).min(3.0);
                    m.said = format!("{with} отступает, мох твой");
                    // Nothing is taken from another player's mountain: it only steps aside.
                    if let Some(o) = self.all.get_mut(&m.with).and_then(|c| c.mount.as_mut()).filter(|o| o.doing == What::Stand) {
                        o.at = (o.at + 1) % VALLEYS as u8;
                    }
                } else {
                    m.scars = (m.scars + 1).min(6);
                    m.moss = (m.moss - 0.2).max(0.0);
                    m.said = format!("{with} крепче. Остался шрам");
                }
            }
            What::Douse => {
                m.moss = (m.moss - 0.4).max(0.0);
                m.said = "Мокрый мох погасил огонь, лес цел".into();
            }
            What::Burn => {
                let lost = if ears { 0.03 } else { 0.07 };
                m.share[at] = (m.share[at] - lost).max(0.0);
                m.moss = (m.moss + 0.35 * k).min(3.0);
                m.said = "Часть леса сгорела, но на золе мох гуще".into();
            }
            What::Host => {
                m.small = (m.small + 3).min(30);
                m.moss = (m.moss - 0.15).max(0.0);
                m.said = "Стадо поселилось на спине и разносит семена".into();
            }
            What::Shake => {
                m.small = m.small.saturating_sub(2);
                m.moss = (m.moss + 0.25).min(3.0);
                m.said = "Гора встряхнулась: тихо, и мох цел".into();
            }
        }
        (m.doing, m.from, m.till, m.led) = (What::Stand, tick, tick + WAITS, false);
        self.think(who, &mut m, tick, players, luck);
        if let Some(c) = self.all.get_mut(&who) {
            c.mount = Some(m);
        }
    }

    /// What is before a mountain now, and what it could do about it: the first is what it does of itself.
    fn think(&self, who: i64, m: &mut Mount, tick: u32, players: &HashMap<i64, Player>, luck: &mut Luck) {
        let at = usize::from(m.at);
        let way = |what, to: usize| Way { what, to: to as u8, with: 0 };
        let rains = rain(tick);
        let wet = rains.into_iter().min_by_key(|v| apart(*v, at)).unwrap_or(0);
        let next = [(at + 1) % VALLEYS, (at + VALLEYS - 1) % VALLEYS, (at + 2) % VALLEYS].into_iter().find(|v| m.share[*v] < 1.0).unwrap_or((at + 3) % VALLEYS);
        let chance = luck.part();
        let done = m.share[at] >= 1.0;
        if chance < 0.24 {
            let with = self.met(who, at, luck);
            m.ask = format!("Навстречу идёт гора: {}", name(players, with));
            m.ways = vec![Way { with, ..way(What::Join, at) }, Way { with, ..way(What::Butt, at) }];
        } else if chance < 0.32 && m.share[at] > 0.25 {
            m.ask = "Молния зажгла лес на спине!".into();
            m.ways = vec![way(What::Douse, at), way(What::Burn, at)];
        } else if chance < 0.40 {
            m.ask = "Звери просятся на спину: там тепло и ягоды".into();
            m.ways = vec![way(What::Host, at), way(What::Shake, at)];
        } else {
            let rain = way(What::Rain, wet);
            if done {
                m.ask = format!("Здесь всё зелёное. Рядом {} долина, там ещё голо", VALLEY[next]);
                m.ways = vec![way(What::Go, next), rain];
            } else if m.moss >= 0.7 {
                m.ask = format!("Мох сочный. Поспишь здесь, и лес займёт долину: уже {}%", whole(m.share[at]));
                m.ways = vec![way(What::Sleep, at), rain];
            } else {
                m.ask = format!("Мох подсох, а в долине «{}» дождь", VALLEY[wet]);
                m.ways = vec![rain, way(What::Sleep, at)];
            }
        }
    }

    fn begin(m: &mut Mount, n: usize, tick: u32, led: bool) {
        let Some(way) = m.ways.get(n).copied() else { return };
        m.ways.clear();
        let long = if way.what.walks() { 16 + 5 * apart(usize::from(m.at), usize::from(way.to)) as u32 } else if way.what == What::Sleep { 26 } else { 12 };
        (m.doing, m.to, m.with, m.from, m.till, m.led) = (way.what, way.to, way.with, tick, tick + long * SECOND, led);
    }
}

/// How warm, wet and thick of air a world is goes into its seeds, by half; the other half is its player's body.
fn seed(body: &Genes, world: &World) -> Five {
    let own = stars::numbers(body);
    let of = [Some(world.warm), Some(1.0 - world.air), Some(world.water), None, Some(world.air)];
    std::array::from_fn(|n| of[n].map_or(own[n], |x| ((f32::from(own[n]) + x * 255.0) / 2.0) as u8))
}

impl Sea {
    fn organs(&self, who: i64) -> [bool; 5] {
        self.land.bonds.get(&who).map_or([false; 5], |b| b.organs)
    }

    /// Something a player does above the land; `free` for those who may go to any scale at once.
    pub fn height(&mut self, who: i64, act: Act, free: bool) {
        let tick = self.tick;
        if self.players.get(&who).is_none_or(|p| p.guest) {
            return;
        }
        let (organs, deeds) = (self.organs(who), self.land.bonds.get(&who).map_or(0.0, |b| b.deeds));
        let small = self.land.bonds.get(&who).map_or(0, |b| b.follow.len() as u8) * 2 + 2;
        let body = self.players.get(&who).and_then(|p| self.find(p.creature)).map(|c| c.genes.clone());
        let up = &mut self.heights;
        if let Some(c) = up.all.get_mut(&who) {
            c.looked = tick;
        }
        match act {
            Act::See => {}
            Act::Rise => {
                let Some(c) = up.all.get(&who).filter(|c| c.mount.is_some()) else {
                    if free || organs.iter().filter(|o| **o).count() >= NEED && deeds >= DEEDS {
                        up.gather_up(who, tick, small);
                        up.all.entry(who).or_default().looked = tick;
                        let name = name(&self.players, who);
                        self.tell(format!("{name}: стадо срослось в гору"));
                    }
                    return;
                };
                if c.world.is_none() && (free || c.mount.as_ref().is_some_and(|m| m.near() >= 1.0)) {
                    let mut luck = Luck(u64::from(tick) ^ who.unsigned_abs());
                    if let Some(c) = up.all.get_mut(&who) {
                        c.world = Some(World::new(tick, &mut luck));
                        c.spores += u8::from(free) * 3;
                    }
                    let name = name(&self.players, who);
                    self.marvel(format!("{name}: гора стала живым миром"));
                }
            }
            Act::Choose(n) => {
                if let Some(m) = up.all.get_mut(&who).and_then(|c| c.mount.as_mut()).filter(|m| m.doing == What::Stand) {
                    Heights::begin(m, n, tick, true);
                }
            }
            Act::Touch(tide) => {
                if let Some(w) = up.all.get_mut(&who).and_then(|c| c.world.as_mut()).filter(|w| w.touches >= 1.0) {
                    w.touches -= 1.0;
                    w.touch(tide);
                }
            }
            Act::Throw(star) => {
                let flying = up.sky.flights.iter().filter(|f| f.who == who).count();
                let full = up.sky.held.get(&star).is_some_and(|h| h.lines.len() >= stars::LINES && h.lines.iter().all(|l| l.who != who));
                let Some((c, body)) = up.all.get_mut(&who).filter(|c| c.spores > 0 && c.world.is_some() && flying < FLYING && !full).zip(body) else { return };
                let has = c.world.as_ref().map(|w| seed(&body, w)).unwrap_or_default();
                c.spores -= 1;
                c.thrown += 1;
                up.sky.flights.push(Flight { who, star, from: tick, till: tick + stars::flies(star), has, body });
            }
            Act::Gather => {
                if let Some((c, p)) = up.all.get_mut(&who).zip(self.players.get_mut(&who)) {
                    let much = c.owed.floor();
                    c.owed -= much;
                    p.gems += much as u32;
                }
            }
            Act::Wear(n) => {
                if up.all.get(&who).is_some_and(|c| n < c.mutants.len()) {
                    // It is worn in the water, where bodies are changed.
                    self.afloat(who);
                    match self.at_ease(who) {
                        Ok(id) => {
                            let Some(mutant) = self.heights.all.get_mut(&who).map(|c| c.mutants.remove(n)) else { return };
                            self.shelve(who, Vec::new());
                            self.wear(who, id, mutant.genes);
                            note(&mut self.players, who, format!("Ты теперь мутант со звезды {}. Прежнее тело ждёт в «Моё тело»", star(mutant.star).name));
                        }
                        Err(_) => note(&mut self.players, who, "Пока за тобой гонятся, тело не меняют".into()),
                    }
                }
            }
        }
    }

    pub(crate) fn heights_step(&mut self) {
        let tick = self.tick;
        let mut up = std::mem::take(&mut self.heights);
        let mut luck = Luck(u64::from(tick) ^ 0x51ed_270b);
        // Mountains that have done what they did, or whose choice has waited long enough.
        let due: Vec<(i64, bool)> = up.all.iter().filter_map(|(who, c)| {
            let m = c.mount.as_ref()?;
            let on = c.looked > 0 && tick.saturating_sub(c.looked) < AWAY;
            (m.till <= tick || !m.ways.is_empty() && !on).then_some((*who, m.ways.is_empty()))
        }).collect();
        for (who, over) in due {
            if over {
                up.finish(who, tick, self.organs(who), &mut self.players, &mut luck);
            } else if let Some(m) = up.all.get_mut(&who).and_then(|c| c.mount.as_mut()) {
                Heights::begin(m, 0, tick, false);
            }
        }
        // Worlds and what the stars give, each player's in a step of their own.
        let slot = tick % BREATH;
        for (_, c) in up.all.iter_mut().filter(|(who, _)| (who.unsigned_abs() % u64::from(BREATH)) as u32 == slot) {
            if let Some(w) = &mut c.world {
                let dt = BREATH as f32 / SECOND as f32 / 60.0;
                w.pass(tick, dt);
                if w.life >= LIVELY && c.spores < READY {
                    w.ripe += dt / RIPENS;
                    if w.ripe >= 1.0 {
                        (w.ripe, c.spores) = (0.0, c.spores + 1);
                    }
                }
            }
        }
        if tick.is_multiple_of(60 * SECOND) {
            up.green.iter_mut().for_each(|g| *g *= 0.9985);
            let mut rate: HashMap<i64, (usize, f32)> = HashMap::new();
            for held in up.sky.held.values() {
                for line in held.lines.iter().filter(|l| l.rooted) {
                    let (many, gives) = rate.entry(line.who).or_default();
                    if *many < GIVING {
                        (*many, *gives) = (*many + 1, *gives + held.gives(line));
                    }
                }
            }
            for (who, (_, gives)) in rate {
                if let Some(c) = up.all.get_mut(&who) {
                    c.owed = (c.owed + gives / 60.0).min((gives * HOURS).max(c.owed));
                }
            }
            up.all.retain(|who, _| self.players.contains_key(who));
        }
        for fate in up.sky.step(tick) {
            up.told_of(fate, tick, &mut self.players);
        }
        self.heights = up;
    }

    /// Whether what is sold for the heights could be done just now.
    pub(crate) fn height_fits(&self, power: Power, who: i64) -> Result<(), Refused> {
        let Some((c, w)) = self.heights.all.get(&who).and_then(|c| Some((c, c.world.as_ref()?))) else { return Err(Refused::Low) };
        let some = match power {
            Power::Comet => w.ice() > 0.3 || w.water < 0.45,
            Power::Rescue => w.tips(),
            Power::Spores => c.spores + 3 <= FULL,
            Power::Wind => self.heights.sky.flights.iter().any(|f| f.who == who),
            _ => self.heights.sky.of(who).iter().any(|(_, held, _)| held.named == 0),
        };
        if some { Ok(()) } else { Err(Refused::Idle) }
    }

    /// Does it: `height_fits` has said that it can be done.
    pub(crate) fn height_cast(&mut self, power: Power, who: i64) {
        let tick = self.tick;
        let first = self.heights.sky.of(who).iter().find(|(_, held, _)| held.named == 0).map(|(n, ..)| *n);
        let up = &mut self.heights;
        up.sky.rev = up.sky.rev.wrapping_add(1).max(1);
        if power == Power::Wind {
            if let Some(f) = up.sky.flights.iter_mut().filter(|f| f.who == who).min_by_key(|f| f.till) {
                f.till = tick;
            }
        } else if power == Power::StarName {
            if let Some(held) = first.and_then(|n| up.sky.held.get_mut(&n)) {
                held.named = who;
            }
        } else if let Some(c) = up.all.get_mut(&who) {
            match (power, &mut c.world) {
                (Power::Spores, _) => c.spores = (c.spores + 3).min(FULL),
                // Ice from afar: water, and the heat and the steam of the blow.
                (Power::Comet, Some(w)) => {
                    (w.water, w.warm, w.air) = (w.water + 0.3, w.warm.max(0.36) + 0.08, w.air + 0.12);
                    w.bound();
                }
                (_, Some(w)) => (w.warm, w.water, w.air, w.life) = (0.5, w.water.max(0.6), 0.55, w.life.max(0.45)),
                _ => {}
            }
        }
    }

    /// A word for the page of whoever has not asked: how near the next scale is, and whether something waits there.
    #[must_use]
    pub fn height_sign(&self, who: i64) -> Value {
        let organs = self.organs(who);
        let c = self.heights.all.get(&who);
        let calls = c.is_some_and(|c| c.world.as_ref().is_some_and(World::tips) || c.spores > 0 || !c.mutants.is_empty() || c.world.is_none() && c.mount.as_ref().is_some_and(|m| m.near() >= 1.0));
        json!([organs.iter().filter(|o| **o).count(), c.map_or(0, |c| if c.world.is_some() { 2 } else { u8::from(c.mount.is_some()) }), calls, ORGANS.iter().zip(organs).filter(|(_, o)| *o).map(|(n, _)| n).collect::<Vec<_>>(), self.land.bonds.get(&who).map_or(0, |b| whole((b.deeds / DEEDS).min(1.0)))])
    }

    /// What a player sees at a scale: 1 the mountain, 2 the world, 3 the sky. Of the sky all is told only to a page
    /// whose number of it, `rev`, is an old one.
    #[must_use]
    pub fn height_told(&self, who: i64, view: u8, rev: u32) -> Value {
        let up = &self.heights;
        let organs = self.organs(who);
        let c = up.all.get(&who);
        let left = |till: u32| (till.saturating_sub(self.tick)) as f32 / SECOND as f32;
        let shown = |who: i64| { let p = self.players.get(&who); json!([name(&self.players, who), p.map_or(0, |p| p.status), p.and_then(|p| self.find(p.creature)).map_or((who.unsigned_abs() % 256) as u8, |c| c.genes.hue)]) };
        let mut told = json!({"organs": organs, "need": NEED, "spores": c.map_or(0, |c| c.spores), "has": c.map_or(0, |c| if c.world.is_some() { 2 } else { u8::from(c.mount.is_some()) })});
        let Some(c) = c else { return told };
        if let Some(m) = c.mount.as_ref().filter(|_| view == 1) {
            let others: Vec<Value> = up.all.iter().filter(|(k, _)| **k != who).filter_map(|(k, o)| Some((k, o.mount.as_ref()?))).filter(|(_, o)| apart(usize::from(o.at), usize::from(m.at)) <= 1).take(4).map(|(k, o)| json!([shown(*k), o.at, o.size])).collect();
            told["mount"] = json!({
                "size": m.size, "moss": whole(m.moss), "small": m.small, "scars": m.scars, "at": m.at, "to": m.to, "name": VALLEY[usize::from(m.at) % VALLEYS], "what": m.doing.id(), "left": left(m.till), "all": (m.till - m.from) as f32 / SECOND as f32,
                "said": m.said, "ask": m.ask, "near": whole(m.near()), "greened": m.green(), "share": m.share.map(whole), "green": up.green.map(whole), "rain": rain(self.tick),
                "with": (m.with != 0 && matches!(m.doing, What::Join | What::Butt)).then(|| shown(m.with)).or_else(|| m.ways.iter().find(|w| w.with != 0).map(|w| shown(w.with))),
                "ways": m.ways.iter().map(|w| { let (label, hint) = w.what.words(); json!([w.what.id(), label, if w.what.walks() { VALLEY[usize::from(w.to)] } else { hint }]) }).collect::<Vec<_>>(),
                "riders": m.riders.iter().map(|r| shown(*r)).collect::<Vec<_>>(), "others": others,
            });
        }
        if let Some(w) = c.world.as_ref().filter(|_| view >= 2) {
            told["world"] = json!({"tides": ([w.warm, w.water, w.air, w.life].map(whole)), "ice": whole(w.ice()), "ill": w.tips(), "bare": w.ill() == Ill::Bare, "words": w.words(), "touches": w.touches as u32, "next": ((1.0 - w.touches.fract()) * (TOUCH / SECOND) as f32) as u32, "ripe": whole(w.ripe), "ripens": w.life >= LIVELY && c.spores < READY, "comet": self.height_fits(Power::Comet, who).is_ok()});
        }
        if view == 3 {
            let mine = c.world.as_ref().zip(self.players.get(&who).and_then(|p| self.find(p.creature))).map(|(w, c)| seed(&c.genes, w));
            let flights: Vec<Value> = up.sky.flights.iter().filter(|f| f.who == who).map(|f| json!([f.star, left(f.till), (f.till - f.from) as f32 / SECOND as f32])).collect();
            told["sky"] = json!({"rev": up.sky.rev, "flights": flights, "owed": c.owed as u32, "mutants": c.mutants.iter().map(|m| json!([star(m.star).name, m.organ, m.genes.hue])).collect::<Vec<_>>(), "mine": up.sky.of(who).len()});
            if rev == 0 || rev != up.sky.rev {
                told["sky"]["held"] = up.sky.held.iter().map(|(n, held)| json!([n, held.lines.iter().map(|l| json!([shown(l.who), held.count(l), l.rooted, l.who == who, held.age - l.from])).collect::<Vec<_>>(), (held.named != 0).then(|| name(&self.players, held.named))])).collect();
                if let Some(mine) = mine {
                    told["sky"]["fits"] = (0..STARS).map(|n| whole(stars::fit(mine, star(n).is))).collect();
                }
            }
            if rev == 0 {
                told["sky"]["stars"] = (0..STARS).map(|n| { let s = star(n); json!([s.name, s.at.map(|x| (x * 10.0).round() / 10.0), s.is, stars::flies(n) / SECOND]) }).collect();
            }
        }
        told
    }
}

impl Heights {
    /// What has come of a spore, told to whom it concerns.
    fn told_of(&mut self, fate: Fate, tick: u32, players: &mut HashMap<i64, Player>) {
        match fate {
            Fate::Full(who, n) => {
                if let Some(c) = self.all.get_mut(&who) {
                    c.spores = (c.spores + 1).min(FULL);
                }
                note(players, who, format!("Звезда {} уже полна жизни, спора вернулась", star(n).name));
            }
            Fate::Landed(who, n) => note(players, who, format!("Спора долетела до звезды {}. Приживётся ли, решит отбор", star(n).name)),
            Fate::Rooted(who, n) => {
                if let Some(c) = self.all.get_mut(&who) {
                    c.rooted = (n, tick);
                }
                note(players, who, format!("Твой род прижился на звезде {}! Она даёт ДНК", star(n).name));
            }
            Fate::Lost(who, n) => note(players, who, format!("На звезде {} твой род не выжил. Подбери звезду ближе к телу", star(n).name)),
            Fate::Mutant(who, n, genes, organ) => {
                if let Some(c) = self.all.get_mut(&who) {
                    c.mutants.push(Mutant { star: n, genes: *genes, organ: organ.to_owned(), at: tick });
                    let over = c.mutants.len().saturating_sub(MUTANTS);
                    c.mutants.drain(..over);
                }
                note(players, who, format!("Со звезды {} вернулся мутант: у него {organ}", star(n).name));
            }
        }
    }
}

#[cfg(test)]
#[path = "heights_tests.rs"]
pub(crate) mod tests;
