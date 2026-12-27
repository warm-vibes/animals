//! Omens: the rare turns of the whole world. Each comes of how the world stands, does something to it that lasts, and
//! is an occasion: a full moon over a hungry pack, a leader's death, a sickness that leaps from kind to kind, a year of
//! high water or of low, a comet, a rainbow, a truce at the last water, a birthday. What viewers bring about by what
//! they do is in `echo`, and what is hidden for them to find in `secrets`.
//!
//! No omen can end a world: the ill ones wait while any kind is few or the mood is low, each does no more than so much,
//! and each rests for years after it has been.

use crate::glut::Face;
use crate::animal::{Animal, Doing};
use crate::echo::Echo;
use crate::lives::{called, plural, Moment};
use crate::secrets::Secrets;
use crate::sky::{Force, Sky, Spell, DAY};
use crate::tell::capital;
use crate::{Event, Power, Stage, World, NATURE, STUBBLE, TICKS, YEAR};
use island_core::{Kind, Land, Sort, Vec2, HEX};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Seconds after one omen before another may begin of itself.
const QUIET: f64 = 45.0;
/// Every so many nights the moon is full, and the most a pack takes under it.
const MOONS: u64 = 5;
const TAKEN_AT_MOST: u16 = 3;
/// How long one has to have led for its end to be told of.
const REIGN: f64 = 1.4 * YEAR as f64;
/// Below so many animals a kind is few: nothing ill begins, and no sickness leaps to it or from it.
const FEW: u32 = 4;
const CROWD: u32 = 12;
/// How far the lakes stray in a year of high water or of low, and what of it stays with them for good.
const HIGH: f32 = 0.55;
const LOW: f32 = -0.4;
const BED: f32 = 0.1;
const BED_AT_MOST: f32 = 0.2;
/// Seconds a comet is seen before it falls or passes, and those left when the animals take fright.
const SEEN_FOR: f64 = 70.0;
const FLIGHT: f64 = 7.0;
/// How far about the last water the truce holds.
const TRUCE: f32 = 520.0;
/// As far as there is: the truce of a birthday holds for the whole island.
const EVERYWHERE: f32 = 1.0e7;
const RAINBOW: f64 = 45.0;
/// The farthest a great walk goes.
const WALK: f32 = 4200.0;

/// Every sort of omen. Saved by its name: a new one goes at the end, and none is renamed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Omen {
    Moon,
    Succession,
    Leap,
    Waters,
    Comet,
    Rainbow,
    Truce,
    Birthday,
    Loved,
    Cursed,
    Tame,
    Glade,
    Spirit,
    Stars,
    Hundredth,
    Saviour,
    Exodus,
}

impl Omen {
    pub const ALL: [Self; 17] = [
        Self::Moon, Self::Succession, Self::Leap, Self::Waters, Self::Comet, Self::Rainbow, Self::Truce, Self::Birthday,
        Self::Loved, Self::Cursed, Self::Tame, Self::Glade, Self::Spirit, Self::Stars, Self::Hundredth, Self::Saviour, Self::Exodus,
    ];

    /// The name by which whoever runs a server switches it off.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Moon => "moon",
            Self::Succession => "succession",
            Self::Leap => "leap",
            Self::Waters => "waters",
            Self::Comet => "comet",
            Self::Rainbow => "rainbow",
            Self::Truce => "truce",
            Self::Birthday => "birthday",
            Self::Loved => "loved",
            Self::Cursed => "cursed",
            Self::Tame => "tame",
            Self::Glade => "glade",
            Self::Spirit => "spirit",
            Self::Stars => "stars",
            Self::Hundredth => "hundredth",
            Self::Saviour => "saviour",
            Self::Exodus => "exodus",
        }
    }

    #[must_use]
    pub fn of(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|omen| omen.id() == id)
    }

    /// The years it rests after it has been. Those that come of what viewers do rest little or not at all.
    const fn rests(self) -> f32 {
        match self {
            Self::Moon => 2.5,
            Self::Truce => 2.0,
            Self::Succession => 3.0,
            Self::Waters | Self::Exodus | Self::Leap => 4.0,
            Self::Comet | Self::Glade => 7.0,
            Self::Rainbow => 1.5,
            Self::Spirit | Self::Stars => 3.0,
            Self::Loved | Self::Cursed | Self::Tame => 0.2,
            Self::Birthday | Self::Hundredth | Self::Saviour => 0.0,
        }
    }
}

/// A hunt under a full moon: whose, until when, and what it has taken.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Moon {
    pack: u32,
    until: f64,
    taken: u16,
}

/// Who leads a herd or a pack, since when, and where it was seen last.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Reign {
    id: u32,
    name: String,
    female: bool,
    since: f64,
    at: Vec2,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Comet {
    at: Vec2,
    seen: f64,
    falls: f64,
    strikes: bool,
    fled: bool,
}

/// Where no one hunts and no one flees, how far about, and until when; whether for a feast and not for want of water.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Truce {
    at: Vec2,
    wide: f32,
    until: f64,
    feast: bool,
}

/// Herds on one way to one grass: each with its own place there; who goes first, and until when they walk.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Exodus {
    herds: BTreeMap<u32, Vec2>,
    leader: u32,
    until: f64,
}

/// The one that has lived longest in this world.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Longest {
    name: String,
    kind: Kind,
    female: bool,
    age: f32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Fate {
    /// Until when each sort of omen rests, and until when none begins of itself.
    rests: BTreeMap<Omen, f64>,
    quiet: f64,
    /// Since when the golden age has gone on without a break.
    pub(crate) golden_since: Option<f64>,
    /// Whether it rained a second ago.
    wet: bool,
    moon: Option<Moon>,
    reigns: BTreeMap<u32, Reign>,
    /// The year whose waters are decided, and until when they stray.
    waters_year: u32,
    waters_until: Option<f64>,
    comet: Option<Comet>,
    rainbow_until: f64,
    pub(crate) stars_until: f64,
    truce: Option<Truce>,
    exodus: Option<Exodus>,
    /// The last birthday kept, in years.
    birthday: u32,
    longest: Option<Longest>,
    pub(crate) echo: Echo,
    pub(crate) secrets: Secrets,
    /// Switched off by whoever runs the server; not kept with the world.
    #[serde(skip)]
    pub off: BTreeSet<Omen>,
}

impl Fate {
    /// Under a full moon's hunt no coat hides anyone and all see as by day.
    pub(crate) const fn moonlit(&self) -> bool {
        self.moon.is_some()
    }

    /// Whether there is a great walk, and whether a herd is on it.
    pub(crate) const fn exodus(&self) -> bool {
        self.exodus.is_some()
    }

    pub(crate) fn walks(&self, herd: u32) -> bool {
        self.exodus.as_ref().is_some_and(|exodus| exodus.herds.contains_key(&herd))
    }

    /// A hunter of a pack has taken its prey.
    pub(crate) fn struck(&mut self, pack: u32) {
        if let Some(moon) = self.moon.as_mut().filter(|moon| moon.pack == pack) {
            moon.taken = moon.taken.saturating_add(1);
        }
    }
}

/// What of the omens is seen in the sky, each 0 to 1; for the comet how far it has come.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Signs {
    pub moon: f32,
    pub rainbow: f32,
    pub comet: f32,
    pub stars: f32,
}

/// What an omen tells of, for the news and the camera.
#[derive(Debug, Clone, PartialEq)]
pub enum Turn {
    MoonRises { id: u32, name: String, count: usize },
    MoonSets { at: Vec2, taken: u16 },
    /// `own`: the heir is the dead one's child.
    Succession { heir: (u32, String, bool), own: bool, pack: bool, old: (String, bool), years: u64 },
    Leap { id: u32, from: Kind, to: Kind },
    WatersStray { flood: bool, at: Vec2 },
    WatersBack { flood: bool, at: Vec2 },
    /// `called`: by the pattern of three votes.
    Comet { called: bool, at: Vec2 },
    CometFeared { at: Vec2 },
    CometPassed,
    /// By two viewers, one of whom sent the rain and the other the grass.
    Rainbow { by: Option<(String, String)>, at: Vec2 },
    Truce { hunters: Kind, prey: Kind, at: Vec2 },
    TruceOver,
    Birthday { years: u32, at: Vec2 },
    Loved { id: u32, kind: Kind },
    Cursed { id: u32, kind: Kind },
    Tame { id: u32, name: String, pack: bool },
    GladeOpens,
    GladeFound { by: Option<String>, one: Option<(Kind, String, bool)>, at: Vec2 },
    GladeCloses,
    Spirit { id: u32 },
    SpiritFound { id: u32, by: String },
    SpiritGone { found: bool },
    Stars { at: Vec2 },
    Hundredth { id: u32, name: String, count: u32, key: String, shown: String },
    Saviour { kind: Kind, by: String, at: Vec2 },
    Exodus { id: u32, name: String, herds: usize, count: usize },
    ExodusEnds { id: u32, count: usize },
    /// A line about a world that has ended.
    Epitaph(String),
    /// A long golden age has brought its fall on itself; and it is over, by the viewer who turned it back or of itself.
    Reckoning { face: Face, at: Vec2 },
    Weathered { by: Option<String> },
}

