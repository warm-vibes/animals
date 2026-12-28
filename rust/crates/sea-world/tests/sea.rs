//! The sea as a whole: it lives by itself, is played, is kept, and is cheap.

use sea_world::body::{Genes, MOST};
use sea_world::space::{BAYS, DT};
use sea_world::sea::{Ask, SECOND, Sea};
use sea_world::wire::{AREAS, Wire};
use sea_world::{Place, V};
use std::time::Instant;

fn enter(sea: &mut Sea, who: i64) {
    sea.ask(Ask::Enter { who, name: format!("Игрок {who}"), guest: false });
}

/// Swims to the nearest crumb, as a finger would.
fn feed(sea: &mut Sea, who: i64) {
    let id = sea.players[&who].creature;
    let at = sea.find(id).unwrap().go.at;
    let to = sea.crumbs.iter().flatten().map(|c| c.at).min_by(|a, b| a.far(at).total_cmp(&b.far(at))).unwrap();
    sea.ask(Ask::Steer { who, want: (to - at).unit() });
}

#[test]
fn a_strand_becomes_a_cell_within_a_minute_and_grows_as_chosen() {
    let mut sea = Sea::new(5);
    enter(&mut sea, 7);
    let mut first = 0;
    for _ in 0..5 * 60 * SECOND {
        feed(&mut sea, 7);
        sea.step();
        let c = sea.find(sea.players[&7].creature).unwrap();
        if first == 0 && !c.cells.is_empty() {
            first = sea.tick;
        }
        if !sea.players[&7].offer.is_empty() {
            let had = c.cells.len();
            assert_eq!(sea.players[&7].offer.len(), 3);
            sea.ask(Ask::Choose { who: 7, n: 0, place: Some(Place::Back) });
            assert!(sea.find(sea.players[&7].creature).unwrap().cells.len() > had, "who chooses gets it");
        }
    }
    println!("first membrane after {} s; record after five minutes {}", first / SECOND, sea.players[&7].record);
    assert!(first > 0 && first < 60 * SECOND);
    assert!(sea.players[&7].record >= 5);
    assert!(sea.all.iter().any(|c| c.owner == 7 && c.id != sea.players[&7].creature) || sea.players[&7].lives > 0, "it has young");
}

#[test]
fn death_passes_play_to_a_child_and_without_one_to_a_new_strand() {
    let mut sea = Sea::new(6);
    enter(&mut sea, 7);
    let id = sea.players[&7].creature;
    let (line, at) = (sea.players[&7].line, sea.find(id).unwrap().go.at);
    let mut child = sea.find(id).unwrap().clone();
    (child.id, child.go.at) = (60_000, at + V { x: 3.0, y: 0.0, z: 0.0 });
    sea.all.push(child);
    let kill = |sea: &mut Sea| {
        let id = sea.players[&7].creature;
        sea.all.iter_mut().find(|c| c.id == id).unwrap().hp = -1.0;
        sea.step();
    };
    kill(&mut sea);
    assert_eq!(sea.players[&7].creature, 60_000);
    kill(&mut sea);
    let next = sea.find(sea.players[&7].creature).unwrap();
    assert!(next.cells.is_empty() && next.line == line);
    assert!(sea.players[&7].notes.back().unwrap().1.contains("новая нить"));
}

