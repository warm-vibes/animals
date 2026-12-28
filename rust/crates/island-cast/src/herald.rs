//! The island's own newspaper: a channel where the bot is an administrator. It tells there of the island's great
//! moments by itself, a few a day and never two close together, each with a picture of the island as it was at
//! that moment and a way in; and it keeps one post at the top with how the island is today.
//!
//! The channel is learnt when an admin of ours makes the bot an administrator of it, or is named on the page or in
//! `CHANNEL_ID`. Off until the admins turn it on. All that is said is made here of what the world and the book
//! say; nothing is posted from here directly, `outbox` carries it.

use crate::art::Spot;
use crate::call::FEW;
use crate::hub::{unix, Hub, Now, Stretch};
use crate::outbox::{self, Letter, MOMENT, NOTE, PIN};
use crate::pay::Book;
use crate::push::last_of;
use island_core::feed::Said;
use island_core::Kind;
use island_world::deed::Deed;
use island_world::tell::capital;
use island_world::{words, Power};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::Path;
use std::sync::mpsc::SyncSender;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::oneshot;

/// How often the world is looked at.
const LOOK: Duration = Duration::from_secs(2);
/// From a moment to its picture: a fire has spread by then, and the feed has told of it.
const SETTLES: Duration = Duration::from_secs(4);
/// The picture of a moment is waited for so long.
const DRAWN: Duration = Duration::from_secs(40);
/// Moments told of in a day at most, of all sorts and of one.
const A_DAY: usize = 5;
const OF_A_SORT: usize = 2;
/// Seconds between two moments: for the great ones, and for the rest.
const GAPS: (u64, u64) = (3600, 9000);
/// Seconds after a world's end in which the birth of the next may follow it at once.
const REBIRTH: u64 = 600;
/// The hours of the day in Moscow in which the channel speaks, and from when its top post is told anew.
const HOURS: std::ops::Range<u64> = 9..23;
const PIN_FROM: u64 = 10;
/// Stars from which a deed is told of with who did it.
const LARGE: u32 = 100;
/// Seconds a moment may wait to be sent, and the top post.
const LIVES: (u64, u64) = (1800, 6 * 3600);

/// Where the bot posts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Channel {
    pub id: i64,
    #[serde(default)]
    pub title: String,
}

/// The day and the hour in Moscow.
const fn moscow(now: u64) -> (u64, u64) {
    let there = now + 3 * 3600;
    (there / 86_400, there / 3600 % 24)
}

/// The channel the bot is in, whether or not it is to speak there.
#[must_use]
pub fn channel(book: &Book) -> Option<Channel> {
    serde_json::from_str(&book.get("channel")?).ok()
}

/// Makes a channel the island's; what went wrong with one before is forgotten.
pub fn hook(book: &Book, id: i64, title: &str) -> bool {
    if channel(book).is_some_and(|known| known.id != id) {
        loose_is(book, "");
    }
    pin_again(book);
    book.set("herald_err", "") && book.set("channel", &serde_json::to_string(&Channel { id, title: title.to_owned() }).unwrap_or_default())
}

/// The channel from the server's own settings, used until an admin names one or takes it away.
pub fn hook_env(book: &Book, given: &str) {
    if let (Ok(id), None) = (given.trim().parse::<i64>(), book.get("channel")) {
        hook(book, id, "");
    }
}

pub fn unhook(book: &Book) -> bool {
    book.give_up_waiting(MOMENT, "no channel");
    book.give_up_waiting(PIN, "no channel");
    book.set("channel", "")
}

/// Turns the posts on or off; false when that could not be written.
pub fn switch(book: &Book, on: bool) -> bool {
    pin_again(book);
    book.set("herald_err", "") && book.set("herald", if on { "1" } else { "" })
}

/// An admin has seen to the channel: the top post that failed today, or that could not be put at the top, is
/// made again and not only tomorrow.
fn pin_again(book: &Book) {
    book.pin_anew(!loose(book).is_empty());
}

#[must_use]
pub fn on(book: &Book) -> bool {
    book.get("herald").is_some_and(|on| on == "1")
}

/// Telegram's words for why the channel takes nothing from the bot; empty when it does.
#[must_use]
pub fn trouble(book: &Book) -> String {
    book.get("herald_err").unwrap_or_default()
}

/// Telegram's words for why the channel's post is not at its top; empty when it is. The posts go on without.
#[must_use]
pub fn loose(book: &Book) -> String {
    book.get("pin_err").unwrap_or_default()
}

pub fn loose_is(book: &Book, said: &str) {
    book.set("pin_err", said);
}

/// The channel does not take the bot's posts: it is let be until an admin sees to it.
pub fn shut(book: &Book, said: &str) {
    book.set("herald_err", said);
    book.give_up_waiting(MOMENT, "shut");
    book.give_up_waiting(PIN, "shut");
}

/// The channel to post to just now: there is one, the admins turned the posts on, the channel takes them, and
/// there is a way into the island to lead to.
#[must_use]
pub fn open(book: &Book) -> Option<Channel> {
    (on(book) && trouble(book).is_empty() && book.door().is_some()).then(|| channel(book)).flatten()
}

