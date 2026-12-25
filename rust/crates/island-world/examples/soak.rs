//! Worlds left to themselves for years, as fast as they step: `soak <seeds> <years>`. A line a year for the first
//! seed, then each seed's end: every kind's number now and at its least, the most animals at once, deaths by
//! thirst and how many of them fell beside water, how close the animals stand, and what a tick cost. With a third
//! number, that many viewers keep an animal each and stay: how far their lines came, and how much news they made.

use island_core::Kind;
use island_world::animal::Cause;
use island_world::{Event, World, DT, YEAR};
use std::collections::BTreeMap;
use std::time::Instant;

/// How many of a hundred animals stand within `near` of another of their kind.
fn heaped(world: &World, near: f32) -> f32 {
    let close = world.animals.iter().filter(|a| world.animals.iter().any(|b| b.id != a.id && b.kind == a.kind && b.at.distance(a.at) < near)).count();
    100.0 * close as f32 / world.animals.len().max(1) as f32
}

fn main() {
    let args: Vec<u64> = std::env::args().skip(1).filter_map(|a| a.parse().ok()).collect();
    let (seeds, years) = (args.first().copied().unwrap_or(4), args.get(1).copied().unwrap_or(10));
    let keepers = args.get(2).copied().unwrap_or(0);
    let mut alive_at_end = [0_u64; 5];
    for seed in 1..=seeds {
        let begun = Instant::now();
        let mut world = World::new(seed, 1);
        let mut low = world.counts();
        let mut deaths = BTreeMap::new();
        let (mut moods, mut stages, mut ended) = (Vec::new(), [0_u32; 3], 0);
        // The most animals at once, and what a tick cost in the year that had them.
        let (mut most, mut most_cost) = (0, 0.0);
        let (mut thirst, mut beside_water, mut back) = (0_u32, 0_u32, Vec::new());
        let (mut heaps, mut looks) = (0.0, 0);
        for keeper in 0..keepers {
            if let Some(id) = world.animals.iter().find(|a| world.may_take(a)).map(|a| a.id) {
                world.adopt(&format!("tg:{keeper}"), "Зритель", id);
            }
        }
        let mut news: BTreeMap<&str, u32> = BTreeMap::new();
        for year in 1..=years {
            let year_begun = Instant::now();
            let mut most_this_year = 0;
            for tick in 0..(YEAR / DT) as u32 {
                world.step();
                if tick % 300 == 0 {
                    for keeper in 0..keepers {
                        world.greet(&format!("tg:{keeper}"));
                    }
                }
                for event in std::mem::take(&mut world.events) {
                    if seed == 1 && year == 1 + years / 2
                        && let Some((text, _)) = island_world::tell::tell(&event, &world)
                    {
                        println!("    {text}");
                    }
                    match event {
                        Event::LineBorn { .. } => *news.entry("young").or_default() += 1,
                        Event::Obituary(_) => *news.entry("obituaries").or_default() += 1,
                        Event::Heir { .. } => *news.entry("heirs").or_default() += 1,
                        Event::Woke { .. } => *news.entry("woke").or_default() += 1,
                        Event::LineWaits { .. } => *news.entry("waiting").or_default() += 1,
                        Event::Died { kind, cause, at, .. } => {
                            *deaths.entry((kind, format!("{cause:?}"))).or_insert(0_u32) += 1;
                            if cause == Cause::Thirst {
                                thirst += 1;
                                beside_water += u32::from(world.water_within(at, 150.0));
                            }
                        }
                        Event::Back(kind) => back.push(format!("{kind:?} in year {year}")),
                        _ => {}
                    }
                }
                most_this_year = most_this_year.max(world.animals.len());
                for kind in Kind::ALL {
                    low[kind.index()] = low[kind.index()].min(world.count(kind));
                }
                if tick % 600 == 0 {
                    heaps += heaped(&world, 12.0);
                    looks += 1;
                }
            }
            if most_this_year > most {
                (most, most_cost) = (most_this_year, year_begun.elapsed().as_secs_f32() * 1e6 / (YEAR / DT));
            }
            moods.push(world.mood);
            stages[world.stage as usize] += 1;
            if world.ended && ended == 0 {
                ended = year;
            }
            if seed == 1 {
                println!("  year {year:>2}: {:?} mood {:.0} hexes {} {:?}", world.counts(), world.mood, world.hexes.len(), world.stage);
            }
        }
        if seed == 1 {
            println!("  deaths: {deaths:?}");
        }
        for kind in Kind::ALL {
            alive_at_end[kind.index()] += u64::from(world.count(kind) > 0);
        }
        let room: Vec<u32> = Kind::ALL.iter().map(|k| world.room(*k) as u32).collect();
        let ticks = years as f32 * YEAR / DT;
        println!(
            "seed {seed}: now {:?} low {low:?} room {room:?} mood now {:.0} least {:.0} mean {:.0} years calm/gold/hell {stages:?} ended {ended} hexes {} kills {} · thirst {thirst}, beside water {beside_water} · came back {back:?} · {:.1}% stand on another · most {most} animals at {most_cost:.0} µs a tick · {:.0} µs a tick over all",
            world.counts(), world.mood, moods.iter().copied().fold(100.0, f32::min), moods.iter().sum::<f32>() / moods.len() as f32, world.hexes.len(), world.tally.kills,
            heaps / looks.max(1) as f32,
            begun.elapsed().as_secs_f32() * 1e6 / ticks
        );
        let generations: Vec<u16> = world.lines.values().map(|line| line.generation).collect();
        println!("  family news {news:?} · lines {} led {} the furthest in generation {:?} · {} feuds · a save of {} bytes", generations.len(), world.lines.values().filter(|line| line.bearer.is_some()).count(), generations.iter().max(), world.feuds().len(), world.save().len());
    }
    println!("alive at the end, of {seeds} worlds: {:?} {alive_at_end:?}", Kind::ALL);
}
