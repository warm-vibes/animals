//! The land: one round island above the water, shared by all, where a body grown in the sea walks on legs and lives
//! among five tribes. It is not fed by the sea's rules: here one sings, dances, gives, growls and bites, and each tribe
//! keeps what it feels towards each player. A creature that walks out is taken out of the water whole and put back the
//! same, so nothing that was grown is ever at stake here.
//!
//! The page knows the same ground (`height`), the same nests and bushes, and the same law of walking.

use crate::body::{Genes, Kind, Part};
use crate::shore::{self, Can, Grown, POOL, STEP, Tale, can, wide};
use crate::sea::{ASIDE, BURNS, Creature, Crumb, FILLS, Flash, HELM_EASE, Player, SECOND, SLIDES, Sea, What};
use crate::space::{DT, Luck, V, v};
use crate::swim::{Motion, Turn, able};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::f32::consts::{PI, TAU};

/// From this rung on one may walk out.
pub const SHORE: u8 = 6;
/// How far from the middle one may go: knee deep in the sea.
pub const WIDE: f32 = 78.0;
/// The lines of the tribes: this and their number, so that a page knows who is whose.
pub const LINE: u32 = 4_000_000_000;
/// The first number of those who were never in the sea.
pub const FIRST: u16 = 65_000;
/// Steps in a day here.
pub const DAY: u32 = 600 * SECOND;
const BUSHES: usize = 22;
/// All the fruit there can be, with the bushes of ground not risen yet.
const SPOTS: usize = (BUSHES + 3 * shore::GROWS as usize) * 3;
const NIGHT: u32 = 90 * SECOND;
const TRIBES: usize = 5;
/// How long a member waits to be answered, and a little for the line to the page.
const WAITS: u32 = 3 * SECOND + 3;
const NEAR: f32 = 11.0;
const HANDS_OFF: u32 = 6 * SECOND;
/// Whoever left the page this long ago is kept, but does not walk about.
const AWAY: u32 = 600 * SECOND;
const FOLLOW: usize = 3;
const TOTEMS: usize = 10;
const POND: V = v(6.0, 0.0, -4.0);

/// What one may do to another here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Act {
    Sing,
    Dance,
    Gift,
    Roar,
    Bite,
    /// A gland spits, a light calms: see `shore`.
    Spit,
    Lull,
}

impl Act {
    pub const ALL: [Self; 7] = [Self::Sing, Self::Dance, Self::Gift, Self::Roar, Self::Bite, Self::Spit, Self::Lull];
    #[must_use]
    pub const fn id(self) -> &'static str {
        ["sing", "dance", "gift", "roar", "bite", "spit", "lull"][self as usize]
    }
}

struct Tribe {
    name: &'static str,
    /// Of whom: «вождь гордых».
    of: &'static str,
    friend: usize,
    foe: usize,
    /// How much it likes a song, a dance, a gift and a growl.
    likes: [f32; 4],
    hue: u8,
    many: usize,
}

const TRIBE: [Tribe; TRIBES] = [
    Tribe { name: "Весёлые", of: "весёлых", friend: 4, foe: 1, likes: [1.0, 1.5, 0.9, 0.4], hue: 34, many: 8 },
    Tribe { name: "Гордые", of: "гордых", friend: 3, foe: 0, likes: [1.5, 0.8, 0.5, 0.7], hue: 160, many: 7 },
    Tribe { name: "Злые", of: "злых", friend: 2, foe: 4, likes: [0.4, 0.8, 0.8, 1.5], hue: 250, many: 7 },
    Tribe { name: "Мудрые", of: "мудрых", friend: 1, foe: 2, likes: [1.3, 0.5, 1.5, 0.2], hue: 212, many: 6 },
    Tribe { name: "Пугливые", of: "пугливых", friend: 0, foe: 2, likes: [1.5, 0.9, 1.3, 0.0], hue: 95, many: 8 },
];
/// The names of the tribes, for those outside.
pub(crate) struct Tribal;
impl Tribal {
    pub(crate) const fn name(tribe: usize) -> &'static str {
        TRIBE[tribe].name
    }
}
const ANGRY: usize = 2;
const TIMID: usize = 4;

/// The names of the steps of a life on land, and what each gives.
pub const RANKS: [(&str, &str); 8] = [
    ("", ""),
    ("Ходок", "у тебя есть ноги"),
    ("Гость", "ходишь быстрее"),
    ("Друг", "песню и танец слышно дальше"),
    ("Свой", "спутник идёт с тобой и поёт хором"),
    ("Вожак", "держишь удар вдвое лучше"),
    ("Посол", "незнакомые племена рады тебе сразу"),
    ("Хранитель суши", "твой тотем стоит на острове для всех"),
];

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * 2.0f32.mul_add(-x, 3.0)
}

/// How high the ground is; the sea lies at nought. The page has the same in `land.js`.
#[must_use]
pub fn height(x: f32, z: f32) -> f32 {
    height_at(x, z, 0)
}

/// The same when the island has grown so many times: the shore is farther out, and from the second time there is another
/// pond, from the third a ridge.
#[must_use]
pub fn height_at(x: f32, z: f32, grown: u8) -> f32 {
    let (out, more) = (x.hypot(z), f32::from(grown) * STEP);
    let hills = 1.7 * (x * 0.085 + 1.0).sin() * (z * 0.075).cos() + 1.2 * (x * 0.05 - z * 0.06 + 2.0).sin() + 0.4 * (x * 0.17 + z * 0.13).sin();
    let inland = smooth((72.0 + more - out) / 34.0);
    let ground = 6.5 * (1.0 - (out / (75.0 + more)).powi(2)).max(-0.35) + hills * inland;
    let ground = if grown < 3 { ground } else { let (along, across) = (x * 0.809 + z * 0.588, x * 0.588 - z * 0.809 - 68.0); ground + 9.0 * (-(across / 7.0).powi(2) - (along / 19.0).powi(2)).exp() };
    let ground = if grown < 2 { ground } else { ground + (2.2 - ground) * smooth((11.0 - (x - POOL.x).hypot(z - POOL.z)) / 7.0) };
    let pond = smooth((15.0 - (x - POND.x).hypot(z - POND.z)) / 9.0);
    ground + (3.6 - ground) * pond
}

#[must_use]
pub fn nest(tribe: usize) -> V {
    let a = (tribe as f32 * 72.0 + 36.0).to_radians();
    stand(a.sin() * 46.0, a.cos() * 46.0, 0)
}

/// The last of them stand on ground that rises later, three each time.
fn bush(n: usize) -> V {
    let out = if n < BUSHES { 20.0 + 44.0 * ((n as f32 + 0.5) / BUSHES as f32).sqrt() } else { ((n - BUSHES) / 3) as f32 * STEP + 69.0 };
    let a = n as f32 * 2.399_963;
    stand(a.sin() * out, a.cos() * out, 0)
}

pub(crate) fn stand(x: f32, z: f32, grown: u8) -> V {
    v(x, height_at(x, z, grown), z)
}

/// What the ground is like for somebody.
pub(crate) fn flat(a: V, b: V) -> f32 {
    (a.x - b.x).hypot(a.z - b.z)
}

#[must_use]
pub fn night(tick: u32) -> bool {
    tick % DAY >= DAY - NIGHT
}

/// What a player and the tribes are to each other. It is kept for good.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Bond {
    /// From -100 to 100, and the best it has been: only what is new is paid for.
    pub feel: [f32; TRIBES],
    best: [f32; TRIBES],
    /// How much they fear one, up to 100.
    pub fear: [f32; TRIBES],
    /// 1 a friend, 2 driven off; and how many pleased in a row.
    pub done: [u8; TRIBES],
    pub row: [u8; TRIBES],
    given: [u8; TRIBES],
    /// The tribes of those who walk with one.
    pub follow: Vec<u8>,
    pub rank: u8,
    /// Players one has made friends with.
    pub friends: Vec<i64>,
    pub rounds: u16,
    /// The organs its friends have given the herd, by the tribe: kept even when a friendship ends. See `heights`.
    pub organs: [bool; TRIBES],
    /// How much one has done for the land: a mountain grows of a herd only where it is at home.
    pub deeds: f32,
}

impl Bond {
    fn tame(&self) -> usize {
        self.done.iter().filter(|d| **d == 1).count()
    }
    fn beaten(&self) -> usize {
        self.done.iter().filter(|d| **d == 2).count()
    }
}

/// A player's creature on land.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Walker {
    pub body: Creature,
    pub carry: bool,
    lift: f32,
    fall: f32,
    #[serde(skip)]
    burnt: u32,
    /// Who asks what of them, since when; and when somebody may again.
    #[serde(skip)]
    pub talk: Option<Talk>,
    #[serde(skip)]
    next: u32,
    #[serde(skip)]
    acted: u32,
    #[serde(skip)]
    show: Option<(Act, u32)>,
    #[serde(skip)]
    foe: u16,
    #[serde(skip)]
    hidden: bool,
    /// Until when what it does counts as done by its player.
    #[serde(skip)]
    pressed: u32,
    /// Until when it carries water, and until when it has wings somebody's stars have lent it.
    #[serde(skip)]
    pub(crate) wet: u32,
    pub(crate) wings: u32,
}

