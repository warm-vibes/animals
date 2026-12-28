//! The sea's own thread: eight steps a second, the frames of the areas somebody looks at, and a save every minute.

use crate::hub::{Ask, Hub, Mine, Packet, unix};
use sea_world::skins;
use sea_world::draft;
use sea_world::body::{Cell, Edit, Genes, build, whole};
use sea_world::rise::{self, RUNGS, TOP};
use sea_world::swim::{Able, able};
use sea_world::space::{BAYS, Luck};
use sea_world::chem::{STEPS, Way, vents, worth};
use sea_world::sea::SECOND;
use sea_world::wire::{LAND, Wire, area};
use sea_world::Sea;
use sea_world::power::{Done, Refused};
use serde_json::{Value, json};
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

const STEP: Duration = Duration::from_millis(125);

/// The sea to its file, whole or not at all.
fn save(sea: &Sea, folder: &Path) -> bool {
    let (new, kept) = (folder.join("sea.new"), folder.join("sea.bin"));
    let done = rmp_serde::to_vec_named(sea).map_err(|e| e.to_string()).and_then(|bytes| {
        std::fs::write(&new, bytes).and_then(|()| std::fs::File::open(&new)?.sync_all()).and_then(|()| std::fs::rename(&new, &kept)).map_err(|e| e.to_string())
    });
    if let Err(e) = &done {
        eprintln!("sea: not saved: {e}");
    }
    done.is_ok()
}

/// Does what is asked. A paid act is answered only once the sea that carried it out is on the disk; asked for again,
/// after a fall or a save that failed, it is known by its name and not done twice.
fn answer(sea: &mut Sea, folder: &Path, ask: Ask) {
    match ask {
        Ask::Play(ask) => sea.ask(ask),
        Ask::Lab { who, reply } => {
            let _ = reply.send(json!({"lab": lab(sea, who)}).to_string());
        }
        Ask::Edit { who, act, reply } => {
            let done = sea.draft(who, act);
            let _ = reply.send(json!({"edit": edit(sea, who, done.err())}).to_string());
        }
        Ask::Spend { who, reply } => {
            let _ = reply.send(sea.spend(who));
        }
        Ask::Fits { power, target, reply } => {
            let _ = reply.send(sea.fits(power, target));
        }
        Ask::Cast { order, power, target, by, thanks, reply } => {
            let thanks = thanks.then(|| (by.clone(), power.title(target)));
            once(sea, folder, order, thanks, reply, |sea| sea.cast(power, target, &by));
        }
        Ask::Card { id, who, strength, stars, reply } => {
            let _ = reply.send(sea.card(&id, who, strength, stars));
        }
        Ask::Payable { deed, reply } => {
            let _ = reply.send(sea.payable(&deed));
        }
        Ask::Carry { order, deed, by, thanks, reply } => {
            let thanks = thanks.then(|| (by.clone(), deed.name.clone()));
            once(sea, folder, order, thanks, reply, |sea| sea.carry(&deed, &by));
        }
        Ask::Height { who, act, free, view, rev, reply } => {
            sea.height(who, act, free);
            let _ = reply.send(json!({"height": sea.height_told(who, view, rev)}).to_string());
        }
        Ask::Feed { who, reply } => {
            let _ = reply.send(sea.feed(who));
        }
        Ask::Face { who, name, status } => sea.face(who, &name, status),
        Ask::Wrote { who } => sea.wrote(who),
        Ask::Carried { order, reply } => {
            let known = !order.is_empty() && sea.last_order == order;
            if !known || save(sea, folder) {
                let _ = reply.send(known);
            }
        }
    }
}

/// Carries out a paid act that was not carried out yet, and answers once that is on the disk.
fn once(sea: &mut Sea, folder: &Path, order: String, thanks: Option<(String, String)>, reply: tokio::sync::oneshot::Sender<Result<Done, Refused>>, act: impl FnOnce(&mut Sea) -> Result<Done, Refused>) {
    let again = !order.is_empty() && sea.last_order == order;
    let done = if again { Ok(Done { text: String::new() }) } else { act(sea) };
    if done.is_err() {
        let _ = reply.send(done);
        return;
    }
    if let Some((by, what)) = thanks.filter(|_| !again) {
        sea.thank(&by, &what);
    }
    if !order.is_empty() {
        sea.last_order = order;
    }
    // Not saved, it is left without an answer: whoever asked asks again, and only the save is tried again.
    if save(sea, folder) {
        let _ = reply.send(done);
    }
}