/// What the camera is to show: an animal by its number or else a place, how near, for how long, and the words under it.
pub type View = (Option<u32>, Vec2, f32, f32, String);

/// «1 год», «3 года», «25 лет».
fn years_of(n: u64) -> String {
    format!("{n} {}", plural(n, ["год", "года", "лет"]))
}

impl Turn {
    /// Its sort, for whoever counts them.
    #[must_use]
    pub const fn sort(&self) -> &'static str {
        match self {
            Self::MoonRises { .. } => "moon hunt",
            Self::MoonSets { .. } => "moon sets",
            Self::Succession { .. } => "succession",
            Self::Leap { .. } => "plague leaps",
            Self::WatersStray { flood: true, .. } => "flood year",
            Self::WatersStray { .. } => "dry year",
            Self::WatersBack { .. } => "waters back",
            Self::Comet { .. } => "comet",
            Self::CometFeared { .. } => "comet feared",
            Self::CometPassed => "comet passed",
            Self::Rainbow { .. } => "rainbow",
            Self::Truce { .. } => "truce",
            Self::TruceOver => "truce over",
            Self::Birthday { .. } => "birthday",
            Self::Loved { .. } => "loved",
            Self::Cursed { .. } => "cursed",
            Self::Tame { .. } => "tame",
            Self::GladeOpens => "glade opens",
            Self::GladeFound { .. } => "glade found",
            Self::GladeCloses => "glade closes",
            Self::Spirit { .. } => "spirit",
            Self::SpiritFound { .. } => "spirit found",
            Self::SpiritGone { .. } => "spirit gone",
            Self::Stars { .. } => "star rain",
            Self::Hundredth { .. } => "hundredth",
            Self::Saviour { .. } => "saviour",
            Self::Exodus { .. } => "great migration",
            Self::ExodusEnds { .. } => "great arrival",
            Self::Epitaph(_) => "epitaph",
            Self::Reckoning { .. } => "reckoning",
            Self::Weathered { .. } => "weathered",
        }
    }

    /// Whether it is a viewer's doing, whose name must be shown its whole time, or a danger they may still turn back.
    #[must_use]
    pub const fn owed(&self) -> bool {
        matches!(self, Self::Rainbow { by: Some(_), .. } | Self::GladeFound { by: Some(_), .. } | Self::SpiritFound { .. } | Self::Stars { .. } | Self::Comet { called: true, .. } | Self::Hundredth { .. } | Self::Saviour { .. } | Self::Reckoning { .. } | Self::Weathered { by: Some(_) })
    }

    /// Whether it only closes what was told of before: let go when there is weightier news.
    #[must_use]
    pub const fn closes(&self) -> bool {
        matches!(self, Self::MoonSets { .. } | Self::TruceOver | Self::GladeCloses | Self::SpiritGone { .. } | Self::CometFeared { .. })
    }

    /// The line of the news and its tone.
    #[must_use]
    pub fn words(&self) -> (String, &'static str) {
        match self {
            Self::MoonRises { name, count, .. } => (format!("Полная луна! Волки выходят на охоту: их {count}, впереди {name}"), "bad"),
            Self::MoonSets { taken: 0, .. } => ("Луна зашла. Стая осталась ни с чем: этой ночью все уцелели".to_owned(), "good"),
            Self::MoonSets { taken, .. } => (format!("Луна зашла, охота окончена. Добыча стаи: {taken}"), "plain"),
            Self::Succession { heir: (_, heir, she), own, pack, old: (old, hers), years } => {
                let whose = match (own, she) {
                    (false, _) => String::new(),
                    (true, true) => format!("{} дочь ", if *hers { "её" } else { "его" }),
                    (true, false) => format!("{} сын ", if *hers { "её" } else { "его" }),
                };
                let (led, them) = (if *hers { "вела" } else { "вёл" }, if *pack { "стаю" } else { "стадо" });
                (format!("{old} {led} {them} {} и больше не вернётся. Теперь впереди {whose}{heir}", years_of(*years)), "bad")
            }
            Self::Leap { from, to, .. } => (format!("Мор перекинулся с {} на {}. Исцеление поможет всем сразу", from.life().of_many, to.life().of_many), "bad"),
            Self::WatersStray { flood: true, .. } => ("Год большой воды: озёра выходят из берегов".to_owned(), "bad"),
            Self::WatersStray { .. } => ("Засушливый год: озёра отступают, звери сходятся к последней воде".to_owned(), "bad"),
            Self::WatersBack { flood: true, .. } => ("Вода ушла и оставила ил: трава у берегов пойдёт гуще, а озёра стали шире".to_owned(), "good"),
            Self::WatersBack { .. } => ("Засушливый год позади. Вода вернулась, но берега уже другие".to_owned(), "good"),
            Self::Comet { called: true, .. } => ("Три голосования сложились в тайный узор и призвали комету!".to_owned(), "gold"),
            Self::Comet { .. } => ("Над островом комета! Упадёт или пройдёт мимо?".to_owned(), "gold"),
            Self::CometFeared { .. } => ("Звери бегут прочь: они чуют, что небо падает".to_owned(), "bad"),
            Self::CometPassed => ("Комета прошла мимо. Остров выдохнул".to_owned(), "good"),
            Self::Rainbow { by: Some((rain, grass)), .. } => (format!("Радуга! Её подарили острову {rain} и {grass}. Кто родится под ней, вырастет крепким"), "gold"),
            Self::Rainbow { .. } => ("Радуга после дождя! Кто родится под ней, вырастет крепким".to_owned(), "gold"),
            Self::Truce { hunters, prey, .. } => (format!("Перемирие у последней воды: {} и {} пьют рядом", hunters.life().many, prey.life().many), "gold"),
            Self::TruceOver => ("Перемирие у воды окончено".to_owned(), "plain"),
            Self::Birthday { years, .. } => (format!("Острову {}! Сегодня никто ни на кого не охотится", years_of(u64::from(*years))), "gold"),
            Self::Loved { kind, .. } => (format!("{} чувствуют любовь зрителей: малышей у них станет больше", capital(kind.life().many)), "good"),
            Self::Cursed { kind, .. } => (format!("{} стали осторожнее: они помнят, сколько бед на них наслали", capital(kind.life().many)), "bad"),
            Self::Tame { name, pack, .. } => {
                let (them, brave) = if *pack { ("Эту стаю", "Теперь она смелее всех") } else { ("Это стадо", "Теперь оно ручное и смелое") };
                (format!("{them} вы спасали не раз. {brave}, впереди {name}"), "good")
            }
            Self::GladeOpens => ("Долгий золотой век открыл тайную поляну. Где она, пока не знает никто".to_owned(), "gold"),
            Self::GladeFound { by: Some(by), .. } => (format!("{by} находит тайную поляну! Там никто никого не трогает"), "gold"),
            Self::GladeFound { one: Some((kind, name, female)), .. } => {
                (format!("Тайную поляну {} {} {name}. Там никто никого не трогает", if *female { "нашла" } else { "нашёл" }, called(*kind, *female)), "gold")
            }
            Self::GladeFound { .. } => ("Тайная поляна найдена! Там никто никого не трогает".to_owned(), "gold"),
            Self::GladeCloses => ("Тайная поляна снова скрылась. До следующего долгого золотого века".to_owned(), "plain"),
            Self::Spirit { .. } => ("Зимняя ночь, и кто-то светится в снегу…".to_owned(), "gold"),
            Self::SpiritFound { by, .. } => (format!("{by} видит Лунного Оленя! Такое бывает только зимней ночью"), "gold"),
            Self::SpiritGone { found: true } => ("Рассвело, и Лунный Олень растаял в снегу".to_owned(), "plain"),
            Self::SpiritGone { .. } => ("К рассвету остались только светлые следы. Кто это был?".to_owned(), "plain"),
            Self::Stars { .. } => ("Три голосования сложились в тайный узор: на остров падают звёзды!".to_owned(), "gold"),
            Self::Hundredth { name, count: 100, shown, .. } => (format!("Сотый малыш в роду ({shown}): {name}!"), "gold"),
            Self::Hundredth { name, count, shown, .. } => (format!("{count}-й малыш в роду ({shown}): {name}!"), "gold"),
            Self::Saviour { kind, by, .. } => (format!("{by} спасает {} от исчезновения!", kind.life().of_many), "gold"),
            Self::Exodus { name, herds, count, .. } => (format!("Великий переход! Пастбища голы, и в путь вышли {herds} {}: оленей {count}, впереди {name}", plural(*herds as u64, ["стадо", "стада", "стад"])), "gold"),
            Self::ExodusEnds { count, .. } => (format!("Великий переход окончен: оленей на новых пастбищах {count}"), "good"),
            Self::Epitaph(line) => (line.clone(), "gold"),
            Self::Reckoning { face, .. } => (face.words().to_owned(), "bad"),
            Self::Weathered { by: Some(by) } => (format!("{by} спасает остров: беда отступила"), "gold"),
            Self::Weathered { by: None } => ("Остров выстоял. Беда отступает".to_owned(), "good"),
        }
    }

    /// Where the camera goes for it; None for what is a riddle, or has nothing to be seen.
    #[must_use]
    pub fn view(&self) -> Option<View> {
        let of = |id: &u32, wide: f32, seconds: f32, words: String| Some((Some(*id), Vec2::ZERO, wide, seconds, words));
        let at = |at: &Vec2, wide: f32, seconds: f32, words: &str| Some((None, *at, wide, seconds, words.to_owned()));
        match self {
            Self::MoonRises { id, name, .. } => of(id, 0.8, 24.0, format!("Охота в полнолуние, впереди {name}")),
            Self::Succession { heir: (id, name, _), pack, .. } => of(id, 1.05, 13.0, format!("{name} теперь ведёт {}", if *pack { "стаю" } else { "стадо" })),
            Self::Leap { id, from, to } => of(id, 1.1, 12.0, format!("Мор: {}, а теперь и {}", from.life().many, to.life().many)),
            Self::WatersStray { flood, at: place } => at(place, 0.62, 13.0, if *flood { "Год большой воды" } else { "Засушливый год" }),
            Self::WatersBack { at: place, .. } => at(place, 0.62, 10.0, "Озёра успокоились"),
            Self::Comet { at: place, .. } => at(place, 0.5, 14.0, "Комета над островом"),
            Self::CometFeared { at: place } => at(place, 0.7, 14.0, "Звери бегут прочь"),
            Self::Rainbow { at: place, .. } => at(place, 0.7, 14.0, "Радуга над островом"),
            Self::Truce { at: place, .. } => at(place, 1.0, 16.0, "Перемирие у последней воды"),
            Self::Birthday { years, at: place } => at(place, 0.42, 16.0, &format!("Острову {}", years_of(u64::from(*years)))),
            Self::Loved { id, kind } => of(id, 1.0, 9.0, format!("{}: любимцы зрителей", capital(kind.life().many))),
            Self::Cursed { id, kind } => of(id, 1.0, 9.0, format!("{} настороже", capital(kind.life().many))),
            Self::Tame { id, name, pack } => of(id, 0.95, 12.0, format!("{name} и {}", if *pack { "спасённая вами стая" } else { "спасённое вами стадо" })),
            Self::GladeFound { at: place, .. } => at(place, 1.0, 16.0, "Тайная поляна"),
            Self::Spirit { id } => of(id, 1.15, 20.0, "Кто это там, в снегу?".to_owned()),
            Self::SpiritFound { id, .. } => of(id, 1.25, 12.0, "Лунный Олень".to_owned()),
            Self::Stars { at: place } => at(place, 0.7, 16.0, "Звездопад над островом"),
            Self::Hundredth { id, name, count, .. } => of(id, 1.3, 14.0, format!("{name}: {count}-й малыш в роду")),
            Self::Exodus { id, name, .. } => of(id, 0.5, 30.0, format!("Великий переход, впереди {name}")),
            Self::ExodusEnds { id, .. } => of(id, 0.6, 11.0, "Стада на новых пастбищах".to_owned()),
            Self::Saviour { kind, at: place, .. } => at(place, 1.0, 12.0, &format!("Спасение: {}", kind.life().many)),
            Self::MoonSets { .. } | Self::CometPassed | Self::TruceOver | Self::GladeOpens | Self::GladeCloses | Self::SpiritGone { .. } | Self::Epitaph(_) | Self::Weathered { .. } => None,
            Self::Reckoning { face, at: place } => at(place, 0.55, 14.0, face.seen()),
        }
    }
}

