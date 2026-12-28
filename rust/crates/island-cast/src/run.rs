//! The world kept running, on a thread of its own: ten ticks a second of the clock on the wall, a look every
//! other tick, a stretch of the feed every two seconds, a save every minute, after every paid power and adoption,
//! and when the server is told to stop; what viewers ask carried out between ticks; and when a world ends, a pause,
//! and the next one.

use crate::call::{self, Sight};
use crate::faces::Faces;
use crate::hub::{Ask, Hub, Item, Now, Offer, Stretch};
use island_core::feed::{Beat, Card, Patch, Play, Said, Shot, Sky, COURTING, DYING, EATING, FLEEING, HURRYING, HURT, NEWBORN, OLD, RESTING, STANDING, YOUNG};
use island_draw::kit::Face;
use island_core::{Kind, Land, Mark, Sector, SECTOR_CELLS};
use island_world::animal::{Animal, Doing};
use island_world::deed::{Deed, Verb};
use island_world::director::Director;
use island_world::fate::Omen;
use island_world::gift::Gift;
use island_world::herald::Herald;
use island_world::places::PATH;
use island_world::power::Refused;
use island_world::sky::{Sky as Weather, Spell};
use island_world::{Event, Power, World, DT, NATURE, TICKS, VOTE};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::mpsc::Receiver;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::oneshot;

/// Ticks between looks, and looks in a stretch.
const LOOK_EVERY: u64 = 2;
const LOOKS: usize = 10;
/// How long a dead world is shown before the next begins, in seconds.
const MOURNING: f32 = 45.0;

fn save_path(data: &Path) -> PathBuf {
    data.join("world.bin")
}

/// The world to its file, whole or not at all: written beside it, put on the disk, then renamed over it.
fn save(world: &World, data: &Path) -> bool {
    use std::io::Write;
    let bytes = world.save();
    let part = data.join("world.bin.part");
    let written = !bytes.is_empty()
        && std::fs::File::create(&part).and_then(|mut file| file.write_all(&bytes).and_then(|()| file.sync_all())).is_ok()
        && std::fs::rename(&part, save_path(data)).is_ok();
    if !written {
        eprintln!("world: the save could not be written");
        return false;
    }
    // The folder too where it can be: a machine losing power must not keep an order closed in the book and forget
    // the world that has it.
    let _ = std::fs::File::open(data).and_then(|folder| folder.sync_all());
    true
}

/// The news of late to their file, so that a link into them opens after a restart; losing them is no harm.
fn keep_annals(hub: &Hub, data: &Path) {
    let whole = hub.annals.read().ok().and_then(|annals| serde_json::to_vec(&*annals).ok());
    let part = data.join("annals.json.part");
    if whole.is_none_or(|whole| std::fs::write(&part, whole).and_then(|()| std::fs::rename(&part, data.join("annals.json"))).is_err()) {
        eprintln!("annals: not kept");
    }
}

fn take_up_annals(hub: &Hub, data: &Path) {
    let kept = std::fs::read(data.join("annals.json")).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok());
    if let (Some(kept), Ok(mut annals)) = (kept, hub.annals.write()) {
        *annals = kept;
    }
}

fn menu(hub: &Hub) -> Vec<Item> {
    Power::ALL.iter().map(|p| Item { id: p.id(), label: p.words().0, note: p.words().1, stars: hub.price(*p), good: p.good(), of_a_kind: p.of_a_kind() }).collect()
}

/// A living card for a page.
fn offer(deed: &Deed, time: f64) -> Offer {
    Offer {
        id: deed.id.clone(),
        label: deed.name.clone(),
        note: deed.effect.clone(),
        reason: deed.reason.clone(),
        stars: deed.price,
        good: deed.good,
        of_a_kind: false,
        rarity: deed.rarity,
        expires_in: (deed.expires_at - time).max(0.0) as u32,
        icon: deed.icon(),
        kind: deed.target.kind().map(|kind| kind as u8),
        gift: deed.target.gift() as u8,
        twist: deed.twist.id(),
        by: deed.by.clone(),
    }
}

fn sky_of(world: &World) -> Sky {
    let (season, through) = Weather::season(world.time);
    let signs = world.signs();
    // A full moon is half a day.
    let day = Weather::daylight(world.time).max(0.4 * signs.moon);
    let tint = [[1.0, 1.0, 1.0], [1.04, 1.01, 0.92], [1.03, 0.95, 0.85], [0.9, 0.95, 1.08]][usize::from(season)];
    let light = [0, 1, 2].map(|c| (([0.34, 0.4, 0.68][c] + (1.0 - [0.34, 0.4, 0.68][c]) * day) * tint[c] * 100.0_f32).round() / 100.0);
    let weather = world.sky.weather();
    let on = |spell: Spell| if weather == spell { 1.0 } else { 0.0 };
    Sky { season, through: (through * 100.0).round() / 100.0, year: Weather::year(world.time), light, rain: on(Spell::Rain), snow: on(Spell::Snow), fog: on(Spell::Fog), heat: on(Spell::Heat), level: (world.sky.level * 100.0).round() / 100.0, moon: signs.moon, rainbow: signs.rainbow, comet: signs.comet, stars: signs.stars }
}

/// Omens an operator has switched off, by their names with commas between: `OMENS_OFF=comet,waters`.
fn quieted(mut world: World) -> World {
    world.fate.off = std::env::var("OMENS_OFF").unwrap_or_default().split(',').filter_map(|id| Omen::of(id.trim())).collect();
    world
}

/// How long before the end of an animal it is told of, in seconds: a stretch says it of all its two seconds, so the
/// last breath, about three seconds long, is drawn as the animal falls and not long before.
const SIGH: f32 = 4.0;

/// What is happening to an animal, for its voice.
fn feel_of(a: &Animal, world: &World) -> u8 {
    let life = a.kind.life();
    let sick = a.sick_until > world.time;
    // What each takes of its health in a second, as the world does it; the heaviest of them.
    let fading = if a.thirst >= 100.0 { 4.0 } else if sick { 1.6 } else if a.hunger >= 100.0 { 1.4 } else { 0.0 };
    if a.health < fading * SIGH || a.age > life.dies_by - SIGH {
        DYING
    } else if a.doing == Doing::Flee && !life.prey.is_empty() {
        FLEEING
    } else if a.age < 10.0 {
        NEWBORN
    } else if sick || a.health < 45.0 || world.fires.contains_key(&Land::cell_of(a.at)) {
        HURT
    } else if a.female && a.grown() && (0.0..12.0).contains(&a.breed_in) && a.hunger < life.breeds_under {
        COURTING
    } else {
        0
    }
}

