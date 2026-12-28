//! The long proof that it is selection which changes the water: `worlds <seeds> <minutes> [first seed] [world …]`. A sea lives so many minutes
//! as it is; from there on it goes four ways, unchanged or with scarce food, many teeth or cold, for so many minutes,
//! and then as many with the world as it was. Beside each runs the control (`Sea::shadow`): the same genomes with as
//! many births and deaths, but whose is chance alone. Printed is how much further than in the unchanged sea the mean
//! of each trait moved, there and after it, in the water and in the control.
use sea_world::body::{Genes, Kind};
use sea_world::sea::{Creature, SECOND, Sea};

fn share(has: bool) -> f32 {
    f32::from(u8::from(has))
}

/// What is looked at: how many times cells double in it, whether it has armour, teeth or a belly, and measures.
type Trait = (&'static str, fn(&Creature) -> f32);
const TRAITS: [Trait; 14] = [
    ("cells", |c| f32::from(c.full).log2()),
    ("scale", |c| c.genes.scale),
    ("speed", |c| c.able.speed),
    ("sight", |c| c.able.sight),
    ("armour", |c| share(c.cells.iter().any(|k| matches!(k.kind, Kind::Shell | Kind::Spike)))),
    ("teeth", |c| share(c.able.bite > 0.0)),
    ("belly", |c| share(c.able.belly > 0.0)),
    ("skin", |c| c.able.skin),
    ("ferment", |c| c.genes.ways[0]),
    ("light", |c| c.genes.ways[1]),
    ("breath", |c| c.genes.ways[2]),
    ("vent", |c| c.genes.ways[3]),
    ("bottom", |c| c.genes.bed),
    ("hunger", |c| c.genes.mind[1]),
];

fn means<'a>(all: impl Iterator<Item = &'a Genes>) -> [f32; 14] {
    let (mut sum, mut many) = ([0.0; 14], 0.0);
    for genes in all {
        let mut c = Creature { genes: genes.clone(), ..Creature::default() };
        c.raised(30);
        TRAITS.iter().zip(&mut sum).for_each(|((_, of), sum)| *sum += of(&c));
        many += 1.0;
    }
    sum.map(|x| x / f32::max(many, 1.0))
}

/// Lives so many minutes, and gives the means of the last ten of them: in the water and in the control.
fn live(sea: &mut Sea, minutes: u32, births: &mut [u32; 3]) -> [[f32; 14]; 2] {
    let mut out = [[0.0; 14]; 2];
    for minute in 0..minutes {
        for _ in 0..60 * SECOND {
            sea.step();
            // The size of the bay is a part of the world too, and stays.
            sea.level = 0;
            births[0] += sea.flashes.iter().filter(|f| f.what as u8 == 3).count() as u32;
            births[1] += u32::from(sea.all.len() >= sea.bay().crowd);
            births[2] += 1;
        }
        if minute + 10 >= minutes {
            let both = [means(sea.all.iter().filter(|c| c.owner == 0 && !c.guest).map(|c| &c.genes)), means(sea.tree.drift.iter().flat_map(|d| &d.1))];
            (0..2).for_each(|k| (0..14).for_each(|t| out[k][t] += both[k][t] / 10.0));
        }
    }
    out
}

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let (seeds, minutes): (u64, u32) = (words[0].parse().unwrap(), words[1].parse().unwrap());
    let first: u64 = words.get(2).map_or(1, |w| w.parse().unwrap());
    let worlds: Vec<&str> = ["same", "hungry", "teeth", "cold"].into_iter().filter(|w| *w == "same" || words.len() < 4 || words[3..].iter().any(|x| x == w)).collect();
    // By world, by trait: how much further than in the unchanged sea it had moved at the end of the change, and at the
    // end of as long a time after it; in the water, and in the control.
    let mut off = vec![vec![<[Vec<f32>; 4]>::default(); 14]; 4];
    let (mut births, mut left, mut from, mut hunters) = ([0; 3], vec![Vec::new(); 4], [0.0f32; 14], [0.0f32; 4]);
    for seed in first..first + seeds {
        let mut sea = Sea::new(seed);
        sea.laws.doom = false;
        sea.shadow(seed);
        let was = live(&mut sea, minutes, &mut births);
        (0..14).for_each(|t| from[t] += was[0][t] / seeds as f32);
        // Each world goes on from the very same water.
        let (kept, laws, drift) = (rmp_serde::to_vec_named(&sea).unwrap(), sea.laws, sea.tree.drift.clone());
        let mut same = [[[0.0; 14]; 2]; 2];
        for (w, world) in worlds.iter().copied().enumerate() {
            let mut sea: Sea = rmp_serde::from_slice(&kept).unwrap();
            (sea.laws, sea.tree.drift) = (laws, drift.clone());
            match world {
                "hungry" => sea.laws.food *= 0.3,
                "teeth" => (sea.laws.fangs, sea.laws.meat) = (4.0, laws.meat * 3.0),
                "cold" => sea.laws.cold = 0.2,
                _ => {}
            }
            let there = live(&mut sea, minutes, &mut births);
            left[w].push(sea.all.len());
            hunters[w] += there[0][5] / seeds as f32;
            sea.laws = laws;
            let back = live(&mut sea, minutes, &mut births);
            if w == 0 {
                same = [there, back];
                continue;
            }
            for (t, off) in off[w].iter_mut().enumerate() {
                for k in 0..2 {
                    off[k * 2].push(there[k][t] - same[0][k][t]);
                    off[k * 2 + 1].push(back[k][t] - same[1][k][t]);
                }
            }
        }
    }
    println!("births a minute {:.1}, full {:.0}% of the time", births[0] as f32 / (births[2] / (60 * SECOND)) as f32, 100.0 * births[1] as f32 / births[2] as f32);
    let mean = |x: &[f32]| x.iter().sum::<f32>() / x.len() as f32;
    for (w, world) in worlds.iter().enumerate().skip(1) {
        println!("WORLD {world}: creatures {:?} against {:?}, of them with teeth {:.2} against {:.2}", left[w], left[0], hunters[w], hunters[0]);
        for (((name, _), off), from) in TRAITS.iter().zip(&off[w]).zip(from) {
            let (far, sure) = (mean(&off[0]), off[0].iter().filter(|x| x.signum() == mean(&off[0]).signum()).count());
            let error = (off[0].iter().map(|x| (x - far).powi(2)).sum::<f32>() / (seeds * (seeds - 1).max(1)) as f32).sqrt();
            let moved = far.abs() > 2.0 * mean(&off[2]).abs() && far.abs() > 2.0 * error;
            let word = if !moved { "" } else if mean(&off[1]).abs() < far.abs() * 0.5 { "MOVED AND BACK" } else { "MOVED" };
            println!("  {name:8} {from:6.2} | off by {far:+.2} (error {error:.2}, {sure} of {seeds} seeds), after {:+.2} | control {:+.2}, after {:+.2} {word}", mean(&off[1]), mean(&off[2]), mean(&off[3]));
        }
    }
}