/// The birthdays a world keeps.
const fn round_age(years: u32) -> bool {
    matches!(years, 5 | 10 | 25) || (years > 0 && years.is_multiple_of(50))
}

impl World {
    pub(crate) fn turn(&mut self, turn: Turn) {
        self.events.push(Event::Turn(turn));
    }

    /// Whether an omen is switched on and rested.
    pub(crate) fn may(&self, omen: Omen) -> bool {
        !self.fate.off.contains(&omen) && self.fate.rests.get(&omen).is_none_or(|until| self.time >= *until)
    }

    /// An omen begins: it is remembered, it rests from now, and no other begins of itself for a while.
    pub(crate) fn begin(&mut self, omen: Omen, place: Vec2, by: Option<String>) {
        self.fate.rests.insert(omen, self.time + f64::from(omen.rests() * YEAR * (1.0 - 0.4 * self.glut.ripe.clamp(0.0, 1.0))));
        // The longer all is well, the sooner the next one.
        self.fate.quiet = self.time + QUIET * f64::from(1.0 - 0.6 * self.glut.ripe.clamp(0.0, 1.0));
        self.note_omen(omen, place, by);
    }

    /// Whether the world can bear something ill of itself.
    fn sound(&self) -> bool {
        self.stage != Stage::Hell && self.mood >= 50.0 && Kind::ALL.iter().all(|kind| self.count(*kind) >= FEW)
    }

    /// Whether it can bear what weighs on every kind for long: a land where the hunters are a single pack cannot.
    fn hale(&self) -> bool {
        self.sound() && self.mood >= 80.0 && Kind::ALL.iter().all(|kind| self.count(*kind) >= 2 * FEW)
    }

    /// Whether no one hunts and no one is feared at a place: by a truce, or on the hidden glade.
    pub(crate) fn at_peace(&self, p: Vec2) -> bool {
        self.fate.truce.as_ref().is_some_and(|truce| truce.at.distance_squared(p) < truce.wide * truce.wide) || self.fate.secrets.on_glade(p)
    }

    /// Whether the moon is full tonight. Nights come once a season, so full moons go round the seasons.
    #[must_use]
    pub fn full_moon(&self) -> bool {
        (self.time / DAY) as u64 % MOONS == MOONS - 2 && Sky::daylight(self.time) < 0.5
    }

    #[must_use]
    pub fn signs(&self) -> Signs {
        // Each comes and goes over a few seconds.
        let left = |until: f64, long: f64| (((until - self.time) / 5.0).min((self.time - until + long) / 3.0)).clamp(0.0, 1.0) as f32;
        let clear = matches!(self.sky.weather(), Spell::Clear | Spell::Heat);
        Signs {
            moon: if self.full_moon() && clear { ((0.5 - Sky::daylight(self.time)) * 2.0).clamp(0.05, 1.0) } else { 0.0 },
            rainbow: left(self.fate.rainbow_until, RAINBOW),
            comet: self.fate.comet.as_ref().map_or(0.0, |comet| (((self.time - comet.seen) / (comet.falls - comet.seen)) as f32).clamp(0.01, 1.0)),
            stars: left(self.fate.stars_until, crate::secrets::STARS),
        }
    }