/// How rare a power of this price is, as the page has it.
const fn rank(stars: u32) -> u8 {
    match stars {
        0..50 => 0,
        50..100 => 1,
        100..200 => 2,
        _ => 3,
    }
}

/// The cards on the table and the powers, as the video shows them.
fn table_of(now: &Now) -> Vec<Face> {
    let living = now.deck.iter().map(|card| Face { name: card.label.clone(), icon: card.icon.to_owned(), good: card.good, rank: card.rarity, price: card.stars, kind: card.kind });
    let powers = now.menu.iter().map(|item| Face { name: item.label.to_owned(), icon: item.id.to_owned(), good: item.good, rank: rank(item.stars), price: item.stars, kind: None });
    living.chain(powers).collect()
}

/// What is gathered between two stretches.
#[derive(Default)]
struct Gathered {
    shots: Vec<Shot>,
    looks: BTreeMap<Sector, Vec<Vec<i32>>>,
    who: BTreeMap<Sector, BTreeMap<u32, Card>>,
    said: Vec<Said>,
    flashes: Vec<(f32, f32, f32)>,
    plays: Vec<Play>,
    /// The number of the last piece of news: they grow over restarts too, by the clock.
    told: u64,
}

impl Gathered {
    fn look(&mut self, world: &World, director: &Director) {
        let at = self.shots.len() as f32 * LOOK_EVERY as f32 * DT;
        let index = self.shots.len();
        self.shots.push(Shot { at, x: director.at.x.round(), y: director.at.y.round(), zoom: (director.zoom * 1000.0).round() / 1000.0, cut: director.cut });
        // Nobody is seen on land that is still under its mist.
        for a in world.animals.iter().filter(|a| !world.veiled(Land::hex_of(a.at))) {
            let sector = Land::sector_of(a.at);
            let looks = self.looks.entry(sector).or_default();
            looks.resize(index + 1, Vec::new());
            let still = a.velocity.length_squared() < 16.0;
            let doing = match a.doing {
                Doing::Graze | Doing::Eat | Doing::Drink if still => EATING,
                Doing::Flee | Doing::Hunt => HURRYING,
                Doing::Rest => RESTING,
                _ => STANDING,
            };
            looks[index].extend([a.id as i32, a.at.x.round() as i32, a.at.y.round() as i32, doing]);
            let card = self.who.entry(sector).or_default().entry(a.id).or_insert_with(|| Card {
                kind: a.kind as u8,
                size: (a.size() * 100.0) as u16,
                name: world.shown_name(a).to_owned(),
                ward: world.keepers(a),
                coat: a.coat().map(|c| (c * 100.0).clamp(40.0, 160.0) as u8),
                sick: a.sick_until > world.time,
                line: world.generation(a),
                state: world.state(a),
                mark: a.genes.mark as u8,
                aura: world.aura(a),
                fresh: a.genes.mark != Mark::Plain && a.age < 8.0,
                noted: world.noted(a),
                dress: world.strain(a).map(island_world::strains::Strain::dress).unwrap_or_default(),
                age: if !a.grown() { YOUNG } else if a.age > a.kind.life().old_at { OLD } else { 0 },
                feel: feel_of(a, world),
                scar: a.tale.scars > 0,
            });
            // A hunter may begin to run for its life at any look of the stretch.
            if doing == HURRYING && card.feel != DYING && feel_of(a, world) == FLEEING {
                card.feel = FLEEING;
            }
        }
    }

    fn hear(&mut self, world: &World, events: &[Event], director: &mut Director, herald: &mut Herald) {
        let at = self.shots.len() as f32 * LOOK_EVERY as f32 * DT;
        herald.hear(world, events);
        if let Some(line) = herald.say(DT) {
            // While a bout is on nothing else is shown, but for the end of the world, which ends the bout too.
            let log = line.log || (world.bouts.on.is_some() && !world.ended);
            self.told = (self.told + 1).max(crate::hub::unix() * 4);
            let (place, who) = line.spot;
            self.said.push(Said::News { at, text: line.text, tone: line.tone.to_owned(), ring: line.ring as u8, log, place: place.map(|p| [p.x as i32, p.y as i32]), who, n: self.told });
        }
        for event in events {
            match event {
                Event::Cast { power, kind, by, .. } if by != NATURE && by != VOTE => {
                    let of = kind.map(|kind| kind as u8);
                    self.plays.push(Play { at, by: by.clone(), name: power.words().0.to_owned(), icon: power.id().to_owned(), good: power.good(), rank: rank(power.stars()), price: power.stars(), kind: of });
                }
                Event::Deed { deed, by, .. } if by != NATURE && by != VOTE => {
                    let of = deed.target.kind().map(|kind| kind as u8);
                    self.plays.push(Play { at, by: by.clone(), name: deed.name.clone(), icon: deed.icon().to_owned(), good: deed.good, rank: deed.rarity, price: deed.price, kind: of });
                }
                _ => {}
            }
            match event {
                Event::Cast { power: Power::Meteor, at: place, .. } => self.flashes.push((at, place.x, place.y)),
                Event::Deed { deed, at: place, .. } if deed.verb == Verb::Strike => self.flashes.push((at, place.x, place.y)),
                _ => {}
            }
        }
        // The camera's own words are not said: only who has paid for what is seen. A vote is no one's.
        if let Some((text, seconds)) = director.caption.take().filter(|(text, _)| director.credits(world) && !text.ends_with(VOTE)) {
            self.said.push(Said::Caption { at, text, seconds });
        }
    }

    /// Whoever has paid is thanked before all.
    fn thank(&mut self, thanks: Vec<String>) {
        let at = self.shots.len() as f32 * LOOK_EVERY as f32 * DT;
        for text in thanks {
            self.told = (self.told + 1).max(crate::hub::unix() * 4);
            self.said.push(Said::News { at, text, tone: "good".to_owned(), ring: island_core::feed::FELT, log: false, place: None, who: 0, n: self.told });
        }
    }

