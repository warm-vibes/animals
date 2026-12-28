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
            assert!(at.x.hypot(at.z) <= wide(sea.land.grown()) + 16.1, "{at:?}");
            let up = at.y - height_at(at.x, at.z, sea.land.grown()).max(-0.7) - sea.land.walkers.values().find(|w| w.body.id == c.id).map_or(0.0, |w| w.lift);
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
            let act = if sea.tick.is_multiple_of(9) { Act::Sing } else { t.act };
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

/// A body of so many cells of each kind, on the land.
fn made(kinds: &[(Kind, usize)], flesh: usize) -> Creature {
    let mut c = Creature::default();
    for (kind, many) in kinds.iter().copied().chain([(Kind::Flesh, flesh)]) {
        c.cells.extend((0..many).map(|_| crate::body::Cell { kind, r: 0.5, ..Default::default() }));
    }
    c
}

#[test]
fn the_body_says_how_it_moves() {
    let ten = can(&made(&[(Kind::Grip, 6)], 6));
    let two = can(&made(&[(Kind::Tail, 3)], 3));
    assert_eq!((ten.feet, two.feet), (10, 2));
    assert!(ten.quick() < two.quick() && ten.steady() < two.steady() && two.jump > ten.jump);
    assert!(can(&made(&[(Kind::Fin, 4)], 8)).wings && !can(&made(&[(Kind::Fin, 2)], 20)).wings && !ten.wings && !ten.spit);
    // Winged, it goes up while the button is held, glides over the water and comes down softly.
    let fly = |wings: bool| {
        let mut sea = walker(11);
        let w = sea.land.walkers.get_mut(&ME).unwrap();
        (w.wings, w.body.nitro) = (if wings { u32::MAX } else { 0 }, 1.0);
        w.body.cells.retain(|c| c.kind != Kind::Fin);
        let (mut high, mut out) = (0.0f32, 0.0f32);
        for n in 0..60 {
            sea.ask(Ask::Steer { who: ME, want: v(0.0, 0.0, 1.0) });
            sea.ask(Ask::Burn { who: ME, on: n < 24 });
            sea.step();
            (high, out) = (high.max(mine(&sea).lift), out.max(mine(&sea).body.go.at.z));
        }
        (high, out)
    };
    let ((high, out), (low, shore)) = (fly(true), fly(false));
    println!("winged: {high:.1} up, {out:.0} out; not: {low:.1}, {shore:.0}");
    assert!(high > 4.0 && out > WIDE + 5.0 && low < 1.0 && shore <= WIDE + 0.1);
}

#[test]
fn poison_wears_down_and_slows_whoever_is_before_one() {
    let mut sea = walker(12);
    let n = sea.land.beasts.iter().position(|b| b.tribe == 0 && b.role == Role::Grown).unwrap();
    let (at, id) = (sea.land.beasts[n].body.go.at, sea.land.beasts[n].body.id);
    let w = sea.land.walkers.get_mut(&ME).unwrap();
    w.body.go.at = at + v(0.0, 0.0, 6.0);
    w.body.go.turn = Turn::to(v(0.0, 0.0, -1.0));
    w.body.cells.retain(|c| c.kind != Kind::Gland);
    sea.ask(Ask::Social { who: ME, act: Act::Spit });
    assert!(sea.land.beasts.iter().all(|b| b.sick == 0), "no gland, no poison");
    let w = sea.land.walkers.get_mut(&ME).unwrap();
    w.acted = 0;
    w.body.cells.push(crate::body::Cell { kind: Kind::Gland, r: 0.4, ..Default::default() });
    sea.ask(Ask::Social { who: ME, act: Act::Spit });
    let b = sea.land.beasts.iter().find(|b| b.sick > 0).expect("somebody before it is poisoned");
    assert!(b.body.hp < 1.0, "{} {id}", b.body.nick);
}