    /// Once a second, before the animals act.
    pub(crate) fn fate_step(&mut self) {
        self.watch();
        self.follow_moon();
        self.follow_comet();
        self.follow_waters();
        self.follow_truce();
        self.follow_exodus();
        if (self.tick / TICKS).is_multiple_of(5) {
            self.reign();
            self.echo_step();
        }
        self.secrets_step();
        if self.time >= self.fate.quiet {
            let _ = self.birthday() || self.truce() || self.set_forth() || self.moonrise() || self.leap() || self.waters() || (self.calm_for(2.5) && self.may(Omen::Comet) && self.rng.chance(0.005) && self.comet(false)) || self.hide_glade() || self.spirit();
        }
    }

    /// Whether a golden age has gone on for so many thirds of a year: it brings its own fall within a year or so.
    pub(crate) fn calm_for(&self, years: f32) -> bool {
        self.fate.golden_since.is_some_and(|since| self.time - since >= f64::from(years * YEAR / 3.0))
    }

    /// How long the golden age has gone on, and whether rain has just ended in it by day.
    fn watch(&mut self) {
        let golden = self.stage == Stage::Golden;
        self.fate.golden_since = if golden { self.fate.golden_since.or(Some(self.time)) } else { None };
        let rain = self.sky.weather() == Spell::Rain;
        let over = std::mem::replace(&mut self.fate.wet, rain) && !rain;
        if over && golden && Sky::daylight(self.time) > 0.6 && self.may(Omen::Rainbow) && self.rng.chance(0.5) {
            self.rainbow(None);
        }
    }

    /// The middle of the largest herd of deer, or of the island when there is none.
    pub(crate) fn largest_herd(&self) -> Vec2 {
        self.scratch.groups.values().filter(|group| group.0 == Kind::Deer).max_by_key(|group| group.2).map_or_else(|| self.middle(), |group| group.1)
    }

    /// A rainbow: a mother of each of three kinds bears under it at once, and all who are born while it stands are
    /// strong and do not fall ill.
    pub(crate) fn rainbow(&mut self, by: Option<(String, String)>) {
        let at = self.largest_herd();
        self.begin(Omen::Rainbow, at, by.as_ref().map(|(rain, grass)| format!("{rain} и {grass}")));
        self.fate.rainbow_until = self.time + RAINBOW;
        let from = self.rng.below(Kind::ALL.len());
        let mut mothers = Vec::new();
        for n in 0..Kind::ALL.len() {
            let kind = Kind::ALL[(from + n) % Kind::ALL.len()];
            if self.count(kind) as f32 >= 0.95 * self.room(kind) || mothers.len() == 3 {
                continue;
            }
            let fit = |a: &&Animal| a.kind == kind && a.female && a.grown() && a.health > 60.0;
            mothers.extend(self.animals.iter().filter(fit).min_by(|a, b| a.at.distance_squared(at).total_cmp(&b.at.distance_squared(at))).map(|a| (a.id, 1)));
        }
        self.births.extend(mothers);
        self.turn(Turn::Rainbow { by, at });
    }

    /// One just born, while there is a rainbow or stars fall.
    pub(crate) fn bless(&mut self, id: u32) {
        let time = self.time;
        if self.fate.rainbow_until <= time {
            return;
        }
        if let Some(child) = self.animals.last_mut().filter(|a| a.id == id) {
            child.nurture *= 1.25;
            child.immune_until = time + 500.0;
            child.past.mark(time, Moment::Rainbow);
        }
    }

    /// A full moon in a clear sky, and a pack to hunt under it.
    fn moonrise(&mut self) -> bool {
        let deer = self.count(Kind::Deer);
        if !self.full_moon() || self.fate.moon.is_some() || !matches!(self.sky.weather(), Spell::Clear | Spell::Heat) || !self.may(Omen::Moon) || !self.sound() || deer < 20 || (deer as f32) < 0.4 * self.room(Kind::Deer) {
            return false;
        }
        let packs = self.scratch.groups.iter().filter(|(_, (kind, _, size))| *kind == Kind::Wolf && *size >= 3);
        let Some((&pack, &(_, middle, size))) = packs.max_by_key(|(_, (.., size))| *size) else { return false };
        let Some(leader) = self.foremost(pack, Kind::Wolf, 0).map(|a| (a.id, a.name().to_owned(), a.at)) else { return false };
        let time = self.time;
        self.begin(Omen::Moon, leader.2, None);
        let midnight = ((time / DAY).floor() + 0.5) * DAY;
        self.fate.moon = Some(Moon { pack, until: midnight + 42.0, taken: 0 });
        let ids: Vec<u32> = self.animals.iter().filter(|a| a.group == pack && a.at.distance(middle) < 1500.0).map(|a| a.id).collect();
        for id in ids {
            // They come together, howl, and are hungry enough to go.
            self.lead(id, middle + Vec2::from_angle(id as f32 * 2.4) * 60.0, false, 5.0);
            if let Some(wolf) = self.who_mut(id).filter(|a| a.grown()) {
                wolf.hunger = wolf.hunger.max(48.0);
            }
        }
        self.turn(Turn::MoonRises { id: leader.0, name: leader.1, count: size as usize });
        true
    }

    fn follow_moon(&mut self) {
        let Some(Moon { pack, taken, until }) = self.fate.moon.clone() else { return };
        if self.time < until && taken < TAKEN_AT_MOST {
            return;
        }
        self.fate.moon = None;
        let time = self.time;
        for wolf in self.animals.iter_mut().filter(|a| a.group == pack && a.doing == Doing::Hunt) {
            (wolf.doing, wolf.prey, wolf.busy_until) = (Doing::Rest, None, time + 15.0);
        }
        let at = self.scratch.groups.get(&pack).map_or_else(|| self.middle(), |group| group.1);
        self.turn(Turn::MoonSets { at, taken });
    }

    /// Whoever would lead a herd or a pack: a grown child of the one before, or else the mightiest; in a herd of deer
    /// one of the does.
    fn foremost(&self, group: u32, kind: Kind, before: u32) -> Option<&Animal> {
        let own = |a: &Animal| before != 0 && (a.past.mother == before || a.past.father == before);
        self.animals
            .iter()
            .filter(|a| a.group == group && a.health > 0.0 && a.grown() && (kind != Kind::Deer || a.female))
            .max_by(|a, b| own(a).cmp(&own(b)).then(Self::might(a).total_cmp(&Self::might(b))).then(b.id.cmp(&a.id)))
    }

    /// Who leads each herd and pack. The death of one that led for long is mourned: its own come to where it fell, and
    /// another goes before them. A pack left to no child of the dead may break in two over it.
    fn reign(&mut self) {
        let time = self.time;
        let led = |kind: Kind, size: u32| (kind == Kind::Deer && size >= 7) || (kind == Kind::Wolf && size >= 3);
        let groups: Vec<(u32, Kind)> = self.scratch.groups.iter().filter(|(_, (kind, _, size))| led(*kind, *size)).map(|(group, (kind, ..))| (*group, *kind)).collect();
        let mut before = std::mem::take(&mut self.fate.reigns);
        let (mut reigns, mut fallen) = (BTreeMap::new(), None);
        for (group, kind) in groups {
            let last = before.remove(&group);
            if let Some(last) = &last
                && let Some(a) = self.who(last.id).filter(|a| a.group == group)
            {
                reigns.insert(group, Reign { at: a.at, ..last.clone() });
                continue;
            }
            let Some(next) = self.foremost(group, kind, last.as_ref().map_or(0, |last| last.id)) else { continue };
            reigns.insert(group, Reign { id: next.id, name: next.name().to_owned(), female: next.female, since: time, at: next.at });
            if let Some(last) = last.filter(|last| self.who(last.id).is_none() && time - last.since >= REIGN && last.name != next.name()) {
                let own = next.past.mother == last.id || next.past.father == last.id;
                fallen = Some((group, kind, last, (next.id, next.name().to_owned(), next.female), own));
            }
        }
        self.fate.reigns = reigns;
        let Some((group, kind, old, heir, own)) = fallen.filter(|_| self.may(Omen::Succession)) else { return };
        self.begin(Omen::Succession, old.at, None);
        self.fate.echo.passes(group, own);
        // The hungry have no time for it.
        let mourners: Vec<u32> = self.animals.iter().filter(|a| a.group == group && a.hunger < 55.0 && a.at.distance(old.at) < 900.0).map(|a| a.id).collect();
        for id in mourners {
            self.send(id, old.at + Vec2::from_angle(id as f32 * 2.4) * (50.0 + (id % 5) as f32 * 24.0), false, 12.0);
        }
        self.write_name(heir.0, 30.0);
        let years = ((time - old.since) / f64::from(YEAR)).round().max(1.0) as u64;
        self.turn(Turn::Succession { heir, own, pack: kind == Kind::Wolf, old: (old.name, old.female), years });
        let size = self.scratch.groups.get(&group).map_or(0, |group| group.2);
        if kind == Kind::Wolf && !own && size >= 6 && self.rng.chance(0.5) {
            self.part(group);
        }
    }