    /// The stretch gathered, and nothing left of it here.
    fn stretch(&mut self, n: u64, world: &World, director: &Director, faces: &Faces) -> Stretch {
        let cells = SECTOR_CELLS;
        let within = |cell: (i32, i32)| [cell.0.rem_euclid(cells) as u8, cell.1.rem_euclid(cells) as u8];
        let mut patches: BTreeMap<Sector, Patch> = BTreeMap::new();
        for (sector, mut looks) in std::mem::take(&mut self.looks) {
            looks.resize(self.shots.len(), Vec::new());
            patches.entry(sector).or_default().looks = looks;
        }
        for (sector, who) in std::mem::take(&mut self.who) {
            patches.entry(sector).or_default().who = who;
        }
        for body in &world.bodies {
            let eaten = ((1.0 - body.meat / body.whole.max(1.0)) * 3.0).clamp(0.0, 2.0) as i32;
            patches.entry(Land::sector_of(body.at)).or_default().bodies.extend([body.at.x as i32, body.at.y as i32, body.kind as i32, eaten]);
        }
        for cell in world.fires.keys() {
            patches.entry(Land::sector_of_cell(*cell)).or_default().fire.extend(within(*cell));
        }
        for cell in world.scorched.keys() {
            patches.entry(Land::sector_of_cell(*cell)).or_default().scorched.extend(within(*cell));
        }
        for (cell, worn) in world.places.wear.iter().filter(|(_, worn)| **worn >= PATH * 0.7) {
            patches.entry(Land::sector_of_cell(*cell)).or_default().paths.extend(within(*cell).into_iter().chain([(worn * 85.0).min(255.0) as u8]));
        }
        for site in &world.places.sites {
            patches.entry(Land::sector_of(site.at)).or_default().sites.extend([site.at.x as i32, site.at.y as i32, site.what as i32, (site.worth * 100.0) as i32, site.kind.map_or(-1, |kind| kind as i32)]);
        }
        for (sector, patch) in &mut patches {
            patch.looks.resize(self.shots.len(), Vec::new());
            if let Some(grass) = world.grass.get(sector) {
                patch.grass = grass.iter().map(|g| char::from_digit((g * 15.0).round().clamp(0.0, 15.0) as u32, 16).unwrap_or('0')).collect();
            }
        }
        let beat = Beat {
            n,
            long: self.shots.len() as f32 * LOOK_EVERY as f32 * DT,
            seed: world.land.seed,
            number: world.number,
            shots: std::mem::take(&mut self.shots),
            sky: sky_of(world),
            said: std::mem::take(&mut self.said),
            follow: director.follow,
            mood: world.mood.round(),
            open: world.open.iter().copied().collect(),
            alive: patches.keys().copied().collect(),
            counts: world.counts(),
            stage: world.stage as u8,
            flashes: std::mem::take(&mut self.flashes),
            herds: n.is_multiple_of(3).then(|| herds_of(world)),
            breeds: breeds_of(world),
            hexes: world.hexes.iter().filter(|hex| !world.veiled(**hex)).copied().collect(),
            title: world.title.clone(),
            bout: world.bout_told(),
            next_bout: world.bouts.next_in().round(),
            land: world.opening_told(),
            plays: std::mem::take(&mut self.plays),
        };
        // Whoever cares for an animal and has a rank is known by the light under it, where it has none of its own.
        for card in patches.values_mut().flat_map(|patch| patch.who.values_mut()).filter(|card| card.aura == [0; 3]) {
            card.aura = crate::faces::light(faces.status(&card.ward));
        }
        // Here the world's letters become names, for the pages and for the video alike.
        let (beat, beat_json) = faces.whole(beat);
        let (mut told, mut patch_json) = (Vec::with_capacity(patches.len()), HashMap::with_capacity(patches.len()));
        for (sector, patch) in patches {
            let (patch, json) = faces.whole(patch);
            told.push((sector, patch));
            patch_json.insert(sector, json);
        }
        Stretch { n, beat_json, beat, patches: told, patch_json }
    }
}

/// Each kind's animals in each quarter of a sector as one herd: their middle, and how many they are.
fn herds_of(world: &World) -> Vec<[i32; 4]> {
    let quarter = island_core::SECTOR / 4.0;
    let mut sums: BTreeMap<(i32, i32, u8), (f32, f32, i32)> = BTreeMap::new();
    for a in world.animals.iter().filter(|a| !world.veiled(Land::hex_of(a.at))) {
        let sum = sums.entry(((a.at.x / quarter).floor() as i32, (a.at.y / quarter).floor() as i32, a.kind as u8)).or_default();
        *sum = (sum.0 + a.at.x, sum.1 + a.at.y, sum.2 + 1);
    }
    sums.into_iter().map(|((_, _, kind), (x, y, n))| [(x / n as f32) as i32, (y / n as f32) as i32, i32::from(kind), n]).collect()
}

/// The breeds alive, the largest first, as they are written beside the counts: «белые олени 14».
fn breeds_of(world: &World) -> Vec<String> {
    let of_marks = world.breeds().into_iter().map(|(kind, mark, count)| (count, mark.breed(kind)));
    let of_descent = world.strains.alive.iter().map(|s| (s.count, s.name.clone()));
    let of_gifts = world.gifted().into_iter().map(|(name, count)| (count, name));
    let mut all: Vec<(u32, String)> = of_marks.chain(of_descent).chain(of_gifts).collect();
    all.sort_by_key(|(count, _)| std::cmp::Reverse(*count));
    all.into_iter().take(3).map(|(count, name)| format!("{name} {count}")).collect()
}

/// Each choice of the vote that is open, by its name, and its votes.
fn choices_of(world: &World) -> Option<Vec<(String, usize)>> {
    world.crowd.vote.as_ref().map(|v| v.choices.iter().zip(v.tally()).map(|(p, n)| (p.words().0.to_owned(), n)).collect())
}

/// What the video says to its viewers just now: what to do, and while a chat is read, how to vote from it.
fn call_of(world: &World, hub: &Hub) -> Vec<String> {
    let sick = world.animals.iter().filter(|a| a.sick_until > world.time).count();
    let sight = Sight { counts: world.counts(), stage: world.stage as u8, burning: world.fires.len(), sick: sick as f32 / world.animals.len().max(1) as f32, ended: world.ended, brink: world.on_the_brink() };
    let bout = world.bouts.on.as_ref().map(|bout| bout.phase);
    let mut call = vec![bout.map_or_else(|| call::act(&sight, |power| hub.price(power)), |phase| call::bout(phase).to_owned())];
    if hub.chat_on.load(Ordering::Relaxed) {
        call.push(if bout.is_some() { call::MOVES.to_owned() } else { call::chat(choices_of(world).as_deref()) });
    }
    if let Some(hall) = hub.hall.read().ok().filter(|hall| !hall.is_empty() && bout.is_none()) {
        call.push(hall.clone());
    }
    call
}

fn now_of(world: &World, seq: u64, first: u64, hub: &Hub) -> Now {
    let vote = world.crowd.vote.as_ref().map(|v| (v.closes - world.time).max(0.0) as f32).zip(choices_of(world));
    Now {
        at: crate::hub::unix() as f64,
        seq,
        first,
        seed: world.land.seed,
        number: world.number,
        counts: world.counts(),
        mood: world.mood.round(),
        stage: world.stage as u8,
        season: Weather::season(world.time).0,
        year: Weather::year(world.time),
        vote,
        next_vote: (world.crowd.next_vote - world.time).max(0.0) as f32,
        // New land is not offered once the world has all it can keep alive: asked for anyway, it is refused and repaid.
        // Nor a card of the chase while none is on.
        menu: menu(hub).into_iter().filter(|item| (item.id != Power::NewLand.id() || world.can_grow()) && Power::of(item.id).is_none_or(|power| world.bouts.takes(power))).collect(),
        deck: world.offers().map(|deed| offer(deed, world.time)).collect(),
        sectors: world.open.len(),
        breeds: breeds_of(world),
        ended: world.ended,
        title: world.title.clone(),
        brink: world.on_the_brink(),
        chase: world.bouts.open(),
    }
}