#[test]
fn what_befalls_the_land_is_won_by_doing_it_and_lost_by_not() {
    use crate::shore::Kin;
    for kin in [Kin::Fire, Kin::Drought, Kin::Raid, Kin::Flood, Kin::Lost] {
        for plays in [true, false] {
            let mut sea = walker(13);
            sea.step();
            let mut luck = Luck(kin as u64 + 5);
            sea.land.begin(kin, false, 1, &mut luck);
            let from = sea.tick;
            let gems = sea.players[&ME].gems;
            while let Some(t) = sea.land.tale.clone() {
                let at = mine(&sea).body.go.at;
                // Plays as told: to the water and the fire, to the spring, at the giant, up the hill, to the child and home.
                let hill = || (0..900).map(|n| { let (a, out) = (n as f32 * 0.7, n as f32 * 0.05); stand(a.sin() * out, a.cos() * out, 0) }).filter(|p| p.y > 5.6).min_by(|a, b| flat(*a, at).total_cmp(&flat(*b, at))).unwrap();
                let to = match kin {
                    Kin::Fire if mine(&sea).wet > sea.tick => t.spots.iter().filter(|s| s.1 > 0.0).map(|s| s.0).min_by(|a, b| flat(*a, at).total_cmp(&flat(*b, at))).unwrap(),
                    Kin::Fire => POND,
                    Kin::Flood => hill(),
                    Kin::Lost if t.leads > 0 => nest(t.tribe),
                    _ => t.at,
                };
                if plays {
                    go(&mut sea, to, if kin == Kin::Raid { 5.0 } else { 0.5 });
                    if kin == Kin::Raid && sea.tick.is_multiple_of(6) {
                        sea.ask(Ask::Social { who: ME, act: Act::Bite });
                    }
                } else {
                    // Stands on the beach.
                    go(&mut sea, stand(0.0, 74.0, 0), 1.0);
                }
                sea.step();
                assert!(sea.tick - from < 200 * SECOND, "it has an end");
            }
            let won = sea.players[&ME].gems >= gems + 8;
            println!("{kin:?}, playing {plays}: {} in {} s", if won { "won" } else { "lost" }, (sea.tick - from) / SECOND);
            assert_eq!(won, plays, "{kin:?}");
            if !plays && !matches!(kin, Kin::Raid | Kin::Lost) {
                assert!(sea.land.fruit.iter().all(Option::is_none), "{kin:?} costs the fruit");
            }
        }
    }
}

#[test]
fn the_land_grows_by_deeds_and_by_a_gift_and_stays_so() {
    let mut sea = walker(14);
    sea.land.deed(ME, 29.0, &sea.players);
    assert_eq!(sea.land.grown(), 0);
    sea.land.deed(ME, 2.0, &sea.players);
    sea.step();
    assert!(sea.land.grown() == 1 && sea.wonder.1.contains("Вася"), "{}", sea.wonder.1);
    let me = crate::power::Target { who: ME, n: 0 };
    for n in 2..=5 {
        sea.cast(crate::power::Power::Raise, me, "Вася").unwrap();
        assert_eq!(sea.land.grown(), n);
    }
    assert_eq!(sea.cast(crate::power::Power::Raise, me, "Вася"), Err(crate::power::Refused::Full));
    sea.land.walkers.get_mut(&ME).unwrap().body.go.at = stand(0.0, 100.0, 5);
    for _ in 0..40 {
        sea.ask(Ask::Steer { who: ME, want: V::default() });
        sea.step();
    }
    assert!(mine(&sea).body.go.at.z > 95.0, "there is ground where the sea was");
    assert!(height_at(40.0, -55.0, 3) > height_at(40.0, -55.0, 2) + 6.0, "a ridge");
    let bytes = rmp_serde::to_vec_named(&sea).unwrap();
    let mut again: Sea = rmp_serde::from_slice(&bytes).unwrap();
    again.mend();
    assert_eq!(again.land.grown(), 5);
    assert!(again.land_told(ME).unwrap()["more"]["grounds"][0][0] == "Вася");
}
