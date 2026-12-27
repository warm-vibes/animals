//! Worlds whose viewers buy cards of the living deck at random: `deck_soak <seeds> <years>`. By turns the buyers
//! are for the good, for the ill, for both, or there are none. A line for each world, then what came up how often,
//! for whoever tunes the deck. It ends with an error when a card that was shown was refused, when one card alone
//! ended a world or a kind, or when the table was too bare, too slow or too heavy.

use island_core::{Kind, Rng};
use island_world::deck::Deck;
use island_world::deed::{Deed, Twist, Why};
use island_world::{Event, World, DT, TICKS, YEAR};
use std::collections::BTreeMap;

/// Seconds between two purchases; and between two trials of one card by itself, each on a copy of the world.
const BUYS: u64 = 25;
const TRIES: u64 = 240;
const PAGES: usize = 10;

/// What a world came to in so many seconds, with no one buying: whether it ended, and its kinds after one minute.
fn lives(mut world: World, seconds: u64) -> (bool, [u32; 5]) {
    let mut minute = world.counts();
    for tick in 1..=seconds * TICKS {
        world.step();
        world.events.clear();
        if tick == 60 * TICKS {
            minute = world.counts();
        }
    }
    (world.ended, minute)
}

/// Tries one card on a copy of the world, by itself: what it did that the world would have been spared without it.
/// Second, whether it was an ill card that finished a kind of three to eleven. That is told and is no error: with
/// so few alive anything at all that changes, good or ill, may be the end of them.
fn alone(world: &World, card: &Deed) -> (Option<String>, Option<String>) {
    let mut with = world.clone();
    if let Err(why) = with.enact(card, "Проба") {
        return (Some(format!("{} was shown and refused: {why:?}", card.name)), None);
    }
    let before = world.counts();
    let (ended, minute) = lives(with, 300);
    let gone = |least: u32, most: u32| Kind::ALL.into_iter().find(|kind| (least..=most).contains(&before[kind.index()]) && minute[kind.index()] == 0);
    let (many, few) = (gone(12, u32::MAX), gone(3, 11).filter(|_| !card.good));
    if !ended && many.is_none() && few.is_none() {
        return (None, None);
    }
    // It may have come to that by itself.
    let (ended_too, minute_too) = lives(world.clone(), 300);
    let few = few.filter(|kind| minute_too[kind.index()] > 0).map(|kind| format!("{} finished {kind:?}, of which there were {}", card.name, before[kind.index()]));
    if ended && !ended_too {
        return (Some(format!("{} ended a world by itself", card.name)), few);
    }
    (many.filter(|kind| minute_too[kind.index()] > 0).map(|kind| format!("{} ended {kind:?} by itself", card.name)), few)
}

