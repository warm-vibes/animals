//! Worlds left to themselves for years, as fast as they step: `soak <seeds> <years>`. A line a year for the first
//! seed, then each seed's end: every kind's number now and at its least, the most animals at once, deaths by
//! thirst and how many of them fell beside water, how close the animals stand, and what a tick cost. With a third
//! number, that many viewers keep an animal each and stay: how far their lines came, and how much news they made.
//! Under it the world's saga: marks born and borne, breeds, legends, each sort of drama a year, and how long a
//! watcher waits; what has come to stand on the land and the breeds by descent; and for the first two seeds the mean
//! and the spread of every trait of each kind in the years 1, 4, 8 and 12.
//! At the end how often each sort of omen and of drama came in each world and how many years lie between two of it.
//! With a fourth number that is not 0 a crowd is there: it sends powers, three good to two ill, votes and cheers.
//! A fifth that is not 0 switches every omen off, to tell what comes of them from what the crowd does.
//! And whether anything runs away over the years: at ten times spread over them each kind's number, the share of it
//! that is marked and its mean speed and size, and the deer that wolves have killed since the time before.

use island_core::{Kind, Mark, Rng, Vec2};
use island_world::animal::{Animal, Cause};
use island_world::fate::Omen;
use island_world::places::PATH;
use island_world::saga::Told;
use island_world::traits::NAMES;
use island_world::{Event, Power, Stage, World, DT, NATURE, YEAR};
use std::collections::BTreeMap;
use std::time::Instant;

/// How many of a hundred animals stand within `near` of another of their kind.
fn heaped(world: &World, near: f32) -> f32 {
    let close = world.animals.iter().filter(|a| world.animals.iter().any(|b| b.id != a.id && b.kind == a.kind && b.at.distance(a.at) < near)).count();
    100.0 * close as f32 / world.animals.len().max(1) as f32
}

/// What a tick costs in a world as large as one grows, with all the animals it can keep.
fn at_its_largest() {
    let mut world = World::new(1, 1);
    while world.can_grow() && world.cast(Power::NewLand, None, NATURE, Vec2::ZERO).is_ok() {}
    for _ in 0..4 {
        for kind in Kind::ALL {
            let room = (world.room(kind) as usize).saturating_sub(world.count(kind) as usize);
            world.settle(kind, room, None);
        }
        for _ in 0..600 {
            world.step();
        }
    }
    world.events.clear();
    let (begun, mut worst, ticks) = (Instant::now(), 0.0_f32, 3000);
    for _ in 0..ticks {
        let tick = Instant::now();
        world.step();
        worst = worst.max(tick.elapsed().as_secs_f32() * 1e3);
        world.events.clear();
    }
    println!("at its largest: {} hexes, {} animals, {} sites, {:.0} µs a tick, the longest {worst:.1} ms, a save of {} bytes", world.hexes.len(), world.animals.len(), world.places.sites.len(), begun.elapsed().as_secs_f32() * 1e6 / ticks as f32, world.save().len());
}

/// Each kind's number, how many of a hundred of it are marked, and its mean speed and size, in hundredths.
fn drift(world: &World) -> String {
    let one = |kind: Kind| {
        let all: Vec<&Animal> = world.animals.iter().filter(|a| a.kind == kind).collect();
        let mean = |of: fn(&Animal) -> f32| all.iter().map(|a| of(a)).sum::<f32>() * 100.0 / all.len().max(1) as f32;
        let marked = mean(|a| f32::from(u8::from(a.genes.mark != Mark::Plain)));
        format!("{kind:?} {} marked {marked:.0}% speed {:.0} size {:.0}", all.len(), mean(|a| a.genes.speed), mean(|a| a.genes.size))
    };
    Kind::ALL.map(one).join(" · ")
}