impl Walker {
    pub(crate) const fn away(&self) -> bool {
        self.hidden
    }
    pub(crate) const fn lifted(&self) -> f32 {
        self.lift
    }
    pub(crate) const fn rests(&mut self, till: u32) {
        self.acted = till;
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Talk {
    pub id: u16,
    pub act: Act,
    pub from: u32,
}

/// The figure of whoever has won the whole land.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Totem {
    pub who: i64,
    pub name: String,
    pub genes: Genes,
    pub cells: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Role {
    #[default]
    Grown,
    Chief,
    Guard,
    Young,
    Follower,
    Totem,
}

/// One who lives here.
#[derive(Debug, Clone, Default)]
struct Beast {
    body: Creature,
    tribe: usize,
    role: Role,
    goal: V,
    /// Until when it stands or goes on with what it does.
    till: u32,
    foe: u16,
    angry: u32,
    away: u32,
    bored: u32,
    show: Option<(Act, u32)>,
    asleep: bool,
    /// 1 to a bush for the young, 2 back with the fruit; 3 to the neighbours.
    errand: u8,
    slot: usize,
    run: bool,
    /// Until when it is poisoned; and when one called for a while goes home again.
    sick: u32,
    leaves: u32,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Land {
    pub walkers: BTreeMap<i64, Walker>,
    pub bonds: HashMap<i64, Bond>,
    pub totems: Vec<Totem>,
    /// How the island has grown: see `shore`; what befalls it now, when something will again, and how much has.
    pub growth: Grown,
    #[serde(skip)]
    pub tale: Option<Tale>,
    #[serde(skip)]
    pub(crate) next: u32,
    pub(crate) told_tales: u32,
    /// No fruit until then.
    #[serde(skip)]
    barren: u32,
    /// What all are to be told.
    #[serde(skip)]
    pub(crate) loud: Vec<String>,
    #[serde(skip)]
    beasts: Vec<Beast>,
    /// Until when each tribe has left its nest.
    #[serde(skip)]
    fled: [u32; TRIBES],
    #[serde(skip)]
    pub fruit: Vec<Option<Crumb>>,
    #[serde(skip)]
    ripe: Vec<u32>,
    #[serde(skip)]
    pub fresh: Vec<u16>,
    #[serde(skip)]
    pub gone: Vec<(u16, u16)>,
    #[serde(skip)]
    pub flashes: Vec<Flash>,
    #[serde(skip)]
    told_of: (usize, usize, usize),
    #[serde(skip)]
    last: u16,
    #[serde(skip)]
    tick: u32,
}

/// The body of a tribe's member: each tribe has a look of its own.
fn look(tribe: usize, small: bool, luck: &mut Luck) -> Genes {
    let mut g = Genes::first(luck);
    let p = |kind: Kind, along: f32, lean: f32, round: f32, times: u8, long: u8, size: f32| Part { kind, along, lean, round, times, long, size, taper: 0.86, sway: 0.12, lag: 0.5, ..Part::default() };
    let up = PI * 0.5;
    let trunk = |long: u8, size: f32, taper: f32, curl: f32| Part { long, size, taper, curl, sway: 0.1, lag: 0.6, times: 1, ..Part::default() };
    g.parts = match tribe {
        // Ears that flap, a curled tail with a lamp.
        0 => vec![trunk(4, 1.0, 0.9, 0.0), p(Kind::Fin, 0.0, 1.5, 0.9, 2, 2, 0.5), p(Kind::Flesh, 1.0, 0.9, up, 1, 4, 0.42), Part { on: 2, along: 1.0, lean: 0.2, ..p(Kind::Light, 1.0, 0.2, up, 1, 1, 0.45) }],
        // A crest along the back and a long neck.
        1 => vec![trunk(5, 0.95, 0.92, 0.0), p(Kind::Fin, 0.0, 1.5, up, 1, 3, 0.62), p(Kind::Fin, 0.5, 1.5, up, 1, 2, 0.6), p(Kind::Flesh, 1.0, 0.6, up, 1, 5, 0.5), p(Kind::Eye, 0.0, 1.0, 0.4, 2, 1, 0.42)],
        // Mostly mouth, and thorns.
        2 => vec![trunk(4, 1.2, 0.84, 0.0), p(Kind::Jaw, 0.0, 2.95, up, 1, 1, 0.95), p(Kind::Spike, 0.35, 1.6, 1.0, 2, 1, 0.5), p(Kind::Spike, 0.75, 1.7, up, 1, 1, 0.5), p(Kind::Tail, 1.0, 0.3, up, 1, 2, 0.6)],
        // A large head with four eyes, a lamp before it, a round belly.
        3 => vec![trunk(4, 1.15, 0.86, 0.0), p(Kind::Light, 0.0, 2.0, up, 1, 1, 0.5), p(Kind::Eye, 0.0, 1.4, 0.35, 2, 1, 0.45), p(Kind::Eye, 0.0, 1.2, 1.05, 2, 1, 0.36), p(Kind::Belly, 0.6, 1.6, -up, 1, 1, 0.9)],
        // Small, all ears and eyes.
        _ => vec![trunk(3, 0.85, 0.95, 0.0), p(Kind::Flesh, 0.0, 1.25, 1.15, 2, 5, 0.34), p(Kind::Eye, 0.0, 1.7, 0.35, 2, 1, 0.55), p(Kind::Bud, 1.0, 0.8, up, 1, 1, 0.45)],
    };
    (g.scale, g.rate) = (if small { 0.8 } else { 1.0 }, 5.0 + luck.part());
    (g.hue, g.other) = (TRIBE[tribe].hue.wrapping_add(luck.below(9) as u8), TRIBE[tribe].hue.wrapping_add(70 + luck.below(12) as u8));
    g.ways = [0.0; 5];
    g
}

/// How large a body is here, whatever it was in the water, and how high it is carried by its legs.
fn fit(c: &mut Creature, wide: f32) -> f32 {
    let reach = c.able.reach.max(0.5);
    c.big = reach.clamp(1.7, 3.0).min(3.0) / reach * wide;
    let low = c.cells.iter().filter(|p| p.at.z > -c.able.reach).map(|p| p.r - p.at.y).fold(0.3f32, f32::max) * c.big;
    low.min(2.4) * 0.75 + 0.55 + 0.22 * reach.min(3.0) * wide
}

/// Carries a body to where it is going, on the ground. The last is how much of its way it takes up in a step.
fn walk(c: &mut Creature, want: V, pace: f32, ride: f32, grip: f32, (most, grown): (f32, u8)) {
    let flat_ = v(want.x, 0.0, want.z).at_most_one();
    let vel = v(c.go.vel.x, 0.0, c.go.vel.z);
    c.go.vel = vel + (flat_ * pace - vel) * (1.0 - (-grip * DT).exp());
    let mut at = c.go.at + c.go.vel * DT;
    let out = at.x.hypot(at.z);
    if out > most {
        at = v(at.x * most / out, 0.0, at.z * most / out);
    }
    c.go.at = v(at.x, height_at(at.x, at.z, grown).max(-0.7) + ride, at.z);
    if flat_.len() > 0.12 {
        face(c, flat_, 9.0);
    }
    let fast = c.go.vel.len();
    c.go.phase = (c.go.phase + DT * (0.35 + fast * 0.16)).fract();
    c.go.drive = (fast / 9.0).clamp(0.12, 1.0);
}

fn face(c: &mut Creature, way: V, quick: f32) {
    // It holds its head up.
    let to = v(way.x, 0.0, way.z).unit();
    let was = v(c.go.turn.z.x, 0.0, c.go.turn.z.z).unit();
    let mut now = was + (to - was) * (1.0 - (-quick * DT).exp());
    if now.len() < 0.2 {
        now = v(to.z, 0.0, -to.x);
    }
    let now = now.unit();
    c.go.turn = Turn::to(v(now.x, 0.16, now.z));
}

impl Land {
    #[must_use]
    pub fn has(&self, who: i64) -> bool {
        self.walkers.contains_key(&who)
    }

    #[must_use]
    pub fn body(&self, id: u16) -> Option<&Creature> {
        self.walkers.values().map(|w| &w.body).find(|c| c.id == id && id > 0)
    }

    pub fn body_mut(&mut self, id: u16) -> Option<&mut Creature> {
        self.walkers.values_mut().map(|w| &mut w.body).find(|c| c.id == id && id > 0)
    }

    /// All who are seen here.
    pub fn all(&self) -> impl Iterator<Item = &Creature> {
        self.beasts.iter().map(|b| &b.body).chain(self.walkers.values().filter(|w| !w.hidden).map(|w| &w.body))
    }

    /// What the page is told of one besides where it is: 1 safe, 2 running, 4 hurt, 8 carries a fruit, 16 sings,
    /// 32 dances, 64 sleeps, 128 a chief; and 192 is a totem.
    #[must_use]
    pub fn marks(&self, c: &Creature) -> u8 {
        let sign = |show: Option<(Act, u32)>| show.map_or(0, |(act, _)| match act { Act::Sing => 16, Act::Dance => 32, _ => 0 });
        if let Some(b) = self.beasts.iter().find(|b| b.body.id == c.id) {
            let role = match b.role { Role::Chief => 128, Role::Totem => 192, _ => 0 };
            return role | sign(b.show) | (u8::from(b.run) * 2) | (u8::from(c.sore > 0) * 4) | (u8::from(b.errand == 2) * 8) | (u8::from(b.asleep) * 64);
        }
        self.walkers.get(&c.owner).map_or(0, |w| sign(w.show) | (u8::from(c.burn) * 2) | (u8::from(c.sore > 0) * 4) | (u8::from(w.carry) * 8))
    }

    fn id(&mut self) -> u16 {
        loop {
            self.last = (self.last + 1) % 500;
            let id = FIRST + self.last;
            if !self.beasts.iter().any(|b| b.body.id == id) {
                return id;
            }
        }
    }

    fn settle(&mut self, tribe: usize, role: Role, slot: usize, at: V, luck: &mut Luck) -> usize {
        let small = role == Role::Young;
        let mut body = Creature { id: self.id(), line: LINE + tribe as u32, genes: look(tribe, small, luck), go: Motion { at, turn: Turn::to(luck.way()), phase: luck.part(), ..Motion::default() }, ..Creature::default() };
        body.raised(40);
        body.nick = match role {
            Role::Chief => format!("Вождь {}", TRIBE[tribe].of),
            Role::Guard => "Страж".into(),
            Role::Young => "Малыш".into(),
            _ => crate::kin::nick(luck),
        };
        body.hp = 1.0;
        self.beasts.push(Beast { body, tribe, role, slot, goal: at, ..Beast::default() });
        self.beasts.len() - 1
    }

    /// The tribes, the fruit and the totems, when they are not there: a save does not keep them.
    fn people(&mut self) {
        // Of their own chance: a sea that is opened again goes on exactly as it would have.
        let luck = &mut Luck(u64::from(self.tick) + 77);
        if self.fruit.is_empty() {
            self.fruit = vec![None; SPOTS];
            self.ripe = vec![0; SPOTS];
        }
        if self.beasts.is_empty() {
            for (t, tribe) in TRIBE.iter().enumerate() {
                for n in 0..tribe.many {
                    let role = match n { 0 => Role::Chief, 1 => Role::Guard, 2 | 3 => Role::Young, _ => Role::Grown };
                    let at = nest(t) + v(luck.between(-5.0, 5.0), 0.0, luck.between(-5.0, 5.0));
                    self.settle(t, role, n, at, luck);
                }
            }
            self.raise(luck);
        }
    }

    /// Puts the totems up, by the pond.
    fn raise(&mut self, luck: &mut Luck) {
        self.beasts.retain(|b| b.role != Role::Totem);
        for (n, t) in self.totems.clone().into_iter().enumerate() {
            let a = n as f32 / TOTEMS as f32 * TAU;
            let at = stand(POND.x + a.sin() * 18.0, POND.z + a.cos() * 18.0, self.grown());
            let k = self.settle(0, Role::Totem, n, at, luck);
            let b = &mut self.beasts[k];
            (b.body.genes, b.body.owner, b.body.name, b.body.nick) = (t.genes, t.who, t.name, "Хранитель суши".into());
            b.body.line = LINE + 90;
            b.body.raised(t.cells.max(1));
            b.body.hp = 1.0;
            let ride = fit(&mut b.body, 0.9);
            b.body.go.at = at + v(0.0, ride + 2.4, 0.0);
            face(&mut b.body, v(a.sin(), 0.0, a.cos()), 99.0);
        }
    }

    pub(crate) fn flash(&mut self, what: What, at: V, a: u16, b: u16) {
        self.flashes.push(Flash { what, at, a, b });
    }

    /// Whoever walks ashore: at the edge of the beach, a little apart from the last.
    fn arrive(&mut self, who: i64, mut c: Creature, luck: &mut Luck) {
        let at = stand(luck.between(-6.0, 6.0), wide(self.grown()) - 8.0, self.grown());
        c.go = Motion { at, turn: Turn::to(v(0.0, 0.0, -1.0)), ..Motion::default() };
        (c.nitro, c.burn, c.slide, c.prey, c.foe, c.rev) = (1.0, false, 0.0, 0, 0, c.rev.wrapping_add(1));
        c.hp = c.able.life;
        self.flash(What::Birth, at, c.id, 0);
        let bond = self.bonds.entry(who).or_default();
        bond.rank = bond.rank.max(1);
        let follow = bond.follow.clone();
        self.walkers.insert(who, Walker { body: c, next: self.tick + 4 * SECOND, ..Walker::default() });
        for t in follow {
            self.join(who, usize::from(t).min(TRIBES - 1), at + v(luck.between(-3.0, 3.0), 0.0, 1.5), luck);
        }
    }

    /// One of a tribe goes with a player from now on.
    fn join(&mut self, who: i64, tribe: usize, at: V, luck: &mut Luck) {
        let slot = self.beasts.iter().filter(|b| b.role == Role::Follower && b.body.owner == who).count();
        if slot >= FOLLOW {
            return;
        }
        let k = self.settle(tribe, Role::Follower, slot, at, luck);
        let name = self.walkers.get(&who).map(|w| w.body.name.clone()).unwrap_or_default();
        let b = &mut self.beasts[k];
        (b.body.owner, b.body.name) = (who, name);
        let id = b.body.id;
        self.flash(What::Birth, at, id, 0);
    }

    /// Changes what a tribe feels, and pays for what is new.
    fn feel(&mut self, who: i64, tribe: usize, much: f32, players: &mut HashMap<i64, Player>) {
        let Some(bond) = self.bonds.get_mut(&who) else { return };
        let now = (bond.feel[tribe] + much).clamp(-100.0, 100.0);
        bond.feel[tribe] = now;
        if now >= bond.best[tribe] + 10.0 {
            bond.best[tribe] = now;
            if let Some(p) = players.get_mut(&who) {
                p.gems += 2;
            }
        }
        if bond.done[tribe] == 1 && now < 30.0 {
            bond.done[tribe] = 0;
            if let Some(p) = players.get_mut(&who) {
                p.note(format!("{} больше тебе не друзья", TRIBE[tribe].name));
            }
        }
    }

    /// Whether a tribe has just become a friend, and what comes of it.
    fn won(&mut self, who: i64, tribe: usize, by: u16, players: &mut HashMap<i64, Player>, luck: &mut Luck) {
        let Some(bond) = self.bonds.get_mut(&who) else { return };
        let (feel, room) = (bond.feel[tribe], bond.follow.len() < FOLLOW);
        let first = bond.done[tribe] != 1 && feel >= 80.0 && bond.row[tribe] >= 3;
        let second = bond.done[tribe] == 1 && feel >= 100.0 && bond.given[tribe] == 1;
        if first {
            let new = bond.best[tribe] < 900.0;
            (bond.done[tribe], bond.fear[tribe], bond.best[tribe]) = (1, 0.0, 1000.0);
            bond.organs[tribe] = true;
            bond.feel[tribe] = feel.max(88.0);
            for (other, k) in [(TRIBE[tribe].friend, 15.0), (TRIBE[tribe].foe, -15.0)] {
                if other != tribe {
                    bond.feel[other] = (bond.feel[other] + k).clamp(-100.0, 100.0);
                }
            }
            if let Some(p) = players.get_mut(&who) {
                p.gems += if new { 25 } else { 0 };
                p.note(format!("{} теперь твои друзья: {} для будущей горы! {} рады, {} злятся", TRIBE[tribe].name, crate::heights::ORGANS[tribe].to_lowercase(), TRIBE[TRIBE[tribe].friend].name, TRIBE[TRIBE[tribe].foe].name));
            }
        }
        let gives = first && self.bonds.get(&who).is_some_and(|b| b.given[tribe] == 0) || second;
        if gives && room {
            if let Some(bond) = self.bonds.get_mut(&who) {
                bond.given[tribe] += 1;
                bond.follow.push(tribe as u8);
            }
            let at = self.beasts.iter().find(|b| b.body.id == by).map_or_else(|| nest(tribe), |b| b.body.go.at);
            self.join(who, tribe, at, luck);
        }
        if first {
            self.deed(who, 10.0, players);
            let at = self.beasts.iter().filter(|b| b.tribe == tribe).map(|b| (b.body.go.at, b.body.id)).collect::<Vec<_>>();
            for (at, id) in at {
                self.flash(What::Joy, at, id, 1);
            }
        }
    }

    /// A tribe is so afraid that it leaves its nest.
    fn scare(&mut self, who: i64, tribe: usize, much: f32, players: &mut HashMap<i64, Player>) {
        let Some(bond) = self.bonds.get_mut(&who) else { return };
        bond.fear[tribe] = (bond.fear[tribe] + much).min(100.0);
        if bond.fear[tribe] < 100.0 || self.fled[tribe] > self.tick {
            return;
        }
        let new = bond.done[tribe] != 2 && bond.best[tribe] < 900.0;
        (bond.done[tribe], bond.row[tribe], bond.fear[tribe], bond.best[tribe]) = (2, 0, 40.0, 1000.0);
        bond.feel[tribe] = bond.feel[tribe].min(-50.0);
        for t in 0..TRIBES {
            if TRIBE[t].foe == tribe {
                bond.feel[t] = (bond.feel[t] + 15.0).min(100.0);
            }
        }
        self.fled[tribe] = self.tick + 240 * SECOND;
        for b in self.beasts.iter_mut().filter(|b| b.tribe == tribe && b.role != Role::Follower && b.role != Role::Totem) {
            (b.foe, b.errand, b.asleep, b.till) = (0, 0, false, 0);
        }
        if let Some(p) = players.get_mut(&who) {
            p.gems += if new { 25 } else { 0 };
            p.note(format!("{} боятся тебя и бросили гнездо!", TRIBE[tribe].name));
        }
    }

    /// Something done by a player: the nearest who can mind it does.
    pub fn act(&mut self, who: i64, act: Act, players: &mut HashMap<i64, Player>, luck: &mut Luck) {
        let tick = self.tick;
        let Some(w) = self.walkers.get_mut(&who).filter(|w| tick >= w.acted) else { return };
        if act == Act::Gift && !w.carry {
            if let Some(p) = players.get_mut(&who) {
                p.note("Сначала возьми плод: они лежат у кустов".into());
            }
            w.acted = tick + SECOND;
            return;
        }
        if matches!(act, Act::Spit | Act::Lull) {
            return self.organ(who, act, players, luck);
        }
        w.acted = tick + if act == Act::Bite { 5 } else { 9 };
        let (at, id, reach, talk) = (w.body.go.at, w.body.id, w.body.reach(), w.talk);
        if act == Act::Bite {
            return self.bite(who, players, luck);
        }
        w.show = Some((act, tick + 12));
        self.flash([What::Song, What::Dance, What::Gift, What::Roar][act as usize], at, id, 0);
        let rank = self.bonds.get(&who).map_or(0, |b| b.rank);
        let choir = self.beasts.iter().filter(|b| b.role == Role::Follower && b.body.owner == who).count();
        let hears = if rank >= 3 { NEAR + 5.0 } else { NEAR };
        for b in self.beasts.iter_mut().filter(|b| b.role == Role::Follower && b.body.owner == who && act != Act::Gift) {
            b.show = Some((act, tick + 12));
        }
        if act == Act::Roar && self.strike(who, at, hears, 0.7 + 0.25 * choir as f32) {
            return;
        }
        // Another player who has just done the same to one, or is now asked to.
        let other = self.walkers.iter().filter(|(k, o)| **k != who && !o.hidden && flat(o.body.go.at, at) < NEAR).min_by(|a, b| flat(a.1.body.go.at, at).total_cmp(&flat(b.1.body.go.at, at))).map(|(k, o)| (*k, o.body.id));
        if let Some((other, it)) = other {
            if talk.is_some_and(|t| t.id == it && t.act == act) {
                if let Some(w) = self.walkers.get_mut(&who) {
                    w.talk = None;
                }
                return self.befriend(who, other, players);
            }
            if talk.is_none() && let Some(o) = self.walkers.get_mut(&other).filter(|o| o.talk.is_none()) {
                o.talk = Some(Talk { id, act, from: tick });
            }
        }
        let choir = 1.0 + 0.2 * choir as f32;
        if let Some(t) = talk
            && let Some(n) = self.beasts.iter().position(|b| b.body.id == t.id)
        {
            let (tribe, to) = (self.beasts[n].tribe, self.beasts[n].body.go.at);
            let right = t.act == act;
            // What it does by itself brings a friend too, but three times as slowly.
            let by_hand = if players.get(&who).is_some_and(|p| p.steered > 0 && tick.saturating_sub(p.steered) < HANDS_OFF) || self.walkers.get(&who).is_some_and(|w| tick < w.pressed) { 1.0 } else { 0.3 };
            if let Some(w) = self.walkers.get_mut(&who) {
                (w.talk, w.next) = (None, tick + if right { 10 } else { 18 });
                if act == Act::Gift {
                    w.carry = false;
                }
            }
            let row = self.bonds.get_mut(&who).map_or(0, |b| {
                b.row[tribe] = if right { b.row[tribe].saturating_add(1) } else { 0 };
                b.row[tribe]
            });
            let b = &mut self.beasts[n];
            (b.till, b.show) = (tick + 14, right.then_some((act, tick + 14)));
            b.bored = tick + if right { 14 * SECOND } else { 4 * SECOND };
            let much = if right { (5.5 + f32::from(row.min(3))) * TRIBE[tribe].likes[act as usize].max(0.7) * choir * by_hand } else { -8.0 * by_hand };
            let id = b.body.id;
            self.flash(if right { What::Joy } else { What::Anger }, to, id, u16::from(row));
            self.feel(who, tribe, much, players);
            self.won(who, tribe, id, players, luck);
            return self.rank(who, players, luck);
        }
        // Not asked for: whoever is near minds it by its temper.
        let mut heard: [Option<usize>; TRIBES] = [None; TRIBES];
        for (n, b) in self.beasts.iter().enumerate().filter(|(_, b)| !matches!(b.role, Role::Follower | Role::Totem) && b.away <= tick && flat(b.body.go.at, at) < hears + reach) {
            if heard[b.tribe].is_none_or(|was| flat(self.beasts[was].body.go.at, at) > flat(b.body.go.at, at)) {
                heard[b.tribe] = Some(n);
            }
        }
        for (tribe, n) in heard.into_iter().enumerate().filter_map(|(t, n)| Some((t, n?))) {
            let likes = TRIBE[tribe].likes[act as usize];
            let (to, id) = (self.beasts[n].body.go.at, self.beasts[n].body.id);
            self.beasts[n].asleep = false;
            let much = match act {
                Act::Gift => 12.0 * likes,
                Act::Roar if tribe != ANGRY => -7.0,
                _ if self.beasts[n].bored > tick => 0.0,
                _ => 1.5 * likes,
            };
            if act == Act::Roar {
                self.scare(who, tribe, if tribe == TIMID { 13.0 } else if tribe == ANGRY { 0.0 } else { 6.0 } * choir, players);
                if tribe == TIMID {
                    for b in self.beasts.iter_mut().filter(|b| b.tribe == tribe && b.role != Role::Follower && flat(b.body.go.at, at) < hears) {
                        let off = b.body.go.at - at;
                        (b.goal, b.till, b.run) = (b.body.go.at + v(off.x, 0.0, off.z).unit() * 16.0, tick + 4 * SECOND, true);
                    }
                }
            } else {
                self.beasts[n].bored = tick + 3 * SECOND;
            }
            if act == Act::Gift {
                if let Some(w) = self.walkers.get_mut(&who) {
                    w.carry = false;
                }
                if let Some(b) = self.bonds.get_mut(&who) {
                    b.row[tribe] = b.row[tribe].saturating_add(1);
                }
            }
            if much.abs() > 0.1 {
                self.flash(if much > 0.0 { What::Joy } else { What::Anger }, to, id, 0);
                self.feel(who, tribe, much, players);
                self.won(who, tribe, id, players, luck);
            }
            if act == Act::Gift {
                break;
            }
        }
        self.rank(who, players, luck);
    }

    fn befriend(&mut self, who: i64, other: i64, players: &mut HashMap<i64, Player>) {
        for (a, b) in [(who, other), (other, who)] {
            let name = players.get(&b).map(|p| p.name.clone()).unwrap_or_default();
            let new = self.bonds.get_mut(&a).is_some_and(|bond| {
                let new = !bond.friends.contains(&b) && bond.friends.len() < 50;
                if new {
                    bond.friends.push(b);
                }
                new
            });
            if let Some(p) = players.get_mut(&a) {
                p.gems += if new { 10 } else { 0 };
                p.note(if new { format!("Вы с {name} теперь друзья!") } else { format!("{name} отвечает тебе") });
            }
            if let Some((at, id)) = self.walkers.get(&a).map(|w| (w.body.go.at, w.body.id)) {
                self.flash(What::Joy, at, id, 1);
            }
        }
    }

    fn bite(&mut self, who: i64, players: &mut HashMap<i64, Player>, luck: &mut Luck) {
        let Some(w) = self.walkers.get(&who) else { return };
        let (at, front, reach, id, bite) = (w.body.go.at, w.body.go.turn.z, w.body.reach(), w.body.id, w.body.able.bite);
        if bite <= 0.0 {
            return;
        }
        if self.strike(who, at + v(front.x, 0.0, front.z) * 2.0, reach + 3.0, 0.9 + bite.min(6.0) * 0.12) {
            return self.flash(What::Bite, at + v(front.x, 0.0, front.z) * 3.0, id, 0);
        }
        let Some(n) = (0..self.beasts.len()).filter(|n| {
            let b = &self.beasts[*n];
            let to = b.body.go.at - at;
            !matches!(b.role, Role::Totem) && !(b.role == Role::Follower && b.body.owner == who) && b.away <= self.tick && flat(b.body.go.at, at) < reach + b.body.reach() + 1.6 && (to.x * front.x + to.z * front.z > -1.0)
        }).min_by(|a, b| flat(self.beasts[*a].body.go.at, at).total_cmp(&flat(self.beasts[*b].body.go.at, at))) else {
            return self.flash(What::Bite, at, id, 0);
        };
        let hard = (0.16 + bite.min(6.0) * 0.03) * if self.bonds.get(&who).is_some_and(|b| b.beaten() >= 3) { 1.6 } else { 1.0 };
        if let Some(w) = self.walkers.get_mut(&who) {
            w.foe = self.beasts[n].body.id;
            w.talk = None;
            w.next = self.tick + 5 * SECOND;
        }
        self.hit(n, who, id, hard, players);
        self.rank(who, players, luck);
    }

    /// A member is bitten by a player or one who walks with them.
    fn hit(&mut self, n: usize, who: i64, by: u16, hard: f32, players: &mut HashMap<i64, Player>) {
        let tick = self.tick;
        let b = &mut self.beasts[n];
        let (tribe, at, id, chief) = (b.tribe, b.body.go.at, b.body.id, b.role == Role::Chief);
        b.body.hp -= hard / match b.role { Role::Chief => 2.2, Role::Young => 0.6, _ => 1.0 };
        b.body.sore = 6;
        b.asleep = false;
        let down = b.body.hp <= 0.0;
        self.flash(What::Bite, at, by, id);
        if self.beasts[n].role == Role::Follower {
            // One who walks with somebody else is not driven off from them.
            self.beasts[n].body.hp = self.beasts[n].body.hp.max(0.1);
            return;
        }
        for o in self.beasts.iter_mut().filter(|o| o.tribe == tribe && !matches!(o.role, Role::Follower | Role::Totem) && flat(o.body.go.at, at) < 16.0) {
            o.asleep = false;
            if tribe == TIMID || o.role == Role::Young {
                let off = o.body.go.at - at;
                (o.goal, o.till, o.run) = (o.body.go.at + v(off.x, 0.0, off.z).unit() * 14.0, tick + 4 * SECOND, true);
            } else if o.away <= tick {
                (o.foe, o.angry) = (by, tick + 12 * SECOND);
            }
        }
        self.feel(who, tribe, -4.0, players);
        if let Some(b) = self.bonds.get_mut(&who) {
            b.row[tribe] = 0;
        }
        if down {
            let b = &mut self.beasts[n];
            (b.away, b.foe, b.till, b.body.hp) = (tick + 75 * SECOND, 0, 0, 0.3);
            self.flash(What::Beaten, at, id, by);
            self.scare(who, tribe, if chief { 36.0 } else { 19.0 }, players);
        }
    }

    /// Where on the way of the land a player stands: it is never taken back, and each step is paid for once.
    fn rank(&mut self, who: i64, players: &mut HashMap<i64, Player>, luck: &mut Luck) {
        let Some(b) = self.bonds.get_mut(&who) else { return };
        let best = b.feel.iter().copied().fold(-100.0, f32::max);
        let all = b.tame() + b.beaten();
        let is = if all >= TRIBES { 7 } else if b.tame() >= 3 || b.beaten() >= 3 { 6 } else if b.follow.len() >= FOLLOW { 5 } else if !b.follow.is_empty() || all > 0 { 4 } else if best >= 50.0 { 3 } else if best >= 20.0 { 2 } else { 1 };
        if is <= b.rank {
            return;
        }
        let terror = b.beaten() > b.tame();
        let was = b.rank;
        b.rank = is;
        if is >= 6 && was < 6 {
            for t in 0..TRIBES {
                if b.done[t] == 0 {
                    b.feel[t] = (b.feel[t] + 20.0).min(100.0);
                }
            }
        }
        let Some(p) = players.get_mut(&who) else { return };
        p.gems += (was + 1..=is).map(|r| u32::from(r) * 8).sum::<u32>();
        if is == 7 {
            let name = p.name.clone();
            if let Some(w) = self.walkers.get(&who) {
                self.totems.retain(|t| t.who != who);
                self.totems.push(Totem { who, name, genes: w.body.genes.clone(), cells: w.body.cells.len() });
                if self.totems.len() > TOTEMS {
                    self.totems.remove(0);
                }
            }
            self.raise(luck);
        } else if is == 6 && terror {
            p.note("Гроза суши: кусаешь вдвое больнее".into());
        }
    }

    /// The name of a rank as this player has it.
    fn title(b: &Bond) -> &'static str {
        if b.rank == 6 && b.beaten() > b.tame() { "Гроза" } else { RANKS[usize::from(b.rank.min(7))].0 }
    }

    /// Everything here, an eighth of a second on. Whoever is to go back into the water is returned.
    fn step(&mut self, tick: u32, players: &mut HashMap<i64, Player>, luck: &mut Luck) -> Vec<Creature> {
        self.tick = tick;
        let (fresh, gone, flashes) = self.told_of;
        self.fresh.drain(..fresh.min(self.fresh.len()));
        self.gone.drain(..gone.min(self.gone.len()));
        self.flashes.drain(..flashes.min(self.flashes.len()));
        // Nobody here is thought of while nobody looks and nobody walks.
        let awake = self.walkers.keys().any(|who| players.get(who).is_some_and(|p| p.open > 0 || tick.saturating_sub(p.seen) < AWAY));
        self.people();
        self.beasts.retain(|b| b.leaves == 0 || b.leaves > tick);
        let lost: Vec<i64> = self.walkers.iter().filter(|(who, w)| players.get(who).is_none_or(|p| p.creature != w.body.id)).map(|(who, _)| *who).collect();
        let mut back: Vec<Creature> = Vec::new();
        for who in lost {
            let known = players.contains_key(&who);
            if let Some(c) = self.leave(who).filter(|_| known) {
                back.push(c);
            }
            if !known {
                self.bonds.remove(&who);
            }
        }
        if awake {
            self.ripen(luck);
            let led: Vec<i64> = self.walkers.keys().copied().collect();
            for who in led {
                self.lead(who, players, luck);
            }
            self.live(players, luck);
            self.befall(players, luck);
        }
        self.told_of = (self.fresh.len(), self.gone.len(), self.flashes.len());
        back
    }

    /// Takes a player's creature off the land, with all who walk with it.
    fn leave(&mut self, who: i64) -> Option<Creature> {
        self.beasts.retain(|b| b.role != Role::Follower || b.body.owner != who);
        self.walkers.remove(&who).map(|w| w.body)
    }

    fn ripen(&mut self, luck: &mut Luck) {
        let n = self.tick as usize % self.fruit.len();
        for n in if self.tick < 2 || self.fruit.iter().all(Option::is_none) { 0..self.fruit.len() } else { n..n + 1 } {
            if self.fruit[n].is_none() && self.tick >= self.ripe[n].max(self.barren) && n / 3 < BUSHES + 3 * usize::from(self.grown()) {
                let (b, a) = (bush(n / 3), (n % 3) as f32 * 2.1 + luck.part());
                let at = stand(b.x + a.sin() * 2.3, b.z + a.cos() * 2.3, self.grown()) + v(0.0, 0.45, 0.0);
                self.fruit[n] = Some(Crumb { at, worth: 9.0 });
                self.fresh.push(n as u16);
            }
        }
    }

    fn pick(&mut self, n: usize, by: u16) {
        self.fruit[n] = None;
        self.ripe[n] = self.tick + 35 * SECOND;
        self.gone.push((n as u16, by));
    }

    fn fruit_near(&self, at: V, far: f32) -> Option<usize> {
        self.fruit.iter().enumerate().filter_map(|(n, f)| Some((n, flat(f.as_ref()?.at, at)))).filter(|(_, d)| *d < far).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(n, _)| n)
    }

    /// How fast a player's creature walks; running is twice that.
    fn pace(&self, who: i64) -> f32 {
        let Some(w) = self.walkers.get(&who) else { return 6.0 };
        let rank = self.bonds.get(&who).map_or(0, |b| b.rank);
        (5.6 + (w.body.able.speed * 0.15).min(1.6) + w.body.reach() * 0.25) * can(&w.body).quick() * if rank >= 2 { 1.12 } else { 1.0 } * if w.lift > 1.0 { 1.15 } else if self.flood(self.tick) > w.body.go.at.y { 0.6 } else { 1.0 }
    }

    /// A step of one player's creature.
    fn lead(&mut self, who: i64, players: &mut HashMap<i64, Player>, luck: &mut Luck) {
        let tick = self.tick;
        let Some((steer, steered, on)) = players.get(&who).map(|p| (p.steer, p.steered, p.open > 0 || tick.saturating_sub(p.seen) < AWAY)) else { return };
        let pace = self.pace(who);
        let alone = steered == 0 || tick.saturating_sub(steered) >= HANDS_OFF;
        let (want, grown) = (if on && alone { self.alone(who, luck) } else { steer }, self.grown());
        let Some(w) = self.walkers.get_mut(&who) else { return };
        // Whoever is long gone is not seen, but stays where they are.
        w.hidden = !on;
        if !on {
            return;
        }
        let Can { wings, .. } = can(&w.body);
        let wings = wings || w.wings > tick;
        // Held on, wings beat; let go, they glide.
        let beats = wings && w.body.burn && tick.saturating_sub(w.burnt) > 2;
        let edge = (wide(grown) + (w.lift * 4.0).min(16.0), grown);
        let c = &mut w.body;
        let ride = fit(c, 1.0);
        if c.burn {
            c.nitro -= BURNS * if beats { 0.5 } else { 1.0 } * DT;
            c.burn = c.nitro > 0.0;
        } else {
            c.nitro += FILLS * 1.5 * DT;
        }
        let grip = if c.burn || c.slide > 0.0 { SLIDES } else { HELM_EASE };
        let (fast, way) = (c.go.vel.len(), v(want.x, 0.0, want.z).unit());
        if !alone && (c.burn || c.slide > 0.0) && want.len() > 0.3 && fast > 7.0 && c.go.vel.unit().dot(way) < ASIDE {
            (c.slide, c.nitro) = ((c.slide + DT).min(1.6), c.nitro + 0.6 * DT);
        } else {
            if c.slide >= 0.5 {
                c.go.vel = c.go.vel + way * (pace * 0.5 * c.slide);
            }
            c.slide = 0.0;
        }
        c.nitro = c.nitro.clamp(0.0, 1.0);
        walk(c, want, pace * if c.burn { 2.0 } else { 1.0 }, ride, grip, edge);
        c.sore = c.sore.saturating_sub(1);
        c.hp = (c.hp + c.able.life * 0.02 * DT).min(c.able.life);
        if beats {
            w.fall = (w.fall + 30.0 * DT).min(4.5);
        }
        if w.lift > 0.0 || w.fall > 0.0 {
            w.lift = (w.lift + w.fall * DT).min(9.0);
            if !beats {
                w.fall = (w.fall - 20.0 * DT).max(if wings { -2.2 } else { -40.0 });
            }
            if w.lift <= 0.0 {
                (w.lift, w.fall) = (0.0, 0.0);
            }
            w.body.go.at.y += w.lift;
        }
        if w.show.is_some_and(|(_, till)| till <= tick) {
            w.show = None;
        }
        let (at, id, reach, hungry, carry) = (w.body.go.at, w.body.id, w.body.reach(), w.body.hp < w.body.able.life * 0.7, w.carry);
        if let Some(n) = self.fruit_near(at, reach * 0.6 + 1.6).filter(|_| !carry || hungry) {
            self.pick(n, id);
            if let Some(w) = self.walkers.get_mut(&who) {
                if hungry {
                    w.body.hp = (w.body.hp + w.body.able.life * 0.35).min(w.body.able.life);
                } else {
                    w.carry = true;
                }
            }
        }
        self.meet(who, luck);
    }

    /// Lets a member who is near and idle ask something of a player, and forget it when it is not answered.
    fn meet(&mut self, who: i64, luck: &mut Luck) {
        let tick = self.tick;
        let Some(w) = self.walkers.get_mut(&who) else { return };
        let at = w.body.go.at;
        if let Some(t) = w.talk {
            let far = self.beasts.iter().map(|b| &b.body).chain(self.walkers.values().map(|w| &w.body)).find(|c| c.id == t.id).is_none_or(|c| flat(c.go.at, at) > NEAR + 8.0);
            let Some(w) = self.walkers.get_mut(&who) else { return };
            if far || tick - t.from > WAITS {
                (w.talk, w.next) = (None, tick + 2 * SECOND);
                if let Some(b) = self.beasts.iter_mut().find(|b| b.body.id == t.id) {
                    b.bored = tick + 3 * SECOND;
                }
            }
            return;
        }
        if tick < w.next {
            return;
        }
        let Some(bond) = self.bonds.get(&who) else { return };
        let carry = w.carry;
        let fled = self.fled;
        let near = self.beasts.iter_mut().filter(|b| !matches!(b.role, Role::Follower | Role::Totem) && b.away <= tick && fled[b.tribe] <= tick && b.bored <= tick && !b.asleep && b.foe == 0 && !b.run && bond.feel[b.tribe] > -45.0 && flat(b.body.go.at, at) < NEAR).min_by(|a, b| flat(a.body.go.at, at).total_cmp(&flat(b.body.go.at, at)));
        let Some(b) = near else { return };
        let likes = TRIBE[b.tribe].likes;
        let act = if carry && luck.part() < likes[2] * 0.3 { Act::Gift } else {
            let mut left = luck.part() * (likes[0] + likes[1] + likes[3]);
            [Act::Sing, Act::Dance, Act::Roar].into_iter().find(|a| {
                left -= likes[*a as usize];
                left <= 0.0
            }).unwrap_or(Act::Sing)
        };
        (b.till, b.goal, b.errand) = (tick + WAITS, b.body.go.at, 0);
        b.show = Some((act, tick + WAITS / 2));
        let (id, to) = (b.body.id, b.body.go.at);
        w.talk = Some(Talk { id, act, from: tick });
        self.flash([What::Song, What::Dance, What::Gift, What::Roar][act as usize], to, id, 1);
    }

    /// What a creature nobody leads wants: to go visiting, to answer, more or less well, and to bring a fruit.
    fn alone(&mut self, who: i64, luck: &mut Luck) -> V {
        let Some((w, bond)) = self.walkers.get(&who).zip(self.bonds.get(&who)) else { return V::default() };
        let at = w.body.go.at;
        let dark = night(self.tick);
        // It makes a friend rather than another: the tribe that likes it best and is none yet.
        let tribe = (0..TRIBES).filter(|t| bond.done[*t] == 0 && self.fled[*t] <= self.tick && (*t != ANGRY || bond.feel[*t] >= 0.0)).max_by(|a, b| (bond.feel[*a] - flat(nest(*a), at) * 0.3).total_cmp(&(bond.feel[*b] - flat(nest(*b), at) * 0.3))).unwrap_or(0);
        let to = self.beasts.iter().filter(|b| b.tribe == tribe && !matches!(b.role, Role::Follower | Role::Totem) && b.bored <= self.tick && !b.asleep).map(|b| b.body.go.at).min_by(|a, b| flat(*a, at).total_cmp(&flat(*b, at))).filter(|to| flat(*to, at) < 40.0).unwrap_or_else(|| nest(tribe));
        let off = to - at;
        let gap = flat(to, at);
        let way = v(off.x, 0.0, off.z).unit();
        if dark && gap < 20.0 {
            return V::default();
        }
        let _ = luck;
        if gap > 6.0 { way * 0.75 } else { V::default() }
    }

    /// The small things a creature does by itself; asked once a step for each nobody leads.
    fn answers(&mut self, players: &mut HashMap<i64, Player>, luck: &mut Luck) {
        let tick = self.tick;
        let free: Vec<(i64, Option<Talk>)> = self.walkers.iter().filter(|(who, w)| !w.hidden && players.get(who).is_some_and(|p| p.steered == 0 || tick.saturating_sub(p.steered) >= HANDS_OFF)).map(|(who, w)| (*who, w.talk)).collect();
        for (who, talk) in free {
            if let Some(t) = talk.filter(|t| tick - t.from == 9) {
                let act = if luck.part() < 0.6 { t.act } else { [Act::Sing, Act::Dance][luck.below(2)] };
                self.act(who, act, players, luck);
            }
        }
    }

    /// All who live here, a step on.
    fn live(&mut self, players: &mut HashMap<i64, Player>, luck: &mut Luck) {
        self.answers(players, luck);
        let tick = self.tick;
        let dark = night(tick);
        let led: Vec<(i64, u16, V, f32, u16, V)> = self.walkers.iter().filter(|(_, w)| !w.hidden).map(|(who, w)| (*who, w.body.id, w.body.go.at, w.body.reach(), w.foe, w.body.go.turn.z)).collect();
        let at_of: Vec<(u16, V, f32, usize, Role, bool)> = self.beasts.iter().map(|b| (b.body.id, b.body.go.at, b.body.reach(), b.tribe, b.role, b.away <= tick)).collect();
        let mut hurts: Vec<(i64, u16, usize, V)> = Vec::new();
        let mut hits: Vec<(usize, i64, u16)> = Vec::new();
        let mut says: Vec<(What, V, u16, u16)> = Vec::new();
        let mut picks: Vec<(usize, u16)> = Vec::new();
        let mut attackers: HashMap<u16, usize> = HashMap::new();
        let grown = self.grown();
        for n in 0..self.beasts.len() {
            let talking = self.walkers.values().find_map(|w| w.talk.filter(|t| t.id == self.beasts[n].body.id).map(|_| w.body.go.at));
            let thinks = (tick as usize + n).is_multiple_of(4);
            let fruit = if thinks && self.beasts[n].errand == 1 { self.fruit_near(self.beasts[n].body.go.at, 3.0) } else { None };
            let fled = self.fled[self.beasts[n].tribe] > tick;
            let b = &mut self.beasts[n];
            if b.role == Role::Totem {
                continue;
            }
            let ride = fit(&mut b.body, if b.role == Role::Young { 0.62 } else if b.role == Role::Chief { 1.3 } else { 0.9 });
            let (at, home) = (b.body.go.at, nest(b.tribe));
            let mut pace = 4.2;
            b.body.sore = b.body.sore.saturating_sub(1);
            b.body.hp = (b.body.hp + 0.02 * DT).min(1.0);
            if b.show.is_some_and(|(_, till)| till <= tick) {
                b.show = None;
            }
            if b.role == Role::Follower {
                let Some((_, _, to, reach, foe, front)) = led.iter().find(|l| l.0 == b.body.owner).copied() else { continue };
                let prey = at_of.iter().find(|o| o.0 == foe && foe > 0 && o.5 && flat(o.1, to) < 16.0);
                if let Some(prey) = prey {
                    b.goal = prey.1;
                    if flat(prey.1, at) < prey.2 + b.body.reach() + 1.2 && (tick as usize + n * 3).is_multiple_of(9) && let Some(k) = at_of.iter().position(|o| o.0 == foe) {
                        hits.push((k, b.body.owner, b.body.id));
                    }
                } else {
                    // Beside and before it, where its player sees them.
                    let side = [-1.0, 1.0, 0.45][b.slot % 3] * (reach + 2.8 + 3.0 * (b.slot / 3) as f32);
                    let back = if b.slot == 2 { -reach - 4.5 } else { -0.6 };
                    b.goal = to + v(front.z * side - front.x * back, 0.0, -front.x * side - front.z * back);
                }
                let gap = flat(b.goal, at);
                if flat(to, at) > 45.0 {
                    b.body.go.at = to + v(1.0, 0.0, 1.0);
                }
                pace = 5.0 + gap * 1.2;
            } else if b.away > tick || fled {
                // Driven off: at the edge of the beach, on the far side of its nest.
                let k = (wide(grown) - 8.0) / 46.0;
                b.goal = v(home.x * k + ((n * 7) % 9) as f32 - 4.0, 0.0, home.z * k + ((n * 5) % 9) as f32 - 4.0);
                (b.run, b.asleep, b.errand) = (flat(b.goal, at) > 3.0, false, 0);
                pace = 9.5;
            } else if let Some(to) = talking {
                b.goal = at;
                face(&mut b.body, to - at, 8.0);
            } else {
                if b.foe > 0 {
                    // After whoever bit one of them.
                    let foe = led.iter().find(|l| l.1 == b.foe).copied();
                    let many = attackers.entry(b.foe).or_default();
                    match foe {
                        Some(l) if b.angry > tick && flat(l.2, home) < 40.0 && *many < 3 => {
                            *many += 1;
                            b.goal = l.2;
                            pace = 7.0;
                            b.run = true;
                            if flat(l.2, at) < l.3 + b.body.reach() + 1.0 {
                                b.goal = at;
                                face(&mut b.body, l.2 - at, 9.0);
                                if (tick as usize + n * 5).is_multiple_of(13) {
                                    hurts.push((l.0, b.body.id, b.tribe, at));
                                }
                            }
                        }
                        _ => (b.foe, b.run) = (0, false),
                    }
                }
                if b.foe == 0 && thinks {
                    let feel = |who: i64| self.bonds.get(&who).map_or(0.0, |f| f.feel[b.tribe]);
                    let near = led.iter().filter(|l| flat(l.2, at) < 15.0).min_by(|x, y| flat(x.2, at).total_cmp(&flat(y.2, at))).copied();
                    if let Some(l) = near.filter(|l| b.tribe != TIMID && b.role != Role::Young && feel(l.0) <= if b.tribe == ANGRY { -20.0 } else { -60.0 }) {
                        (b.foe, b.angry, b.asleep) = (l.1, tick + 8 * SECOND, false);
                    } else if let Some(l) = near.filter(|l| b.tribe == TIMID && feel(l.0) < 10.0 && flat(l.2, at) < 4.5 && !b.asleep && b.till < tick) {
                        let off = at - l.2;
                        (b.goal, b.till, b.run) = (at + v(off.x, 0.0, off.z).unit() * 6.0, tick + 12, true);
                    } else if b.till <= tick {
                        b.run = false;
                        if b.errand == 1 && flat(b.goal, at) < 3.0 {
                            if let Some(f) = fruit {
                                picks.push((f, b.body.id));
                                b.errand = 2;
                            } else {
                                b.errand = 0;
                            }
                        }
                        let young = at_of.iter().find(|o| o.3 == b.tribe && o.4 == Role::Young).map(|o| o.1);
                        if b.errand == 2 {
                            if let Some(young) = young {
                                b.goal = young;
                                if flat(young, at) < 3.5 {
                                    b.errand = 0;
                                    b.till = tick + 2 * SECOND;
                                    says.push((What::Joy, young, b.body.id, 0));
                                }
                            }
                        } else if b.errand == 3 && flat(b.goal, at) < 5.0 {
                            // Come to the neighbours: a song for friends, a growl for the others.
                            let friends = b.slot.is_multiple_of(2);
                            b.show = Some((if friends { Act::Sing } else { Act::Roar }, tick + 16));
                            says.push((if friends { What::Song } else { What::Roar }, at, b.body.id, 2));
                            if let Some(o) = at_of.iter().find(|o| o.3 != b.tribe && o.4 != Role::Totem && flat(o.1, at) < 14.0) {
                                says.push((if friends { What::Song } else { What::Roar }, o.1, o.0, 2));
                            }
                            (b.errand, b.till) = (0, tick + 4 * SECOND);
                        } else if dark && b.role != Role::Guard {
                            // They sleep about the nest, each in its own place.
                            let a = b.slot as f32 * 0.9;
                            b.goal = home + v(a.sin() * 3.4, 0.0, a.cos() * 3.4);
                            b.asleep = flat(b.goal, at) < 1.6;
                            b.errand = 0;
                        } else if b.errand != 1 || flat(b.goal, at) < 1.0 {
                            b.asleep = false;
                            let a = luck.between(0.0, TAU);
                            let chance = luck.part();
                            match b.role {
                                Role::Guard => {
                                    let a = (tick / (5 * SECOND)) as f32 * 0.7;
                                    b.goal = home + v(a.sin() * 9.0, 0.0, a.cos() * 9.0);
                                    b.till = tick + 3 * SECOND;
                                }
                                Role::Chief => {
                                    b.goal = home + v(a.sin(), 0.0, a.cos()) * luck.between(2.0, 13.0);
                                    b.till = tick + (5 + luck.below(6) as u32) * SECOND;
                                    if chance < 0.35 {
                                        // The whole tribe takes it up.
                                        b.show = Some((Act::Dance, tick + 3 * SECOND));
                                        says.push((What::Song, at, b.body.id, 2));
                                    }
                                }
                                _ if chance < 0.14 && b.role == Role::Grown => {
                                    let k = (0..BUSHES).min_by(|x, y| flat(bush(*x), at).total_cmp(&flat(bush(*y), at))).unwrap_or(0);
                                    let a = luck.between(0.0, TAU);
                                    (b.goal, b.errand, b.till) = (bush(k) + v(a.sin() * 2.3, 0.0, a.cos() * 2.3), 1, tick + SECOND);
                                }
                                _ if chance < 0.18 && b.role == Role::Grown => {
                                    let to = if b.slot.is_multiple_of(2) { TRIBE[b.tribe].friend } else { TRIBE[b.tribe].foe };
                                    let gate = nest(to) + (home - nest(to)).unit() * 11.0;
                                    (b.goal, b.errand, b.till) = (gate, 3, tick + SECOND);
                                }
                                _ => {
                                    // After the chief, or about where it is.
                                    let about = at_of.iter().find(|o| o.3 == b.tribe && o.4 == Role::Chief && o.5).map_or(home, |o| o.1);
                                    b.goal = about + v(a.sin(), 0.0, a.cos()) * luck.between(3.5, 9.0);
                                    b.till = tick + (3 + luck.below(7) as u32) * SECOND;
                                }
                            }
                        }
                    }
                }
                if b.run && b.foe == 0 {
                    pace = 8.0;
                }
                if b.errand == 3 {
                    pace = 5.5;
                }
            }
            let to = b.goal - b.body.go.at;
            let gap = to.x.hypot(to.z);
            let mut want = if gap > 0.8 { v(to.x, 0.0, to.z).unit() * (gap * 0.5).min(1.0) } else { V::default() };
            if b.asleep || talking.is_some() && b.role != Role::Follower {
                want = V::default();
            }
            // They do not stand in each other.
            for o in at_of.iter().filter(|o| o.0 != b.body.id && (o.1.x - at.x).abs() < 5.0 && (o.1.z - at.z).abs() < 5.0) {
                let (gap, room) = (flat(o.1, at), (o.2 + b.body.reach()) * 0.62);
                if gap < room && gap > 0.01 && want.len() + f32::from(u8::from(b.asleep)) > 0.05 {
                    want = want + v(at.x - o.1.x, 0.0, at.z - o.1.z).unit() * (1.0 - gap / room);
                }
            }
            if b.sick > tick {
                pace *= 0.45;
                if (tick + n as u32).is_multiple_of(4) {
                    b.body.hp = (b.body.hp - 0.025).max(0.05);
                }
            }
            walk(&mut b.body, want, pace, if b.asleep { ride * 0.55 } else { ride }, 4.0, (wide(grown), grown));
        }
        for (what, at, a, b) in says {
            self.flash(what, at, a, b);
        }
        for (n, by) in picks {
            if self.fruit[n].is_some() {
                self.pick(n, by);
            }
        }
        for (n, who, by) in hits {
            self.hit(n, who, by, 0.12, players);
            self.rank(who, players, luck);
        }
        for (who, by, _, _) in hurts {
            self.hurt(who, by, players);
        }
    }

    /// What a tribe feels changes, with all that comes of it.
    pub(crate) fn pleased(&mut self, who: i64, tribe: usize, much: f32, players: &mut HashMap<i64, Player>, luck: &mut Luck) {
        if let Some(b) = self.bonds.get_mut(&who).filter(|_| much > 0.0) {
            b.row[tribe] = b.row[tribe].saturating_add(1);
        }
        self.feel(who, tribe, much, players);
        self.won(who, tribe, 0, players, luck);
        self.rank(who, players, luck);
    }

    pub(crate) const fn now(&self) -> u32 {
        self.tick
    }

    /// Nothing is left on the bushes, and nothing grows on them until then.
    pub(crate) fn bare(&mut self, till: u32) {
        self.barren = till;
        (0..self.fruit.len()).filter(|n| self.fruit[*n].is_some()).collect::<Vec<_>>().into_iter().for_each(|n| self.pick(n, 0));
    }

    /// After a rain every bush bears at once.
    pub(crate) fn pour(&mut self) {
        self.barren = 0;
        self.ripe.fill(0);
        let grown = self.grown();
        for n in 0..(BUSHES + 3 * usize::from(grown)) * 3 {
            if self.fruit[n].is_none() {
                let (b, a) = (bush(n / 3), (n % 3) as f32 * 2.1);
                self.fruit[n] = Some(Crumb { at: stand(b.x + a.sin() * 2.3, b.z + a.cos() * 2.3, grown) + v(0.0, 0.45, 0.0), worth: 9.0 });
                self.fresh.push(n as u16);
            }
        }
    }

    pub(crate) fn flee(&mut self, tribe: usize, till: u32) {
        self.fled[tribe] = till;
        for b in self.beasts.iter_mut().filter(|b| b.tribe == tribe && b.role != Role::Follower && b.role != Role::Totem) {
            (b.foe, b.errand, b.asleep, b.till) = (0, 0, false, 0);
        }
    }

    /// Poison takes the nearest before one: it slows them and wears them down.
    pub(crate) fn poison(&mut self, who: i64, (at, front, id): (V, V, u16), till: u32, players: &mut HashMap<i64, Player>) {
        let tick = self.tick;
        let near = self.beasts.iter().enumerate().filter(|(_, b)| !matches!(b.role, Role::Follower | Role::Totem) && b.away <= tick).filter(|(_, b)| { let to = b.body.go.at - at; let far = to.x.hypot(to.z); far < 15.0 && (to.x * front.x + to.z * front.z) > far * 0.75 }).min_by(|a, b| flat(a.1.body.go.at, at).total_cmp(&flat(b.1.body.go.at, at))).map(|(n, _)| n);
        if let Some(n) = near {
            self.beasts[n].sick = till;
            self.hit(n, who, id, 0.2, players);
        }
    }

    /// A light in the dark: whoever was angry near it is so no more, and by night the tribes like it.
    pub(crate) fn calm(&mut self, who: i64, at: V, dark: bool, players: &mut HashMap<i64, Player>, luck: &mut Luck) {
        let mut near = [false; TRIBES];
        for b in self.beasts.iter_mut().filter(|b| !matches!(b.role, Role::Follower | Role::Totem) && flat(b.body.go.at, at) < if dark { 18.0 } else { 9.0 }) {
            (b.foe, b.angry, b.run) = (0, 0, false);
            near[b.tribe] = true;
        }
        if dark {
            (0..TRIBES).filter(|t| near[*t]).for_each(|t| self.pleased(who, t, 3.0, players, luck));
        }
    }

    pub(crate) fn flocks(&self, who: i64) -> bool {
        self.beasts.iter().any(|b| b.leaves > 0 && b.body.owner == who)
    }

    /// Three more go with a player for a while.
    pub(crate) fn flock(&mut self, who: i64, till: u32, luck: &mut Luck) {
        let Some((at, name)) = self.walkers.get(&who).map(|w| (w.body.go.at, w.body.name.clone())) else { return };
        for n in 0..3 {
            let k = self.settle([ANGRY, 0, 1][n], Role::Follower, 3 + n, at + v(luck.between(-4.0, 4.0), 0.0, 2.0), luck);
            let b = &mut self.beasts[k];
            (b.body.owner, b.leaves) = (who, till);
            b.body.name.clone_from(&name);
            let id = b.body.id;
            self.flash(What::Birth, at, id, 0);
        }
    }

    /// A player's creature is bitten: at the end of its strength it is chased off to the beach, and nothing worse.
    pub(crate) fn hurt(&mut self, who: i64, by: u16, players: &mut HashMap<i64, Player>) {
        let firm = self.bonds.get(&who).is_some_and(|b| b.rank >= 5);
        let Some(w) = self.walkers.get_mut(&who) else { return };
        let c = &mut w.body;
        c.hp -= c.able.life * 0.05 * (12.0 / (6.0 + c.able.life)).clamp(0.5, 1.0) * can(c).steady() * if firm { 0.5 } else { 1.0 };
        c.sore = 6;
        let (at, id) = (c.go.at, c.id);
        if c.hp <= 0.0 {
            c.hp = c.able.life * 0.5;
            c.go.at = stand(0.0, 70.0, 0);
            c.go.vel = V::default();
            (w.carry, w.talk, w.foe, w.next) = (false, None, 0, self.tick + 5 * SECOND);
            for b in self.beasts.iter_mut().filter(|b| b.foe == id) {
                b.foe = 0;
            }
            if let Some(p) = players.get_mut(&who) {
                p.note("Тебя прогнали к воде. Отдышись, съешь плод и возвращайся".into());
            }
        }
        self.flash(What::Bite, at, by, id);
    }

    /// What to do now, in one sentence.
    fn goal(&self, who: i64) -> String {
        let (Some(w), Some(b)) = (self.walkers.get(&who), self.bonds.get(&who)) else { return String::new() };
        if let Some(t) = w.talk {
            return match t.act {
                Act::Sing => "Тебе поют: ответь песней",
                Act::Dance => "Для тебя танцуют: станцуй в ответ",
                Act::Gift => "Просят плод: подари",
                _ => "Рычат, но не со зла: рыкни в ответ",
            }.into();
        }
        if w.body.hp < w.body.able.life * 0.4 {
            return "Ты слаб: отойди и съешь плод у куста".into();
        }
        let done = b.tame() + b.beaten();
        match b.rank {
            0 | 1 => "Иди к гнезду и отвечай тем же: на песню песней, на танец танцем".into(),
            2 => "Порадуй это племя ещё: отвечай тем же, что просят".into(),
            3 => "Трое довольных подряд, и племя твоё: оно даст спутника".into(),
            4 => format!("Спутников {} из 3: подружись со следующим племенем", b.follow.len()),
            5 => format!("Покори три племени песней или страхом: уже {done}"),
            6 => format!("Осталось племён: {}. Потом на острове встанет твой тотем", TRIBES - done.min(TRIBES)),
            _ => "Твой тотем у пруда. Живи здесь или начни новую жизнь с наследством".into(),
        }
    }

    /// What a player is told of the land, for their page.
    #[must_use]
    pub fn told(&self, who: i64) -> Option<serde_json::Value> {
        let (w, b) = (self.walkers.get(&who)?, self.bonds.get(&who)?);
        let at = w.body.go.at;
        let near = self.beasts.iter().filter(|m| !matches!(m.role, Role::Follower | Role::Totem) && m.away <= self.tick).map(|m| (flat(m.body.go.at, at), m)).filter(|(d, _)| *d < NEAR + 3.0).min_by(|a, b| a.0.total_cmp(&b.0));
        let by = self.walkers.iter().any(|(k, o)| *k != who && !o.hidden && flat(o.body.go.at, at) < NEAR);
        Some(serde_json::json!({
            "rank": b.rank, "title": Self::title(b), "gives": RANKS[usize::from(b.rank.min(7))].1, "goal": self.goal(who), "wide": wide(self.grown()),
            "ride": w.body.go.at.y - w.lift - height_at(at.x, at.z, self.grown()).max(-0.7), "pace": self.pace(who), "carry": w.carry, "bite": w.body.able.bite > 0.0,
            "talk": w.talk.map(|t| serde_json::json!([t.id, t.act.id(), WAITS.saturating_sub(self.tick - t.from)])),
            "near": near.map(|(_, m)| serde_json::json!([m.body.id, m.tribe])), "met": near.is_some() || by, "line": LINE,
            "hour": (self.tick % DAY) as f32 / DAY as f32, "night": night(self.tick), "follow": b.follow.len(), "heir": b.rank >= 7,
            "tribes": TRIBE.iter().enumerate().map(|(n, t)| serde_json::json!({"name": t.name, "hue": t.hue, "feel": b.feel[n].round(), "fear": b.fear[n].round(), "done": b.done[n], "fled": self.fled[n] > self.tick})).collect::<Vec<_>>(),
        }))
    }

    #[cfg(test)]
    fn at(&self, id: u16) -> Option<(V, usize)> {
        self.beasts.iter().find(|b| b.body.id == id).map(|b| (b.body.go.at, b.tribe))
    }
}

impl Sea {
    /// A player's creature leaves the water as it is and walks out; `free` for those who may at any rung.
    pub fn ashore(&mut self, who: i64, free: bool) {
        let Some(p) = self.players.get_mut(&who).filter(|p| free || p.rung >= SHORE) else { return };
        let id = p.creature;
        if self.land.has(who) {
            return;
        }
        let Some(n) = self.all.iter().position(|c| c.id == id && c.owner == who && !c.cells.is_empty()) else {
            p.note("Сначала стань клеткой: нить по суше не ходит".into());
            return;
        };
        p.offer.clear();
        let c = self.all.swap_remove(n);
        self.land.tick = self.tick;
        self.land.arrive(who, c, &mut self.luck);
    }

