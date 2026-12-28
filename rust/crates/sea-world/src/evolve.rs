//! Who is left, and who came from whom. No list says how many of a form there may be: life costs more as the water
//! fills, those of one blood who crowd together fall ill, a hunter finds the shapes it meets often, and teeth are a
//! poor sieve for crumbs. What is common pays for it and what is rare is let be, and that keeps many forms alive.
//!
//! A species is a cluster of lines: whoever is born too unlike the first of its own begins another, whose ancestor it
//! is. Only when the water is nearly dead, or nobody has hunted in it for ten minutes, does one come back: a changed
//! copy of somebody who did live here.

use crate::body::{Genes, Kind, PARTS};
use crate::form::Form;
use crate::sea::{Creature, SECOND, Sea};
use crate::space::Luck;
use crate::swim::Motion;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The most species remembered, living and dead.
const KEPT: usize = 28;
/// So many at once make a species worth a word to everybody.
const KNOWN: u16 = 8;
const NEWS_APART: u32 = 40 * SECOND;
/// Nobody hunts for so long before a hunter of the past comes back.
const TAME: u32 = 600 * SECOND;
/// A species reaches so far for the sickness to pass.
const TOUCH: f32 = 14.0;

/// How strong each feedback is. Tests turn them to see that it is they that do it.
#[derive(Debug, Clone, Copy)]
pub struct Laws {
    /// How many times the crumbs the water brought before it was left to itself.
    pub food: f32,
    /// How much of a body's reach its mouth sifts: a tiny one finds less.
    pub mouth: f32,
    /// What it costs anybody, large or small, to find room in full water, a second.
    pub tight: f32,
    /// How badly teeth sift crumbs.
    pub teeth: f32,
    /// How many times what a player has of a kill one of the wild has.
    pub meat: f32,
    /// How far a hunter sees prey of a shape it never meets, of 1; and how soon a shape is familiar.
    pub blind: f32,
    pub image: f32,
    /// How often sickness breaks out among those of one blood or one shape, by how many more they are than their part.
    pub sick: f32,
    /// How unlike the first of its species one must be to begin another: see `profile`.
    pub apart: f32,
    /// The climate: how much warmth a small body loses away from the vents; and how hard the wild bite the wild.
    pub cold: f32,
    pub fangs: f32,
    /// What the toothless get out of carrion, of 1: they cannot tear it.
    pub carrion: f32,
    /// How much barer the food is for the many of one species.
    pub bare: f32,
    /// Whether disasters come by themselves.
    pub doom: bool,
}

impl Default for Laws {
    fn default() -> Self {
        Self { food: 1.5, mouth: 1.5, tight: 0.1, teeth: 0.15, meat: 2.0, blind: 0.35, image: 4.0, sick: 0.02, apart: 1.8, cold: 0.0, fangs: 1.0, carrion: 0.4, bare: 4.0, doom: true }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Species {
    pub id: u16,
    pub name: String,
    /// The species it broke away from, 0 for the first and for a player's strays; and whose stray began it.
    pub from: u16,
    pub blood: i64,
    pub form: Form,
    /// The first of it: what all others are measured by.
    pub first: Genes,
    pub born: u32,
    pub died: u32,
    pub now: u16,
    pub most: u16,
    pub hunts: bool,
}

/// An organ, when the water first had it, and in whom.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Found {
    pub organ: Kind,
    pub when: u32,
    pub species: String,
    pub blood: i64,
    /// Since when nobody of the wild has it, 0 while somebody does.
    pub gone: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Tree {
    pub species: Vec<Species>,
    next: u16,
    wild: u16,
    pub found: Vec<Found>,
    /// The best of the last hunters, for a time when there are none; and when one was last seen.
    hunter: Option<Genes>,
    hunted: u32,
    pub ruler: u16,
    /// The player whose blood runs in half of the hunters, once told of.
    pub lord: i64,
    told: u32,
    /// How many came back from memory.
    pub back: u32,
    /// The control: see `Sea::shadow`.
    #[serde(skip)]
    pub drift: Option<(Luck, Vec<Genes>)>,
}

/// The measures by which bodies and ways of life are told apart.
fn profile(genes: &Genes) -> [f32; 21] {
    let mut out = [0.0; 21];
    for p in genes.parts.iter().take(PARTS) {
        out[p.kind as usize] += f32::from(p.times.clamp(1, 8)) * f32::from(p.long.max(1));
    }
    out.iter_mut().take(13).for_each(|x| *x = x.sqrt());
    for (to, way) in out[13..18].iter_mut().zip(&genes.ways) {
        *to = way * 1.5;
    }
    (out[18], out[19]) = (genes.scale * 2.0, genes.rate * 0.2);
    out[20] = genes.bed * 1.2;
    out
}

fn apart(a: &[f32; 21], b: &[f32; 21]) -> f32 {
    a.iter().zip(b).map(|(a, b)| (a - b).powi(2)).sum::<f32>().sqrt()
}

const fn kind_words(form: Form) -> &'static str {
    match form {
        Form::Worm => "Черви",
        Form::Star => "Звёзды",
        Form::Bell => "Медузы",
        Form::Ray => "Скаты",
        Form::Spiny => "Ежи",
        Form::Jaws => "Пасти",
        Form::Fry => "Мальки",
        Form::Lump => "Комки",
    }
}

/// An organ as what somebody has grown.
#[must_use]
pub const fn organ(kind: Kind) -> &'static str {
    ["тело", "глаза", "хвост", "пасть", "шипы", "панцирь", "огонёк", "железу", "желудок", "почку", "плавники", "пузырь", "присоски"][kind as usize]
}

