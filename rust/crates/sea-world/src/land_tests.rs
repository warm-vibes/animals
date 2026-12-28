use super::*;
use crate::body::Place;
use crate::body::Edit;
use crate::sea::Ask;

const ME: i64 = 7;

fn walker(seed: u64) -> Sea {
    let mut sea = Sea::new(seed);
    sea.ask(Ask::Enter { who: ME, name: "Вася".into(), guest: false });
    sea.ask(Ask::Stand { who: ME, rung: 8 });
    let id = sea.players[&ME].creature;
    let mut luck = Luck(3);
    if let Some(c) = sea.all.iter_mut().find(|c| c.id == id) {
        c.genes.edit(Edit::Add(Kind::Jaw, Place::Front), &mut luck);
        c.raised(20);
    }
    sea.ask(Ask::Shore { who: ME, free: false });
    assert!(sea.land.has(ME));
    sea.step();
    sea
}

fn mine(sea: &Sea) -> &Walker {
    &sea.land.walkers[&ME]
}

/// Leads it to a place, at arm's length from it.
fn go(sea: &mut Sea, to: V, near: f32) {
    let off = to - mine(sea).body.go.at;
    let want = if off.x.hypot(off.z) > near { v(off.x, 0.0, off.z).unit() } else { V::default() };
    sea.ask(Ask::Steer { who: ME, want });
}

#[test]
fn it_walks_on_the_ground_and_stays_on_the_island() {
    let mut sea = walker(1);
    for n in 0..1600u32 {
        let a = (n / 200) as f32 * 1.9;
        sea.ask(Ask::Steer { who: ME, want: v(a.sin(), if n % 7 == 0 { f32::NAN } else { 9.0 }, a.cos()) });
        sea.ask(Ask::Burn { who: ME, on: n % 90 < 30 });
        sea.step();
        for c in sea.land.all().filter(|c| c.line != LINE + 90) {
            let at = c.go.at;
            assert!(at.x.hypot(at.z) <= WIDE + 0.01, "{at:?}");
            let up = at.y - height(at.x, at.z).max(-0.7);
            assert!((0.2..6.5).contains(&up), "{up} {}", c.nick);
        }
    }
    assert!(mine(&sea).lift < 2.5);
}

#[test]
fn the_right_answer_pleases_and_a_wrong_one_does_not() {
    for right in [true, false] {
        let mut sea = walker(2);
        let (mut was, mut asked) = ([0.0; 5], 0);
        for _ in 0..1500 {
            go(&mut sea, nest(0), 3.0);
            sea.step();
            let Some(t) = mine(&sea).talk else { continue };
            let tribe = sea.land.at(t.id).unwrap().1;
            let act = if right { t.act } else if t.act == Act::Sing { Act::Dance } else { Act::Sing };
            was[tribe] = sea.land.bonds[&ME].feel[tribe];
            sea.ask(Ask::Social { who: ME, act });
            let now = sea.land.bonds[&ME].feel[tribe];
            assert!(if right { now >= was[tribe] + 4.0 || now >= 88.0 } else { now < was[tribe] }, "{right} {:?} {} {now}", t.act, was[tribe]);
            asked += 1;
            if asked > 4 {
                break;
            }
        }
        assert!(asked > 4);
    }
    // Asked by nobody, and with nothing to give, one gains nothing by shouting.
    let mut sea = walker(2);
    for _ in 0..200 {
        (0..20).for_each(|_| Act::ALL.into_iter().for_each(|act| sea.ask(Ask::Social { who: ME, act })));
        sea.step();
    }
    assert!(sea.land.bonds[&ME].done.iter().all(|d| *d == 0));
}

fn won(sea: &Sea, how: u8) -> bool {
    sea.land.bonds[&ME].done.contains(&how)
}

#[test]
fn a_tribe_is_won_by_song_and_another_by_force() {
    let mut sea = walker(3);
    let from = sea.tick;
    while !won(&sea, 1) && sea.tick - from < 300 * SECOND {
        go(&mut sea, nest(0), 3.0);
        sea.step();
        // A person needs a second to see what is asked, and errs at times.
        if let Some(t) = mine(&sea).talk.filter(|t| sea.tick - t.from == 9) {
            let act = if sea.tick % 9 == 0 { Act::Sing } else { t.act };
            sea.ask(Ask::Social { who: ME, act });
        }
    }
    println!("by song in {} s, feelings {:?}", (sea.tick - from) / SECOND, sea.land.bonds[&ME].feel);
    assert!(won(&sea, 1));
    let bond = &sea.land.bonds[&ME];
    assert!(bond.rank >= 4 && bond.follow.len() == 1 && bond.feel[1] < 0.0 && bond.feel[4] > 0.0, "{bond:?}");
    let from = sea.tick;
    while !won(&sea, 2) && sea.tick - from < 300 * SECOND {
        let at = mine(&sea).body.go.at;
        let prey = sea.land.beasts.iter().filter(|b| b.tribe == 1 && b.role != Role::Follower && b.away <= sea.tick).map(|b| b.body.go.at).min_by(|a, b| flat(*a, at).total_cmp(&flat(*b, at)));
        go(&mut sea, prey.unwrap_or_else(|| nest(1)), 1.0);
        sea.ask(Ask::Social { who: ME, act: Act::Bite });
        sea.step();
    }
    println!("by force in {} s, gems {}", (sea.tick - from) / SECOND, sea.players[&ME].gems);
    assert!(won(&sea, 2));
}