    /// And back: the same body, on the same rung.
    pub fn afloat(&mut self, who: i64) {
        if let Some(c) = self.land.leave(who) {
            self.wet(c);
            let id = self.players.get(&who).map_or(0, |p| p.creature);
            self.crown(who, id);
        }
    }

    fn wet(&mut self, mut c: Creature) {
        let at = self.luck.place(self.bay());
        c.go = Motion { at, turn: Turn::to(self.luck.way()), ..Motion::default() };
        c.big = crate::rise::large(c.rung);
        (c.burn, c.slide, c.sore, c.prey, c.foe) = (false, 0.0, 0, 0, 0);
        c.hp = c.hp.max(c.able.life * 0.5);
        c.safe = c.safe.max(8 * SECOND as u16);
        c.dies = c.dies.max(self.tick + 300 * SECOND);
        c.rev = c.rev.wrapping_add(1);
        self.all.push(c);
    }

    /// Something a player does to those about them on land.
    pub fn social(&mut self, who: i64, act: Act) {
        if let Some(w) = self.land.walkers.get_mut(&who) {
            w.pressed = self.tick + 2;
        }
        self.land.act(who, act, &mut self.players, &mut self.luck);
    }

    /// The helm on land: a hold of the nitro is a run, and a tap is a hop.
    pub(crate) fn run(&mut self, who: i64, on: bool) {
        let tick = self.tick;
        let Some(w) = self.land.walkers.get_mut(&who) else { return };
        if on && !w.body.burn && w.body.nitro > 0.12 {
            (w.body.burn, w.burnt) = (true, tick);
        } else if !on {
            if w.body.burn && tick.saturating_sub(w.burnt) <= 2 && w.lift <= 0.0 {
                w.fall = can(&w.body).jump;
            }
            w.body.burn = false;
        }
    }