impl Tree {
    /// What part of the wild a species was when last counted; nobody's is none.
    pub(crate) fn part(&self, id: u16) -> f32 {
        self.get(id).map_or(0.0, |s| f32::from(s.now) / f32::from(self.wild.max(1)))
    }

    #[must_use]
    pub fn get(&self, id: u16) -> Option<&Species> {
        self.species.iter().find(|s| s.id == id && id > 0)
    }

    /// One of the control is gone, whichever.
    pub(crate) fn lost(&mut self) {
        if let Some((luck, all)) = self.drift.as_mut().filter(|(_, all)| !all.is_empty()) {
            all.swap_remove(luck.below(all.len()));
        }
    }

    /// One comes into the control: a child of anybody there, or whoever came into the water from outside.
    pub(crate) fn came(&mut self, outside: Option<&Genes>) {
        if let Some((luck, all)) = &mut self.drift {
            let genes = match outside {
                None if !all.is_empty() => all[luck.below(all.len())].copied(luck).0,
                _ => outside.cloned().unwrap_or_else(|| Genes::any(luck)),
            };
            all.push(genes);
        }
    }

    /// Finds one just born its species, and says whether it is a new one.
    fn place(&mut self, c: &Creature, tick: u32, name: String, far: f32) -> (u16, bool) {
        let own = profile(&c.genes);
        if self.get(c.species).is_some_and(|s| apart(&profile(&s.first), &own) < far) {
            return (c.species, false);
        }
        // Of its nearest kin first: the same step taken twice makes no two species.
        let near = self.species.iter().filter(|s| s.died == 0 && (c.species == 0 && s.blood == c.blood || c.species > 0 && s.from == c.species)).map(|s| (apart(&profile(&s.first), &own), s.id)).min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, id)) = near.filter(|(off, _)| *off < far) {
            return (id, true);
        }
        if self.species.len() >= KEPT && !self.forget() {
            return (c.species, false);
        }
        self.next = self.next.wrapping_add(1).max(1);
        while self.get(self.next).is_some() {
            self.next = self.next.wrapping_add(1).max(1);
        }
        let from = self.get(c.species).map_or(0, |s| s.id);
        self.species.push(Species { id: self.next, name: format!("{} {name}", kind_words(c.form)), from, blood: c.blood, form: c.form, first: c.genes.clone(), born: tick, now: 1, most: 1, hunts: c.able.bite > 0.0, ..Species::default() });
        (self.next, true)
    }

    /// Lets go of the dead species that came to least; its children are then its ancestor's.
    fn forget(&mut self) -> bool {
        let least = self.species.iter().enumerate().filter(|(_, s)| s.now == 0).min_by_key(|(_, s)| (s.most, s.born)).map(|(n, _)| n);
        let Some(n) = least else { return false };
        let gone = self.species.remove(n);
        self.species.iter_mut().filter(|s| s.from == gone.id).for_each(|s| s.from = gone.from);
        true
    }
}

