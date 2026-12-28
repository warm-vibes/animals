//! The living hand: cards made of what is happening in the water, for one player or for the world, and gone when it
//! is over. A card that is bought founds a line and has a child, stronger or with something added, which comes when
//! its reason comes again; a line that is shown and not bought dies out. Two world cards bought within a minute join
//! into one. And now and then two opposite deeds stand against each other in a dispute.
//!
//! The deck throws dice of its own, so that dealing a card moves no creature.

use crate::body::stage;
use crate::deed::{Atom, Deed, STRENGTHS, Verb};
use crate::evolve::organ;
use crate::power::Refused;
use crate::sea::{Creature, SECOND, Sea};
use crate::space::{Luck, V, v};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// How long a card lies on the table at least and at most, and how long after its reason is over.
const LIVES: (u32, u32) = (120 * SECOND, 300 * SECOND);
const LINGERS: u32 = 12 * SECOND;
/// How long a card that has gone can still be found, for the finger already on it; and a pause before its like.
const GRACE: u32 = 40 * SECOND;
/// The most cards of the world and of one player at once.
const WORLD: usize = 4;
const OWN: usize = 4;
const LINES: usize = 24;
/// Two world cards bought within this make a third.
const MEET: u32 = 60 * SECOND;
/// A dispute: how long stakes are taken, how long after that one paid for in time may still arrive, and from the end
/// of one to the next.
const DISPUTE: u32 = 90 * SECOND;
const LATE: u32 = 12 * SECOND;
const PEACE: u32 = 540 * SECOND;
/// How long one remembers who ate them.
const GRUDGE: u32 = 180 * SECOND;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Why {
    Hunted,
    Child,
    Eaten,
    Near,
    Empty,
    #[default]
    Calm,
    Dying,
    Ruling,
    Want,
    Organ,
    Tame,
    Toothy,
    Doom,
    Joined,
}

impl Why {
    /// It is offered by itself, once, over the water.
    const fn strong(self) -> bool {
        matches!(self, Self::Hunted | Self::Child | Self::Eaten)
    }

    /// The picture on it, by the page's names.
    const fn icon(self) -> &'static str {
        match self {
            Self::Hunted => "murk",
            Self::Child => "shield",
            Self::Eaten => "jaws",
            Self::Near | Self::Calm => "belly",
            Self::Empty | Self::Want => "rain",
            Self::Dying => "brood",
            Self::Ruling => "gland",
            Self::Organ => "wave",
            Self::Tame => "giant",
            Self::Toothy => "calm",
            Self::Doom => "blood",
            Self::Joined => "whirl",
        }
    }
}

/// A card on the table.
#[derive(Debug, Clone)]
pub struct Card {
    pub deed: Deed,
    pub why: Why,
    /// Whose alone it is, 0 for the world's.
    pub whose: i64,
    /// What of its reason it is about, so that one matter has one card.
    about: u64,
    icon: &'static str,
    line: u32,
    /// The step its reason was last seen, and it left the table, 0 while it lies there.
    seen: u32,
    left: u32,
}