    /// From the top of the land another life begins, and an organ is open to it for good.
    pub fn heir(&mut self, who: i64) {
        if self.land.bonds.get(&who).is_none_or(|b| b.rank < 7) || !self.land.has(who) {
            return;
        }
        self.afloat(who);
        let Some(p) = self.players.get_mut(&who) else { return };
        let calling = p.calling;
        let gift = Kind::GROWN.into_iter().find(|k| !p.opened.contains(k) && crate::draft::price(*k) > 0);
        if let Some(kind) = gift {
            p.opened.push(kind);
        } else {
            p.gems += 100;
        }
        if let Some(b) = self.land.bonds.get_mut(&who) {
            *b = Bond { organs: b.organs, deeds: b.deeds, rounds: b.rounds + 1, friends: std::mem::take(&mut b.friends), feel: b.feel.map(|f| (f * 0.3).clamp(-20.0, 20.0)), best: b.best, ..Bond::default() };
        }
        self.fresh(who, calling);
        if let Some(p) = self.players.get_mut(&who) {
            p.note("Новая жизнь. Наследство: ещё один орган открыт навсегда".into());
        }
    }

    pub(crate) fn land_step(&mut self) {
        for c in self.land.step(self.tick, &mut self.players, &mut self.luck) {
            self.wet(c);
        }
        for text in std::mem::take(&mut self.land.loud) {
            self.marvel(text);
        }
    }

