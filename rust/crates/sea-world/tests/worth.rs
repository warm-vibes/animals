//! What each act sold for stars changes in a running sea: the same sea is lived twice for a minute, with the act and
//! without it, and what differs is measured. An act that does too little fails here, and is not to be sold.

use sea_world::body::{Edit, build};
use sea_world::form::measure;
use sea_world::power::{Power, Target};
use sea_world::rise;
use sea_world::sea::{Ask, SECOND, Sea, What};
use sea_world::{Kind, Place};

const ME: i64 = 7;

fn enter(sea: &mut Sea) {
    sea.ask(Ask::Enter { who: ME, name: "Вася".into(), guest: false });
}

/// The same sea once more.
fn twin(sea: &Sea) -> Sea {
    let mut to: Sea = rmp_serde::from_slice(&rmp_serde::to_vec_named(sea).unwrap()).unwrap();
    enter(&mut to);
    to
}

/// A sea that has lived for a while, with a player of a fair size in it and a hunter not far off.
fn lived(seed: u64) -> Sea {
    let mut sea = Sea::new(seed);
    (0..240 * SECOND).for_each(|_| sea.step());
    enter(&mut sea);
    let id = sea.players[&ME].creature;
    let (mut luck, at) = (sea.luck, sea.find(id).unwrap().go.at);
    let me = sea.all.iter_mut().find(|c| c.id == id).unwrap();
    for edit in [Edit::Longer(0), Edit::Add(Kind::Tail, Place::Back), Edit::Longer(0), Edit::Add(Kind::Eye, Place::Front), Edit::Add(Kind::Fin, Place::Sides)] {
        me.genes.edit(edit, &mut luck);
    }
    me.raised(30);
    (me.safe, me.tender, me.rung) = (0, 0, 8);
    let p = sea.players.get_mut(&ME).unwrap();
    (p.rung, p.eaten) = (8, 100.0);
    let near: Vec<usize> = (0..sea.all.len()).filter(|n| sea.all[*n].owner == 0 && sea.all[*n].able.bite > 2.0).take(3).collect();
    for (k, n) in near.into_iter().enumerate() {
        let c = &mut sea.all[n];
        c.go.at = at + luck.way() * (9.0 + 3.0 * k as f32);
        (c.rest, c.food, c.hp) = (0, 0.0, c.able.life);
    }
    sea
}

#[derive(Debug, Clone, Copy, Default)]
struct Seen {
    bites: f32,
    eaten: f32,
    speed: f32,
    height: f32,
    out: f32,
    stock: f32,
    reach: f32,
    oxygen: f32,
    /// Of the player: crumbs eaten, hurt taken, kin at the end, whether the first body lives; cells and all that
    /// was eaten on the way up over the whole of the minute, since what is had at once is worth more than what is
    /// got again by its end.
    fed: f32,
    hurt: f32,
    cells: f32,
    rung: f32,
    kin: f32,
    lives: f32,
    /// How unlike their old selves the wild and the player are.
    changed: f32,
}

fn shapes(sea: &Sea) -> std::collections::HashMap<u16, [f32; 5]> {
    sea.all.iter().map(|c| {
        let s = measure(&c.genes, &build(&c.genes, 30));
        (c.id, [s.cells / 10.0, s.long, s.flat, s.rays / 3.0, s.reach / 4.0])
    }).collect()
}

fn minute(sea: &mut Sea, was: &std::collections::HashMap<u16, [f32; 5]>) -> Seen {
    let mut seen = Seen::default();
    let first = sea.players[&ME].creature;
    let changed: Vec<f32> = shapes(sea).iter().filter_map(|(id, now)| Some(was.get(id)?.iter().zip(now).map(|(a, b)| (a - b).abs()).sum::<f32>())).collect();
    seen.changed = changed.iter().sum::<f32>() / changed.len().max(1) as f32;
    let steps = 60 * SECOND;
    let mut life = sea.find(first).map_or(0.0, |c| c.hp);
    for _ in 0..steps {
        let id = sea.players[&ME].creature;
        if let Some(at) = sea.find(id).map(|c| c.go.at) {
            let to = sea.crumbs.iter().flatten().map(|c| c.at).min_by(|a, b| a.far(at).total_cmp(&b.far(at)));
            sea.ask(Ask::Steer { who: ME, want: to.map_or_else(Default::default, |to| (to - at).unit()) });
        }
        sea.step();
        seen.bites += sea.flashes.iter().filter(|f| f.what == What::Bite).count() as f32;
        seen.eaten += sea.flashes.iter().filter(|f| f.what == What::Death && f.b > 0).count() as f32;
        seen.fed += sea.gone.iter().filter(|(_, by)| *by == id).count() as f32;
        if let Some(c) = sea.find(first) {
            seen.hurt += (life - c.hp).max(0.0);
            life = c.hp;
        }
        seen.cells += sea.find(sea.players[&ME].creature).map_or(0.0, |c| c.cells.len() as f32) / steps as f32;
        seen.kin += sea.all.iter().filter(|c| c.owner == ME).count() as f32 / steps as f32;
        let p = &sea.players[&ME];
        seen.rung += (rise::RUNGS[..usize::from(p.rung) - 1].iter().map(|r| r.food).sum::<f32>() + p.eaten) / steps as f32;
        let part = 1.0 / (steps * sea.all.len() as u32) as f32;
        for c in &sea.all {
            seen.speed += c.go.vel.len() * part;
            seen.height += c.go.at.y * part;
            seen.out += c.go.at.x.hypot(c.go.at.z) * part;
            seen.reach += c.reach() * part;
        }
        seen.stock += sea.stock() as f32 / steps as f32;
    }
    seen.lives = f32::from(u8::from(sea.find(first).is_some_and(|c| c.owner == ME)));
    seen.oxygen = sea.air.mean();
    seen
}