impl Sea {
    /// Whom a wild one is of, and a line of its own for whoever is the first of a species.
    pub(crate) fn settle_in(&mut self, c: &mut Creature) {
        if c.owner != 0 || c.guest {
            return;
        }
        let name = crate::kin::nick(&mut Luck(u64::from(self.tick) << 20 ^ u64::from(c.id) << 3 ^ self.tree.species.len() as u64));
        let had = c.species;
        let (species, moved) = self.tree.place(c, self.tick, name, self.laws.apart);
        c.species = species;
        if moved && had > 0 {
            c.line = 0;
        }
    }

    /// A stray: the young of one of a player's line that goes off to live with the wild, with that player's blood.
    pub(crate) fn stray(&mut self, parent: u16) {
        self.room();
        let mut luck = self.luck;
        let Some(p) = self.find(parent).filter(|p| p.owner != 0) else { return };
        let at = p.go.at + luck.way() * (p.reach() + 1.5);
        let mut c = Creature { parent, blood: p.owner, age: p.age.saturating_add(1), genes: p.genes.copied(&mut luck).0, go: Motion { at, turn: p.go.turn, ..Motion::default() }, safe: 40, ..Creature::default() };
        let cells = (p.cells.len() / 2).max(1);
        self.luck = luck;
        c.raised(cells);
        self.born(c);
    }

    /// One comes back from the memory of the water: a changed copy of a species that was, and of a hunter if need be.
    pub(crate) fn rescue(&mut self, hunts: bool) {
        let mut luck = self.luck;
        let past: Vec<&Genes> = if hunts { self.tree.hunter.iter().chain(self.tree.species.iter().filter(|s| s.hunts).map(|s| &s.first)).collect() } else { self.tree.species.iter().map(|s| &s.first).collect() };
        // A sea kept from before it had a memory has none of them.
        let genes = if past.is_empty() { Genes::founder(if hunts { Form::Jaws } else { Form::FOUNDERS[luck.below(7)] }, &mut luck) } else { past[luck.below(past.len())].copied(&mut luck).0 };
        self.luck = luck;
        self.tree.back += 1;
        self.let_in(genes);
    }

    /// Begins a control beside the water: the same genomes now, and from now on as many births, deaths and strangers
    /// at the same moments with the same mistakes in copying, but who has a child and who dies is chance alone. What
    /// the genes of the water do and those of the control do not, selection did.
    pub fn shadow(&mut self, seed: u64) {
        self.tree.drift = Some((Luck(seed), self.all.iter().filter(|c| c.owner == 0 && !c.guest).map(|c| c.genes.clone()).collect()));
    }

    /// The feedbacks that go by the second: sickness among those who crowd, and those who come back.
    pub(crate) fn evolve(&mut self) {
        let wild = self.all.iter().filter(|c| c.owner == 0 && !c.guest).count();
        if self.tick.is_multiple_of(10 * SECOND) {
            self.census(wild);
        }
        self.fates();
        if self.hushed() {
            return;
        }
        if wild * 4 < self.bay().crowd {
            self.rescue(false);
        } else if self.tick.saturating_sub(self.tree.hunted) > TAME {
            self.tree.hunted = self.tick;
            self.rescue(true);
        }
        self.sicken(wild);
    }

    /// Sickness knows a body by its blood or by its shape, and breaks out where there are most of a kind: those near
    /// the first to fall ill lose a part of their life, and some of them all of it.
    fn sicken(&mut self, wild: usize) {
        let mut luck = self.luck;
        let (all, forms) = (wild.max(1) as f32, self.forms());
        let mut breaks = |n: f32, fair: f32| n / all > fair && luck.part() < n * (n / all - fair) * self.laws.sick;
        let mut ill: Vec<(u16, Option<Form>)> = self.tree.species.iter().filter(|s| breaks(f32::from(s.now), 0.1)).map(|s| (s.id, None)).collect();
        ill.extend(Form::ALL.into_iter().filter(|f| breaks(forms[*f as usize] as f32, 0.2)).map(|f| (0, Some(f))));
        for (species, form) in ill {
            let of = |c: &Creature| c.owner == 0 && !c.guest && form.map_or(c.species == species, |f| c.form == f);
            let many = self.all.iter().filter(|c| of(c)).count();
            let Some(at) = self.all.iter().filter(|c| of(c)).nth(luck.below(many)).map(|c| c.go.at) else { continue };
            for c in self.all.iter_mut().filter(|c| of(c) && c.go.at.far(at) < TOUCH) {
                c.hp -= c.able.life * luck.between(0.2, 1.3);
                (c.poison, c.bitten) = (c.poison.max(16), 0);
            }
        }
        self.luck = luck;
    }