/// The message at the top of a channel, by its number.
#[must_use]
pub fn pinned(book: &Book, chat: i64) -> Option<i64> {
    let (of, message) = book.get("pinned").and_then(|note| note.split_once(' ').map(|(of, message)| (of.to_owned(), message.to_owned())))?;
    if of == chat.to_string() { message.parse().ok() } else { None }
}

pub fn pin_is(book: &Book, chat: i64, message: i64) {
    book.set("pinned", &format!("{chat} {message}"));
}

/// The bot was let into a channel, or put out of one, as Telegram's `my_chat_member` tells it. Only an admin of
/// ours makes a channel the island's: anyone may add a bot to theirs. And one the island has already is not left for
/// another because the bot was let into that too: which it is to be is said on the page.
pub fn member(book: &Book, admins: &[i64], change: &Value) {
    let (Some(id), Some(status)) = (change["chat"]["id"].as_i64(), change["new_chat_member"]["status"].as_str()) else { return };
    let known = channel(book).is_some_and(|channel| channel.id == id);
    if status == "administrator" {
        let by = change["from"]["id"].as_i64().unwrap_or(0);
        if !admins.contains(&by) {
            return;
        }
        let title = change["chat"]["title"].as_str().unwrap_or_default();
        let note = |text: String| book.post(&Letter { key: format!("note:{by}:{id}:{}", unix()), sort: NOTE, chat: by, text, until: unix() + 3600, ..Letter::default() });
        if let Some(kept) = channel(book).filter(|kept| kept.id != id) {
            let kept = if kept.title.is_empty() { kept.id.to_string() } else { kept.title };
            note(format!("Я теперь админ и в канале «{title}», а посты острова по-прежнему идут в «{kept}». Сменить канал можно на острове, в листе «Эфир»."));
            return;
        }
        if hook(book, id, title) && !known {
            println!("herald: the channel {id} is the island's");
            note(format!("Канал «{title}» подключён. Посты острова включаются на острове, в листе «Эфир»."));
        }
    } else if known {
        println!("herald: the bot is no longer an administrator of its channel");
        unhook(book);
    }
}

/// Something worth telling of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Moment {
    End { number: u32, year: u32 },
    Born { number: u32 },
    Hell,
    Golden,
    Gone(Kind),
    /// A kind's last few.
    Few(Kind, u32),
    /// A new breed, a legend: whatever the world itself tells of in gold, in its own words.
    /// With the world and the number of that piece of news.
    Marvel(String, (u32, u64)),
    /// A viewer's large deed: the order, the name they show, what was carried out.
    Deed { order: String, by: String, did: Did },
}

/// What a viewer paid for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Did {
    Power(Power, Option<Kind>),
    /// A card of the living deck, by its name and what it does, as it was sold.
    Card { name: String, does: String },
}

/// Whether Telegram could make a link of something in these words: a channel's post is read by all, and a place
/// in it for an address is not for sale.
pub(crate) fn linked(text: &str) -> bool {
    let dotted = text.match_indices('.').any(|(at, _)| text[at + 1..].starts_with(char::is_alphanumeric));
    dotted || text.contains(['@', '/', '#', '$'])
}

/// A viewer's name as it may stand in the channel: letters, digits and what joins them in a name. A name with
/// anything of an address in it is not shown at all.
fn fit(name: &str) -> String {
    let plain: String = name.chars().filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '\'' | '\u{2019}')).collect();
    let plain = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    if linked(name) || !plain.chars().any(char::is_alphabetic) { "Зритель".to_owned() } else { plain.chars().take(24).collect::<String>().trim_end().to_owned() }
}

/// What a viewer did, and what comes of it, in the present, which fits a name of either sex.
fn deed(did: &Did) -> (String, String) {
    let (power, kind) = match did {
        Did::Power(power, kind) => (power, kind),
        // Of what a card does its first sentence is told: the rest is what comes with it.
        Did::Card { name, does } => return (format!("разыгрывает карту «{name}»"), format!("{}.", does.split(". ").next().unwrap_or_default().trim_end_matches('.'))),
    };
    let of = kind.map_or("зверей", |kind| kind.life().of_many);
    let (did, then) = match power {
        Power::Rain => ("вызывает ливень", "Пожары гаснут, озёра полнеют."),
        Power::Bloom => ("дарит острову буйную траву", "Стадам теперь сытно."),
        Power::Heal => ("исцеляет остров", "Все сыты, напоены и здоровы."),
        Power::Litter => return (format!("дарит детёнышей: {}", kind.map_or("звери", |kind| kind.life().many)), "На острове пополнение.".to_owned()),
        Power::Ark => return (format!("спасает {of}"), "Ковчег уже у берега.".to_owned()),
        Power::NewLand => ("открывает новые земли", "Туман отступает, остров растёт."),
        Power::Drought => ("насылает сушь", "Озёра мелеют, острову нужен дождь."),
        Power::Frost => ("насылает стужу", "Зверям сейчас нужна помощь."),
        Power::Plague => return (format!("насылает мор на {of}"), "Их ещё можно исцелить.".to_owned()),
        Power::Wolves => ("выпускает стаю волков", "Она идёт к самому большому стаду."),
        Power::Fire => ("поджигает остров", "Его ещё можно потушить."),
        Power::Breath => ("даёт беглецу второе дыхание", "Погоня ещё не решена."),
        Power::Fog => ("прячет беглеца в тумане", "Погоня ещё не решена."),
        Power::Bone => ("бросает охотникам кость", "Стая грызётся, беглец уходит."),
        Power::Trap => ("ставит капкан", "Охотники уже близко."),
        Power::Aid => ("зовёт охотникам подмогу", "Беглецу нужна помощь."),
        Power::Meteor => ("роняет метеорит на остров", "На его месте воронка и огонь."),
    };
    (did.to_owned(), then.to_owned())
}