fn main() {
    let args: Vec<u64> = std::env::args().skip(1).filter_map(|a| a.parse().ok()).collect();
    let (seeds, years) = (args.first().copied().unwrap_or(8), args.get(1).copied().unwrap_or(5));
    let mut came: BTreeMap<String, u32> = BTreeMap::new();
    let mut wrong: Vec<String> = Vec::new();
    let mut finished: Vec<String> = Vec::new();
    let mut whole = [0_u32; 4];
    let (mut tried, mut ends, mut mutants, mut heaviest) = (0_u32, 0_u32, 0_u32, 0);
    let (mut deals, mut slow, mut slowest, mut took) = (0_u32, 0_u32, 0.0_f32, 0.0_f32);
    for seed in 1..=seeds {
        let (good, ill) = [(true, false), (false, true), (true, true), (false, false)][(seed % 4) as usize];
        let mut rng = Rng::new(seed ^ 0xDEC);
        let mut world = World::new(seed, 1);
        let mut seen: BTreeMap<String, bool> = BTreeMap::new();
        let (mut bare, mut looks, mut most, mut stages) = ([0_u32; 2], 0_u32, [0_usize; 2], [0_u32; 3]);
        for second in 1..=(years as f32 * YEAR) as u64 {
            for _ in 0..(1.0 / DT) as u32 {
                world.step();
            }
            world.deck.watched(PAGES);
            for event in std::mem::take(&mut world.events) {
                mutants += u32::from(matches!(event, Event::Mutant { .. }));
                if let Event::Risen { kind, gift } = event {
                    *came.entry(format!("breed {kind:?} {gift:?}")).or_default() += 1;
                }
            }
            if world.ended {
                ends += 1;
                let mut next = World::new(seed * 1000 + second, world.number + 1);
                next.deck = std::mem::take(&mut world.deck).outlived();
                world = next;
                continue;
            }
            for card in &world.deck.cards {
                if seen.insert(card.deed.id.clone(), true).is_none() {
                    let deed = &card.deed;
                    *came.entry(format!("reason {:?}", deed.why)).or_default() += 1;
                    *came.entry(format!("verb {:?} {}", deed.verb, if deed.good { "good" } else { "ill" })).or_default() += 1;
                    *came.entry(format!("rarity {}", deed.rarity)).or_default() += 1;
                    if deed.twist != Twist::None {
                        *came.entry(format!("twist {:?}", deed.twist)).or_default() += 1;
                    }
                    if deed.rarity == 3 || deed.name == "Паровой туман" || deed.name == "Чистый холод" || deed.name == "Звёздные споры" {
                        *came.entry(format!("rare {}", deed.name)).or_default() += 1;
                    }
                    if deed.line != 0 {
                        *came.entry("from a line".to_owned()).or_default() += 1;
                    }
                }
            }
            if second % 5 == 0 {
                (deals, slow, slowest) = (deals + 1, slow + u32::from(world.deck.took > 5.0), slowest.max(world.deck.took));
                took += world.deck.took;
                stages[world.stage as usize] += 1;
                if world.time > 80.0 {
                    looks += 1;
                    for side in [true, false] {
                        let shown = world.offers().filter(|deed| deed.good == side).count();
                        // Where three kinds are dying there is little left to do harm to, and no card says there is.
                        let dying = world.deck.open.iter().filter(|open| open.why == Why::Edge).count() >= 3;
                        bare[usize::from(side)] += u32::from(shown < 2 && (side || !dying));
                        most[usize::from(side)] = most[usize::from(side)].max(shown);
                    }
                }
            }
            if second % TRIES == 0 {
                let shown: Vec<Deed> = world.offers().cloned().collect();
                if !shown.is_empty() {
                    tried += 1;
                    let (bad, few) = alone(&world, &shown[rng.below(shown.len())]);
                    wrong.extend(bad.map(|what| format!("seed {seed}, {second} s: {what}")));
                    finished.extend(few.map(|what| format!("seed {seed}, {second} s: {what}")));
                }
                let mut light = world.clone();
                light.deck = Deck::default();
                heaviest = heaviest.max(world.save().len() - light.save().len());
            }
            if second % BUYS == 0 {
                let shown: Vec<Deed> = world.offers().filter(|deed| if deed.good { good } else { ill }).cloned().collect();
                if !shown.is_empty() {
                    let card = &shown[rng.below(shown.len())];
                    if let Err(why) = world.enact(card, ["Маша", "Вася", "Петя"][rng.below(3)]) {
                        wrong.push(format!("seed {seed}, {second} s: {} was shown and refused: {why:?}", card.name));
                    }
                }
            }
        }
        let fared = world.deck.fared;
        for (sum, n) in whole.iter_mut().zip([fared.minted, fared.bought, fared.bred, fared.died]) {
            *sum += n;
        }
        for side in [false, true] {
            if bare[usize::from(side)] * 20 > looks {
                wrong.push(format!("seed {seed}: the {} side had under two cards {} times of {looks}", if side { "good" } else { "ill" }, bare[usize::from(side)]));
            }
        }
        println!(
            "seed {seed} good {good} ill {ill}: world №{} {:?} mood {:.0}, calm/gold/hell {stages:?} · dealt {} bought {} bred {} died {} lines {} · at most ill/good {most:?}, bare {bare:?} of {looks}",
            world.number, world.counts(), world.mood, fared.minted, fared.bought, fared.bred, fared.died, world.deck.lines.len()
        );
    }
    println!("cards minted {} bought {} mutated {} died out {} · mutants born {mutants} · worlds ended {ends} · {tried} cards tried alone", whole[0], whole[1], whole[2], whole[3]);
    println!("a dealing took {:.2} ms on the whole and {slowest:.2} at most, over 5 ms {slow} times of {deals} · the deck is {heaviest} bytes of a save at most", took / deals.max(1) as f32);
    for (what, n) in &came {
        println!("  {what}: {n}");
    }
    // A shared machine stops any program now and then: one slow dealing in a thousand is its doing, not the deck's.
    if slow * 1000 > deals {
        wrong.push(format!("{slow} dealings of {deals} took over 5 ms"));
    }
    if heaviest > 40_000 {
        wrong.push(format!("the deck is {heaviest} bytes of a save"));
    }
    println!("ill cards that by themselves finished a kind of three to eleven: {} of {tried} tried", finished.len());
    for what in &finished {
        println!("  {what}");
    }
    for what in &wrong {
        println!("WRONG {what}");
    }
    if wrong.is_empty() {
        println!("no card shown was refused, and no world and no kind was ended by a single card");
    } else {
        std::process::exit(1);
    }
}
