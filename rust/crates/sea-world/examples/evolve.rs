//! What comes of evolution in hours of the sea by itself: `evolve <hours> <seeds> [law=number …] [/ law=number …]`, each
//! set of laws in its turn, where a law may be `food`, `tight`, `teeth`, `blind`, `image`, `sick`, `apart` or `select`. For tuning, and for the long proof.
use sea_world::sea::{Creature, SECOND, Sea};

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let (hours, seeds): (u32, u64) = (words[0].parse().unwrap(), words[1].parse().unwrap());
    for laws in words[2..].split(|w| w == "/") {
    println!("LAWS {laws:?}");
    for seed in 1..=seeds {
        let mut sea = Sea::new(seed);
        for (law, n) in laws.iter().filter_map(|w| w.split_once('=')) {
            let n: f32 = n.parse().unwrap();
            match law {
                "food" => sea.laws.food = n,
                "tight" => sea.laws.tight = n,
                "teeth" => sea.laws.teeth = n,
                "blind" => sea.laws.blind = n,
                "image" => sea.laws.image = n,
                "sick" => sea.laws.sick = n,
                "apart" => sea.laws.apart = n,
                "select" => sea.laws.select = n > 0.0,
                _ => panic!("{law}"),
            }
        }
        for half in 0..hours * 2 {
            let (from, mut ends, mut births, mut news) = (std::time::Instant::now(), [0; 2], 0, Vec::new());
            let mut few = usize::MAX;
            for _ in 0..1800 * SECOND {
                sea.step();
                for f in &sea.flashes {
                    if f.what as u8 == 2 { ends[usize::from(f.b == 0)] += 1; }
                    births += u32::from(f.what as u8 == 3);
                }
                few = few.min(sea.all.len());
                if let Some(n) = sea.news.back().filter(|n| news.last() != Some(*n)) { news.push(n.clone()); }
            }
            if half % 2 == 0 && laws.len() > 0 {
                continue;
            }
            let mean = |f: fn(&Creature) -> f32| sea.all.iter().map(f).sum::<f32>() / sea.all.len() as f32;
            let kinds = sea.tree.species.iter().filter(|s| s.now >= 4).count();
            println!("{seed} {:4.1}h {:.2}ms n{} (min {few}) {:?} bite {} kinds {kinds} max {} back {} | eaten/other {ends:?} born {births} | cells {:.1} speed {:.1} teeth {:.2} skin {:.1} thorn {:.1} belly {:.2} work {:.2} life {:.1} light {:.2} breath {:.2} o2 {:.3} lvl {} ways {:?} crumbs {}",
                f64::from(half + 1) / 2.0, from.elapsed().as_secs_f64() * 1e3 / f64::from(1800 * SECOND), sea.all.len(), sea.forms(), sea.all.iter().filter(|c| c.able.bite > 0.0).count(), sea.tree.species.iter().map(|s| s.now).max().unwrap_or(0), sea.tree.back,
                mean(|c| f32::from(c.full)), mean(|c| c.able.speed), mean(|c| c.able.bite), mean(|c| c.able.skin), mean(|c| c.able.thorn), mean(|c| c.able.belly), mean(|c| c.work), mean(|c| c.able.life), mean(|c| c.genes.ways[1]), mean(|c| c.genes.ways[2]), sea.air.mean(), sea.level, sea.living.ways, sea.stock());
            if half + 1 == hours * 2 && words.len() == 2 {
                news.iter().for_each(|n| println!("   {} {}", n.0, n.1));
                println!("   {}", sea.tree());
            }
        }
    }
    }
}