    /// The sick of a crowded kind among another as crowded: one of those falls ill too, and it goes on from there.
    fn leap(&mut self) -> bool {
        if !self.may(Omen::Leap) || !self.hale() {
            return false;
        }
        let crowded = |kind: Kind| self.count(kind) >= CROWD && self.count(kind) as f32 > 0.7 * self.room(kind);
        let mut found = None;
        for sick in self.scratch.seen.iter().filter(|seen| seen.sick && crowded(seen.kind)) {
            self.near(sick.at, 110.0, |other| {
                if found.is_none() && other.kind != sick.kind && !other.sick && crowded(other.kind) && self.who(other.id).is_some_and(|a| a.immune_until < self.time && a.health > 60.0) {
                    found = Some((sick.kind, other.id, other.kind, other.at));
                }
            });
            if found.is_some() {
                break;
            }
        }
        let Some((from, id, to, at)) = found else { return false };
        if !self.rng.chance(0.3) {
            return false;
        }
        self.begin(Omen::Leap, at, None);
        let time = self.time;
        if let Some(a) = self.who_mut(id) {
            (a.sick_until, a.immune_until) = (time + 55.0, time + 400.0);
        }
        self.turn(Turn::Leap { id, from, to });
        true
    }

    /// As a summer begins, the spring behind it decides: full lakes may overflow for a year, low ones shrink for one.
    fn waters(&mut self) -> bool {
        let year = Sky::year(self.time);
        let (season, through) = Sky::season(self.time);
        if season != 1 || through > 0.3 || self.fate.waters_year == year || self.fate.waters_until.is_some() {
            return false;
        }
        self.fate.waters_year = year;
        let flood = self.sky.level > 0.3;
        if !(flood || self.sky.level < 0.2) || !self.may(Omen::Waters) || !self.hale() || !self.rng.chance(0.45) {
            return false;
        }
        let herd = self.largest_herd();
        let at = self.water_near(herd, 0, &[]).unwrap_or(herd);
        self.begin(Omen::Waters, at, None);
        self.sky.tide = if flood { HIGH } else { LOW };
        self.fate.waters_until = Some(self.time + f64::from(YEAR));
        self.turn(Turn::WatersStray { flood, at });
        true
    }

    /// The year of the waters ends: the lakes are never quite what they were, and a flood leaves its silt.
    fn follow_waters(&mut self) {
        if self.fate.waters_until.is_none_or(|until| self.time < until) {
            return;
        }
        self.fate.waters_until = None;
        let flood = self.sky.tide > 0.0;
        self.sky.tide = 0.0;
        self.sky.bed = (self.sky.bed + if flood { BED } else { -BED }).clamp(-BED_AT_MOST, BED_AT_MOST);
        if flood {
            let banks: Vec<Vec2> = self.scratch.water.values().flatten().filter(|spot| spot.dries_at > 0.1).map(|spot| spot.at).collect();
            for bank in banks {
                self.enrich(bank, 150.0, 0.12);
            }
        }
        let herd = self.largest_herd();
        let at = self.water_near(herd, 0, &[]).unwrap_or(herd);
        self.turn(Turn::WatersBack { flood, at });
    }

    /// Whether a comet may fall there: no one's animal, no more than a few of any, none of a kind that is few, and
    /// nothing that took years to grow.
    fn spares(&self, at: Vec2) -> bool {
        let (mut near, mut dear) = (0, false);
        self.near(at, 330.0, |seen| {
            near += 1;
            dear |= self.count(seen.kind) <= 2 * FEW || self.who(seen.id).is_some_and(|a| a.ward.is_some() || !a.tale.title.is_empty());
        });
        near <= 3 && !dear && !self.places.sites.iter().any(|site| matches!(site.what, Sort::GreatTree | Sort::CraterLake | Sort::Glade) && site.at.distance(at) < 500.0)
    }

    /// A comet: seen for a while, and then it falls where it harms hardly anyone, or passes by.
    pub(crate) fn comet(&mut self, called: bool) -> bool {
        if self.fate.comet.is_some() || !self.may(Omen::Comet) || !self.sound() {
            return false;
        }
        let mut place = None;
        for _ in 0..24 {
            let at = self.anywhere();
            if self.spares(at) {
                place = Some(at);
                break;
            }
        }
        let strikes = place.is_some() && self.rng.chance(0.65);
        let at = place.unwrap_or_else(|| self.middle());
        self.begin(Omen::Comet, at, None);
        self.fate.comet = Some(Comet { at, seen: self.time, falls: self.time + SEEN_FOR, strikes, fled: false });
        self.turn(Turn::Comet { called, at });
        true
    }

    fn follow_comet(&mut self) {
        let Some(comet) = self.fate.comet.clone() else { return };
        if comet.strikes && !comet.fled && self.time >= comet.falls - FLIGHT {
            if let Some(comet) = &mut self.fate.comet {
                comet.fled = true;
            }
            let mut close = Vec::new();
            self.near(comet.at, 700.0, |seen| close.push((seen.id, seen.at)));
            for (id, at) in close {
                let away = (at - comet.at).normalize_or(Vec2::from_angle(id as f32 * 2.4));
                let to = self.nearest_land(comet.at + away * 950.0, 400.0).unwrap_or(at);
                self.send(id, to, true, FLIGHT + 3.0);
            }
            self.turn(Turn::CometFeared { at: comet.at });
        }
        if self.time < comet.falls {
            return;
        }
        self.fate.comet = None;
        // Looked at once more: someone's animal may have come there meanwhile.
        if !(comet.strikes && self.spares(comet.at) && self.cast(Power::Meteor, None, NATURE, comet.at).is_ok()) {
            self.turn(Turn::CometPassed);
        }
    }

    /// The lakes are all but dry, and hunters and prey have come to one water: while the want lasts they drink there
    /// side by side.
    fn truce(&mut self) -> bool {
        if self.sky.level > -0.45 || self.fate.truce.is_some() || !self.may(Omen::Truce) {
            return false;
        }
        let drinking = |a: &&Animal| a.doing == Doing::Drink && a.goal.distance(a.at) < 400.0;
        let shores: Vec<Vec2> = self.animals.iter().filter(drinking).map(|a| a.goal).collect();
        if shores.is_empty() {
            return false;
        }
        let at = shores[self.rng.below(shores.len())];
        let mut about = BTreeMap::new();
        self.near(at, TRUCE, |seen| *about.entry(seen.kind).or_insert(0_u32) += 1);
        let most = |hunts: bool| about.iter().filter(|(kind, _)| kind.life().prey.is_empty() != hunts).max_by_key(|(_, count)| **count).map(|(kind, count)| (*kind, *count));
        let (Some((hunters, _)), Some((prey, count))) = (most(true), most(false)) else { return false };
        if count < 3 {
            return false;
        }
        self.begin(Omen::Truce, at, None);
        self.fate.truce = Some(Truce { at, wide: TRUCE, until: self.time + 100.0, feast: false });
        self.turn(Turn::Truce { hunters, prey, at });
        true
    }

    fn follow_truce(&mut self) {
        let Some(truce) = &self.fate.truce else { return };
        let (over, feast) = (self.time >= truce.until || (!truce.feast && self.sky.level > -0.3), truce.feast);
        if over {
            self.fate.truce = None;
            if !feast {
                self.turn(Turn::TruceOver);
            }
        }
    }