/// Carries out what was paid for, as `act` does it. It is answered only when the world that holds it is on the
/// disk: the order is closed on that answer, and a restart must not find a world from before it.
fn carry(world: &mut World, data: &Path, order: String, reply: oneshot::Sender<Result<(), String>>, act: impl FnOnce(&mut World) -> Result<(), Refused>) {
    // The same order again means its answer was lost or its save failed: it is saved again, never done again.
    let done = if !order.is_empty() && world.last_order == order {
        Ok(())
    } else if world.ended {
        Err("ended".to_owned())
    } else {
        act(world).map_err(|refused| format!("{refused:?}"))
    };
    if done.is_ok() {
        // What was done under no name is not remembered: it must not wipe the name of the paid order before it,
        // which may yet be asked for again.
        if !order.is_empty() {
            world.last_order = order;
        }
        if !save(world, data) {
            // Left without an answer: whoever asked asks again, and only the save is tried again.
            return;
        }
    }
    let _ = reply.send(done);
}

/// With the deck put away its cards can be neither seen nor bought: no one is told of a new one.
fn hush(events: &mut Vec<Event>, deck_off: bool) {
    if deck_off {
        events.retain(|event| !matches!(event, Event::Dealt { .. } | Event::Bred { .. }));
    }
}

/// Does what was asked of the world and answers it.
fn answer(world: &mut World, director: &Director, data: &Path, ask: Ask) {
    match ask {
        Ask::Cast { order, power, kind, by, thanks, reply } => {
            let paid = !order.is_empty();
            carry(world, data, order, reply, |world| {
                world.cast(power, kind, &by, director.focus())?;
                // Within the same act, so it is saved with it and an order asked again does not pull again.
                // A card of the chase has weighed already.
                if thanks {
                    world.thanks.push(format!("Спасибо, {by}! {}", power.words().0));
                }
                if paid && !power.of_chase() {
                    world.paid_push(&by, power.good(), power.stars());
                }
                Ok(())
            });
        }
        Ask::Enact { order, deed, by, vetted, thanks, reply } => {
            let paid = !order.is_empty();
            carry(world, data, order, reply, |world| {
                if !vetted {
                    world.payable(&deed)?;
                }
                world.enact(&deed, &by)?;
                if thanks {
                    world.thanks.push(format!("Спасибо, {by}! {}", deed.name));
                }
                if paid {
                    world.paid_push(&by, deed.good, deed.price);
                }
                Ok(())
            });
        }
        Ask::Deal { id, reply } => {
            let _ = reply.send(world.deck.find(&id).map(|deed| (Box::new(deed.clone()), world.payable(deed).map_err(|refused| format!("{refused:?}")))));
        }
        Ask::Fits { deed, reply } => {
            let _ = reply.send(world.payable(&deed).map_err(|refused| format!("{refused:?}")));
        }
        Ask::Carried { order, reply } => {
            if order.is_empty() || world.last_order != order {
                let _ = reply.send(false);
            } else if save(world, data) {
                let _ = reply.send(true);
            }
        }
        Ask::Named { uid, name } => world.rename(|one| (one == uid).then(|| name.clone())),
        Ask::Feed { viewer, reply } => {
            let _ = reply.send(world.feed(&viewer));
        }
        Ask::Vote { viewer, choice, reply } => {
            let _ = reply.send(world.vote(&viewer, choice));
        }
        Ask::Cheer { viewer, kind } => world.cheer(&viewer, kind),
        Ask::Move { viewer, shown, choice, reply } => {
            let taken = choice.is_some_and(|(side, what)| world.choose(&viewer, &shown, side, what));
            let _ = reply.send((taken, world.peek(&viewer)));
        }
        Ask::Steps { viewer, shown, side, steps, reply } => {
            let _ = reply.send(world.step_on(&viewer, &shown, side, steps));
        }
        Ask::Adopt { viewer, shown, id, swap, reply } => {
            // The old one is let go only for one that can be taken.
            if swap && world.animals.iter().any(|a| a.id == id && world.may_take(a) && a.ward.as_ref().is_none_or(|(key, _)| *key != viewer)) {
                world.release(&viewer);
            }
            let taken = world.adopt(&viewer, &shown, id);
            if taken {
                // A viewer told the animal is theirs finds it theirs after a restart too.
                save(world, data);
            }
            let _ = reply.send(taken);
        }
        // The camera is not the world's: whoever runs both turns it.
        Ask::Look { .. } => {}
        Ask::Here { viewer } => world.greet(&viewer),
        Ask::Life { id, reply } => {
            let _ = reply.send(world.life(id));
        }
        Ask::Find { viewer, shown, id, at, reply } => {
            let _ = reply.send(world.find(&viewer, &shown, id, at));
        }
    }
}

/// How the living deck does, for the log.
fn said_of_deck(world: &World) -> String {
    let side = |good: bool| world.offers().filter(|deed| deed.good == good).count();
    let mutants = world.animals.iter().filter(|a| a.genes.gift != Gift::Plain).count();
    let fared = world.deck.fared;
    format!(
        "deck: good {} ill {} lines {} mutants {mutants}, deal {:.1} ms · dealt {} bought {} bred {} died {}",
        side(true), side(false), world.deck.lines.len(), world.deck.took, fared.minted, fared.bought, fared.bred, fared.died
    )
}

fn seed_now() -> u64 {
    crate::hub::unix() ^ 0x1514_AD00
}

/// The world that follows one that ended. It remembers the order the ended one carried out last: asked for again
/// (its answer lost on the way to the book), that order is not carried out a second time in the new world. The
/// deck goes on into it, with what viewers have made of it and without a card on the table; and so do the viewers'
/// lines, each when its keeper is there.
fn after(ended: &mut World, seed: u64) -> World {
    let mut world = World::new(seed, ended.number + 1);
    world.last_order = std::mem::take(&mut ended.last_order);
    world.carry_lines(ended);
    world.bouts.readers = std::mem::take(&mut ended.bouts.readers);
    world.deck = std::mem::take(&mut ended.deck).outlived();
    world
}