    /// Counts the species, and tells everybody of what has truly changed.
    fn census(&mut self, wild: usize) {
        let tick = self.tick;
        self.tree.wild = wild as u16;
        self.tree.species.iter_mut().for_each(|s| s.now = 0);
        let (mut organs, mut hunters) = ([false; 13], 0u32);
        let mut best: Option<&Creature> = None;
        for c in self.all.iter().filter(|c| c.owner == 0 && !c.guest) {
            if let Some(s) = self.tree.species.iter_mut().find(|s| s.id == c.species) {
                s.now += 1;
            }
            c.cells.iter().for_each(|cell| organs[cell.kind as usize] = true);
            if c.able.bite > 0.0 {
                hunters += 1;
                if best.is_none_or(|b| c.earned[5] > b.earned[5]) {
                    best = Some(c);
                }
            }
        }
        let mut news: Vec<String> = Vec::new();
        // Whoever has just grown what nobody of the wild had.
        for kind in Kind::GROWN.into_iter().filter(|k| organs[*k as usize]) {
            let known = self.tree.found.iter().position(|f| f.organ == kind);
            // What comes and goes is no news: only what was not there for an hour.
            if let Some(f) = known.map(|n| &mut self.tree.found[n]).filter(|f| f.gone == 0 || tick - f.gone < 3600 * SECOND) {
                f.gone = 0;
                continue;
            }
            let Some(c) = self.all.iter().find(|c| c.owner == 0 && !c.guest && c.cells.iter().any(|cell| cell.kind == kind)) else { continue };
            let species = self.tree.get(c.species).map_or_else(String::new, |s| s.name.clone());
            let of = self.blood(c.blood).map_or_else(String::new, |who| format!(", потомки рода {who}"));
            if tick > 60 * SECOND {
                news.push(format!("Новый орган у диких: {species} отрастили {}{of}", organ(kind)));
            }
            let found = Found { organ: kind, when: tick, species, blood: c.blood, gone: 0 };
            match known {
                Some(n) => self.tree.found[n] = found,
                None => self.tree.found.push(found),
            }
        }
        for f in &mut self.tree.found {
            f.gone = if organs[f.organ as usize] { 0 } else { f.gone.max(1).max(if f.gone == 0 { tick } else { 0 }) };
        }
        if let Some(best) = best {
            (self.tree.hunter, self.tree.hunted) = (Some(best.genes.clone()), tick);
        }
        for s in &mut self.tree.species {
            s.most = s.most.max(s.now);
            if s.now > 0 {
                s.died = 0;
            } else if s.died == 0 {
                s.died = tick;
                if s.most >= KNOWN {
                    news.push(format!("Больше нет: {}. Было их {}, прожили {} мин", s.name, s.most, (tick - s.born.min(tick)) / (60 * SECOND)));
                }
            }
        }
        // What was never more than a few leaves no memory.
        let few = |s: &Species| s.now == 0 && s.most < 4;
        for id in self.tree.species.iter().filter(|s| few(s)).map(|s| (s.id, s.from)).collect::<Vec<_>>() {
            self.tree.species.iter_mut().filter(|s| s.from == id.0).for_each(|s| s.from = id.1);
        }
        self.tree.species.retain(|s| !few(s));
        let held = self.tree.get(self.tree.ruler).map_or(0, |s| s.now);
        if let Some(top) = self.tree.species.iter().max_by_key(|s| (s.now, s.id)).filter(|s| s.id != self.tree.ruler && s.now >= KNOWN && s.now > held + 2) {
            let of = self.blood(top.blood).map_or_else(String::new, |who| format!(". Они из рода {who}"));
            news.push(format!("{} обогнали всех: их {} из {wild}{of}", top.name, top.now));
            self.tree.ruler = top.id;
        }
        let mut lords: Vec<(i64, u32)> = Vec::new();
        for c in self.all.iter().filter(|c| c.owner == 0 && c.blood != 0 && c.able.bite > 0.0) {
            match lords.iter_mut().find(|(who, _)| *who == c.blood) {
                Some((_, n)) => *n += 1,
                None => lords.push((c.blood, 1)),
            }
        }
        let lord = lords.into_iter().max_by_key(|(who, n)| (*n, *who)).filter(|(_, n)| n * 2 >= hunters && *n >= 5).map_or(0, |(who, _)| who);
        if lord != self.tree.lord {
            self.tree.lord = lord;
            if let Some(who) = self.blood(lord) {
                news.insert(0, format!("Половина хищников лагуны: потомки рода {who}"));
            }
        }
        if tick >= self.tree.told + NEWS_APART
            && let Some(first) = news.into_iter().next()
        {
            self.tree.told = tick;
            self.tell(first);
        }
    }