/// The sea as it was kept, brought up to this version; a new one where there was none. One that makes no sense is put
/// aside, and a new sea begins only once it is.
///
/// # Errors
/// When there is one and the disk does not give it, or does not let it be put aside: a new sea would be written over
/// it within a minute, so none is begun.
fn load(folder: &Path) -> Result<Sea, String> {
    let kept = folder.join("sea.bin");
    let bytes = match std::fs::read(&kept) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Sea::new(unix())),
        Err(e) => return Err(format!("{} is there and cannot be read: {e}", kept.display())),
    };
    match rmp_serde::from_slice::<Sea>(&bytes) {
        Ok(mut sea) => {
            sea.mend();
            Ok(sea)
        }
        Err(bad) => {
            let aside = folder.join(format!("sea.{}.bad", unix()));
            std::fs::rename(&kept, &aside).map_err(|e| format!("the kept one makes no sense ({bad}) and cannot be put aside: {e}"))?;
            eprintln!("sea: the kept one makes no sense ({bad}); put aside as {} and a new one begun", aside.display());
            Ok(Sea::new(unix()))
        }
    }
}

/// A body as a page can draw it, and what it is good at.
fn body(genes: &Genes, cells: &[Cell], can: &Able) -> Value {
    let at = |v: sea_world::V| [v.x, v.y, v.z].map(|x| (x * 100.0).round() / 100.0);
    let cells: Vec<Value> = cells.iter().map(|c| json!({"kind": c.kind as u8, "parent": c.parent, "step": c.step, "at": at(c.at), "r": c.r, "axis": at(c.axis), "flex": at(c.flex), "late": c.late})).collect();
    json!({"hue": genes.hue, "other": genes.other, "rate": genes.rate, "cells": cells, "can": {"speed": can.speed, "bite": can.bite, "life": can.life, "sight": can.sight, "thorn": can.thorn, "belly": can.belly, "light": can.light, "reach": can.reach}})
}

/// What a player may do with their body just now.
fn lab(sea: &Sea, who: i64) -> Value {
    let Some((p, c)) = sea.players.get(&who).and_then(|p| Some((p, sea.find(p.creature)?))) else { return Value::Null };
    // As large as it would be when taken: see `lab` of the world.
    let most = c.cells.len().max(4).min(rise::of(p.rung).cells.max(1));
    let shown = |genes: &Genes| {
        let cells = build(genes, most);
        body(genes, &cells, &able(&cells, genes.rate))
    };
    let (back, look) = sea.waits(who);
    json!({
        "now": shown(&c.genes), "back": back, "look": look,
        "past": p.past.iter().map(|past| shown(&past.genes)).collect::<Vec<_>>(),
        "mutants": p.mutants.iter().map(shown).collect::<Vec<_>>(),
        "undo": !p.past.is_empty(),
    })
}

/// A player's draft as it would be when grown, what it can do, and what else may be put on it.
fn edit(sea: &Sea, who: i64, no: Option<&str>) -> Value {
    let Some((p, d)) = sea.players.get(&who).and_then(|p| Some((p, p.draft.as_ref()?))) else { return json!({"no": no}) };
    let (cells, of, can) = draft::shown(&d.genes);
    let parts: Vec<Value> = d.genes.parts.iter().enumerate().map(|(n, p)| json!({"kind": p.kind.id(), "place": draft::place(&d.genes, n).map(sea_world::Place::id), "long": p.long, "times": p.times})).collect();
    let tray: Vec<Value> = draft::TRAY.iter().map(|k| json!({"kind": k.id(), "cells": draft::cells(*k), "gems": if sea.opened(who, *k) { 0 } else { draft::price(*k) }})).collect();
    json!({
        "no": no, "anew": d.anew.map(|c| c.words().0), "body": body(&d.genes, &cells, &can), "was": body(&d.base, &[], &draft::shown(&d.base).2)["can"],
        "of": of, "parts": parts, "tray": tray, "cells": cells.len(), "most": sea.budget(who), "gems": p.gems, "toll": if d.anew.is_some() { 0 } else { draft::toll(&d.base, &d.genes) },
        // What each part would bring, what is sold already, and whether there is a step to take back.
        "sells": (0..d.genes.parts.len()).map(|n| if n == 0 { 0 } else { draft::selling(&d.genes, n, d.sold).gems - d.sold.gems }).collect::<Vec<_>>(), "sold": d.sold.gems, "back": d.steps(), "same": d.base.parts == d.genes.parts,
        "skin": p.skin.saturating_sub(skins::FIRST), "skins": skins::SKINS.iter().enumerate().map(|(n, (name, stars))| json!([name, stars, p.skins.contains(&(n as u8 + 1))])).collect::<Vec<_>>(), "throw": sea.throw_in(who), "throws": skins::THROW,
    })
}

