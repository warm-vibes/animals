//! What comes of evolution in hours of the sea by itself: `evolve <hours> <seeds> [law=number …] [/ law=number …]`, each
//! set of laws in its turn, where a law may be `food`, `mouth`, `tight`, `teeth`, `meat`, `blind`, `image`, `sick`, `apart`, `carrion`, `cold`, `fangs` or `doom` (2: one every twenty minutes). For tuning, and for the long proof.
use sea_world::sea::{Creature, SECOND, Sea};

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let (hours, seeds): (u32, u64) = (words[0].parse().unwrap(), words[1].parse().unwrap());
    for laws in words[2..].split(|w| w == "/") {
    println!("LAWS {laws:?}");
    for seed in 1..=seeds {
        let (mut sea, mut forced) = (Sea::new(seed), false);
        for (law, n) in laws.iter().filter_map(|w| w.split_once('=')) {
            let n: f32 = n.parse().unwrap();
            match law {
                "food" => sea.laws.food = n,
                "tight" => sea.laws.tight = n,
                "mouth" => sea.laws.mouth = n,
                "bare" => sea.laws.bare = n,
                "doom" => (sea.laws.doom, forced) = (n == 1.0, n > 1.0),
                "meat" => sea.laws.meat = n,
                "teeth" => sea.laws.teeth = n,
                "blind" => sea.laws.blind = n,
                "image" => sea.laws.image = n,
                "sick" => sea.laws.sick = n,
                "apart" => sea.laws.apart = n,
                "carrion" => sea.laws.carrion = n,
                "cold" => sea.laws.cold = n,
                "fangs" => sea.laws.fangs = n,
                _ => panic!("{law}"),
            }
        }
        // Of the looks, how many found one species over half of the wild; each such reign and each time at the top, in
        // minutes; and how many species of four and more there were.
        let (mut over, mut all_looks, mut living, mut reign, mut top, mut dooms) = (0, 0, 0, Vec::<u32>::new(), Vec::<(u16, u32)>::new(), Vec::new());
        let mut since = 0;
        // Whoever was first as a disaster began: how many they were, how many three minutes after it, and whether another is
        // first now.
        let (mut ruled, mut felled) = ((0, 0), Vec::new());
        for half in 0..hours * 2 {
            let (from, mut ends, mut births) = (std::time::Instant::now(), [0; 2], 0);
            // Every ten seconds: how many forms have three and more, hunters, crumbs, and the least of the first two.
            let (mut forms, mut hunters, mut crumbs, mut least, mut looks) = (0, 0, 0, [99; 2], 0);
            for _ in 0..1800 * SECOND {
                // To see many of them: one every twenty minutes, each kind in its turn.
                if forced && sea.tick % (1200 * SECOND) == 600 * SECOND {
                    sea.doom(sea_world::doom::Doom::ALL[(sea.tick / (1200 * SECOND) + seed as u32) as usize % 5]);
                }
                sea.step();
                for f in &sea.flashes {
                    if f.what as u8 == 2 { ends[usize::from(f.b == 0)] += 1; }
                    births += u32::from(f.what as u8 == 3);
                }
                let first = |sea: &Sea| {
                    let mut now = std::collections::HashMap::new();
                    sea.all.iter().filter(|c| c.owner == 0 && !c.guest).for_each(|c| *now.entry(c.species).or_insert(0u32) += 1);
                    now.into_iter().max_by_key(|n| (n.1, n.0)).unwrap_or_default()
                };
                if sea.fate.coming.is_some_and(|c| sea.tick == c.from) {
                    ruled = first(&sea);
                }
                if ruled.0 > 0 && sea.tick == sea.fate.last + 180 * SECOND {
                    let now = first(&sea);
                    let left = sea.all.iter().filter(|c| c.species == ruled.0).count();
                    felled.push((dooms.last().map_or("", |d: &String| d.split(' ').next().unwrap_or("")).to_owned(), ruled.1, left, now.0 != ruled.0));
                    ruled = (0, 0);
                }
                if let Some(c) = sea.fate.coming.filter(|c| sea.tick == c.till - SECOND) {
                    dooms.push(format!("{} {:.1}h {}->{}", c.doom.id(), f64::from(sea.tick) / 28800.0, c.had, sea.all.len()));
                }
                if sea.tick.is_multiple_of(10 * SECOND) {
                    let first = sea.tree.species.iter().max_by_key(|s| s.now).unwrap();
                    let rules = usize::from(first.now) * 2 > sea.all.len();
                    (over, all_looks, living) = (over + u32::from(rules), all_looks + 1, living + sea.tree.species.iter().filter(|s| s.now >= 4).count());
                    if rules && since == 0 { since = sea.tick; }
                    if !rules && since > 0 {
                        reign.push((sea.tick - since) / (60 * SECOND));
                        since = 0;
                    }
                    if top.last().is_none_or(|t| t.0 != first.id) { top.push((first.id, 0)); }
                    top.last_mut().unwrap().1 += 1;
                    let (f, h) = (sea.forms().iter().filter(|n| **n >= 3).count(), sea.all.iter().filter(|c| c.owner == 0 && c.able.bite > 0.0).count());
                    (forms, hunters, crumbs, looks, least) = (forms + f, hunters + h, crumbs + sea.stock(), looks + 1, [least[0].min(f), least[1].min(h)]);
                }
            }
            if half % 2 == 0 && hours > 1 || hours > 4 && (half + 1) % 4 != 0 {
                continue;
            }
            let mean = |f: fn(&Creature) -> f32| sea.all.iter().map(f).sum::<f32>() / sea.all.len() as f32;
            let kinds = sea.tree.species.iter().filter(|s| s.now >= 4).count();
            println!("{seed} {:4.1}h {:.2}ms n{} {:?} forms {:.1} (least {}) hunters {:.1} (least {}) crumbs {} kinds {kinds} max {} back {} | eaten/other {ends:?} born {births} | cells {:.1} speed {:.1} teeth {:.2} skin {:.1} thorn {:.1} belly {:.2} work {:.2} life {:.1} light {:.2} breath {:.2} o2 {:.3} lvl {} ways {:?}",
                f64::from(half + 1) / 2.0, from.elapsed().as_secs_f64() * 1e3 / f64::from(1800 * SECOND), sea.all.len(), sea.forms(), forms as f32 / looks as f32, least[0], hunters as f32 / looks as f32, least[1], crumbs / looks, sea.tree.species.iter().map(|s| s.now).max().unwrap_or(0), sea.tree.back,
                mean(|c| f32::from(c.full)), mean(|c| c.able.speed), mean(|c| c.able.bite), mean(|c| c.able.skin), mean(|c| c.able.thorn), mean(|c| c.able.belly), mean(|c| c.work), mean(|c| c.able.life), mean(|c| c.genes.ways[1]), mean(|c| c.genes.ways[2]), sea.air.mean(), sea.level, sea.living.ways);
            if half + 1 == hours * 2 {
                println!("   over half {:.0}% of the time, longest reign {:?} min{}; living species {:.1}; at the top longest {} min; disasters {dooms:?}, the first in each (were, left, felled) {felled:?}, deaths of the water {}, back {}", 100.0 * over as f32 / all_looks as f32, reign.iter().max(), if since > 0 { format!(" and one of {} min going on", (sea.tick - since) / (60 * SECOND)) } else { String::new() }, living as f32 / all_looks as f32, top.iter().map(|t| t.1).max().unwrap() / 6, sea.fate.deaths, sea.tree.back);
            }
            if half + 1 == hours * 2 && words.len() == 2 {
                sea.news.iter().for_each(|n| println!("   {} {}", n.0, n.1));
                println!("   {}", sea.tree());
            }
        }
    }
    }
}