#[test]
fn the_sea_lives_by_itself_and_is_kept_whole() {
    let mut sea = Sea::new(1);
    let (mut deaths, mut births) = (0, 0);
    for _ in 0..20 * 60 * SECOND {
        sea.step();
        deaths += sea.flashes.iter().filter(|f| f.what as u8 == 2 && f.b > 0).count();
        births += sea.flashes.iter().filter(|f| f.what as u8 == 3).count();
        assert!(sea.all.len() <= BAYS[0].crowd + 1);
        assert!(sea.all.iter().all(|c| c.go.at.len().is_finite() && c.go.at.y > 0.0));
    }
    let size = |sea: &Sea| sea.all.iter().map(|c| c.cells.len()).sum::<usize>() as f32 / sea.all.len() as f32;
    let largest = sea.all.iter().map(|c| c.cells.len()).max().unwrap();
    let jaws = sea.all.iter().filter(|c| c.able.bite > 0.0).count();
    println!("after 20 min: {} creatures, {:.1} cells each, largest {largest}, with jaws {jaws}, crumbs {}, eaten {deaths}, born {births}, oldest line {}", sea.all.len(), size(&sea), sea.stock(), sea.all.iter().map(|c| c.age).max().unwrap());
    assert!(births > 50 && deaths > 15 && jaws * 8 > sea.all.len());
    let mean = |f: &dyn Fn(&sea_world::sea::Creature) -> f32| sea.all.iter().map(f).sum::<f32>() / sea.all.len() as f32;
    println!("mean speed {:.1}, agility {:.1}, parts {:.1}, rays or mirrors {:.1}", mean(&|c| c.able.speed), mean(&|c| c.able.agile), mean(&|c| c.genes.parts.len() as f32), mean(&|c| c.genes.parts.iter().filter(|p| p.times > 1).count() as f32));
    println!("oxygen {:.4}, living {:?}, level {}", sea.air.mean(), sea.living, sea.level);
    let mut habits = std::collections::BTreeMap::new();
    for c in &sea.all {
        *habits.entry(c.habit.words(c.able.bite > 0.0)).or_insert(0) += 1;
    }
    println!("seen to be {habits:?}");
    let kept = rmp_serde::to_vec_named(&sea).unwrap();
    println!("kept in {} KB", kept.len() / 1024);
    let mut again: Sea = rmp_serde::from_slice(&kept).unwrap();
    (0..50).for_each(|_| {
        again.step();
        sea.step();
    });
    assert_eq!(serde_json::to_string(&again.all).unwrap(), serde_json::to_string(&sea.all).unwrap());
}

/// 300 creatures of 40 cells, with every area packed: what a step costs of the eighth of a second it lasts.
#[test]
fn a_full_sea_costs_under_a_seventh_of_a_core() {
    let mut sea = Sea::new(2);
    sea.level = 4;
    let mut luck = sea.luck;
    for _ in 0..2000 {
        if sea.all.len() >= BAYS[4].crowd {
            break;
        }
        let mut c = sea.all[0].clone();
        c.id = 40_000 + sea.all.len() as u16;
        c.line = u32::from(c.id);
        c.go.at = luck.place(&BAYS[4]);
        sea.all.push(c);
    }
    for c in &mut sea.all {
        while c.cells.len() < MOST {
            c.genes = Genes::any(&mut luck);
            c.genes.parts[0].long = 16;
            c.raised(MOST);
        }
        c.hp = c.able.life;
        c.dies = u32::MAX;
    }
    let mut wire = Wire::default();
    let (from, mut bytes, steps) = (Instant::now(), 0, 400);
    for _ in 0..steps {
        sea.step();
        for area in 0..AREAS {
            bytes += wire.frame(&sea, area, false).0.len();
        }
    }
    let each = from.elapsed().as_secs_f64() / f64::from(steps);
    let core = each / f64::from(DT) * 100.0;
    println!("a step with all its frames: {:.2} ms, {core:.1}% of a core; an area {:.1} KB/s; {} creatures at the end", each * 1e3, bytes as f64 / f64::from(steps) / 16.0 * 8.0 / 1024.0, sea.all.len());
    assert!(cfg!(debug_assertions) || core < 15.0);
}