impl Moment {
    const fn sort(&self) -> &'static str {
        match self {
            Self::End { .. } => "end",
            Self::Born { .. } => "born",
            Self::Hell => "hell",
            Self::Golden => "golden",
            Self::Gone(_) => "gone",
            Self::Few(..) => "few",
            Self::Marvel(..) => "marvel",
            Self::Deed { .. } => "deed",
        }
    }

    /// The word of its own it is kept under: the same moment seen again is the same.
    fn key(&self, day: u64) -> String {
        let own = match self {
            Self::End { number, .. } | Self::Born { number } => format!("{number}:{day}"),
            Self::Hell | Self::Golden => day.to_string(),
            Self::Gone(kind) | Self::Few(kind, _) => format!("{}:{day}", kind.index()),
            Self::Marvel(text, _) => hex::encode(&Sha256::digest(text)[..8]),
            Self::Deed { order, .. } => order.clone(),
        };
        format!("{}:{own}", self.sort())
    }

    /// Of two seen at once the weightier is told.
    const fn weight(&self) -> u8 {
        match self {
            Self::End { .. } => 8,
            Self::Born { .. } => 7,
            Self::Hell | Self::Golden => 6,
            Self::Marvel(..) => 5,
            Self::Gone(_) => 4,
            Self::Deed { .. } => 3,
            Self::Few(..) => 2,
        }
    }

    /// Whether it may be told now, after what was told in the last day: keys and when, the latest last.
    fn may(&self, told: &[(String, u64)], now: u64) -> bool {
        if !HOURS.contains(&moscow(now).1) || told.len() >= A_DAY {
            return false;
        }
        let of_sort = told.iter().filter(|(key, _)| key.split(':').next() == Some(self.sort())).count();
        if of_sort >= if matches!(self, Self::Marvel(..) | Self::Deed { .. }) { OF_A_SORT } else { 1 } {
            return false;
        }
        let Some((last, at)) = told.last() else { return true };
        let since = now.saturating_sub(*at);
        // A new world is told of right after the end of the old one, when that was told.
        if let Self::Born { number } = self
            && last.starts_with(&format!("end:{}:", number.saturating_sub(1)))
            && since < REBIRTH
        {
            return true;
        }
        since >= if self.weight() >= 6 { GAPS.0 } else { GAPS.1 }
    }

    /// What stands large on its picture.
    fn title(&self) -> String {
        let title = match self {
            Self::End { number, .. } => format!("Остров №{number} погиб"),
            Self::Born { number } => format!("Родился остров №{number}"),
            Self::Hell => "Остров в аду".to_owned(),
            Self::Golden => "Золотой век".to_owned(),
            Self::Gone(kind) => format!("{} вымерли", kind.life().many),
            Self::Few(kind, _) => format!("Последние {}", kind.life().many),
            // «Новая порода: белые олени, их уже 5» is short enough whole; of a legend its deed is left to the text.
            Self::Marvel(text, _) if text.chars().count() <= 45 => text.clone(),
            Self::Marvel(text, _) => text.split(':').next().unwrap_or_default().chars().take(60).collect(),
            Self::Deed { by, did: Did::Card { name, .. }, .. } => format!("{}: {name}", fit(by)),
            Self::Deed { by, did, .. } => format!("{} {}", fit(by), deed(did).0),
        };
        title.to_uppercase()
    }

    fn text(&self) -> String {
        match self {
            Self::End { number, year } => format!("Остров №{number} погиб на {year}-м году. Прямо сейчас рождается новый, и его судьба снова открыта."),
            Self::Born { number } => format!("Родился остров №{number}, и первые стада уже на траве. Загляни к ним с самого начала."),
            Self::Hell => "Остров в аду: молнии бьют сами, земля горит. Его ещё можно вытащить.".to_owned(),
            Self::Golden => "На острове золотой век! Всё цветёт, и стада растут.".to_owned(),
            Self::Gone(kind) => format!("{} вымерли, и остров стал тише. Вернуть их может ковчег.", capital(kind.life().many)),
            Self::Few(kind, left) => format!("{}. {} ещё можно спасти.", last_of(*kind, *left), if *left == 1 { "Его" } else { "Их" }),
            Self::Marvel(text, _) => format!("{}. Остров живёт прямо сейчас.", text.trim_end_matches(['.', '!'])),
            Self::Deed { by, did, .. } => {
                let (did, then) = deed(did);
                format!("{} {did}! {then}", fit(by))
            }
        }
    }

    /// Where on the island its picture is taken.
    const fn spot(&self) -> Spot {
        match self {
            Self::Few(kind, _) => Spot::Kind(*kind),
            Self::Hell => Spot::Fire,
            // A deed with a place has the camera on it.
            _ => Spot::Camera,
        }
    }
}