/// Runs the world until the server is told to stop; then the world is saved and this returns. It returns at once
/// when there is a save that can be neither read nor set aside, so as not to begin a world and write it over.
pub fn run(hub: &Arc<Hub>, asks: &Receiver<Ask>, data: &Path) {
    let mut world = match std::fs::read(save_path(data)) {
        Err(none) if none.kind() == std::io::ErrorKind::NotFound => World::new(seed_now(), 1),
        Err(why) => {
            eprintln!("world: the save is there and could not be read: {why}");
            return;
        }
        Ok(bytes) => match World::load(&bytes) {
            Ok(world) => world,
            Err(bad) => {
                // A save this server cannot read, damaged or of another version, is set aside, never written over, and a new
                // world begins. Orders are in the book and not in it: one paid for and not done yet is done in the new world.
                let aside = data.join(format!("world.bin.{}.bad", crate::hub::unix()));
                if let Err(why) = std::fs::rename(save_path(data), &aside) {
                    eprintln!("world: the save is not readable ({bad:?}) and could not be set aside: {why}");
                    return;
                }
                eprintln!("world: the save is not readable ({bad:?}); kept as {} and a new world begun", aside.display());
                World::new(seed_now(), 1)
            }
        },
    };
    world = quieted(world);
    // Those the save still has by name are known by their letters from here on.
    world.rename(|uid| hub.faces.of(uid));
    take_up_annals(hub, data);
    let mut director = Director::new(&world);
    let mut herald = Herald::default();
    let mut gathered = Gathered::default();
    // Stretch numbers grow over restarts too, so nothing kept anywhere answers with an older world's.
    let mut n = crate::hub::unix() / 2;
    let first = n + 1;
    let mut next = Instant::now();
    let mut ended_for = 0.0;
    let mut kinds: BTreeSet<Kind> = BTreeSet::new();
    // What goes by the clock on the wall: the feed, the numbers and the saves. The world itself may go slower.
    let (mut wall, mut due) = (0_u64, 0.0_f32);
    println!("world №{} seed {} · {} animals · {} hexes", world.number, world.land.seed, world.animals.len(), world.hexes.len());
    loop {
        next += Duration::from_millis(1000 / TICKS);
        let now = Instant::now();
        if next > now {
            std::thread::sleep(next - now);
        } else if now - next > Duration::from_millis(500) {
            next = now;   // too far behind to catch up: the world is a little late, not in a hurry
        }
        if hub.stop.load(Ordering::Relaxed) {
            // Whatever is still asked is left unanswered, which is safe: a paid order not answered is asked again.
            keep_annals(hub, data);
            if save(&world, data) {
                println!("world №{} saved; stopping", world.number);
            }
            return;
        }
        while let Ok(ask) = asks.try_recv() {
            if let Ask::Look { place, who } = ask {
                director.visit(&world, place, who);
            } else {
                answer(&mut world, &director, data, ask);
            }
        }
        wall += 1;
        world.openings_step(DT);
        world.bouts_step(DT);
        due += world.pace();
        if due >= 1.0 {
            due -= 1.0;
            world.step();
        }
        let mut events = std::mem::take(&mut world.events);
        hush(&mut events, hub.deck_off.load(Ordering::Relaxed));
        director.update(&world, &events, DT);
        gathered.hear(&world, &events, &mut director, &mut herald);
        gathered.thank(std::mem::take(&mut world.thanks));
        if let Ok(mut wards) = hub.wards.lock() {
            wards.note(&world, &events, crate::hub::unix());
        }
        if world.ended {
            ended_for += DT;
        }
        if wall.is_multiple_of(LOOK_EVERY) {
            gathered.look(&world, &director);
        }
        if gathered.shots.len() >= LOOKS {
            n += 1;
            hub.push(gathered.stretch(n, &world, &director, &hub.faces));
        }
        if wall.is_multiple_of(TICKS) {
            let mut now = now_of(&world, n, first, hub);
            hub.faces.reveal(&mut now.title);
            now.deck.iter_mut().for_each(|card| [&mut card.label, &mut card.note, &mut card.reason, &mut card.by].into_iter().for_each(|text| hub.faces.reveal(text)));
            now.breeds.iter_mut().for_each(|text| hub.faces.reveal(text));
            if let Ok(mut table) = hub.table.write() {
                *table = table_of(&now);
            }
            if let Ok(mut state) = hub.now.write() {
                *state = now;
            }
            let call = call_of(&world, hub);
            if let Ok(mut told) = hub.calls.write() {
                *told = call;
            }
            if !hub.deck_off.load(Ordering::Relaxed) {
                world.deck.watched(hub.pages());
            }
            kinds.extend(Kind::ALL.iter().filter(|k| world.count(**k) > 0));
        }
        if wall.is_multiple_of(TICKS * 60) && !world.ended {
            println!("{}", said_of_deck(&world));
            save(&world, data);
            keep_annals(hub, data);
        }
        if ended_for >= MOURNING {
            println!("world №{} ended in year {} · good {} ill {}", world.number, Weather::year(world.time), world.tally.good, world.tally.bad);
            world = quieted(after(&mut world, seed_now()));
            director = Director::new(&world);
            ended_for = 0.0;
            save(&world, data);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("island-run-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    /// Asks the world for rain under an order's name: what it answered, or None when it gave no answer.
    fn rain(world: &mut World, director: &Director, data: &Path, order: &str) -> Option<Result<(), String>> {
        let (reply, mut heard) = oneshot::channel();
        answer(world, director, data, Ask::Cast { order: order.to_owned(), power: Power::Rain, kind: None, by: "Вася".to_owned(), thanks: false, reply });
        heard.try_recv().ok()
    }

    fn on_disk(data: &Path) -> World {
        World::load(&std::fs::read(save_path(data)).expect("a save")).expect("a world")
    }

    #[test]
    fn an_order_asked_twice_is_cast_once_and_is_on_the_disk_before_it_is_answered() {
        let data = folder("twice");
        std::fs::create_dir_all(&data).expect("a folder");
        let mut world = World::new(7, 1);
        let director = Director::new(&world);
        assert_eq!(rain(&mut world, &director, &data, "a"), Some(Ok(())));
        assert_eq!((world.tally.good, on_disk(&data).tally.good, on_disk(&data).last_order.as_str()), (1, 1, "a"), "answered, so on the disk");
        assert_eq!(rain(&mut world, &director, &data, "a"), Some(Ok(())), "asked again it is still done");
        assert_eq!(world.tally.good, 1, "and was not cast again");
        assert_eq!(rain(&mut world, &director, &data, "b"), Some(Ok(())));
        assert_eq!((world.tally.good, on_disk(&data).last_order.as_str()), (2, "b"));
        // A world loaded after a restart knows the order too.
        let mut loaded = on_disk(&data);
        assert_eq!(rain(&mut loaded, &director, &data, "b"), Some(Ok(())));
        assert_eq!(loaded.tally.good, 2);
        let carried = |world: &mut World, order: &str| {
            let (reply, mut heard) = oneshot::channel();
            answer(world, &director, &data, Ask::Carried { order: order.to_owned(), reply });
            heard.try_recv().ok()
        };
        assert_eq!((carried(&mut world, "b"), carried(&mut world, "a"), carried(&mut world, "")), (Some(true), Some(false), Some(false)));
        // A cast under no name is carried out and leaves the remembered order as it was.
        assert_eq!(rain(&mut world, &director, &data, ""), Some(Ok(())));
        assert_eq!((world.tally.good, world.last_order.as_str(), on_disk(&data).last_order.as_str()), (3, "b", "b"));
        assert_eq!(rain(&mut world, &director, &data, "b"), Some(Ok(())));
        assert_eq!(world.tally.good, 3, "so the order before it is still not cast twice");
        // An animal kept has its keeper on its card and its life told to whoever asks.
        let id = world.animals[0].id;
        let (reply, mut heard) = oneshot::channel();
        answer(&mut world, &director, &data, Ask::Adopt { viewer: "tg:1".to_owned(), shown: "Аня".to_owned(), id, swap: false, reply });
        assert_eq!(heard.try_recv(), Ok(true));
        let (reply, mut heard) = oneshot::channel();
        answer(&mut world, &director, &data, Ask::Life { id, reply });
        assert!(heard.try_recv().is_ok_and(|life| life.is_some_and(|life| life.keeper == "Аня" && life.generation == 1)));
        let mut gathered = Gathered::default();
        gathered.look(&world, &director);
        assert!(gathered.who.values().any(|who| who.get(&id).is_some_and(|card| card.ward == "Аня" && card.line == 1)));
        // A refusal changes nothing and is answered at once.
        world.ended = true;
        assert_eq!(rain(&mut world, &director, &data, "c"), Some(Err("ended".to_owned())));
        assert_eq!((world.last_order.as_str(), world.tally.good), ("b", 3));
        assert_eq!(rain(&mut world, &director, &data, "b"), Some(Ok(())), "what was done before the end is still done");
        let mut next = after(&mut world, 8);
        assert_eq!((next.number, next.tally.good), (2, 0));
        assert!(next.lines.contains_key("tg:1") && next.animals.iter().all(|a| a.ward.is_none()), "a line sleeps till its keeper is there");
        answer(&mut next, &director, &data, Ask::Here { viewer: "tg:1".to_owned() });
        assert!(next.animals.iter().any(|a| a.ward.is_some()), "and goes on");
        assert_eq!(rain(&mut next, &director, &data, "b"), Some(Ok(())));
        assert_eq!(next.tally.good, 0, "nor is it cast in the world that follows");
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn a_cast_that_cannot_be_saved_is_not_answered_and_asked_again_is_only_saved() {
        let data = folder("unsaved");
        let mut world = World::new(7, 1);
        let director = Director::new(&world);
        assert_eq!(rain(&mut world, &director, &data, "a"), None, "no folder to save into: no answer");
        assert_eq!(world.tally.good, 1);
        std::fs::create_dir_all(&data).expect("a folder");
        assert_eq!(rain(&mut world, &director, &data, "a"), Some(Ok(())));
        assert_eq!((world.tally.good, on_disk(&data).tally.good), (1, 1), "cast once, and now kept");
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn a_paid_card_of_the_chase_acts_once_however_often_it_is_asked_and_is_refused_with_no_chase() {
        let data = folder("chase");
        let mut world = World::new(7, 1);
        let director = Director::new(&world);
        let lay = |world: &mut World, order: &str| {
            let (reply, mut heard) = oneshot::channel();
            answer(world, &director, &data, Ask::Cast { order: order.to_owned(), power: Power::Breath, kind: None, by: "Вася".to_owned(), thanks: false, reply });
            heard.try_recv().ok()
        };
        assert_eq!(lay(&mut world, "z"), Some(Err("NoChase".to_owned())), "refused, and so paid back");
        for _ in 0..2400 {
            world.bouts_step(DT);
            world.step();
            if world.bout_told().is_some_and(|bout| bout.phase == island_core::feed::ROUND) {
                break;
            }
        }
        let gap = |world: &World| world.bout_told().map(|bout| bout.gap);
        let before = gap(&world).expect("a bout");
        // Its save fails: carried out, not answered, and the gap is wider already.
        assert_eq!(lay(&mut world, "a"), None);
        assert_eq!(gap(&world), Some(before + 1));
        std::fs::create_dir_all(&data).expect("a folder");
        assert_eq!(lay(&mut world, "a"), Some(Ok(())));
        let mut kept = on_disk(&data);
        assert_eq!(lay(&mut kept, "a"), Some(Ok(())), "nor after a restart");
        assert_eq!((gap(&world), gap(&kept)), (Some(before + 1), Some(before + 1)));
        let _ = std::fs::remove_dir_all(&data);
    }

    /// A world with cards on its table, and one of them.
    fn dealt() -> (World, Deed) {
        let mut world = World::new(7, 1);
        (0..300).for_each(|_| world.step());
        let card = world.offers().next().cloned().expect("a card");
        (world, card)
    }

    #[test]
    fn a_card_is_carried_out_once_under_its_order_as_a_power_is() {
        let data = folder("card");
        let (mut world, card) = dealt();
        let director = Director::new(&world);
        let enact = |world: &mut World, order: &str, deed: &Deed| {
            let (reply, mut heard) = oneshot::channel();
            answer(world, &director, &data, Ask::Enact { order: order.to_owned(), deed: Box::new(deed.clone()), by: "Вася".to_owned(), vetted: true, thanks: false, reply });
            heard.try_recv().ok()
        };
        assert_eq!(enact(&mut world, "a", &card), None, "no folder to save into: no answer");
        assert_eq!((world.deck.fared.bought, world.deck.lines.len()), (1, 2));
        std::fs::create_dir_all(&data).expect("a folder");
        assert_eq!(enact(&mut world, "a", &card), Some(Ok(())), "asked again it is only saved");
        let mut kept = on_disk(&data);
        assert_eq!((kept.deck.fared.bought, kept.deck.lines.len(), kept.last_order.as_str()), (1, 2, "a"), "its child is in the same save");
        assert_eq!(enact(&mut kept, "a", &card), Some(Ok(())), "nor after a restart is it done again");
        assert_eq!((kept.deck.fared.bought, kept.deck.lines[0].fit), (1, world.deck.lines[0].fit));
        // What does not fit is refused by name, and a card of the world before by the world after.
        assert_eq!(enact(&mut kept, "b", &Deed { strength: 9, ..card.clone() }), Some(Err("NoKind".to_owned())));
        assert_eq!(kept.last_order, "a");
        kept.ended = true;
        assert_eq!(enact(&mut kept, "b", &card), Some(Err("ended".to_owned())));
        let mut next = after(&mut kept, 8);
        assert_eq!(next.deck.lines, world.deck.lines, "the deck goes on");
        assert_eq!((enact(&mut next, "a", &card), next.deck.fared.bought), (Some(Ok(())), 1));
        assert_eq!(enact(&mut next, "c", &card), Some(Err("Ended".to_owned())));
        // Paid for with no question asked first, as with TON, it is done only while it may still be paid for.
        let (mut world, card) = dealt();
        let unasked = |world: &mut World, order: &str, deed: &Deed| {
            let (reply, mut heard) = oneshot::channel();
            answer(world, &director, &data, Ask::Enact { order: order.to_owned(), deed: Box::new(deed.clone()), by: "Вася".to_owned(), vetted: false, thanks: false, reply });
            heard.try_recv().ok()
        };
        let late = Deed { expires_at: world.time - 600.0, ..card.clone() };
        assert_eq!((unasked(&mut world, "d", &late), world.deck.fared.bought), (Some(Err("Gone".to_owned())), 0));
        assert_eq!((unasked(&mut world, "d", &card), world.deck.fared.bought), (Some(Ok(())), 1));
        assert_eq!((unasked(&mut world, "d", &late), world.deck.fared.bought), (Some(Ok(())), 1), "done already, it is not judged anew");
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn a_card_is_given_by_its_name_while_it_can_be_done() {
        let data = folder("deal");
        let (mut world, card) = dealt();
        let director = Director::new(&world);
        let deal = |world: &mut World, id: &str| {
            let (reply, mut heard) = oneshot::channel();
            answer(world, &director, &data, Ask::Deal { id: id.to_owned(), reply });
            heard.try_recv().expect("an answer")
        };
        let fits = |world: &mut World, deed: &Deed| {
            let (reply, mut heard) = oneshot::channel();
            answer(world, &director, &data, Ask::Fits { deed: Box::new(deed.clone()), reply });
            heard.try_recv().expect("an answer")
        };
        let shown = Box::new(card.clone());
        assert_eq!(deal(&mut world, &card.id), Some((shown.clone(), Ok(()))));
        assert_eq!(deal(&mut world, "deed-ffffffff"), None);
        assert_eq!(fits(&mut world, &card), Ok(()));
        // An invoice kept until long after its card's time is not paid for.
        let late = Deed { expires_at: world.time - 600.0, ..card.clone() };
        assert_eq!(fits(&mut world, &late), Err("Gone".to_owned()));
        world.ended = true;
        assert_eq!((deal(&mut world, &card.id), fits(&mut world, &card)), (Some((shown, Err("Ended".to_owned()))), Err("Ended".to_owned())));
    }

    #[test]
    fn a_page_is_shown_the_cards_that_can_be_bought_beside_the_powers() {
        let (mut world, card) = dealt();
        let hub = Hub::new(std::sync::mpsc::channel().0);
        let now = now_of(&world, 1, 1, &hub);
        assert_eq!(now.menu.len(), 12);
        assert_eq!(now.deck.len(), world.offers().count());
        let shown = now.deck.iter().find(|offer| offer.id == card.id).expect("the card");
        assert_eq!((shown.label.as_str(), shown.note.as_str(), shown.stars, shown.good, shown.rarity), (card.name.as_str(), card.effect.as_str(), card.price, card.good, card.rarity));
        let json = serde_json::to_value(shown).expect("json");
        let mut names: Vec<&str> = json.as_object().expect("an object").keys().map(String::as_str).collect();
        names.sort_unstable();
        assert_eq!(names, ["by", "expires_in", "gift", "good", "icon", "id", "kind", "label", "note", "of_a_kind", "rarity", "reason", "stars", "twist"]);
        // A card that cannot be done is not shown, though it has its place on the table still.
        world.ended = true;
        assert!(now_of(&world, 2, 1, &hub).deck.is_empty() && world.deck.find(&card.id).is_some());
        assert!(said_of_deck(&world).starts_with("deck: good 0 ill 0 "));
    }

    #[test]
    fn no_card_is_told_of_while_the_deck_is_put_away() {
        let all = || vec![Event::Dealt { name: "Живая стена".to_owned(), reason: String::new(), good: true }, Event::Bred { name: "Мор".to_owned(), by: "Вася".to_owned() }, Event::VoteOpen];
        let (mut told, mut hushed) = (all(), all());
        hush(&mut told, false);
        hush(&mut hushed, true);
        assert_eq!((told, hushed), (all(), vec![Event::VoteOpen]));
    }

    #[test]
    fn a_price_the_admins_set_is_on_the_menu_and_on_the_video_at_once() {
        let (asks, _asked) = std::sync::mpsc::channel();
        let (hub, mut world) = (Hub::new(asks), World::new(7, 1));
        let rain = |now: &Now| now.menu.iter().find(|item| item.id == "rain").map(|item| item.stars);
        assert_eq!(rain(&now_of(&world, 2, 1, &hub)), Some(Power::Rain.stars()));
        hub.prices.write().expect("the prices").insert("rain".to_owned(), 30);
        assert_eq!(rain(&now_of(&world, 2, 1, &hub)), Some(30));
        world.fires.extend((0..40).map(|x| ((x, 0), 10.0)));
        assert_eq!(call_of(&world, &hub), ["Остров горит — потуши: 30 ⭐"], "and no word of a chat no one reads");
        hub.chat_on.store(true, Ordering::Relaxed);
        assert_eq!(call_of(&world, &hub)[1..], [call::chat(None)]);
    }

    #[test]
    fn a_save_the_disk_does_not_give_is_not_written_over() {
        let data = folder("unread");
        // Something that is there and cannot be read as a file.
        std::fs::create_dir_all(save_path(&data).join("inside")).expect("a folder");
        let (asks, asked) = std::sync::mpsc::channel();
        run(&Arc::new(Hub::new(asks)), &asked, &data);
        assert!(save_path(&data).join("inside").is_dir(), "the thread ended, and what was there is there");
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn the_one_that_shines_has_no_name_on_its_card_until_it_is_found() {
        let card = |world: &World, id: u32| {
            let mut gathered = Gathered::default();
            gathered.look(world, &Director::new(world));
            gathered.who.values().find_map(|who| who.get(&id).cloned()).expect("a card")
        };
        // It comes by chance, on a winter's night.
        let came = (1..=12).find_map(|seed| {
            let mut world = World::new(seed, 1);
            world.time = 3.5 * f64::from(island_world::SEASON) - 14.0;
            world.fate.off = Omen::ALL.into_iter().filter(|omen| *omen != Omen::Spirit).collect();
            (0..TICKS * 25).find_map(|_| {
                world.step();
                world.events.drain(..).find_map(|event| if let Event::Turn(island_world::fate::Turn::Spirit { id }) = event { Some(id) } else { None })
            }).map(|id| (world, id))
        });
        let (mut world, id) = came.expect("a night on which it came");
        let hidden = card(&world, id);
        assert_eq!((hidden.name.as_str(), hidden.noted, hidden.mark, hidden.aura), ("???", false, Mark::Glowing as u8, Mark::Glowing.aura()));
        assert!(world.find("tg:1", "Аня", id, island_core::Vec2::ZERO).is_some_and(|found| found.first));
        let found = card(&world, id);
        assert_eq!((found.name.as_str(), found.noted), (island_world::secrets::SPIRIT, true));
    }

    #[test]
    fn a_card_says_no_more_than_there_is_and_an_older_one_is_read() {
        let plain = Card { kind: 1, size: 98, name: "Шалун".into(), coat: [100; 3], ..Card::default() };
        let kept = Card { ward: "Аня".into(), line: 3, state: island_core::feed::ORPHAN, ..plain.clone() };
        assert_eq!(serde_json::to_string(&plain).expect("a card"), r#"{"kind":1,"size":98,"name":"Шалун","ward":"","coat":[100,100,100],"sick":false}"#);
        for card in [plain, kept] {
            assert_eq!(serde_json::from_str::<Card>(&serde_json::to_string(&card).expect("a card")).expect("read"), card);
        }
    }

    #[test]
    fn an_animal_is_told_of_by_its_age_and_what_happens_to_it() {
        let world = World::new(7, 1);
        let mut a = world.animals.iter().find(|a| a.kind == Kind::Deer && a.female).expect("a deer").clone();
        let life = a.kind.life();
        (a.age, a.breed_in) = (life.grown_at + 50.0, 100.0);
        assert_eq!(feel_of(&a, &world), 0);
        a.breed_in = 5.0;
        assert_eq!(feel_of(&a, &world), COURTING);
        a.health = 30.0;
        assert_eq!(feel_of(&a, &world), HURT);
        (a.health, a.thirst) = (6.0, 100.0);
        assert_eq!(feel_of(&a, &world), DYING);
        (a.health, a.thirst, a.sick_until) = (10.0, 0.0, world.time + 30.0);
        assert_eq!(feel_of(&a, &world), HURT, "six seconds to live are too long for a last breath");
        a.health = 5.0;
        assert_eq!(feel_of(&a, &world), DYING);
        (a.health, a.sick_until, a.doing) = (100.0, 0.0, Doing::Flee);
        assert_eq!(feel_of(&a, &world), COURTING, "a deer has nobody to hunt: that it hurries says enough");
        a.kind = Kind::Wolf;
        assert_eq!(feel_of(&a, &world), FLEEING);
        (a.kind, a.doing, a.age) = (Kind::Deer, Doing::Idle, 3.0);
        assert_eq!(feel_of(&a, &world), NEWBORN);
        a.age = life.dies_by - 2.0;
        assert_eq!(feel_of(&a, &world), DYING);
    }

    #[test]
    fn told_to_stop_the_world_is_saved_and_its_thread_ends() {
        let data = folder("stop");
        std::fs::create_dir_all(&data).expect("a folder");
        let (asks, asked) = std::sync::mpsc::channel();
        let hub = Arc::new(Hub::new(asks));
        hub.stop.store(true, Ordering::Relaxed);
        run(&hub, &asked, &data);
        assert_eq!(on_disk(&data).number, 1);
        let _ = std::fs::remove_dir_all(&data);
    }

    /// What leaves the world has names in it as they are shown at that moment: on an animal, on a card played, in the
    /// thanks. Whoever hides is nowhere in it, and the light of their rank goes too.
    #[test]
    fn whoever_hides_is_in_nothing_the_pages_and_the_video_are_told() {
        use crate::people::Seen;
        let path = std::env::temp_dir().join(format!("island-hidden-{}", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let (asks, _asked) = std::sync::mpsc::channel();
        let (book, hub) = (crate::pay::Book::open(&path).unwrap(), Hub::new(asks));
        assert!(book.seen(&Seen { uid: 7, name: "Вася", start: None, writes: true, tz: None, opened: true }).is_some());
        book.tagged(7, Some("vasya"));
        let order = crate::pay::Order { id: "a".to_owned(), uid: 7, name: "Вася".to_owned(), power: "rain".to_owned(), kind: None, stars: 500, gift: false, charge: None };
        assert!(book.make(&order) && book.paid("a", 7, "c", 500).is_some());
        let letter = hub.faces.look(&book, 7).unwrap();
        let mut world = World::new(7, 1);
        let id = world.animals.iter().find(|a| !world.veiled(Land::hex_of(a.at)) && world.aura(a) == [0; 3] && world.may_take(a)).unwrap().id;
        assert!(world.adopt("tg:7", &letter, id));
        let tell = |world: &mut World| {
            let (mut gathered, mut director) = (Gathered::default(), Director::new(world));
            world.cast(Power::Rain, None, &letter, director.focus()).unwrap();
            gathered.look(world, &director);
            let events = std::mem::take(&mut world.events);
            gathered.hear(world, &events, &mut director, &mut Herald::default());
            gathered.thank(vec![format!("Спасибо, {letter}! Дождь")]);
            let stretch = gathered.stretch(1, world, &director, &hub.faces);
            let all = String::from_utf8(stretch.patch_json.values().chain([&stretch.beat_json]).flatten().copied().collect()).unwrap();
            let card = stretch.patches.iter().find_map(|(_, patch)| patch.who.get(&id)).unwrap();
            (all, stretch.beat.plays[0].by.clone(), card.ward.clone(), card.aura)
        };
        let (all, by, ward, aura) = tell(&mut world);
        assert_eq!((by.as_str(), ward.as_str(), aura), ("Меценат Вася @vasya", "Меценат Вася @vasya", crate::faces::light(3)));
        assert!(all.contains("Спасибо, Меценат Вася @vasya! Дождь"), "{all}");
        crate::voice::hide(&hub, &book, 7, true).unwrap();
        world.sky = World::new(7, 1).sky;
        let (all, by, ward, aura) = tell(&mut world);
        assert_eq!((by.as_str(), ward.as_str(), aura), ("Аноним", "Аноним", [0; 3]));
        assert!(!all.contains("Вася") && !all.contains("vasya") && !all.contains(&letter));
        let _ = std::fs::remove_file(&path);
    }
}