/// Six hours of the sea by itself. Long, so only when asked: what comes of evolution, printed as it goes.
#[test]
#[ignore = "takes minutes; run it to see where evolution goes"]
fn where_six_hours_lead() {
    let mut sea = Sea::new(77);
    let mean = |sea: &Sea, f: &dyn Fn(&sea_world::sea::Creature) -> f32| sea.all.iter().map(f).sum::<f32>() / sea.all.len() as f32;
    for quarter in 1..=24 {
        (0..15 * 60 * SECOND).for_each(|_| sea.step());
        println!("{:4} min: bay {}, {} creatures, {:.1} cells, oxygen {:.3}, ways {:?}, speed {:.1}, bite {:.1}, armour {:.1}, light {:.2}, breath {:.2}, {}", quarter * 15, sea.level, sea.all.len(), mean(&sea, &|c| c.cells.len() as f32), sea.air.mean(), sea.living.ways, mean(&sea, &|c| c.able.speed), mean(&sea, &|c| c.able.bite), mean(&sea, &|c| c.able.life), mean(&sea, &|c| c.genes.ways[1]), mean(&sea, &|c| c.genes.ways[2]), sea.news.back().map_or("", |n| &n.1));
    }
}

#[test]
fn what_players_do_between_steps_is_told_with_the_next() {
    let mut sea = Sea::new(9);
    sea.step();
    enter(&mut sea, 7);
    let id = sea.players[&7].creature;
    sea.ask(Ask::Dash { who: 7 });
    assert!(sea.flashes.iter().all(|f| f.what as u8 != 6), "a strand has not learnt to dash");
    sea.all.iter_mut().find(|c| c.id == id).unwrap().rung = 3;
    sea.ask(Ask::Dash { who: 7 });
    sea.step();
    assert!(sea.fresh.len() >= 10, "the strand's first crumbs");
    assert!(sea.flashes.iter().any(|f| f.what as u8 == 6));
    sea.step();
    assert!(!sea.flashes.iter().any(|f| f.what as u8 == 6), "and once");
}

/// How far apart the bodies of the sea are, by each measure: the mean and the spread about it.
fn spread(sea: &Sea) -> [(f32, f32); 5] {
    let shapes: Vec<[f32; 5]> = sea.all.iter().filter(|c| c.owner == 0 && !c.guest).map(|c| {
        let s = sea_world::form::measure(&c.genes, &c.cells);
        [s.cells, s.long, s.flat, s.rays, s.reach]
    }).collect();
    std::array::from_fn(|n| {
        let mean = shapes.iter().map(|s| s[n]).sum::<f32>() / shapes.len() as f32;
        (mean, (shapes.iter().map(|s| (s[n] - mean).powi(2)).sum::<f32>() / shapes.len() as f32).sqrt())
    })
}

#[test]
fn the_sea_is_full_of_unlike_bodies_and_stays_so() {
    let mut sea = Sea::new(31);
    for hour in 0..=2 {
        let (forms, spread) = (sea.forms(), spread(&sea));
        let all: usize = forms.iter().sum();
        println!("hour {hour}: worm star bell ray spiny jaws fry lump {forms:?}; mean and spread of cells, length, flatness, rays, reach {spread:.1?}");
        assert!(forms[..7].iter().filter(|n| **n * 28 >= all).count() >= 6, "six forms and more, each seen often");
        assert!(forms.iter().all(|n| n * 3 < all), "and none a third of the sea");
        assert!(spread[0].1 > 4.0 && spread[1].1 > 0.6 && spread[3].1 > 1.2 && spread[4].1 > 1.5);
        let reach = |least: bool| sea.all.iter().filter(|c| !c.guest).map(|c| c.able.reach).fold(if least { f32::MAX } else { 0.0 }, |a, b| if least { a.min(b) } else { a.max(b) });
        assert!(reach(false) > reach(true) * 7.0);
        if hour < 2 {
            // Of each form, how many were eaten, and how many died otherwise.
            let mut ends = [[0; 2]; 8];
            for _ in 0..3600 * SECOND {
                let of: std::collections::HashMap<u16, usize> = if sea.tick.is_multiple_of(8) { sea.all.iter().map(|c| (c.id, c.form as usize)).collect() } else { Default::default() };
                sea.step();
                for f in sea.flashes.iter().filter(|f| f.what as u8 == 2) {
                    if let Some(form) = of.get(&f.a) {
                        ends[*form][usize::from(f.b == 0)] += 1;
                    }
                }
            }
            println!("in an hour, an eighth of the deaths by form, eaten and otherwise: {ends:?}");
        }
    }
}