/// What a player is told of their creature.
fn told(sea: &Sea, who: i64) -> Option<(sea_world::V, Value)> {
    let p = sea.players.get(&who)?;
    let c = sea.find(p.creature)?;
    let have = c.cells.len();
    let offer: Vec<Value> = p.offer.iter().map(|edit| {
        let mut would = c.genes.clone();
        would.edit(*edit, &mut Luck(1));
        let more = whole(&would).min(rise::of(p.rung).cells).saturating_sub(have);
        let of = |n: u8| would.parts.get(usize::from(n)).map_or("flesh", |p| p.kind.id());
        match edit {
            Edit::Add(kind, place) => json!({"how": "add", "kind": kind.id(), "place": place.id(), "more": more}),
            Edit::Longer(n) => json!({"how": "longer", "kind": of(*n), "more": more}),
            Edit::Way(n) => json!({"how": "way", "kind": Way::ALL[usize::from(*n).min(5)].id(), "more": 0}),
            Edit::More(n) => json!({"how": "more", "kind": of(*n), "more": more}),
        }
    }).collect();
    let ways: Vec<Value> = Way::ALL.iter().take(5).filter(|w| c.genes.ways[**w as usize] >= 0.25).map(|w| json!(w.id())).collect();
    let (food, fear) = sea.sides(c);
    let danger = sea.danger(c).map(|(id, after)| json!([id, after]));
    let young: Vec<u16> = sea.all.iter().filter(|k| k.owner == who && k.id != c.id).map(|k| k.id).collect();
    // What the page needs to swim its own creature as it is swum here.
    let cruise = sea.pace(c) / if c.dash > 0 { 2.0 } else { 1.0 } * if sea.thick() { 0.35 } else { 1.0 };
    let flow = { let f = sea.flow(c.go.at); [f.x, f.y, f.z] };
    let mut value = json!({
        "id": c.id, "line": c.line, "name": p.name, "nick": c.nick, "cells": have, "stage": rise::of(p.rung).name, "rung": p.rung, "eaten": p.eaten, "goal": rise::of(p.rung).food, "next": RUNGS.get(usize::from(p.rung)).map(|r| json!({"name": r.name, "gift": r.gift})), "top": TOP, "rounds": p.rounds, "deed": rise::deed(p.rung).map(|(words, need, _)| json!([words, p.deed, need])), "record": p.record,
        "food": (c.food * 10.0).round() / 10.0, "need": if have > 0 && have < usize::from(c.full) { c.need() * 0.5 } else { c.need() }, "full": c.full, "most": rise::of(p.rung).cells,
        "life": (c.hp / c.able.life.max(0.1)).clamp(0.0, 1.0), "pace": sea.pace(c), "cruise": cruise, "nitro": c.nitro, "flow": flow, "sight": c.able.sight, "bite": c.able.bite,
        "agile": c.able.agile, "quick": c.able.quick, "tired": f32::from(c.tired) / SECOND as f32, "fallen": p.fallen.as_ref().map(|f| 180u32.saturating_sub(sea.tick.saturating_sub(f.when) / SECOND)).filter(|left| *left > 0), "safe": f32::from(c.safe.max(c.tender)) / SECOND as f32,
        "offer": offer, "danger": danger, "food_ids": food, "fear_ids": fear, "calling": p.calling.id(), "gems": p.gems, "gifts": p.gifts, "lived": {"seconds": p.life.played / SECOND, "eaten": p.life.eaten as u32, "kills": p.life.kills, "bitten": p.life.bitten, "pays": p.life.pays()}, "crumb": worth(&c.genes.ways, sea.air.at(c.go.at, sea.bay())) * (1.0 + c.able.belly.min(6.0) * 0.2), "ways": ways, "habit": c.habit.words(c.able.thorn + c.able.bite > 2.0), "young": young, "lives": p.lives, "kills": p.kills, "gen": c.age,
        "note": p.notes.back(), "meal": sea.hungry_in(who), "status": p.status, "auto": sea.tick.saturating_sub(p.steered) >= 6 * SECOND,
    });
    // The living hand once a second is enough: in between the page keeps the last it was told.
    if sea.tick % SECOND < 2 {
        value["cards"] = sea.hand(who);
    }
    value["up"] = sea.height_sign(who);
    value["shore"] = json!(p.rung >= sea_world::land::SHORE);
    // On land the water's dangers and offers are nothing to it.
    if let Some(land) = sea.land_told(who) {
        (value["cruise"], value["pace"], value["flow"]) = (land["pace"].clone(), land["pace"].clone(), json!([0, 0, 0]));
        (value["danger"], value["food_ids"], value["fear_ids"], value["offer"], value["deed"]) = (Value::Null, json!([]), json!([]), json!([]), Value::Null);
        value["land"] = land;
    }
    Some((c.go.at, value))
}

