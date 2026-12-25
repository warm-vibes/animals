//! Worlds left to themselves for years, as fast as they step: `soak <seeds> <years>`. A line a year for the first
//! seed, then each seed's end: every kind's number, the mood, the land.

use island_core::Kind;
use island_world::{Event, World, DT, YEAR};
use std::collections::BTreeMap;
use std::time::Instant;

fn main() {
    let args: Vec<u64> = std::env::args().skip(1).filter_map(|a| a.parse().ok()).collect();
    let (seeds, years) = (args.first().copied().unwrap_or(4), args.get(1).copied().unwrap_or(10));
    for seed in 1..=seeds {
        let begun = Instant::now();
        let mut world = World::new(seed, 1);
        let mut low = world.counts();
        let mut high = low;
        let mut deaths = BTreeMap::new();
        let (mut moods, mut stages, mut ended) = (Vec::new(), [0_u32; 3], 0);
        for year in 1..=years {
            for _ in 0..(YEAR / DT) as u32 {
                world.step();
                for event in world.events.drain(..) {
                    if let Event::Died { kind, cause, .. } = event {
                        *deaths.entry((kind, format!("{cause:?}"))).or_insert(0_u32) += 1;
                    }
                }
            }
            moods.push(world.mood);
            stages[world.stage as usize] += 1;
            if world.ended && ended == 0 {
                ended = year;
            }
            for kind in Kind::ALL {
                low[kind.index()] = low[kind.index()].min(world.count(kind));
                high[kind.index()] = high[kind.index()].max(world.count(kind));
            }
            if seed == 1 {
                println!("  year {year:>2}: {:?} mood {:.0} sectors {} {:?}", world.counts(), world.mood, world.open.len(), world.stage);
            }
        }
        if seed == 1 {
            println!("  deaths: {deaths:?}");
        }
        let room: Vec<u32> = Kind::ALL.iter().map(|k| world.room(*k) as u32).collect();
        let ticks = years as f32 * YEAR / DT;
        println!(
            "seed {seed}: now {:?} low {low:?} room {room:?} mood now {:.0} least {:.0} mean {:.0} years calm/gold/hell {stages:?} ended {ended} sectors {} kills {} · {:.0} µs a tick",
            world.counts(), world.mood, moods.iter().copied().fold(100.0, f32::min), moods.iter().sum::<f32>() / moods.len() as f32, world.open.len(), world.tally.kills,
            begun.elapsed().as_secs_f32() * 1e6 / ticks
        );
    }
}
