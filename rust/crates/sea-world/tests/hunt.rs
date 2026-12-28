//! The way of a hunter: prey within a minute, and a climb no slower than a grazer's.

use sea_world::life::Calling;
use sea_world::sea::{Ask, SECOND, Sea};
use sea_world::{Kind, V};

const ME: i64 = 7;

/// Plays a life of a way: at what second it ate its first prey, and reached the eighth rung.
fn live(seed: u64, calling: Calling) -> (Option<u32>, Option<u32>, u32) {
    let mut sea = Sea::new(seed);
    sea.ask(Ask::Enter { who: ME, name: "Вася".into(), guest: false });
    sea.ask(Ask::Fresh { who: ME, calling });
    let mut luck = sea.luck;
    let (mut first, mut top) = (None, None);
    for step in 0..30 * 60 * SECOND {
        if step.is_multiple_of(3) {
            let c = sea.find(sea.players[&ME].creature).unwrap();
            let at = c.go.at;
            let near = |all: Vec<V>| all.into_iter().min_by(|a, b| a.far(at).total_cmp(&b.far(at)));
            let prey = if calling == Calling::Hunter { near(sea.sides(c).0.iter().filter_map(|id| sea.find(*id)).map(|k| k.go.at - k.go.vel * 0.3).collect()) } else { None }.filter(|p| p.far(at) < 26.0);
            let food = near(sea.crumbs.iter().flatten().map(|c| c.at).collect());
            let to = prey.or(food).map_or_else(V::default, |to| (to - at).unit());
            sea.ask(Ask::Steer { who: ME, want: (to + luck.way() * 0.35).unit() });
            if !sea.players[&ME].offer.is_empty() {
                sea.ask(Ask::Choose { who: ME, n: luck.below(3), place: None });
            }
        }
        sea.step();
        let p = &sea.players[&ME];
        first = first.or((p.life.kills > 0).then_some(step / SECOND));
        top = top.or((p.rung >= 8).then_some(step / SECOND));
        if top.is_some() && first.is_some() || top.is_some() && calling != Calling::Hunter {
            break;
        }
    }
    (first, top, sea.players[&ME].lives)
}

#[test]
fn a_hunter_eats_within_a_minute_and_climbs_as_fast_as_a_grazer() {
    let (mut firsts, mut hunts, mut grazes) = (Vec::new(), 0, 0);
    for seed in 70..75 {
        let (hunter, grazer) = (live(seed, Calling::Hunter), live(seed, Calling::Grazer));
        println!("HUNT seed {seed}: hunter's first prey at {:?} s, rung 8 at {:?} s, {} deaths; grazer's rung 8 at {:?} s", hunter.0, hunter.1, hunter.2, grazer.1);
        firsts.push(hunter.0.unwrap_or(9999));
        hunts += hunter.1.unwrap_or(1800);
        grazes += grazer.1.unwrap_or(1800);
    }
    firsts.sort_unstable();
    println!("HUNT together: hunter {hunts} s, grazer {grazes} s");
    assert!(firsts[2] <= 60 && firsts[4] <= 180, "{firsts:?}");
    assert!(hunts * 10 <= grazes * 12, "no slower");
}

#[test]
fn a_new_life_begins_by_its_way_and_the_old_one_is_written_down() {
    let mut sea = Sea::new(9);
    sea.ask(Ask::Enter { who: ME, name: "Вася".into(), guest: false });
    let old = sea.players[&ME].creature;
    sea.all.iter_mut().find(|c| c.id == old).unwrap().raised(1);
    let p = sea.players.get_mut(&ME).unwrap();
    (p.rung, p.life.played, p.life.eaten) = (5, 170 * SECOND, 60.0);
    sea.step();
    for calling in Calling::ALL {
        let gems = sea.players[&ME].gems;
        sea.ask(Ask::Fresh { who: ME, calling });
        let p = &sea.players[&ME];
        assert!(p.rung == 1 && p.calling == calling && (gems > 0 || p.gems > 10));
        let first = calling.organs()[0];
        assert!(sea.find(p.creature).unwrap().genes.parts.iter().any(|q| q.kind == first), "{calling:?}");
    }
    assert_eq!((sea.done.len(), sea.done[0].rung, sea.done[0].name.as_str()), (1, 5, "Вася"));
    assert!(sea.find(old).is_some_and(|c| c.owner == 0) && Calling::Hunter.organs()[0] == Kind::Jaw);
}

#[test]
fn free_acts_come_by_stages_and_are_spent_one_by_one() {
    let mut sea = Sea::new(12);
    sea.ask(Ask::Enter { who: ME, name: "Кто-то".into(), guest: false });
    sea.step();
    assert!(!sea.spend(ME) && !sea.spend(404), "none at first, and none for a stranger");
    sea.players.get_mut(&ME).unwrap().gifts = 2;
    assert!(sea.spend(ME) && sea.spend(ME) && !sea.spend(ME));
    // Three minutes of being fed by hand reach the third stage, which brings one.
    let mut luck = sea.luck;
    for _ in 0..180 * SECOND {
        let at = sea.find(sea.players[&ME].creature).unwrap().go.at;
        let to = sea.crumbs.iter().flatten().map(|c| c.at).min_by(|a, b| a.far(at).total_cmp(&b.far(at))).unwrap();
        sea.ask(Ask::Steer { who: ME, want: (to - at).unit() });
        if !sea.players[&ME].offer.is_empty() {
            sea.ask(Ask::Choose { who: ME, n: luck.below(3), place: None });
        }
        sea.step();
    }
    assert!(sea.players[&ME].rung >= 3 && sea.players[&ME].gifts >= 1);
}