    /// Whose blood it is, as everybody is shown them now.
    #[must_use]
    pub fn blood(&self, who: i64) -> Option<String> {
        let p = self.players.get(&who).filter(|_| who != 0)?;
        let nick = self.find(p.creature).map_or("", |c| c.nick.as_str());
        Some(if nick.is_empty() { p.name.clone() } else { format!("{nick}, {}", p.name) })
    }

    /// The tree as the page shows it: how many wild there are; species, the most numerous first and then the last to
    /// die out, `[id, name, now, from, minutes since it began, minutes since it ended or -1, hue, hunts, blood]`;
    /// organs, `[organ, minutes, species, blood, lost]`; and blood, `[name, percent of the wild, of the hunters]`.
    #[must_use]
    pub fn tree(&self) -> Value {
        let ago = |when: u32| self.tick.saturating_sub(when) / (60 * SECOND);
        let short = |name: Option<String>| name.map(|n| n.chars().take(28).collect::<String>());
        let mut all: Vec<&Species> = self.tree.species.iter().filter(|s| s.now > 1 || s.most >= 4).collect();
        all.sort_by_key(|s| (std::cmp::Reverse(s.now), std::cmp::Reverse(s.died)));
        let wild = self.all.iter().filter(|c| c.owner == 0 && !c.guest).count();
        let hunters = self.all.iter().filter(|c| c.owner == 0 && c.able.bite > 0.0).count();
        let mut bloods: Vec<(i64, usize, usize)> = Vec::new();
        for c in self.all.iter().filter(|c| c.owner == 0 && c.blood != 0) {
            let n = bloods.iter().position(|b| b.0 == c.blood).unwrap_or_else(|| { bloods.push((c.blood, 0, 0)); bloods.len() - 1 });
            bloods[n].1 += 1;
            bloods[n].2 += usize::from(c.able.bite > 0.0);
        }
        bloods.sort_by_key(|b| (std::cmp::Reverse(b.1), b.0));
        let bloods: Vec<Value> = bloods.iter().take(3).filter_map(|(who, n, bite)| Some(json!([short(self.blood(*who))?, n * 100 / wild.max(1), bite * 100 / hunters.max(1)]))).collect();
        let mut found: Vec<&Found> = self.tree.found.iter().collect();
        found.sort_by_key(|f| std::cmp::Reverse(f.when));
        let organs = |many: usize| found.iter().take(many).map(|f| json!([organ(f.organ), ago(f.when), f.species, short(self.blood(f.blood)), u8::from(f.gone > 0)])).collect::<Vec<_>>();
        let kinds = |many: usize| all.iter().take(many).map(|s| json!([s.id, s.name, s.now, s.from, ago(s.born), if s.died > 0 { i64::from(ago(s.died)) } else { -1 }, s.first.hue, u8::from(s.hunts), short(self.blood(s.blood))])).collect::<Vec<_>>();
        // As much as goes into a kilobyte and a half, whatever the names are.
        let (mut many, mut of) = (12, 8);
        loop {
            let tree = json!({"wild": wild, "kinds": kinds(many), "organs": organs(of), "blood": bloods});
            if tree.to_string().len() <= 1500 || many + of == 0 {
                return tree;
            }
            if many > of { many -= 1 } else { of -= 1 }
        }
    }
}