/// The world as it was at the last look, and what of it is waited for.
#[derive(Debug)]
struct Was {
    number: u32,
    ended: bool,
    stage: u8,
    counts: [u32; 5],
    /// Kinds there were enough of since their last few were told of.
    many: [bool; 5],
}

/// Watches for moments. What was so when the server started is no moment.
#[derive(Debug, Default)]
struct Watch {
    was: Option<Was>,
    /// The last stretch of the feed read, and when the last large deed was done.
    read: Option<u64>,
    done: f64,
}

impl Watch {
    fn look(&mut self, now: &Now) -> Vec<Moment> {
        let mut many = now.counts.map(|left| left >= FEW);
        let mut seen = Vec::new();
        if let Some(was) = self.was.as_ref().filter(|was| was.number == now.number) {
            if now.ended && !was.ended {
                seen.push(Moment::End { number: now.number, year: now.year });
            }
            if now.stage != was.stage && !now.ended {
                match now.stage {
                    1 => seen.push(Moment::Golden),
                    2 => seen.push(Moment::Hell),
                    _ => {}
                }
            }
            for kind in Kind::ALL {
                let (n, left) = (kind.index(), now.counts[kind.index()]);
                if left == 0 && was.counts[n] > 0 && !now.ended {
                    seen.push(Moment::Gone(kind));
                }
                if (1..FEW).contains(&left) && was.many[n] {
                    seen.push(Moment::Few(kind, left));
                }
                // A kind that wavers about its last few is told of again only after it had been well.
                many[n] = if left >= FEW + 4 { true } else { left >= FEW && was.many[n] };
            }
        } else if self.was.is_some() {
            seen.push(Moment::Born { number: now.number });
        }
        self.was = Some(Was { number: now.number, ended: now.ended, stage: now.stage, counts: now.counts, many });
        seen
    }

    /// What the world told of in gold since the last look, but for the golden age, which `look` sees by itself.
    fn read(&mut self, stretches: &[Arc<Stretch>]) -> Vec<Moment> {
        let Some(last) = stretches.last() else { return Vec::new() };
        let Some(read) = self.read.replace(last.n) else { return Vec::new() };
        let said = stretches.iter().filter(|stretch| stretch.n > read).flat_map(|stretch| stretch.beat.said.iter().map(|said| (stretch.beat.number, said)));
        said.filter_map(|(world, said)| match said {
            // Words that Telegram could make a link of have someone's name in them; and a legendary card that was played
            // is its viewer's deed, told as one.
            Said::News { text, tone, n, .. } if matches!(tone.as_str(), "gold" | "evolve" | "wonder") && !text.starts_with("Золотой век") && !linked(text) && !words::played(text) => Some(Moment::Marvel(text.clone(), (world, *n))),
            _ => None,
        })
        .collect()
    }

    /// Large deeds paid for and carried out since the last look; an admin's gift is no viewer's deed.
    fn deeds(&mut self, book: &Book) -> Vec<Moment> {
        let rows = book.with(|db| {
            db.prepare("SELECT o.id, CASE WHEN EXISTS (SELECT 1 FROM people p WHERE p.uid=o.uid AND p.hidden=1) THEN 'Аноним' ELSE COALESCE(o.name, '') END, o.power, COALESCE(o.species, ''), o.settled, COALESCE(d.deed, '') FROM orders o LEFT JOIN deeds d ON d.order_id=o.id WHERE o.state='done' AND o.gift=0 AND o.stars >= ?1 AND o.settled > ?2 ORDER BY o.settled")?
                .query_map(params![LARGE, self.done], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?, row.get(5)?)))?
                .collect::<rusqlite::Result<Vec<(String, String, String, String, f64, String)>>>()
        });
        let mut deeds = Vec::new();
        for (order, by, power, kind, settled, card) in rows.unwrap_or_default() {
            self.done = settled;
            let did = match Power::of(&power) {
                Some(power) => Some(Did::Power(power, kind.parse().ok().and_then(Kind::of))),
                None => serde_json::from_str::<Deed>(&card).ok().map(|deed| Did::Card { name: deed.name, does: deed.effect }),
            };
            deeds.extend(did.map(|did| Moment::Deed { order, by, did }));
        }
        deeds
    }
}

/// The one of these to tell of now, if any may be.
fn choose(moments: Vec<Moment>, told: &[(String, u64)], now: u64) -> Option<Moment> {
    moments.into_iter().filter(|moment| moment.may(told, now)).max_by_key(Moment::weight)
}