#[test]
fn a_beginner_is_left_alone_among_hunters() {
    for seed in 60..64 {
        let mut sea = Sea::new(seed);
        enter(&mut sea, 7);
        let id = sea.players[&7].creature;
        for step in 0..110 * SECOND {
            // The nearest hunters are kept at its side all the while.
            let at = sea.find(id).expect("it lives").go.at;
            if step.is_multiple_of(80) {
                for c in sea.all.iter_mut().filter(|c| c.owner == 0 && c.able.bite > 0.0).take(5) {
                    c.go.at = at + V { x: 4.0, y: 2.0, z: 0.0 };
                }
            }
            feed(&mut sea, 7);
            if sea.players[&7].rung >= sea_world::rise::HUNTED {
                break;
            }
            sea.step();
            assert!(!sea.flashes.iter().any(|f| f.what as u8 == 1 && f.b == id), "nobody bites it");
        }
    }
}

#[test]
fn whatever_is_chosen_grows_however_little_room_is_left() {
    for seed in 0..12 {
        let mut sea = Sea::new(seed);
        enter(&mut sea, 7);
        let id = sea.players[&7].creature;
        sea.all.iter_mut().find(|c| c.id == id).unwrap().raised(1);
        let mut luck = sea.luck;
        for rung in 2..=sea_world::rise::TOP {
            sea.players.get_mut(&7).unwrap().rung = rung;
            let most = sea_world::rise::of(rung).cells;
            loop {
                let had = sea.find(id).unwrap().cells.len();
                if had >= most {
                    break;
                }
                let kind = sea_world::Kind::GROWN[luck.below(12)];
                let place = Place::ALL[luck.below(4)];
                let player = sea.players.get_mut(&7).unwrap();
                player.offer = vec![sea_world::Edit::Add(kind, place)];
                player.gift = true;
                sea.ask(Ask::Choose { who: 7, n: 0, place: None });
                let now = sea.find(id).unwrap().cells.len();
                assert!(now > had && now <= most, "seed {seed} rung {rung}: {kind:?} {place:?} {had} -> {now} of {most}");
            }
        }
    }
}

#[test]
fn no_crumb_ever_lies_where_nobody_can_come_to_it() {
    let mut sea = Sea::new(12);
    for _ in 0..20 {
        (0..60 * SECOND).for_each(|_| sea.step());
        let wide = sea.bay().wide;
        assert!(sea.crumbs.iter().flatten().all(|c| c.at.x.hypot(c.at.z) < wide - 2.0 && c.at.y > 1.0 && c.at.y < sea.bay().deep));
    }
}

#[test]
fn a_body_never_outgrows_its_rung() {
    let mut sea = Sea::new(12);
    enter(&mut sea, 7);
    let id = sea.players[&7].creature;
    let mut luck = sea.luck;
    for rung in [2, 3, 5, 9] {
        sea.players.get_mut(&7).unwrap().rung = rung;
        for _ in 0..30 {
            let c = sea.all.iter_mut().find(|c| c.id == id).unwrap();
            c.genes = Genes::any(&mut luck);
            c.genes.parts.push(sea_world::body::Part { times: 8, long: 3, lean: 1.5, size: 0.6, taper: 0.9, ..Default::default() });
            c.raised(1);
            for _ in 0..40 {
                let c = sea.all.iter_mut().find(|c| c.id == id).unwrap();
                (c.food, c.hp) = (99.0, 50.0);
                let now = c.cells.len();
                assert!(now <= sea_world::rise::of(rung).cells, "rung {rung}: {now}");
                sea.players.get_mut(&7).unwrap().eaten = 0.0;
                sea.step();
            }
        }
    }
}