/// A sort of card that has been bought: what is added to the plain one of its reason, and how it stands with buyers.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Line {
    pub id: u32,
    pub why: Why,
    /// Percent of the plain card's acts.
    pub force: u16,
    pub also: Option<(Verb, u16)>,
    pub by: String,
    pub fit: f32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Side {
    pub name: String,
    pub act: Atom,
    /// What it gets if it loses with something staked on it.
    pub small: Atom,
    pub sum: u32,
    pub by: Vec<(String, u32)>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Dispute {
    pub id: u32,
    pub till: u32,
    pub sides: [Side; 2],
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Deck {
    #[serde(skip)]
    pub cards: Vec<Card>,
    pub lines: Vec<Line>,
    pub dispute: Option<Dispute>,
    /// The losing side's deed that is still to be done: whose words, what, and when.
    owed: Vec<(String, Atom, u32)>,
    next_dispute: u32,
    next: u32,
    throws: u64,
    /// The last world deeds carried out: when, by whom, and what.
    recent: Vec<(u32, String, Deed)>,
    /// Bought, and lines born and died.
    pub fared: [u32; 3],
}

/// A card thought of: its reason, what of it, its acts, its name and why, in words.
struct Draft {
    whose: i64,
    why: Why,
    about: u64,
    acts: Vec<Atom>,
    name: String,
    reason: String,
}

fn called(c: &Creature) -> String {
    match (c.name.is_empty(), c.nick.is_empty()) {
        (false, false) => format!("{} · {}", c.nick, c.name),
        (false, true) => c.name.clone(),
        (true, false) => format!("{}, {}", c.nick, stage(c.cells.len()).to_lowercase()),
        _ => stage(c.cells.len()).to_owned(),
    }
}

impl Deck {
    fn luck(&mut self) -> Luck {
        self.throws += 1;
        Luck(self.throws.wrapping_mul(0x5851_f42d_4c95_7f2d))
    }

    /// Puts stars on a side of the dispute.
    pub(crate) fn stake(&mut self, side: usize, stars: u32, by: &str) {
        let Some(side) = self.dispute.as_mut().and_then(|d| d.sides.get_mut(side)) else { return };
        side.sum = side.sum.saturating_add(stars);
        match side.by.iter_mut().find(|(who, _)| who == by) {
            Some((_, had)) => *had += stars,
            None => side.by.push((by.to_owned(), stars)),
        }
        side.by.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        side.by.truncate(20);
    }

    /// Every word of the deck that may have somebody's name in it.
    pub(crate) fn said(&mut self) -> impl Iterator<Item = &mut String> {
        let cards = self.cards.iter_mut().flat_map(|c| [&mut c.deed.reason, &mut c.deed.name]);
        let sides = self.dispute.iter_mut().flat_map(|d| d.sides.iter_mut()).flat_map(|s| s.by.iter_mut().map(|(who, _)| who));
        cards.chain(sides).chain(self.lines.iter_mut().map(|l| &mut l.by)).chain(self.recent.iter_mut().map(|r| &mut r.1))
    }

    fn on_table(&self, whose: i64) -> impl Iterator<Item = &Card> {
        self.cards.iter().filter(move |c| c.whose == whose && c.left == 0)
    }
}

impl Sea {
    /// Looks over what is happening and brings the table up to it. Asked every step; it works on few of them.
    pub(crate) fn deal(&mut self) {
        let tick = self.tick;
        self.disputes();
        if tick % (2 * SECOND) != 5 {
            return;
        }
        let mut drafts = Vec::new();
        let here: Vec<i64> = self.players.iter().filter(|(_, p)| p.open > 0).map(|(who, _)| *who).collect();
        for who in &here {
            self.own_reasons(*who, &mut drafts);
        }
        let world = tick % (6 * SECOND) == 5;
        if world && !here.is_empty() {
            self.world_reasons(&mut drafts);
        }
        for draft in drafts {
            self.put(draft);
        }
        // What cannot be done, whose reason is over or whose time is up, goes.
        let mut unsold = Vec::new();
        for n in 0..self.deck.cards.len() {
            let c = &self.deck.cards[n];
            let lingers = if c.whose == 0 { LINGERS * 2 } else { LINGERS };
            if c.left == 0 && (tick > c.deed.until || tick > c.seen + lingers || self.able_to(&c.deed).is_err()) {
                // Only one that lay there its whole time was passed by.
                if tick > c.deed.until && c.line > 0 {
                    unsold.push(c.line);
                }
                self.deck.cards[n].left = tick;
            }
        }
        self.deck.cards.retain(|c| c.left == 0 || tick < c.left + GRACE && (c.whose == 0 || here.contains(&c.whose)));
        for line in &mut self.deck.lines {
            line.fit -= 0.34 * unsold.iter().filter(|id| **id == line.id).count() as f32;
        }
        let had = self.deck.lines.len();
        self.deck.lines.retain(|l| l.fit > 0.0);
        self.deck.fared[2] += (had - self.deck.lines.len()) as u32;
    }

    /// What a player has to do something about.
    fn own_reasons(&self, who: i64, out: &mut Vec<Draft>) {
        let Some((p, c)) = self.players.get(&who).and_then(|p| Some((p, self.find(p.creature)?))) else { return };
        if self.land.has(who) || c.cells.is_empty() {
            return;
        }
        let at = c.go.at;
        let mut say = |why, about: u64, acts, name: &str, reason| out.push(Draft { whose: who, why, about, acts, name: name.into(), reason });
        if let Some(k) = self.danger(c).filter(|(_, after)| *after).and_then(|(id, _)| self.find(id)).filter(|k| !k.guest) {
            let about = u64::from(k.id);
            say(Why::Hunted, about, vec![Atom::of(Verb::Blind, 10).to(k)], "Чернила в глаза", format!("За тобой гонится {}", called(k)));
            say(Why::Hunted, about | 1 << 32, vec![Atom::of(Verb::Glue, 12).to(k)], "Пусть вязнет", format!("За тобой гонится {}", called(k)));
        }
        let child = self.all.iter().filter(|k| k.owner == who && k.id != c.id && k.safe == 0).find_map(|k| Some((k, self.all.iter().find(|h| h.prey == k.id && !h.guest)?)));
        if let Some((k, h)) = child {
            say(Why::Child, u64::from(k.id), vec![Atom::of(Verb::Guard, 42).to(k)], "Закрыть собой", format!("{} гонится за твоим малышом {}", called(h), k.nick));
        }
        if let Some((f, k)) = p.fallen.as_ref().filter(|f| self.tick.saturating_sub(f.when) < GRUDGE).and_then(|f| Some((f, self.all.iter().find(|k| k.id == f.by && k.line == f.by_line)?))) {
            say(Why::Eaten, u64::from(f.when), vec![Atom::of(Verb::Glue, 12).to(k), Atom::of(Verb::Fury, 20)], "Месть", format!("Тебя съел {}. Он ещё в воде", called(k)));
        }
        let near = self.players.iter().filter(|(w, q)| **w != who && q.open > 0 && !self.land.has(**w)).filter_map(|(w, q)| Some((*w, q, self.find(q.creature)?))).filter(|(_, _, k)| !k.cells.is_empty() && k.go.at.far(at) < 40.0).min_by(|a, b| a.2.go.at.far(at).total_cmp(&b.2.go.at.far(at)));
        if let Some((w, q, _)) = near {
            say(Why::Near, w.unsigned_abs(), vec![Atom::of(Verb::Feast, 96)], "Пир на двоих", format!("Рядом {}. Хватит обоим", q.name));
        }
        if self.crumbs.iter().flatten().filter(|crumb| crumb.at.far(at) < 28.0).count() < 5 {
            say(Why::Empty, 0, vec![Atom::of(Verb::Feast, 64)], "Полный стол", "Вокруг тебя ни крошки".into());
        } else {
            say(Why::Calm, 0, vec![Atom::of(Verb::Feast, 64)], "Угощение", format!("{} не прочь перекусить", if c.nick.is_empty() { &p.name } else { &c.nick }));
        }
    }

    /// What is the matter with the water.
    fn world_reasons(&self, out: &mut Vec<Draft>) {
        let mut say = |why, about: u64, acts, name: String, reason| out.push(Draft { whose: 0, why, about, acts, name, reason });
        let wild = self.all.iter().filter(|c| c.owner == 0 && !c.guest).count().max(1);
        let hunters = self.all.iter().filter(|c| c.owner == 0 && !c.guest && c.able.bite > 0.0).count();
        let of = |blood: i64| self.blood(blood).map_or_else(String::new, |who| format!(". Они из рода {who}"));
        for s in self.tree.species.iter().filter(|s| s.most >= 12 && (s.now > 0 && s.now <= 3 || s.now == 0 && self.tick.saturating_sub(s.died) < 240 * SECOND)).take(2) {
            let left = if s.now == 0 { "Их больше нет. Вода ещё помнит".to_owned() } else { format!("Их осталось {}, а было {}", s.now, s.most) };
            say(Why::Dying, u64::from(s.id), vec![Atom::of(Verb::Brood, 3).about(s.id)], format!("Вернуть: {}", s.name), left + &of(s.blood));
        }
        if let Some(s) = self.tree.species.iter().max_by_key(|s| s.now).filter(|s| usize::from(s.now) * 5 > wild && s.now >= 14) {
            say(Why::Ruling, u64::from(s.id), vec![Atom::of(Verb::Sicken, 18).about(s.id)], format!("Хворь: {}", s.name), format!("Их уже {} из {wild}{}", s.now, of(s.blood)));
        }
        if self.stock() * 5 < self.bay().crumbs * 2 {
            // Where there is the least of it.
            let bay = self.bay();
            let corners = (0..8).map(|n| {
                let turn = n as f32 * std::f32::consts::FRAC_PI_4;
                v(turn.cos() * bay.wide * 0.55, bay.deep * 0.6, turn.sin() * bay.wide * 0.55)
            });
            let count = |at: V| self.crumbs.iter().flatten().filter(|c| c.at.far(at) < 30.0).count();
            if let Some(at) = corners.min_by_key(|at| count(*at)) {
                say(Why::Want, 0, vec![Atom::of(Verb::Feast, 160).at(at)], "Дождь в пустой угол".into(), format!("Еды в воде мало: {} из {}", self.stock(), bay.crumbs));
            }
        }
        if let Some(f) = self.tree.found.iter().filter(|f| f.when > 60 * SECOND && f.gone == 0 && self.tick.saturating_sub(f.when) < 300 * SECOND).max_by_key(|f| f.when) {
            say(Why::Organ, f.organ as u64, vec![Atom { organ: f.organ, ..Atom::of(Verb::Grant, 6) }], format!("Мода на {}", organ(f.organ)), format!("{} первыми отрастили {}{}", f.species, organ(f.organ), of(f.blood)));
        }
        if let Some(c) = self.fate.coming {
            let (name, _) = c.doom.words();
            say(Why::Doom, u64::from(c.from), vec![Atom::of(Verb::Soften, 12)], "Укрытия на дне".into(), format!("{name}: {}", if self.tick < c.from { "уже скоро" } else { "прямо сейчас" }));
            say(Why::Doom, u64::from(c.from) | 1 << 40, vec![Atom::of(Verb::Stoke, 12)], "Раздуть беду".into(), format!("{name}: пусть останутся лучшие"));
        }
        if hunters * 16 < wild {
            say(Why::Tame, 0, vec![Atom::of(Verb::Wake, 2)], "Зубы из прошлого".into(), format!("Хищников {hunters} на {wild}: вода расслабилась"));
        } else if hunters * 3 > wild {
            say(Why::Toothy, 0, vec![Atom::of(Verb::Lull, 24)], "Тихий час".into(), format!("Хищников уже {hunters} из {wild}"));
        }
    }

    /// Keeps the card there is for a matter, or makes one: the plain one, and beside it one of a line bought before.
    fn put(&mut self, draft: Draft) {
        let tick = self.tick;
        let mut had = false;
        for c in self.deck.cards.iter_mut().filter(|c| c.whose == draft.whose && c.why == draft.why && c.about == draft.about) {
            had = true;
            if c.left == 0 {
                c.seen = tick;
            }
        }
        if had {
            return;
        }
        let mut luck = self.deck.luck();
        let lines: Vec<Line> = self.deck.lines.iter().filter(|l| l.why == draft.why).cloned().collect();
        let sum: f32 = lines.iter().map(|l| l.fit).sum();
        let mut at = luck.part() * sum;
        let bred = lines.into_iter().find(|l| { at -= l.fit; at <= 0.0 });
        let place = draft.acts.iter().find(|a| a.place != [0; 3]).map(|a| a.place);
        for line in [None, bred.map(Some)].into_iter().map(Option::flatten) {
            if line.is_none() && self.deck.cards.iter().any(|c| c.whose == draft.whose && c.why == draft.why && c.about == draft.about) {
                continue;
            }
            let room = if draft.whose == 0 { WORLD } else { OWN };
            // A strong reason takes the place of a quiet one.
            if self.deck.on_table(draft.whose).count() >= room {
                let quiet = self.deck.cards.iter_mut().find(|c| c.whose == draft.whose && c.left == 0 && draft.why.strong() && !c.why.strong());
                let Some(quiet) = quiet else { return };
                quiet.left = tick;
            }
            let (mut acts, mut name, mut reason, mut icon) = (draft.acts.clone(), draft.name.clone(), draft.reason.clone(), draft.why.icon());
            let mut price: u32 = acts.iter().map(|a| a.verb.price(a.much)).sum();
            let id = line.as_ref().map_or(0, |l| l.id);
            if let Some(line) = &line {
                acts.iter_mut().for_each(|a| a.much = ((u32::from(a.much) * u32::from(line.force)).div_ceil(100) as u16).clamp(1, a.verb.most()));
                if let Some((verb, much)) = line.also {
                    acts.push(Atom { place: place.unwrap_or_default(), ..Atom::of(verb, much) });
                    // Of three acts at the most, and never the same one twice.
                    name = format!("{name} и {}", match verb { Verb::Feast => "пир", Verb::Lull => "тишина", Verb::Wake => "зубы", _ => "ярость" });
                    icon = "leap";
                } else if acts == draft.acts {
                    continue;
                } else {
                    name = format!("{name}, крепче");
                }
                // What is stronger costs a little less for each part of it.
                price = acts.iter().map(|a| a.verb.price(a.much)).sum::<u32>() * 85 / 100;
                price = price.div_ceil(5) * 5;
                reason = format!("{reason}. Порода карт: {}", line.by);
            }
            self.deck.next += 1;
            let until = tick + LIVES.0 + luck.below((LIVES.1 - LIVES.0) as usize) as u32;
            let deed = Deed { id: format!("c{}", self.deck.next), who: draft.whose, acts, strength: 1, price: price.max(5), own: draft.whose != 0, name, reason, until, side: None };
            if self.able_to(&deed).is_ok() || draft.whose == 0 && self.able_to(&Deed { who: 0, ..deed.clone() }).is_ok() {
                self.deck.cards.push(Card { deed, why: draft.why, whose: draft.whose, about: draft.about, icon, line: id, seen: tick, left: 0 });
            }
        }
    }

    /// The deed of a card for whoever is about to buy it, so strong; or of a stake of so many stars on a side.
    ///
    /// # Errors
    /// When there is no such card any more, or it cannot be done now.
    pub fn card(&self, id: &str, who: i64, strength: u8, stars: u32) -> Result<Deed, Refused> {
        let stake = || {
            let (n, side) = id.strip_prefix('s')?.split_once('-')?;
            let (d, side) = (self.deck.dispute.as_ref()?, side.parse::<u8>().ok()?);
            (n.parse() == Ok(d.id) && side < 2).then(|| Deed { id: id.to_owned(), who, strength: 1, price: stars, name: d.sides[usize::from(side)].name.clone(), until: d.till, side: Some((d.id, side)), ..Deed::default() })
        };
        let card = || self.deck.cards.iter().find(|c| c.deed.id == id && (c.whose == 0 || c.whose == who)).map(|c| Deed { who, strength, ..c.deed.clone() });
        let deed = stake().or_else(card).ok_or(Refused::Gone)?;
        self.payable(&deed)?;
        Ok(deed)
    }

    /// A card was bought and done: its line stands higher, a child is born to it, and two that came together join.
    pub(crate) fn sold(&mut self, deed: &Deed, by: &str) {
        let tick = self.tick;
        self.deck.fared[0] += 1;
        let mut luck = self.deck.luck();
        if let Some(c) = self.deck.cards.iter_mut().find(|c| c.deed.id == deed.id) {
            let (why, id) = (c.why, c.line);
            if c.left == 0 {
                c.left = tick;
            }
            let was = self.deck.lines.iter_mut().find(|l| l.id == id).map(|l| {
                l.fit = (l.fit + 1.0).min(4.0);
                l.clone()
            });
            let (force, also) = was.map_or((100, None), |l| (l.force, l.also));
            let extras: &[(Verb, u16)] = if deed.own { &[(Verb::Feast, 48), (Verb::Fury, 15), (Verb::Lull, 8)] } else { &[(Verb::Feast, 96), (Verb::Lull, 10), (Verb::Wake, 1)] };
            let extra = extras[luck.below(extras.len())];
            let twist = also.is_none() && !deed.acts.iter().any(|a| a.verb == extra.0) && luck.part() < 0.5;
            let child = if twist { (force, Some(extra)) } else { ((force * 3 / 2).min(300), also) };
            if why != Why::Joined && !self.deck.lines.iter().any(|l| (l.why, l.force, l.also) == (why, child.0, child.1)) {
                self.deck.next += 1;
                self.deck.fared[1] += 1;
                self.deck.lines.push(Line { id: self.deck.next, why, force: child.0, also: child.1, by: by.to_owned(), fit: 1.0 });
                if self.deck.lines.len() > LINES
                    && let Some(least) = (0..LINES).min_by(|a, b| self.deck.lines[*a].fit.total_cmp(&self.deck.lines[*b].fit))
                {
                    self.deck.lines.remove(least);
                }
            }
        }
        if deed.own || deed.acts.len() > 1 {
            return;
        }
        self.deck.recent.retain(|r| tick < r.0 + MEET);
        let other = self.deck.recent.iter().position(|r| r.2.acts[0].verb != deed.acts[0].verb);
        if let Some((_, first, was)) = other.map(|n| self.deck.recent.remove(n)) {
            self.deck.next += 1;
            let acts = vec![was.acts[0], deed.acts[0]];
            let price = (acts.iter().map(|a| a.verb.price(a.much)).sum::<u32>() * 80 / 100).div_ceil(5) * 5;
            let joined = Deed { id: format!("c{}", self.deck.next), acts, strength: 1, price, name: "Две силы разом".into(), reason: format!("{first} и {by} сошлись: «{}» и «{}»", was.name, deed.name), until: tick + 180 * SECOND, ..Deed::default() };
            self.tell("Две карты сошлись в одну: она на столе три минуты".into());
            self.deck.cards.push(Card { deed: joined, why: Why::Joined, whose: 0, about: u64::from(self.deck.next), icon: Why::Joined.icon(), line: 0, seen: tick + 180 * SECOND, left: 0 });
        } else {
            self.deck.recent.push((tick, by.to_owned(), deed.clone()));
        }
    }

    /// Begins a dispute when it is time, and settles one whose time is up.
    fn disputes(&mut self) {
        let tick = self.tick;
        while let Some(n) = self.deck.owed.iter().position(|o| o.2 <= tick) {
            let (words, act, _) = self.deck.owed.remove(n);
            self.act(&act, act.much, 0);
            self.tell(words);
        }
        if self.deck.dispute.as_ref().is_some_and(|d| tick >= d.till + LATE) {
            let Some(d) = self.deck.dispute.take() else { return };
            self.deck.next_dispute = tick + PEACE;
            let [a, b] = &d.sides;
            if a.sum + b.sum == 0 {
                return self.tell("Спор ничем не кончился: никто ничего не поставил".into());
            }
            if a.sum == b.sum {
                for s in &d.sides {
                    self.deck.owed.push((format!("Поровну: малое получает и «{}»", s.name), s.small, tick));
                }
                return self.marvel(format!("Спор вничью, {} ★ на {} ★: обе стороны получат малое", a.sum, b.sum));
            }
            let (won, lost) = if a.sum > b.sum { (a, b) } else { (b, a) };
            let first = won.by.first().map_or("", |(who, _)| who.as_str());
            self.marvel(format!("Спор решён: «{}», {} ★ против {} ★. Больше всех поставил {first}", won.name, won.sum, lost.sum));
            if lost.sum > 0 {
                self.deck.owed.push((format!("И проигравшим своё: «{}», малая сила", lost.name), lost.small, tick + 15 * SECOND));
            }
            self.act(&won.act, won.act.much, 0);
            return;
        }
        if self.deck.dispute.is_some() || !tick.is_multiple_of(SECOND) {
            return;
        }
        if self.deck.next_dispute == 0 {
            self.deck.next_dispute = tick + PEACE / 3;
        }
        if tick >= self.deck.next_dispute && self.players.values().any(|p| p.open > 0) {
            let about = self.deck.luck().below(3);
            self.quarrel_about(about);
        }
    }

    /// Two opposite deeds against each other: about the species there is most of with 0, about hunters with 1, about food.
    pub fn quarrel_about(&mut self, what: usize) {
        let bay = self.bay();
        let at = v(0.0, bay.deep * 0.6, 0.0);
        let wild = self.all.iter().filter(|c| c.owner == 0 && !c.guest).count();
        let top = self.tree.species.iter().max_by_key(|s| s.now).filter(|s| usize::from(s.now) * 7 > wild && s.now >= 14).map(|s| (s.id, s.name.clone()));
        let side = |name: String, act: Atom, small: u16| Side { name, act, small: Atom { much: small, ..act }, ..Side::default() };
        let sides = match (what, top) {
            (0, Some((id, name))) => [side(format!("{name} множатся"), Atom::of(Verb::Brood, 12).about(id), 3), side(format!("{name} хворают"), Atom::of(Verb::Sicken, 70).about(id), 15)],
            (1, _) => [side("Проснутся хищники прошлого".into(), Atom::of(Verb::Wake, 8), 2), side("Хищники уснут".into(), Atom::of(Verb::Lull, 90), 20)],
            _ => [side("Сытая вода".into(), Atom::of(Verb::Feast, 500).at(at), 100), side("Голод".into(), Atom::of(Verb::Drain, 70), 15)],
        };
        self.argue(sides, self.tick + DISPUTE);
    }

    /// A dispute over a disaster that has just been told of: it is over before that begins. One that goes on already is
    /// let be, for stars may lie on it.
    pub(crate) fn quarrel_over(&mut self, name: &str, from: u32) {
        if self.deck.dispute.is_none() {
            let side = |words: &str, verb, much| Side { name: format!("{name}: {words}"), act: Atom::of(verb, much), small: Atom::of(verb, 10), ..Side::default() };
            self.argue([side("смягчить", Verb::Soften, 60), side("раздуть", Verb::Stoke, 60)], from - LATE - 8 * SECOND);
        }
    }

    fn argue(&mut self, sides: [Side; 2], till: u32) {
        self.deck.next += 1;
        self.tell(format!("Спор, секунд: {}. «{}» или «{}»", (till - self.tick) / SECOND, sides[0].name, sides[1].name));
        self.deck.dispute = Some(Dispute { id: self.deck.next, till, sides });
    }

    /// The cards of one player, or the world's with 0, as the page shows them: with what each will do at every
    /// strength, `%n` in the words standing for the n-th number of `much`.
    #[must_use]
    pub fn hand(&self, whose: i64) -> Value {
        let mut cards: Vec<&Card> = self.deck.on_table(whose).filter(|c| c.deed.until > self.tick).collect();
        cards.sort_by_key(|c| (!c.why.strong(), c.why == Why::Calm, c.deed.id.len(), c.deed.id.clone()));
        let shown = |c: &Card| {
            let words: Vec<String> = c.deed.acts.iter().enumerate().map(|(n, a)| a.verb.words().replace('%', &format!("%{n}"))).collect();
            json!({
                "id": c.deed.id, "name": c.deed.name, "why": c.deed.reason, "note": words.join(". "), "much": c.deed.acts.iter().map(|a| STRENGTHS.map(|s| a.times(s))).collect::<Vec<_>>(),
                "stars": c.deed.price, "left": c.deed.until.saturating_sub(self.tick) / SECOND, "hot": c.why.strong(), "own": c.deed.own, "icon": c.icon, "bred": c.line > 0,
            })
        };
        cards.into_iter().map(shown).collect()
    }

    /// The dispute as the page shows it, while stakes are taken.
    #[must_use]
    pub fn dispute(&self) -> Value {
        let Some(d) = self.deck.dispute.as_ref() else { return Value::Null };
        let sides: Vec<Value> = d.sides.iter().map(|s| {
            let words = |a: &Atom| a.verb.words().replace('%', &a.much.to_string());
            json!({"name": s.name, "note": words(&s.act), "small": words(&s.small), "sum": s.sum, "by": s.by.iter().take(3).collect::<Vec<_>>()})
        }).collect();
        json!({"id": d.id, "left": d.till.saturating_sub(self.tick) / SECOND, "sides": sides})
    }
}
