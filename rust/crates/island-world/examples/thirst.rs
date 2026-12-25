//! Scratch: who is dying of thirst, and why.
use island_world::animal::{Cause, Doing};
use island_world::sky::Force;
use island_world::{Event, World, DT, YEAR};
use std::collections::BTreeMap;

fn main() {
    let args: Vec<u64> = std::env::args().skip(1).filter_map(|a| a.parse().ok()).collect();
    let (seed, years) = (args.first().copied().unwrap_or(1), args.get(1).copied().unwrap_or(12));
    let mut world = World::new(seed, 1);
    let mut tally: BTreeMap<String, u32> = BTreeMap::new();
    // What each parched animal was doing, second by second, while its thirst was at the top.
    let mut last: BTreeMap<u32, Vec<String>> = BTreeMap::new();
    let mut shown = 0;
    for tick in 0..(years as f32 * YEAR / DT) as u64 {
        world.step();
        for event in std::mem::take(&mut world.events) {
            if let Event::Died { id, kind, cause: Cause::Thirst, at, .. } = event {
                let beside = world.water_within(at, 150.0);
                let story = last.remove(&id).unwrap_or_default();
                let fled = story.iter().filter(|s| s.starts_with("Flee")).count();
                let key = format!("{kind:?} beside {beside} drought {} mostly {}", world.sky.has(Force::Drought), if fled * 2 > story.len() { "fleeing" } else { "other" });
                *tally.entry(key).or_insert(0) += 1;
                if beside && shown < 14 {
                    shown += 1;
                    println!("t {:.0} {kind:?} #{id} died at {:.0},{:.0} level {:.2}:", world.time, at.x, at.y, world.sky.level);
                    for line in story.iter().rev().take(26).rev() {
                        println!("      {line}");
                    }
                }
            }
        }
        if tick % 20 != 0 {
            continue;
        }
        for a in world.animals.iter().filter(|a| a.thirst >= 75.0) {
            let water = world.water_for(a);
            let hunter = world.animals.iter().filter(|h| h.kind.life().prey.contains(&a.kind)).map(|h| (h.at.distance(a.at), h.doing, h.prey == Some(a.id))).min_by(|x, y| x.0.total_cmp(&y.0));
            let line = format!(
                "{:?} thirst {:.0} health {:.0} at {:.0},{:.0} goal {:.0} away, water {:.0} away, lake within 150 {}, on land {}, hunter {:?}",
                a.doing, a.thirst, a.health, a.at.x, a.at.y, a.goal.distance(a.at), water.map_or(-1.0, |w| w.distance(a.at)), world.water_within(a.at, 150.0), world.walkable(a.at),
                hunter.map(|(far, doing, after_it)| format!("{far:.0} {doing:?}{}", if after_it { " AFTER IT" } else { "" }))
            );
            let story = last.entry(a.id).or_default();
            story.push(line);
            if story.len() > 60 {
                story.remove(0);
            }
        }
        if tick % 6000 == 0 {
            last.retain(|id, _| world.animals.iter().any(|a| a.id == *id && a.thirst >= 75.0));
        }
        let _ = Doing::Idle;
    }
    let mut rows: Vec<(u32, String)> = tally.into_iter().map(|(k, n)| (n, k)).collect();
    rows.sort();
    for (n, key) in rows.iter().rev().take(24) {
        println!("{n:>5}  {key}");
    }
}