    /// What a player is told of the land and of what befalls it.
    #[must_use]
    pub fn land_told(&self, who: i64) -> Option<serde_json::Value> {
        let mut told = self.land.told(who)?;
        told["more"] = self.land.told_shore(who, &self.players);
        Some(told)
    }

    /// What a save does not know is worked out again.
    pub(crate) fn land_mend(&mut self) {
        for w in self.land.walkers.values_mut() {
            w.body.able = able(&w.body.cells, w.body.genes.rate);
        }
        for b in self.land.bonds.values_mut() {
            b.follow.truncate(FOLLOW);
            (0..TRIBES).filter(|t| b.done[*t] == 1).for_each(|t| b.organs[t] = true);
            // Whoever stood high before there were deeds has done theirs.
            if b.deeds <= 0.0 && b.rank >= 6 {
                b.deeds = crate::heights::DEEDS;
            }
            b.feel = b.feel.map(|f| if f.is_finite() { f.clamp(-100.0, 100.0) } else { 0.0 });
        }
        let mut luck = Luck(u64::from(self.tick) + 78);
        self.land.people();
        let walk: Vec<(i64, Vec<u8>, V)> = self.land.walkers.iter().map(|(who, w)| (*who, self.land.bonds.get(who).map(|b| b.follow.clone()).unwrap_or_default(), w.body.go.at)).collect();
        for (who, follow, at) in walk {
            for t in follow {
                self.land.join(who, usize::from(t).min(TRIBES - 1), at, &mut luck);
            }
        }
    }
}

#[cfg(test)]
#[path = "land_tests.rs"]
mod tests;