fn world(sea: &Sea, hub: &Hub) -> Value {
    let mut all = plain(sea, hub);
    (all["cards"], all["dispute"], all["fate"]) = (sea.hand(0), sea.dispute(), sea.fate());
    if sea.tick % (4 * SECOND) == 2 * SECOND {
        all["silt"] = json!(sea.silt.picture());
    }
    // The tree is long and changes slowly.
    if sea.tick.is_multiple_of(4 * SECOND) {
        all["tree"] = sea.tree();
    }
    all
}

fn plain(sea: &Sea, hub: &Hub) -> Value {
    let show = &sea.show;
    let on = sea.tick >= show.from;
    let soon = !on && show.from - sea.tick <= 20 * SECOND;
    let left = if on { show.till.saturating_sub(sea.tick) } else { show.from - sea.tick } / SECOND;
    let (name, hint) = show.kin.words();
    json!({
        "tick": sea.tick, "level": sea.level, "bay": sea.bay().name, "wide": sea.bay().wide, "deep": sea.bay().deep, "cells": sea.bay().cells, "creatures": sea.all.len(), "crumbs": sea.stock(), "players": sea.players.values().filter(|p| p.open > 0).count(),
        "watching": hub.open.load(Ordering::Relaxed), "cost": hub.cost.load(Ordering::Relaxed), "news": sea.news, "top": sea.top, "day": sea.best.who.ne(&0).then(|| json!([sea.best.name, sea.best.much])), "mods": sea.mods.iter().map(|m| json!({"id": m.power.id(), "name": m.power.words().0, "by": m.by, "left": m.till.saturating_sub(sea.tick) / SECOND})).collect::<Vec<_>>(), "wonder": sea.wonder,
        "oxygen": sea.air.mean(), "mass": sea.living.mass, "ways": Way::ALL.iter().filter(|w| sea.living.ways[**w as usize] >= 4).map(|w| w.words()).collect::<Vec<_>>(),
        "next": STEPS.get(usize::from(sea.level)).map(|s| json!({"name": BAYS[usize::from(sea.level) + 1].name, "oxygen": s.oxygen, "mass": s.mass, "ways": s.ways})),
        "vents": vents(sea.level).iter().map(|v| [v.x, v.z]).collect::<Vec<_>>(),
        "show": (on || soon).then(|| json!({"id": show.kin.id(), "name": name, "hint": hint, "on": on, "left": left, "at": [show.at.x, show.at.y, show.at.z], "way": [show.way.x, show.way.z]})),
    })
}