    /// The range is bare under most herds at once: they set out together for the best grass that most of them have a dry
    /// way to. One bare herd alone walks by itself (`saga`).
    fn set_forth(&mut self) -> bool {
        // Not late in a year: whoever is on the way when the frost comes does not come through it.
        let (season, through) = Sky::season(self.time);
        if season == 3 || (season == 2 && through > 0.3) || !(self.tick / TICKS).is_multiple_of(3) || self.fate.exodus() || self.on_a_trek() || !self.may(Omen::Exodus) || !self.sound() {
            return false;
        }
        let herds: Vec<(u32, Vec2, bool)> = self.scratch.groups.iter().filter(|(_, (kind, _, size))| *kind == Kind::Deer && *size >= 5).map(|(herd, (_, middle, _))| (*herd, *middle, self.sward(*middle) < STUBBLE + 0.16)).collect();
        let bare: Vec<(u32, Vec2)> = herds.iter().filter(|(.., bare)| *bare).map(|(herd, middle, _)| (*herd, *middle)).collect();
        if bare.len() < 3 || bare.len() * 2 < herds.len() {
            return false;
        }
        let mut best: Option<(usize, f32, Vec2, Vec<u32>)> = None;
        for _ in 0..14 {
            let to = self.anywhere();
            let grass = self.sward(to);
            if grass < STUBBLE + 0.3 {
                continue;
            }
            let walk: Vec<u32> = bare.iter().filter(|(_, from)| (600.0..WALK).contains(&from.distance(to)) && self.dry_way(*from, to)).map(|(herd, _)| *herd).take(4).collect();
            if walk.len() >= 2 && best.as_ref().is_none_or(|(many, green, ..)| (walk.len(), grass) > (*many, *green)) {
                best = Some((walk.len(), grass, to, walk));
            }
        }
        let Some((many, _, to, walk)) = best else { return false };
        let first = self.animals.iter().filter(|a| walk.contains(&a.group) && a.female && a.grown()).max_by(|a, b| a.age.total_cmp(&b.age)).map(|a| (a.id, a.name().to_owned()));
        let Some((leader, name)) = first else { return false };
        let count = self.animals.iter().filter(|a| walk.contains(&a.group)).count();
        self.begin(Omen::Exodus, to, None);
        let places = walk.into_iter().enumerate().map(|(n, herd)| {
            // Apart, or they would have it as bare as what they left.
            let place = to + Vec2::from_angle(n as f32 * std::f32::consts::TAU / many as f32) * 420.0;
            (herd, self.nearest_land(place, 300.0).filter(|place| self.dry_way(to, *place)).unwrap_or(to))
        });
        let herds = places.collect();
        self.fate.exodus = Some(Exodus { herds, leader, until: self.time + f64::from(1.7 * WALK / Kind::Deer.life().walk) });
        self.turn(Turn::Exodus { id: leader, name, herds: many, count });
        true
    }

    /// A second of the great walk: whoever is not there yet is led on, and only the one in front is named.
    fn follow_exodus(&mut self) {
        let Some(exodus) = self.fate.exodus.clone() else { return };
        let (mut there, mut on_the_way) = (Vec::new(), Vec::new());
        for a in &self.animals {
            let Some(to) = exodus.herds.get(&a.group) else { continue };
            if a.at.distance(*to) < 340.0 {
                there.push(a.id);
            } else if a.hunger < 70.0 {
                on_the_way.push((a.id, *to));
            }
        }
        let (count, all) = (there.len(), there.len() + on_the_way.len());
        if self.time > exodus.until || self.sky.has(Force::Frost) || count * 3 >= all * 2 {
            self.fate.exodus = None;
            if let Some(id) = there.iter().find(|id| **id == exodus.leader).or_else(|| there.first()) {
                self.turn(Turn::ExodusEnds { id: *id, count });
            }
            return;
        }
        for (id, to) in on_the_way {
            self.send(id, to + Vec2::from_angle(id as f32 * 2.4) * (40.0 + (id % 9) as f32 * 24.0), false, 2.0);
        }
        self.write_name(exodus.leader, 3.0);
    }

    /// A round number of years: no one hunts for a while, and the first land blooms.
    fn birthday(&mut self) -> bool {
        let years = Sky::year(self.time) - 1;
        if self.fate.birthday == years || !round_age(years) || !self.may(Omen::Birthday) {
            return false;
        }
        self.fate.birthday = years;
        let at = self.middle();
        self.begin(Omen::Birthday, at, None);
        self.fate.truce = Some(Truce { at, wide: EVERYWHERE, until: self.time + 40.0, feast: true });
        self.enrich(Land::hex_middle(self.land.home_hex()), HEX, 0.25);
        self.turn(Turn::Birthday { years, at });
        true
    }

    /// Whether one of the dead lived longer than any before it.
    pub(crate) fn outlived(&mut self, a: &Animal) {
        if self.fate.longest.as_ref().is_none_or(|longest| a.age > longest.age) {
            self.fate.longest = Some(Longest { name: a.name().to_owned(), kind: a.kind, female: a.female, age: a.age });
        }
    }