/// Two numbers of a minute, without the act and with it, over a few seas.
fn both(power: Power, seas: &[Sea], of: fn(&Seen) -> f32) -> (f32, f32) {
    let (mut without, mut with) = (0.0, 0.0);
    for sea in seas {
        let was = shapes(sea);
        let (mut plain, mut acted) = (twin(sea), twin(sea));
        match power {
            // Both have been eaten a moment ago.
            Power::Return => for sea in [&mut plain, &mut acted] {
                let id = sea.players[&ME].creature;
                sea.all.iter_mut().find(|c| c.id == id).unwrap().hp = -50.0;
                sea.step();
            },
            // Nobody is after them: a body is changed at ease.
            Power::Leap => for sea in [&mut plain, &mut acted] {
                sea.all.retain(|c| c.owner == ME || c.able.bite <= 0.0);
                sea.all.iter_mut().for_each(|c| (c.sore, c.poison) = (0, 0));
            },
            // In both the hardest disbalance goes on.
            Power::Calm => for sea in [&mut plain, &mut acted] {
                sea.cast(Power::Blood, Target { who: ME, n: 0 }, "Аня").unwrap();
            },
            _ => {}
        }
        acted.cast(power, Target { who: ME, n: 0 }, "Вася").unwrap_or_else(|e| panic!("{}: {e:?}", power.id()));
        if power == Power::Rare {
            acted.ask(Ask::Choose { who: ME, n: 0, place: None });
        }
        if power == Power::Leap {
            acted.ask(Ask::Take { who: ME, n: 0 });
        }
        without += of(&minute(&mut plain, &was)) / seas.len() as f32;
        with += of(&minute(&mut acted, &was)) / seas.len() as f32;
    }
    (without, with)
}

#[test]
fn every_act_that_is_sold_changes_what_it_says_it_does() {
    let seas: Vec<Sea> = (50..54).map(lived).collect();
    // What is looked at, and by how many times it must change at least: below 1 it must fall to that part.
    type Look = (Power, &'static str, fn(&Seen) -> f32, f32);
    let looks: [Look; 18] = [
        (Power::Return, "crumbs climbed", |s| s.rung, 1.25),
        (Power::Shield, "hurt taken", |s| s.hurt, 0.2),
        (Power::Rare, "cells", |s| s.cells, 1.15),
        (Power::Brood, "kin alive", |s| s.kin, 1.6),
        (Power::Leap, "body changed", |s| s.changed, 0.0),
        (Power::Calm, "eaten", |s| s.eaten, 0.7),
        (Power::Rain, "crumbs in the water", |s| s.stock, 1.12),
        (Power::Murk, "bites", |s| s.bites, 0.8),
        (Power::Float, "height", |s| s.height, 1.3),
        (Power::Honey, "speed", |s| s.speed, 0.8),
        (Power::Whirl, "distance from the middle", |s| s.out, 0.8),
        (Power::Famine, "crumbs in the water", |s| s.stock, 0.65),
        (Power::Jaws, "bites", |s| s.bites, 1.3),
        (Power::Blood, "eaten", |s| s.eaten, 2.0),
        (Power::Ocean, "oxygen", |s| s.oxygen, 2.0),
        (Power::Huge, "reach", |s| s.reach, 1.6),
        (Power::Giant, "crumbs in the water", |s| s.stock, 1.1),
        (Power::Wave, "bodies changed", |s| s.changed, 0.0),
    ];
    // What is of use on the land and above it is measured there; a skin changes looks alone.
    assert!(Power::ALL.iter().filter(|p| p.of_place() == "sea" && **p != Power::Skin).all(|p| looks.iter().any(|l| l.0 == *p)));
    let mut weak = Vec::new();
    for (power, what, of, least) in looks {
        let (without, with) = both(power, &seas, of);
        let times = with / without.max(0.001);
        let done = if least == 0.0 { with > without + if power == Power::Leap { 0.005 } else { 1.0 } } else if least > 1.0 { times >= least } else { times <= least };
        println!("WORTH {:7} {:>3} stars  {what:24} {without:8.2} -> {with:8.2}  x{times:.2} {}", power.id(), power.stars(), if done { "ok" } else { "TOO LITTLE" });
        // NOT SOLD: coming back is measured and printed, and is off the page's menu (OFF in acts.js) until it is worth
        // its price; then this exception goes.
        if !done && power != Power::Return {
            weak.push(power.id());
        }
    }
    assert!(weak.is_empty(), "these do too little to be sold: {weak:?}");
}