/// A viewer does something: every forty seconds one sends a power, votes and cheers.
fn act(world: &mut World, chance: &mut Rng) {
    if world.animals.is_empty() {
        return;
    }
    let (at, by) = (world.animals[chance.below(world.animals.len())].at, format!("Зритель {}", chance.below(4)));
    let good = chance.chance(0.6);
    let powers: Vec<Power> = Power::ALL.into_iter().filter(|power| power.good() == good && *power != Power::NewLand).collect();
    let _ = world.cast(powers[chance.below(powers.len())], Kind::of(chance.below(5)), &by, at);
    world.vote(&by, chance.below(3));
    world.cheer(&by, if chance.chance(0.6) { Kind::Hare } else { Kind::Wolf });
}

fn main() {
    let args: Vec<u64> = std::env::args().skip(1).filter_map(|a| a.parse().ok()).collect();
    let (seeds, years) = (args.first().copied().unwrap_or(4), args.get(1).copied().unwrap_or(10));
    let keepers = args.get(2).copied().unwrap_or(0);
    let (crowd, plain) = (args.get(3).copied().unwrap_or(0) > 0, args.get(4).copied().unwrap_or(0) > 0);
    let mut alive_at_end = [0_u64; 5];
    // How often each sort came in each world.
    let mut table: BTreeMap<&str, Vec<u32>> = BTreeMap::new();
    let (mut whole, mut ends) = (0, 0);
    for seed in 1..=seeds {
        let begun = Instant::now();
        let mut world = World::new(seed, 1);
        let mut chance = Rng::new(seed ^ 0xC407D);
        if plain {
            world.fate.off = Omen::ALL.into_iter().collect();
        }
        let mut low = world.counts();
        let mut deaths = BTreeMap::new();
        let (mut moods, mut stages, mut ended) = (Vec::new(), [0_u32; 3], 0);
        // When harmony fell to the brink, coming from above 60, and how it was each half a minute.
        let (mut falls, mut fallen, mut curve): (Vec<f64>, bool, Vec<String>) = (Vec::new(), false, Vec::new());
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
        let (mut sorts, mut arose, mut lines) = (BTreeMap::new(), BTreeMap::new(), Vec::new());
        // What came of late, printed when a kind dies out or a hell begins: what led to it.
        let mut late: Vec<String> = Vec::new();
        // When the last new mark and the last drama were, and the longest anyone waited for the next.
        // Who hunts whom: each animal's kind by its number, kept past its death.
        let (mut wolves, mut deer_killed) = (std::collections::BTreeSet::new(), 0_u32);
        let (mut mark_at, mut drama_at, mut mark_wait, mut drama_wait) = (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
        let (mut new, mut firsts) = (BTreeMap::new(), Vec::new());
        for year in 1..=years {
            let year_begun = Instant::now();
            let mut most_this_year = 0;
            for tick in 0..(YEAR / DT) as u32 {
                world.step();
                if world.mood <= 42.0 && !fallen {
                    fallen = true;
                    falls.push(world.time / 60.0);
                } else if world.mood >= 60.0 {
                    fallen = false;
                }
                if tick % 300 == 0 {
                    curve.push(format!("{:.0}", world.mood));
                    for keeper in 0..keepers {
                        world.greet(&format!("tg:{keeper}"));
                    }
                }
                if crowd && tick % 400 == 0 {
                    act(&mut world, &mut chance);
                }
                for event in std::mem::take(&mut world.events) {
                    if seed == 1 && year == 1 + years / 2
                        && let Some((text, _)) = island_world::tell::tell(&event, &world)
                    {
                        println!("    {text}");
                    }
                    let word = match &event {
                        Event::Turn(turn) => turn.sort().to_owned(),
                        Event::Cast { power, kind, by, .. } => format!("{power:?} {kind:?} of {by}"),
                        Event::Stage(stage) => format!("{stage:?}"),
                        Event::Gone(kind) => format!("{kind:?} gone"),
                        _ => String::new(),
                    };
                    if !word.is_empty() {
                        late.push(format!("{:.2} {word} {:?} mood {:.0}", world.time / f64::from(YEAR), world.counts(), world.mood));
                        if matches!(event, Event::Gone(_) | Event::Stage(Stage::Hell)) {
                            println!("  what led to it in seed {seed}:\n    {}", late[late.len().saturating_sub(24)..].join("\n    "));
                        }
                    }
                    match event {
                        Event::LineBorn { .. } => *news.entry("young").or_default() += 1,
                        Event::Obituary(_) => *news.entry("obituaries").or_default() += 1,
                        Event::Heir { .. } => *news.entry("heirs").or_default() += 1,
                        Event::Woke { .. } => *news.entry("woke").or_default() += 1,
                        Event::LineWaits { .. } => *news.entry("waiting").or_default() += 1,
                        Event::Chase { hunter, prey, .. } => {
                            if world.animals.iter().any(|a| a.id == hunter && a.kind == Kind::Wolf) {
                                wolves.insert(prey);
                            }
                        }
                        Event::Died { id, kind, cause, at, .. } => {
                            // Foxes take fawns too: a deer a wolf had chased is counted as the wolves'.
                            deer_killed += u32::from(wolves.remove(&id) && kind == Kind::Deer && cause == Cause::Killed);
                            *deaths.entry((kind, format!("{cause:?}"))).or_insert(0_u32) += 1;
                            if cause == Cause::Thirst {
                                thirst += 1;
                                beside_water += u32::from(world.water_within(at, 150.0));
                            }
                        }
                        Event::Arose { what, first, .. } => {
                            *new.entry(what).or_insert(0_u32) += 1;
                            if first {
                                firsts.push(format!("{what:?} in year {year}"));
                            }
                        }
                        Event::Turn(turn) => table.entry(turn.sort()).or_insert_with(|| vec![0; seeds as usize])[seed as usize - 1] += 1,
                        Event::Back(kind) => back.push(format!("{kind:?} in year {year}")),
                        Event::Saga(told) => {
                            *sorts.entry(told.sort()).or_insert(0_u32) += 1;
                            table.entry(told.sort()).or_insert_with(|| vec![0; seeds as usize])[seed as usize - 1] += 1;
                            if let Told::Mutant { mark, .. } = told {
                                *arose.entry(mark).or_insert(0_u32) += 1;
                                mark_wait = mark_wait.max(world.time - mark_at);
                                mark_at = world.time;
                            } else {
                                drama_wait = drama_wait.max(world.time - drama_at);
                                drama_at = world.time;
                            }
                            match told {
                                Told::Breed { .. } | Told::Rules { .. } | Told::BreedGone { .. } | Told::Legend { .. } | Told::LegendDied { .. } | Told::Returned { .. } => {
                                    let event = Event::Saga(told);
                                    if let Some((text, _)) = island_world::tell::tell(&event, &world) {
                                        lines.push(format!("{year}: {text}"));
                                    }
                                }
                                _ => {}
                            }
                        }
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
            if seed <= 2 && matches!(year, 1 | 4 | 8 | 12) {
                for kind in Kind::ALL {
                    let (mean, spread) = world.traits_of(kind);
                    let told: Vec<String> = NAMES.iter().zip(mean.iter().zip(spread)).map(|(name, (mean, spread))| format!("{name} {mean:.2}±{spread:.2}")).collect();
                    println!("    year {year:>2} {kind:?}: {}", told.join(" "));
                }
            }
            moods.push(world.mood);
            stages[world.stage as usize] += 1;
            if year % (years / 10).max(1) == 0 {
                println!("  seed {seed} year {year}: {} · deer killed by wolves {deer_killed}", drift(&world));
                deer_killed = 0;
            }
            if world.ended && ended == 0 {
                ended = year;
            }
            if seed == 1 && years <= 20 {
                println!("  year {year:>2}: {:?} mood {:.0} hexes {} {:?}", world.counts(), world.mood, world.hexes.len(), world.stage);
            }
        }
        if seed == 1 {
            println!("  deaths: {deaths:?}");
        }
        for kind in Kind::ALL {
            alive_at_end[kind.index()] += u64::from(world.count(kind) > 0);
        }
        whole += u64::from(Kind::ALL.iter().all(|kind| world.count(*kind) > 0));
        ends += u64::from(world.ended);
        let room: Vec<u32> = Kind::ALL.iter().map(|k| world.room(*k) as u32).collect();
        let ticks = years as f32 * YEAR / DT;
        println!(
            "seed {seed}: now {:?} low {low:?} room {room:?} mood now {:.0} least {:.0} mean {:.0} years calm/gold/hell {stages:?} ended {ended} hexes {} kills {} · thirst {thirst}, beside water {beside_water} · came back {back:?} · {:.1}% stand on another · most {most} animals at {most_cost:.0} µs a tick · {:.0} µs a tick over all",
            world.counts(), world.mood, moods.iter().copied().fold(100.0, f32::min), moods.iter().sum::<f32>() / moods.len() as f32, world.hexes.len(), world.tally.kills,
            heaps / looks.max(1) as f32,
            begun.elapsed().as_secs_f32() * 1e6 / ticks
        );
        let apart: Vec<f64> = falls.windows(2).map(|two| two[1] - two[0]).collect();
        println!("  harmony on the brink {} times, at minute {}; {:.1} minutes apart, {:.1} at the least and {:.1} at the most", falls.len(), falls.iter().map(|at| format!("{at:.0}")).collect::<Vec<_>>().join(" "), apart.iter().sum::<f64>() / apart.len().max(1) as f64, apart.iter().copied().fold(f64::MAX, f64::min), apart.iter().copied().fold(0.0, f64::max));
        println!("  harmony each half a minute: {}", curve.join(" "));
        let generations: Vec<u16> = world.lines.values().map(|line| line.generation).collect();
        println!("  family news {news:?} · lines {} led {} the furthest in generation {:?} · {} feuds · a save of {} bytes", generations.len(), world.lines.values().filter(|line| line.bearer.is_some()).count(), generations.iter().max(), world.feuds().len(), world.save().len());
        let mut standing: BTreeMap<_, u32> = BTreeMap::new();
        for site in &world.places.sites {
            *standing.entry(site.what).or_default() += 1;
        }
        let paths = world.places.wear.values().filter(|worn| **worn >= PATH).count();
        println!("  new on the land: {} · rare ones and firsts {new:?} · standing now {standing:?} · {paths} cells of path of {} trodden", firsts.join(", "), world.places.wear.len());
        let strains: Vec<String> = world.strains.alive.iter().map(|s| format!("{} {}", s.name, s.count)).collect();
        println!("  breeds by descent: {} found, alive {strains:?}", world.strains.minted);
        let minutes = f64::from(years as f32 * YEAR) / 60.0;
        let marks: u32 = arose.values().sum();
        let dramas = sorts.iter().filter(|(sort, _)| **sort != "mutant").map(|(_, n)| n).sum::<u32>();
        let a_year: Vec<String> = sorts.iter().map(|(sort, n)| format!("{sort} {:.1}", *n as f32 / years as f32)).collect();
        println!("  born {} · new marks {arose:?}, one in {:.1} min, longest wait {:.1} · dramas one in {:.1} min, longest wait {:.1}", world.tally.born, minutes / f64::from(marks.max(1)), mark_wait / 60.0, minutes / f64::from(dramas.max(1)), drama_wait / 60.0);
        println!("  a year: {}", a_year.join(", "));
        let shares: Vec<String> = Kind::ALL.iter().map(|k| format!("{k:?} {:?}", Mark::RARE.map(|m| world.bearers(*k, m)))).collect();
        let alive: Vec<String> = world.breeds().iter().map(|(k, m, n)| format!("{} {n}", m.breed(*k))).collect();
        println!("  bearers of {:?}: {} · breeds alive {alive:?}", Mark::RARE, shares.join(", "));
        lines.truncate(16);
        println!("  {}", lines.join("\n  "));
    }
    at_its_largest();
    println!("what came, in each of {seeds} worlds of {years} years, and the years between two of it:");
    for (sort, counts) in &table {
        let all: u32 = counts.iter().sum();
        println!("  {sort:<15} {} · one in {:.1}", counts.iter().map(|n| format!("{n:>4}")).collect::<String>(), (seeds * years) as f32 / all as f32);
    }
    println!("alive at the end, of {seeds} worlds: {:?} {alive_at_end:?} · every kind in {whole} · ended {ends}", Kind::ALL);
}