    /// What is said of a world that has ended, after the news of its end. One that lived a year or two has nothing
    /// to be said of it.
    pub(crate) fn epitaph(&mut self) {
        let years = Sky::year(self.time) - 1;
        if years < 2 {
            return;
        }
        let mut lines = vec![format!("Мир №{} прожил {}", self.number, years_of(u64::from(years)))];
        if let Some(Longest { name, kind, female, age }) = &self.fate.longest {
            let lived = ((age / YEAR) as u64).max(1);
            lines.push(format!("Дольше всех {} {} {name}: {}", if *female { "жила" } else { "жил" }, called(*kind, *female), years_of(lived)));
        }
        let mut keepers: Vec<(u16, &str)> = self.lines.values().map(|line| (line.generation, line.shown.as_str())).collect();
        keepers.sort_by_key(|keeper| std::cmp::Reverse(*keeper));
        let mut names: Vec<&str> = keepers.into_iter().map(|(_, shown)| shown).filter(|shown| !shown.is_empty()).collect();
        names.dedup();
        names.truncate(4);
        if !names.is_empty() {
            lines.push(format!("В новый мир идут их роды: {}", names.join(", ")));
        }
        for line in lines {
            self.turn(Turn::Epitaph(line));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animal::{Cause, Genes};
    use crate::DT;
    use island_core::SECTOR_CELLS;

    fn turns(world: &mut World, seconds: f64) -> Vec<Turn> {
        let mut turns = Vec::new();
        for _ in 0..(seconds / f64::from(DT)).round() as u32 {
            world.step();
            turns.extend(world.events.drain(..).filter_map(|event| if let Event::Turn(turn) = event { Some(turn) } else { None }));
        }
        turns
    }

    fn sorts(turns: &[Turn]) -> Vec<&'static str> {
        turns.iter().map(Turn::sort).collect()
    }

    /// The world at a time of its calendar, without the turn of a season being made much of.
    fn at_time(world: &mut World, time: f64) {
        world.time = time;
        world.season = Sky::season(time).0;
        world.fate.quiet = f64::MAX;
        world.look();
    }

    fn put(world: &mut World, kind: Kind, at: Vec2, group: u32, female: bool) -> u32 {
        let genes = Genes::first(&mut world.rng);
        let spot = world.land_near(at, 60.0);
        world.spawn(kind, spot, 400.0, group, genes, female)
    }

    /// A world that is well: enough of every kind.
    fn thrive(world: &mut World) {
        for kind in Kind::ALL {
            world.settle(kind, (2 * FEW).saturating_sub(world.count(kind)) as usize, None);
        }
        world.mood = 90.0;
        world.look();
    }

    #[test]
    fn a_pack_hunts_under_a_full_moon_and_takes_no_more_than_three() {
        let mut world = World::new(7, 1);
        at_time(&mut world, 3.5 * DAY - 12.0);
        world.sky.spell = Spell::Clear;
        assert!(world.full_moon() && world.signs().moon > 0.3);
        assert!(world.moonrise(), "{:?}", world.counts());
        let pack = world.fate.moon.as_ref().expect("a hunt").pack;
        assert!(world.fate.moonlit() && world.animals.iter().filter(|a| a.group == pack && a.grown()).all(|a| a.hunger >= 48.0));
        assert!(!world.moonrise(), "one at a time, and it rests");
        (0..5).for_each(|_| world.fate.struck(pack));
        world.fate.struck(pack + 999);
        let told = turns(&mut world, 1.5);
        assert!(matches!(told[..], [Turn::MoonRises { .. }, Turn::MoonSets { taken: 5, .. }]), "{told:?}");
        assert!(!world.animals.iter().any(|a| a.group == pack && a.doing == Doing::Hunt));
        // Another night the moon is not full.
        world.time += DAY;
        assert!(!world.full_moon());
    }

    #[test]
    fn in_a_truce_a_starving_wolf_lets_the_deer_beside_it_be() {
        let killed = |truce: bool| {
            let mut world = World::new(7, 1);
            let at = world.animals.iter().find(|a| a.kind == Kind::Deer).expect("a deer").at;
            world.animals.clear();
            at_time(&mut world, 20.0);
            for n in 0..6 {
                put(&mut world, Kind::Deer, at, 1, n % 2 == 0);
            }
            for _ in 0..3 {
                put(&mut world, Kind::Wolf, at, 2, false);
            }
            world.look();
            for wolf in world.animals.iter_mut().filter(|a| a.kind == Kind::Wolf) {
                wolf.hunger = 75.0;
            }
            if truce {
                world.fate.truce = Some(Truce { at, wide: EVERYWHERE, until: world.time + 60.0, feast: true });
            }
            turns(&mut world, 58.0);
            (world.tally.kills, world.fate.truce.is_some())
        };
        assert_eq!(killed(true), (0, true));
        assert!(killed(false).0 > 0);
    }

    #[test]
    fn hunters_and_prey_at_the_last_water_make_a_truce_until_the_rain() {
        let mut world = World::new(7, 1);
        at_time(&mut world, 30.0);
        let deer = world.animals.iter().find(|a| a.kind == Kind::Deer).map(|a| a.at).expect("a deer");
        let shore = world.water_near(deer, 0, &[]).expect("water");
        for n in 0..5 {
            put(&mut world, Kind::Deer, shore, 1, n % 2 == 0);
        }
        put(&mut world, Kind::Fox, shore, 0, true);
        world.look();
        for a in world.animals.iter_mut().rev().take(6) {
            (a.doing, a.goal) = (Doing::Drink, shore);
        }
        let before: Vec<u32> = world.animals.iter().rev().take(6).map(|a| a.id).collect();
        world.animals.retain(|a| before.contains(&a.id));
        world.look();
        assert!(!world.truce(), "there is water enough");
        world.sky.level = -0.7;
        assert!(world.truce());
        assert!(world.at_peace(shore) && !world.at_peace(shore + Vec2::new(900.0, 0.0)));
        world.sky.level = 0.4;
        let told = turns(&mut world, 1.5);
        assert_eq!(sorts(&told), ["truce", "truce over"]);
        assert!(matches!(told[0], Turn::Truce { hunters: Kind::Fox, prey: Kind::Deer, .. }));
    }

    #[test]
    fn herds_on_bare_land_set_forth_together_and_come_to_grass() {
        // Not every land has a dry way from so many places to one.
        let walked = (1..=8).any(|seed| {
            let mut world = World::new(seed, 1);
            at_time(&mut world, 20.0);
            for grass in world.grass.values_mut().flatten().filter(|sward| **sward > 0.0) {
                *grass = 0.9;
            }
            let herds: Vec<Vec2> = world.scratch.groups.values().filter(|group| group.0 == Kind::Deer).map(|group| group.1).collect();
            for (sector, grass) in &mut world.grass {
                for (index, sward) in grass.iter_mut().enumerate() {
                    let (column, row) = (index as i32 % SECTOR_CELLS, index as i32 / SECTOR_CELLS);
                    let at = Land::middle_of((sector.0 * SECTOR_CELLS + column, sector.1 * SECTOR_CELLS + row));
                    if herds.iter().any(|herd| herd.distance(at) < 500.0) {
                        *sward = sward.min(0.2);
                    }
                }
            }
            world.tick = 0;
            if !(0..30).any(|_| world.set_forth()) {
                return false;
            }
            world.follow_exodus();
            let walking: Vec<&Animal> = world.animals.iter().filter(|a| a.tale.led.is_some()).collect();
            let named = walking.iter().filter(|a| world.noted(a)).count();
            assert!(walking.len() >= 10 && named <= 1, "{named} names over {} that walk", walking.len());
            let told = turns(&mut world, 130.0);
            assert!(matches!(told.first(), Some(Turn::Exodus { herds: 2.., count: 10.., .. })), "{told:?}");
            assert!(!world.fate.exodus(), "it has an end");
            told.iter().any(|turn| matches!(turn, Turn::ExodusEnds { count: 10.., .. }))
        });
        assert!(walked);
    }

    #[test]
    fn a_leader_of_years_is_mourned_and_its_child_goes_first() {
        let mut world = World::new(7, 1);
        let at = world.animals.iter().find(|a| a.kind == Kind::Deer).expect("a deer").at;
        world.animals.clear();
        at_time(&mut world, 5000.0);
        let old = put(&mut world, Kind::Deer, at, 1, true);
        for n in 0..8 {
            put(&mut world, Kind::Deer, at, 1, n % 2 == 0);
        }
        world.look();
        // The mightiest doe by far, and her daughter the weakest.
        world.who_mut(old).expect("the leader").genes.size = 1.4;
        let daughter = world.animals.iter().rev().find(|a| a.female).expect("a doe").id;
        let child = world.who_mut(daughter).expect("a doe");
        (child.past.mother, child.genes.size) = (old, 0.7);
        world.tick = 0;
        world.reign();
        assert_eq!(world.fate.reigns[&1].id, old);
        world.time += REIGN + 1.0;
        world.reign();
        assert!(world.events.is_empty(), "she leads still");
        let leader = world.who_mut(old).expect("the leader");
        (leader.health, leader.cause) = (0.0, Cause::Age);
        world.bury();
        world.look();
        world.events.clear();
        world.reign();
        let Some(Event::Turn(Turn::Succession { heir, own: true, pack: false, old: (_, true), years: 1 })) = world.events.first() else { panic!("{:?}", world.events) };
        assert_eq!((heir.0, world.fate.reigns[&1].id), (daughter, daughter));
        assert!(world.animals.iter().filter(|a| a.tale.led.is_some()).count() >= 6, "they come to where she fell");
        assert_eq!(world.animals.iter().filter(|a| world.noted(a)).map(|a| a.id).collect::<Vec<_>>(), [daughter], "only the heir is named");
    }

    #[test]
    fn a_sickness_leaps_between_kinds_that_are_crowded_and_no_others() {
        let mut world = World::new(7, 1);
        at_time(&mut world, 30.0);
        thrive(&mut world);
        let at = world.animals.iter().find(|a| a.kind == Kind::Deer).expect("a deer").at;
        for kind in [Kind::Hare, Kind::Deer] {
            let room = (world.room(kind) as usize).saturating_sub(world.count(kind) as usize);
            (0..room).for_each(|n| {
                put(&mut world, kind, at, 1, n % 2 == 0);
            });
            world.look();
        }
        let ill = world.animals.iter().rev().find(|a| a.kind == Kind::Deer).expect("a deer").id;
        let until = world.time + 60.0;
        world.who_mut(ill).expect("a deer").sick_until = until;
        world.look();
        let leapt = |world: &mut World| (0..40).any(|_| world.leap());
        world.mood = 30.0;
        assert!(!leapt(&mut world), "not upon a world that is badly off");
        world.mood = 80.0;
        assert!(leapt(&mut world));
        assert!(matches!(world.events[..], [Event::Turn(Turn::Leap { from: Kind::Deer, .. })]), "{:?}", world.events);
        assert!(world.animals.iter().any(|a| a.kind != Kind::Deer && a.sick_until > world.time));
        assert!(!leapt(&mut world), "it rests");
    }

    #[test]
    fn a_year_of_high_water_ends_and_leaves_the_lakes_wider_and_one_of_low_water_narrower() {
        for (level, bed) in [(0.6, BED), (-0.2, -BED)] {
            let mut world = World::new(7, 1);
            at_time(&mut world, 0.26 * f64::from(YEAR));
            world.sky.level = level;
            assert!(!(0..60).any(|_| {
                world.fate.waters_year = 0;
                world.waters()
            }), "not upon a single pack");
            thrive(&mut world);
            let began = (0..60).any(|_| {
                world.fate.waters_year = 0;
                world.waters()
            });
            assert!(began && world.sky.tide.signum() == bed.signum());
            assert!(!world.waters(), "asked once a year");
            for _ in 0..3000 {
                let time = world.time;
                world.sky.step(time, &mut world.rng);
            }
            assert!((-0.85..0.9).contains(&world.sky.level) && (world.sky.level > 0.0) == (bed > 0.0), "{}", world.sky.level);
            world.events.clear();
            world.time += f64::from(YEAR);
            world.follow_waters();
            assert_eq!((world.sky.tide, world.sky.bed), (0.0, bed));
            assert!(matches!(world.events[..], [Event::Turn(Turn::WatersBack { .. })]));
            for _ in 0..9 {
                (world.sky.tide, world.fate.waters_until) = (bed.signum() * HIGH, Some(0.0));
                world.follow_waters();
            }
            assert!(world.sky.bed.abs() <= BED_AT_MOST, "never without end");
        }
    }

    #[test]
    fn a_comet_is_seen_first_and_falls_where_it_harms_hardly_anyone() {
        let (mut fell, mut passed) = (0, 0);
        for seed in 1..=6 {
            let mut world = World::new(seed, 1);
            at_time(&mut world, 30.0);
            let wards: Vec<u32> = world.animals.iter().step_by(9).map(|a| a.id).collect();
            for id in &wards {
                assert!(world.adopt(&format!("tg:{id}"), "Аня", *id));
            }
            assert!(world.comet(false) && !world.comet(false));
            assert!(world.signs().comet > 0.0);
            let mut struck = 0;
            let mut told = Vec::new();
            for _ in 0..740 {
                world.step();
                for event in world.events.drain(..) {
                    match event {
                        Event::Died { cause: Cause::Meteor, ward, .. } => {
                            assert_eq!(ward, None, "seed {seed}");
                            struck += 1;
                        }
                        Event::Turn(turn) => told.push(turn),
                        Event::Cast { power: Power::Meteor, by, .. } => {
                            assert_eq!(by, NATURE);
                            fell += 1;
                        }
                        _ => {}
                    }
                }
            }
            assert!(struck <= 3, "seed {seed}: {struck}");
            passed += told.iter().filter(|turn| matches!(turn, Turn::CometPassed)).count();
            assert!(world.fate.comet.is_none() && world.signs().comet == 0.0);
        }
        assert_eq!(fell + passed, 6);
        assert!(fell > 0, "none of six fell");
    }

    #[test]
    fn who_is_born_under_a_rainbow_is_strong_and_remembers_it() {
        let mut world = World::new(7, 1);
        at_time(&mut world, 30.0);
        world.rainbow(None);
        assert_eq!(world.births.len(), 3);
        let first = world.next_id;
        turns(&mut world, 0.2);
        let young: Vec<&Animal> = world.animals.iter().filter(|a| a.id >= first).collect();
        assert_eq!(young.len(), 3);
        assert!(young.iter().all(|a| a.immune_until > world.time + 400.0 && a.nurture > 1.1 && a.past.times(&Moment::Rainbow) == 1));
        assert!(world.life(young[0].id).is_some_and(|story| story.lines[0].contains("под радугой")));
    }

    #[test]
    fn a_birthday_is_kept_once_and_no_one_hunts_on_it() {
        let mut world = World::new(7, 1);
        world.time = 5.0 * f64::from(YEAR) + 3.0;
        assert!(world.birthday() && !world.birthday());
        assert!(world.at_peace(Vec2::new(-5000.0, 9000.0)));
        world.time += f64::from(YEAR);
        assert!(!world.birthday(), "six is no round number");
        assert_eq!([1, 5, 10, 25, 50, 75, 150].map(round_age), [false, true, true, true, true, false, true]);
    }

    #[test]
    fn what_is_switched_off_never_begins_and_what_is_on_its_way_is_saved() {
        let mut world = World::new(7, 1);
        world.fate.off = Omen::ALL.into_iter().collect();
        world.sky.bring(Force::Drought, 1e9);
        assert_eq!(turns(&mut world, 300.0), []);
        let mut world = World::new(7, 1);
        at_time(&mut world, 30.0);
        assert!(world.comet(false));
        world.rainbow(None);
        turns(&mut world, 5.0);
        let mut back = World::load(&world.save()).expect("a save");
        assert_eq!(back.fate, world.fate);
        turns(&mut world, 80.0);
        turns(&mut back, 80.0);
        assert_eq!(back.save(), world.save());
        for (n, omen) in Omen::ALL.into_iter().enumerate() {
            assert_eq!((omen as usize, Omen::of(omen.id())), (n, Some(omen)));
        }
    }

    #[test]
    fn a_world_that_has_ended_is_given_its_due() {
        let mut world = World::new(7, 3);
        let id = world.animals[0].id;
        assert!(world.adopt("tg:1", "Аня", id));
        world.epitaph();
        assert!(!world.events.iter().any(|event| matches!(event, Event::Turn(_))), "it is too young");
        world.time = 212.4 * f64::from(YEAR);
        let mut old = world.animals[0].clone();
        old.age = 3.2 * YEAR;
        world.outlived(&old);
        world.events.clear();
        world.epitaph();
        let lines: Vec<String> = world.events.iter().filter_map(|event| crate::tell::tell(event, &world)).map(|(text, _)| text).collect();
        assert_eq!((lines.len(), lines[0].as_str(), lines[2].as_str()), (3, "Мир №3 прожил 212 лет", "В новый мир идут их роды: Аня"));
        assert!(lines[1].starts_with("Дольше всех жил") && lines[1].ends_with("3 года"), "{lines:?}");
    }

    #[test]
    fn every_omen_reads_well_and_fits_the_banner() {
        let (at, name, shown) = (Vec2::ZERO, "Лебёдушка".to_owned(), "Константин Константинопо".to_owned());
        let mut all = vec![
            Turn::MoonRises { id: 1, name: name.clone(), count: 9 }, Turn::MoonSets { at, taken: 0 }, Turn::MoonSets { at, taken: 3 },
            Turn::Comet { called: true, at }, Turn::Comet { called: false, at }, Turn::CometFeared { at }, Turn::CometPassed,
            Turn::Rainbow { by: None, at }, Turn::Rainbow { by: Some((shown.clone(), shown.clone())), at }, Turn::TruceOver, Turn::Birthday { years: 50, at },
            Turn::Weathered { by: None }, Turn::Weathered { by: Some(shown.clone()) }, Turn::GladeOpens, Turn::GladeFound { by: Some(shown.clone()), one: None, at }, Turn::GladeCloses, Turn::Spirit { id: 1 }, Turn::SpiritFound { id: 1, by: shown.clone() },
            Turn::Exodus { id: 1, name: name.clone(), herds: 6, count: 112 }, Turn::ExodusEnds { id: 1, count: 98 }, Turn::SpiritGone { found: true }, Turn::SpiritGone { found: false }, Turn::Stars { at },
        ];
        for yes in [true, false] {
            all.extend([Turn::WatersStray { flood: yes, at }, Turn::WatersBack { flood: yes, at }, Turn::Tame { id: 1, name: name.clone(), pack: yes }]);
            for she in [true, false] {
                all.extend([true, false].map(|own| Turn::Succession { heir: (1, name.clone(), she), own, pack: yes, old: ("Багульник".to_owned(), yes), years: 3 }));
            }
        }
        for kind in Kind::ALL {
            all.extend([Turn::Loved { id: 1, kind }, Turn::Cursed { id: 1, kind }, Turn::Saviour { kind, by: shown.clone(), at }, Turn::GladeFound { by: None, one: Some((kind, name.clone(), true)), at }]);
            all.extend(Kind::ALL.map(|to| Turn::Leap { id: 1, from: kind, to }));
            all.push(Turn::Truce { hunters: Kind::Wolf, prey: kind, at });
        }
        all.extend([100, 300].map(|count| Turn::Hundredth { id: 1, name: name.clone(), count, key: "tg:1".to_owned(), shown: shown.clone() }));
        all.extend([Face::Plague, Face::Bare, Face::Dry].map(|face| Turn::Reckoning { face, at }));
        for turn in &all {
            let (text, tone) = turn.words();
            assert!(text.chars().count() <= 135 && !text.contains("  ") && !text.contains("()"), "{text}");
            assert!(["good", "bad", "gold", "plain"].contains(&tone));
            if let Some((_, _, wide, seconds, caption)) = turn.view() {
                assert!((0.3..1.6).contains(&wide) && seconds >= 8.0 && caption.chars().count() <= 48, "{caption}");
            }
        }
        let said = |turn: Turn| turn.words().0;
        assert_eq!(said(Turn::Succession { heir: (1, name, true), own: true, pack: true, old: ("Клык".to_owned(), false), years: 2 }), "Клык вёл стаю 2 года и больше не вернётся. Теперь впереди его дочь Лебёдушка");
        assert_eq!(said(Turn::Leap { id: 1, from: Kind::Deer, to: Kind::Hare }), "Мор перекинулся с оленей на зайцев. Исцеление поможет всем сразу");
    }
}