/// A picture asked of the thread that draws, answered with a PNG; an ask it cannot carry out is dropped.
pub struct Card {
    pub spot: Spot,
    pub title: String,
    pub note: String,
    pub reply: oneshot::Sender<Vec<u8>>,
}

pub struct Herald {
    hub: Arc<Hub>,
    book: Arc<Book>,
    cards: SyncSender<Card>,
    pictures: std::path::PathBuf,
    settles: Duration,
}

impl Herald {
    #[must_use]
    pub fn new(hub: Arc<Hub>, book: Arc<Book>, cards: SyncSender<Card>, data: &Path) -> Self {
        Self { hub, book, cards, pictures: outbox::pictures(data), settles: SETTLES }
    }

    /// A picture of the island in the folder of pictures, by its name there; None when it could not be made.
    async fn picture(&self, spot: Spot, title: String) -> Option<String> {
        let note = self.hub.now.read().ok().map(|now| format!("мир №{} · год {} · гармония {:.0}%", now.number, now.year, now.mood))?;
        let (reply, drawn) = oneshot::channel();
        self.cards.try_send(Card { spot, title, note, reply }).ok()?;
        let png = tokio::time::timeout(DRAWN, drawn).await.ok()?.ok().filter(|png| !png.is_empty())?;
        let name = format!("{}.png", hex::encode(&Sha256::digest(&png)[..8]));
        tokio::fs::create_dir_all(&self.pictures).await.ok()?;
        tokio::fs::write(self.pictures.join(&name), png).await.ok()?;
        Some(name)
    }

    async fn tell(&self, channel: &Channel, moment: &Moment, now: u64) {
        let key = moment.key(moscow(now).0);
        if self.book.posted(&key) {
            return;
        }
        tokio::time::sleep(self.settles).await;
        let photo = self.picture(moment.spot(), moment.title()).await.unwrap_or_default();
        let to = if let Moment::Marvel(_, (world, n @ 1..)) = moment { format!("-e_{world}_{n}") } else { String::new() };
        let letter = Letter { key, sort: MOMENT, chat: channel.id, text: moment.text(), button: "Смотреть", link: "ch_{id}", to, photo, until: now + LIVES.0 };
        if self.book.post(&letter) {
            println!("herald: {}", letter.key);
        }
    }

    /// The post at the top, once a day; false when it is due and its picture could not be made.
    async fn pin(&self, channel: &Channel, now: u64) -> bool {
        let (day, hour) = moscow(now);
        let key = format!("pin:{}:{day}", channel.id);
        // The first one is made as soon as the channel may speak.
        let from = if pinned(&self.book, channel.id).is_some() { PIN_FROM } else { HOURS.start };
        if !(from..HOURS.end).contains(&hour) || self.book.posted(&key) {
            return true;
        }
        let Some(text) = self.hub.now.read().ok().map(|now| today(&now)) else { return false };
        let Some(photo) = self.picture(Spot::Camera, "ОСТРОВ ЖИВЁТ".to_owned()).await else { return false };
        self.book.post(&Letter { key, sort: PIN, chat: channel.id, text, button: "Смотреть", link: "ch_pin", photo, until: now + LIVES.1, ..Letter::default() })
    }
}

/// How the island is today, for the post at the top.
fn today(now: &Now) -> String {
    let alive: Vec<String> = Kind::ALL.iter().map(|kind| format!("{} {}", kind.life().many, now.counts[kind.index()])).collect();
    let state = match now.stage {
        1 => "золотой век".to_owned(),
        2 => "остров в аду".to_owned(),
        _ => format!("гармония {:.0}%", now.mood),
    };
    format!("Живой остров: звери здесь живут сами, день и ночь.\nСегодня: мир №{}, год {}, {state}. {}.", now.number, now.year, capital(&alive.join(", ")))
}