#[test]
fn followers_follow_and_are_three_at_most() {
    let mut sea = walker(4);
    if let Some(b) = sea.land.bonds.get_mut(&ME) {
        (b.done, b.given) = ([1; 5], [1; 5]);
    }
    let mut luck = Luck(1);
    for t in 0..5 {
        sea.land.bonds.get_mut(&ME).unwrap().feel[t] = 100.0;
        sea.land.won(ME, t, 0, &mut sea.players, &mut luck);
        sea.land.join(ME, t, nest(t), &mut luck);
    }
    assert_eq!(sea.land.bonds[&ME].follow.len(), 3);
    for _ in 0..400 {
        go(&mut sea, nest(3), 2.0);
        sea.step();
    }
    let at = mine(&sea).body.go.at;
    let all: Vec<f32> = sea.land.beasts.iter().filter(|b| b.role == Role::Follower).map(|b| flat(b.body.go.at, at)).collect();
    assert!(all.len() == 3 && all.iter().all(|far| *far < 14.0), "{all:?}");
}

#[test]
fn back_in_the_water_it_is_as_it_was_and_the_land_is_kept() {
    let mut sea = walker(5);
    let was = (mine(&sea).body.cells.len(), mine(&sea).body.id, sea.players[&ME].rung);
    sea.land.bonds.get_mut(&ME).unwrap().feel[2] = 33.0;
    let bytes = rmp_serde::to_vec_named(&sea).unwrap();
    let mut sea: Sea = rmp_serde::from_slice(&bytes).unwrap();
    sea.mend();
    sea.step();
    assert!(sea.land.has(ME) && sea.land.all().count() >= 36);
    sea.ask(Ask::Water { who: ME });
    sea.step();
    let c = sea.find(sea.players[&ME].creature).unwrap();
    assert_eq!((c.cells.len(), c.id, sea.players[&ME].rung), was);
    assert!(!sea.land.has(ME) && sea.all.iter().any(|c| c.id == was.1));
    sea.ask(Ask::Shore { who: ME, free: false });
    assert!((sea.land.bonds[&ME].feel[2] - 33.0).abs() < 0.1);
    // Another life ends the walk; a rung too low, and the shore is shut.
    sea.ask(Ask::Fresh { who: ME, calling: crate::life::Calling::Hunter });
    sea.step();
    assert!(!sea.land.has(ME) && sea.players[&ME].rung == 1);
    sea.ask(Ask::Shore { who: ME, free: false });
    assert!(!sea.land.has(ME));
}

#[test]
fn all_five_raise_a_totem_and_give_an_inheritance() {
    let mut sea = walker(6);
    let mut luck = Luck(1);
    sea.land.bonds.get_mut(&ME).unwrap().done = [1, 1, 2, 1, 1];
    sea.land.rank(ME, &mut sea.players, &mut luck);
    assert!(sea.land.totems.len() == 1 && sea.land.bonds[&ME].rank == 7);
    sea.step();
    assert!(sea.land.all().any(|c| c.nick == "Хранитель суши" && c.name == "Вася"));
    let had = sea.players[&ME].opened.len();
    sea.ask(Ask::Heir { who: ME });
    sea.step();
    assert!(sea.players[&ME].opened.len() == had + 1 && !sea.land.has(ME) && sea.land.totems.len() == 1);
}

#[test]
fn it_lives_by_itself_and_costs_little() {
    let mut sea = walker(7);
    for who in 100..120 {
        sea.ask(Ask::Enter { who, name: "Б".into(), guest: false });
        sea.ask(Ask::Stand { who, rung: 8 });
        sea.ask(Ask::Shore { who, free: true });
    }
    let mut land = std::mem::take(&mut sea.land);
    let mut luck = sea.luck;
    let from = std::time::Instant::now();
    let many = 6000u32;
    for n in 1..=many {
        land.step(sea.tick + n, &mut sea.players, &mut luck);
    }
    let took = from.elapsed().as_secs_f64() / f64::from(many);
    sea.land = land;
    println!("{} on land: {:.0} us a step, {:.2}% of a core; moods {:?}", sea.land.all().count(), took * 1e6, took * 800.0, sea.land.bonds[&ME].feel);
    assert!(sea.land.bonds[&ME].best.iter().any(|b| *b > 0.0), "alone it makes friends slowly");
    let mut wire = crate::wire::Wire::default();
    println!("a key of {} bytes", wire.frame(&sea, crate::wire::LAND, true).1.unwrap().len());
    println!("a frame of {} bytes", wire.frame(&sea, crate::wire::LAND, false).0.len());
}