pub fn run(hub: &Arc<Hub>, asked: &mpsc::Receiver<Ask>, folder: &Path) {
    let mut sea = match load(folder) {
        Ok(sea) => sea,
        Err(why) => return eprintln!("sea: {why}; nothing is begun in its place"),
    };
    sea.clock = unix();
    if let Ok(mut old) = hub.old.write() {
        *old = sea.players.iter().filter(|(who, p)| **who > 0 && !p.guest).map(|(who, p)| (*who, p.name.clone())).collect();
    }
    let mut wire = Wire::default();
    let (mut next, mut saved, mut cost) = (Instant::now(), Instant::now(), 0.0f64);
    println!("sea: {} creatures, step {}", sea.all.len(), sea.tick);
    while !hub.stopping() {
        let from = Instant::now();
        for ask in asked.try_iter() {
            answer(&mut sea, folder, ask);
        }
        sea.clock = unix();
        sea.step();
        for (n, to) in hub.areas.iter().enumerate() {
            if to.receiver_count() > 0 {
                let (frame, key) = wire.frame(&sea, n, hub.wants[n].swap(false, Ordering::Relaxed));
                let _ = to.send(Packet { frame: frame.into(), key: key.map(Into::into) });
            }
        }
        if sea.tick.is_multiple_of(2)
            && let Ok(mut all) = hub.mine.write()
        {
            all.retain(|who, _| sea.players.get(who).is_some_and(|p| p.open > 0));
            for (who, _) in sea.players.iter().filter(|(_, p)| p.open > 0) {
                if let Some((at, value)) = told(&sea, *who) {
                    let was = all.get(who).map_or(usize::MAX, |m| m.area);
                    all.insert(*who, Arc::new(Mine { area: if sea.land.has(*who) { LAND } else { area(at, was) }, words: json!({"me": value}).to_string().into() }));
                }
            }
        }
        if sea.tick.is_multiple_of(2 * SECOND)
            && let Ok(mut all) = hub.trees.write()
        {
            let tree = |who: i64, quiet: bool| json!({"tree": {"now": sea.tick, "family": sea.family(who), "quiet": quiet}}).to_string().into();
            *all = sea.players.iter().filter(|(_, p)| p.open > 0).map(|(who, p)| (*who, tree(*who, p.quiet))).collect();
        }
        if sea.tick.is_multiple_of(60 * SECOND) {
            let letters = sea.letters();
            if let Ok(mut all) = hub.letters.lock() {
                *all = letters;
            }
        }
        if sea.tick.is_multiple_of(SECOND)
            && let Ok(mut all) = hub.world.write()
        {
            *all = json!({"world": world(&sea, hub)}).to_string().into();
        }
        cost = cost.mul_add(0.98, from.elapsed().as_secs_f64() * 1e6 * 0.02);
        hub.cost.store(cost as u32, Ordering::Relaxed);
        if let Ok(mut now) = hub.now.write() {
            now.at = unix() as f64;
        }
        if saved.elapsed() > Duration::from_secs(60) {
            save(&sea, folder);
            saved = Instant::now();
        }
        next += STEP;
        let now = Instant::now();
        if next > now {
            std::thread::sleep(next - now);
        } else if now - next > STEP * 8 {
            // The machine was busy: the lost time is not lived through again.
            next = now;
        }
    }
    save(&sea, folder);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_paid_act_is_done_once_and_is_on_the_disk_before_it_is_answered() {
        use sea_world::power::{Power, Target};
        let folder = std::env::temp_dir().join(format!("sea-act-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let mut sea = Sea::new(4);
        let ask = |sea: &mut Sea, folder: &Path| {
            let (reply, mut answer_) = tokio::sync::oneshot::channel();
            answer(sea, folder, Ask::Cast { order: "a".into(), power: Power::Ocean, target: Target { who: 1, n: 0 }, by: "Аня".into(), thanks: true, reply });
            answer_.try_recv().ok()
        };
        let (was, seen) = (sea.air.mean(), sea.wonder.0);
        // A folder that is not there: done, and not answered.
        assert!(ask(&mut sea, &folder.join("none")).is_none());
        assert!(ask(&mut sea, &folder).unwrap().is_ok());
        assert!((sea.air.mean() - was - 0.04).abs() < 1e-3, "once, though asked for twice");
        assert_eq!(sea.wonder, (seen + 2, "Спасибо: Аня. Вдох океана".to_owned()), "thanked once too");
        assert_eq!(load(&folder).unwrap().last_order, "a");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_stake_counts_once_and_outlives_a_restart() {
        let folder = std::env::temp_dir().join(format!("sea-stake-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let mut sea = Sea::new(4);
        sea.quarrel_about(2);
        let id = format!("s{}-1", sea.dispute()["id"]);
        let deed = sea.card(&id, 7, 1, 25).unwrap();
        let ask = |sea: &mut Sea, order: &str, folder: &Path| {
            let (reply, mut said) = tokio::sync::oneshot::channel();
            answer(sea, folder, Ask::Carry { order: order.into(), deed: deed.clone(), by: "Аня".into(), thanks: true, reply });
            said.try_recv().ok()
        };
        // Not on the disk, so not answered; asked again, it is not staked twice; nor after a fall and a start.
        assert!(ask(&mut sea, "a", &folder.join("none")).is_none());
        assert!(ask(&mut sea, "a", &folder).unwrap().is_ok());
        let mut sea = load(&folder).unwrap();
        assert!(ask(&mut sea, "a", &folder).unwrap().is_ok());
        assert_eq!(sea.dispute()["sides"][1]["sum"], 25);
        assert!(ask(&mut sea, "b", &folder).unwrap().is_ok());
        assert_eq!(sea.dispute()["sides"][1]["sum"], 50, "another payment is another stake");
        // Over: what comes after it is refused, and its stars go back.
        (0..110 * SECOND).for_each(|_| sea.step());
        assert_eq!(ask(&mut sea, "c", &folder), Some(Err(Refused::Gone)));
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// Every save on the shelf is what a real server of that version wrote, with one player in it. Before anything that
    /// is kept is changed, the save of the version before is put there; all of them open here for ever.
    #[test]
    fn a_save_of_every_version_before_opens_with_its_player_in_it() {
        let shelf: [(&str, &[u8]); 2] = [("f590f54", include_bytes!("../saves/f590f54.bin")), ("ee60fe2", include_bytes!("../saves/ee60fe2.bin"))];
        for (version, bytes) in shelf {
            let folder = std::env::temp_dir().join(format!("sea-shelf-{version}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&folder);
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join("sea.bin"), bytes).unwrap();
            let mut sea = load(&folder).unwrap();
            assert!(sea.tick > 1000, "{version}: it is the old sea and no new one");
            let (who, p) = sea.players.iter().next().unwrap();
            let (who, name, rung, record) = (*who, p.name.clone(), p.rung, p.record);
            assert!(name.starts_with("Разработчик") && rung >= 2 && record > 0, "{version}: {name} {rung} {record}");
            assert_eq!(sea.find(p.creature).map(|c| (c.owner, c.rung)), Some((who, rung)));
            assert!(p.opened.is_empty() && p.plan.is_none() && p.draft.is_none(), "it knew of no editor");
            (0..200).for_each(|_| sea.step());
            // It knew of nothing above the land, and may go there.
            assert!(sea.heights.all.is_empty());
            (0..2).for_each(|_| sea.height(who, sea_world::heights::Act::Rise, true));
            assert!(sea.height_told(who, 2, 0)["world"].is_object());
            // And what this version keeps of it opens again, no rung lost.
            assert!(save(&sea, &folder));
            let again = load(&folder).unwrap();
            assert_eq!((again.tick, &again.players[&who].name, again.players[&who].rung), (sea.tick, &name, sea.players[&who].rung));
            assert!(again.heights.all[&who].world.is_some());
            let _ = std::fs::remove_dir_all(&folder);
        }
    }

    #[test]
    fn a_sea_the_disk_does_not_give_is_left_as_it_is() {
        let folder = std::env::temp_dir().join(format!("sea-unread-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(folder.join("sea.bin")).unwrap();
        assert!(load(&folder).is_err());
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_sea_that_cannot_be_read_is_put_aside() {
        let folder = std::env::temp_dir().join(format!("sea-run-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let mut sea = Sea::new(4);
        sea.step();
        save(&sea, &folder);
        assert_eq!(load(&folder).unwrap().tick, 1);
        std::fs::write(folder.join("sea.bin"), b"no").unwrap();
        assert_eq!(load(&folder).unwrap().tick, 0);
        assert!(std::fs::read_dir(&folder).unwrap().flatten().any(|f| f.file_name().to_string_lossy().ends_with(".bad")));
        let _ = std::fs::remove_dir_all(&folder);
    }
}