/// Watches the world and tells the channel, for as long as the server runs.
pub async fn run(herald: Herald) {
    let mut watch = Watch { done: unix() as f64, ..Watch::default() };
    let mut pin_from = Instant::now();
    loop {
        tokio::time::sleep(LOOK).await;
        let Some(state) = herald.hub.now.read().ok().map(|now| now.clone()).filter(|now| unix() as f64 - now.at < 15.0) else { continue };
        // Watched also while nothing is to be told: what happened then is no news once it is.
        let mut moments = watch.look(&state);
        moments.extend(watch.read(&herald.hub.after(watch.read.unwrap_or(0))));
        moments.extend(watch.deeds(&herald.book));
        let Some(channel) = open(&herald.book) else { continue };
        let now = unix();
        if !moments.is_empty() {
            // A book that cannot be read says nothing of what was told, so nothing more is.
            let Some(told) = herald.book.lately(MOMENT, now.saturating_sub(86_400)) else { continue };
            if let Some(moment) = choose(moments, &told, now) {
                herald.tell(&channel, &moment, now).await;
            }
        } else if Instant::now() >= pin_from && !state.ended && !herald.pin(&channel, now).await {
            pin_from = Instant::now() + Duration::from_secs(600);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pay::tests::{shared, wait};
    use crate::pay::{Order, Paid};
    use island_core::feed::Beat;
    use serde_json::json;
    use std::collections::HashMap;

    /// Noon in Moscow, on a day of its own.
    const NOON: u64 = 20_000 * 86_400 + 9 * 3600;

    fn calm() -> Now {
        Now { at: 1.0, number: 7, year: 12, counts: [40, 9, 12, 30, 20], mood: 63.0, ..Now::default() }
    }

    fn deed_of(order: &str) -> Moment {
        Moment::Deed { order: order.to_owned(), by: "Аня".to_owned(), did: Did::Power(Power::Ark, Some(Kind::Wolf)) }
    }

    #[test]
    fn a_moment_is_seen_once_when_it_comes_and_never_for_what_was_there_before() {
        let mut watch = Watch::default();
        assert!(watch.look(&Now { stage: 2, counts: [40, 0, 3, 30, 20], ..calm() }).is_empty(), "so it was when the server started");
        assert!(watch.look(&calm()).is_empty());
        let wolves = |left: u32| Now { counts: [40, 9, left, 30, 20], ..calm() };
        assert_eq!(watch.look(&wolves(5)), [Moment::Few(Kind::Wolf, 5)]);
        for left in [4, 6, 5, 7, 3] {
            assert!(watch.look(&wolves(left)).is_empty(), "about the same few: {left}");
        }
        assert_eq!(watch.look(&wolves(0)), [Moment::Gone(Kind::Wolf)]);
        assert!(watch.look(&wolves(0)).is_empty() && watch.look(&wolves(6)).is_empty() && watch.look(&wolves(10)).is_empty());
        assert_eq!(watch.look(&wolves(2)), [Moment::Few(Kind::Wolf, 2)], "well again since, and few again");
        assert_eq!(watch.look(&Now { stage: 2, ..wolves(2) }), [Moment::Hell]);
        assert_eq!(watch.look(&Now { stage: 1, ..wolves(2) }), [Moment::Golden]);
        // All that dies with a world is its end and not the end of each kind.
        assert_eq!(watch.look(&Now { counts: [0; 5], ended: true, stage: 2, ..calm() }), [Moment::End { number: 7, year: 12 }]);
        assert!(watch.look(&Now { counts: [0; 5], ended: true, stage: 2, ..calm() }).is_empty());
        assert_eq!(watch.look(&Now { number: 8, ..calm() }), [Moment::Born { number: 8 }]);
        assert!(watch.look(&Now { number: 8, ..calm() }).is_empty());
    }

    #[test]
    fn what_the_world_tells_in_gold_is_a_marvel_but_for_the_golden_age() {
        let stretch = |n: u64, told: &[(&str, &str)]| {
            let said = told.iter().map(|(text, tone)| Said::News { at: 0.0, text: (*text).to_owned(), tone: (*tone).to_owned(), ring: 0, log: false, place: None, who: 0, n: 0 }).collect();
            Arc::new(Stretch { n, beat: Beat { n, said, ..Beat::default() }, patches: Vec::new(), beat_json: Vec::new(), patch_json: HashMap::new() })
        };
        // The world's own words for the golden age are the ones passed by.
        let world = island_world::World::new(7, 1);
        let (golden, tone) = island_world::tell::tell(&island_world::Event::Stage(island_world::Stage::Golden), &world).expect("its words");
        let mut watch = Watch::default();
        let breed = "Новая порода: белые олени, их уже 5";
        assert!(watch.read(&[stretch(4, &[(breed, "gold")])]).is_empty(), "told before the server watched");
        let told = [stretch(4, &[(breed, "gold")]), stretch(5, &[(breed, "gold"), (&golden, tone), ("Волки вымерли", "bad"), ("Новая порода у @ad", "gold"), ("Аня: Ковчег предков", "gold")])];
        assert_eq!(watch.read(&told), [Moment::Marvel(breed.to_owned(), (0, 0))]);
        assert!(watch.read(&told).is_empty() && watch.read(&[]).is_empty());
    }

    #[test]
    fn a_large_deed_is_a_viewers_paid_and_carried_out() {
        let (book, path) = shared("herald-deeds");
        let make = |id: &str, stars: u32, gift: bool| assert!(book.make(&Order { id: id.to_owned(), uid: 7, name: "Аня".to_owned(), power: "ark".to_owned(), kind: Some(2), stars, gift, charge: None }));
        make("large", 150, false);
        make("small", 25, false);
        make("gift", 150, true);
        make("back", 150, false);
        for id in ["large", "small", "back"] {
            assert!(book.paid(id, 7, id, 1).is_some_and(|paid| paid == Paid::Fresh));
        }
        let mut watch = Watch { done: unix() as f64 - 5.0, ..Watch::default() };
        assert!(watch.deeds(&book).is_empty(), "paid, and not carried out yet");
        for id in ["large", "small", "gift"] {
            assert_eq!(book.close(id, "done", ""), Some(true));
        }
        assert_eq!(book.close("back", "back", "NoLand"), Some(true));
        assert_eq!(watch.deeds(&book), [deed_of("large")]);
        assert!(watch.deeds(&book).is_empty());
        // A card is told of by the name and the words it was sold with.
        let card = Deed { price: 120, ..crate::pay::tests::card() };
        assert!(book.make_deed(&Order { id: "card".to_owned(), uid: 7, name: "Аня".to_owned(), power: card.id.clone(), kind: None, stars: card.price, gift: false, charge: None }, &card));
        assert_eq!((book.paid("card", 7, "c", 120), book.close("card", "done", "")), (Some(Paid::Fresh), Some(true)));
        // The book tells time in whole seconds, and all of this is done within one.
        watch.done -= 1.0;
        assert!(book.with(|db| db.execute("UPDATE orders SET settled=settled-9 WHERE id<>'card'", [])).is_some());
        assert_eq!(watch.deeds(&book), [Moment::Deed { order: "card".to_owned(), by: "Аня".to_owned(), did: Did::Card { name: card.name, does: card.effect } }]);
        // Whoever hides is nameless in the channel too.
        assert!(book.seen(&crate::people::Seen { uid: 7, name: "Аня", start: None, writes: true, tz: None, opened: true }).is_some() && book.hide(7, true).is_some());
        watch.done = 0.0;
        assert!(watch.deeds(&book).iter().all(|deed| matches!(deed, Moment::Deed { by, .. } if by == crate::clan::HIDDEN)));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_few_moments_a_day_with_room_between_them_and_none_at_night() {
        let told = |all: &[(&str, u64)]| all.iter().map(|(key, ago)| ((*key).to_owned(), NOON - ago)).collect::<Vec<_>>();
        let may = |moment: &Moment, before: &[(&str, u64)]| moment.may(&told(before), NOON);
        let few = Moment::Few(Kind::Wolf, 4);
        assert!(may(&few, &[]));
        assert!(!may(&few, &[("deed:a", GAPS.1 - 1)]) && may(&few, &[("deed:a", GAPS.1)]));
        assert!(!may(&Moment::Hell, &[("deed:a", GAPS.0 - 1)]) && may(&Moment::Hell, &[("deed:a", GAPS.0)]), "a great one waits less");
        assert!(!may(&Moment::Hell, &[("hell:1", 50_000), ("deed:a", 40_000)]), "one of a sort a day");
        assert!(may(&deed_of("b"), &[("deed:a", 50_000)]) && !may(&deed_of("c"), &[("deed:a", 50_000), ("deed:b", 40_000)]));
        assert!(!may(&Moment::End { number: 7, year: 2 }, &[("deed:a", 80_000), ("deed:b", 70_000), ("few:1", 60_000), ("gone:1", 50_000), ("hell:1", 40_000)]), "so many a day and no more");
        let born = Moment::Born { number: 8 };
        assert!(may(&born, &[("end:7:20000", 30)]), "right after the end it follows");
        assert!(!may(&born, &[("end:6:20000", 30)]) && !may(&born, &[("end:7:20000", REBIRTH)]) && !may(&born, &[("hell:1", 30)]));
        for (hour, open) in [(0, false), (8, false), (9, true), (22, true), (23, false)] {
            assert_eq!(few.may(&[], 20_000 * 86_400 + 21 * 3600 + hour * 3600), open, "{hour}");
        }
        // Of several at once the weightiest that may be told.
        let all = || vec![few.clone(), Moment::Hell, deed_of("a")];
        assert_eq!(choose(all(), &[], NOON), Some(Moment::Hell));
        assert_eq!(choose(all(), &told(&[("hell:1", 50_000)]), NOON), Some(deed_of("a")));
        assert_eq!(choose(all(), &told(&[("few:1", 60)]), NOON), None);
    }

    #[test]
    fn every_post_reads_well_and_makes_no_link() {
        let mut moments = vec![Moment::End { number: 7, year: 412 }, Moment::Born { number: 8 }, Moment::Hell, Moment::Golden, Moment::Marvel("Легенда! Серый теперь Кровавый Клык: десять добыч".to_owned(), (1, 9))];
        for kind in Kind::ALL {
            moments.extend([Moment::Gone(kind), Moment::Few(kind, 1), Moment::Few(kind, 5)]);
            for power in Power::ALL {
                for by in ["Аня", "t.me/ad @ad", "Константин Константинопольский-Заречный"] {
                    moments.push(Moment::Deed { order: "a".to_owned(), by: by.to_owned(), did: Did::Power(power, power.of_a_kind().then_some(kind)) });
                }
            }
        }
        let card = Did::Card { name: "Большой выводок III".to_owned(), does: "Призрачные тетерева: детёныши прямо сейчас, выводков до 10. Дар часто переходит детям".to_owned() };
        moments.push(Moment::Deed { order: "a".to_owned(), by: "Константин Константинопольский-Заречный".to_owned(), did: card });
        let keys: std::collections::HashSet<String> = moments.iter().map(|moment| moment.key(1)).collect();
        assert_eq!(keys.len(), 5 + 5 * 2 + 1);
        for moment in &moments {
            let (title, text) = (moment.title(), moment.text());
            assert!((1..=70).contains(&title.chars().count()), "{title}");
            assert!((20..200).contains(&text.chars().count()) && text.ends_with('.') && !text.contains(['@', '/', '{']) && !text.contains(".."), "{text}");
        }
        assert_eq!(deed_of("a").text(), "Аня спасает волков! Ковчег уже у берега.");
        assert!(moments.iter().any(|moment| moment.text().ends_with("разыгрывает карту «Большой выводок III»! Призрачные тетерева: детёныши прямо сейчас, выводков до 10.")));
        assert_eq!(fit("🔥 Вася 🔥"), "Вася");
        assert_eq!([fit("t.me/x"), fit("12345"), fit("@vasya"), fit("ставки.рф")], ["Зритель"; 4]);
        assert_eq!([fit("vasya_p"), fit("O'Neil Jr.")], ["vasya_p", "O'Neil Jr"]);
        assert!(!linked("Не стало легенды: Седая Матерь, голод. Остров её помнит"));
        assert_eq!(today(&calm()), "Живой остров: звери здесь живут сами, день и ночь.\nСегодня: мир №7, год 12, гармония 63%. Олени 40, лисы 9, волки 12, зайцы 30, тетерева 20.");
    }

    #[test]
    fn only_an_admin_of_ours_makes_a_channel_the_islands() {
        let (book, path) = shared("herald-member");
        let change = |by: i64, status: &str| json!({"chat": {"id": -1001, "type": "channel", "title": "Остров"}, "from": {"id": by}, "new_chat_member": {"status": status}});
        member(&book, &[1], &change(2, "administrator"));
        assert_eq!(channel(&book), None);
        member(&book, &[1], &change(1, "administrator"));
        assert_eq!(channel(&book), Some(Channel { id: -1001, title: "Остров".to_owned() }));
        assert_eq!(book.lately(NOTE, 0).map(|notes| notes.len()), Some(1), "and is told so");
        assert!(book.set("door", "https://t.me/island_bot?startapp=") && open(&book).is_none(), "off until it is turned on");
        assert!(switch(&book, true) && open(&book).is_some());
        // Let into another by an admin, it stays with the one it has, and says so.
        member(&book, &[1], &json!({"chat": {"id": -5, "type": "channel", "title": "Проба"}, "from": {"id": 1}, "new_chat_member": {"status": "administrator"}}));
        assert_eq!((channel(&book).map(|channel| channel.id), book.lately(NOTE, 0).map(|notes| notes.len())), (Some(-1001), Some(2)));
        // Another channel it is put out of is nothing to it; its own is.
        member(&book, &[1], &json!({"chat": {"id": -5}, "new_chat_member": {"status": "left"}}));
        assert!(open(&book).is_some());
        member(&book, &[1], &change(9, "left"));
        assert!(channel(&book).is_none() && open(&book).is_none());
        hook_env(&book, "-1002");
        assert!(channel(&book).is_none(), "taken away by a person, it is not brought back by a setting");
        let _ = std::fs::remove_file(path);
        let (book, path) = shared("herald-env");
        hook_env(&book, "");
        assert!(book.get("channel").is_none());
        hook_env(&book, "-1002");
        assert_eq!(channel(&book).map(|channel| channel.id), Some(-1002));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_moment_is_posted_with_its_picture_and_without_one_when_none_is_drawn() {
        let (book, path) = shared("herald-tell");
        let data = path.with_extension("data");
        let (asks, _) = std::sync::mpsc::channel();
        let hub = Arc::new(Hub::new(asks));
        *hub.now.write().expect("now") = calm();
        let (cards, asked) = std::sync::mpsc::sync_channel::<Card>(1);
        let drawing = std::thread::spawn(move || {
            let card = asked.recv().expect("an ask");
            let _ = card.reply.send(b"png".to_vec());
            (card.spot, card.title, card.note)
        });
        let herald = Herald { settles: Duration::ZERO, ..Herald::new(hub, book.clone(), cards, &data) };
        let channel = Channel { id: -1001, title: String::new() };
        let rows = || book.with(|db| db.prepare("SELECT sort, text, photo FROM outbox ORDER BY id")?.query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, String>(2)?)))?.collect::<rusqlite::Result<Vec<_>>>()).expect("rows");
        wait(async {
            herald.tell(&channel, &Moment::Few(Kind::Wolf, 4), NOON).await;
            assert_eq!(rows().len(), 1);
            assert!(outbox::pictures(&data).join(&rows()[0].2).is_file());
            // The one who draws is gone: a post is a post all the same, but the one at the top waits for a picture.
            herald.tell(&channel, &Moment::Hell, NOON).await;
            herald.tell(&channel, &Moment::Hell, NOON).await;
            assert!(!herald.pin(&channel, NOON).await);
        });
        assert_eq!(drawing.join().ok(), Some((Spot::Kind(Kind::Wolf), "ПОСЛЕДНИЕ ВОЛКИ".to_owned(), "мир №7 · год 12 · гармония 63%".to_owned())));
        assert_eq!(rows().len(), 2);
        assert_eq!((rows()[1].0.as_str(), rows()[1].2.as_str()), (MOMENT, ""));
        let _ = std::fs::remove_file(path);
        let _ = std::fs::remove_dir_all(data);
    }
}
