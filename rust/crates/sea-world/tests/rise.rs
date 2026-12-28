//! How long the ladder takes somebody of no great skill: a hand that is on the water two thirds of the time, goes for
//! what is near and not for what is best, is slow to choose and does not always get away.

use sea_world::rise::{RUNGS, TOP};
use sea_world::sea::{Ask, Fangs, SECOND, Sea};
use sea_world::{Place, V};

const ME: i64 = 7;

/// What came of the hunters: deaths by a wild one and by the giant, and the shortest time a hunter was seen before it
/// killed, in steps.
#[derive(Default, Debug)]
struct Hunted {
    wild: u32,
    giant: u32,
    other: u32,
    chases: u32,
    least: u32,
}

/// Plays until the top or for so many seconds; at what second each rung was first reached.
fn climb(seed: u64, seconds: u32, fangs: Fangs) -> (Vec<u32>, u32, Hunted) {
    let mut sea = Sea::new(seed);
    sea.fangs = fangs;
    sea.ask(Ask::Enter { who: ME, name: "Вася".into(), guest: false });
    let mut luck = sea.luck;
    let (mut reached, mut best, mut on, mut chosen) = (vec![0], 1, true, 0);
    let (mut hunted, mut seen) = (Hunted { least: u32::MAX, ..Hunted::default() }, 0u32);
    let mut last = 0u32;
    let (mut fed, mut kills, mut hungry, mut lone) = (0u32, 0, 0u32, 0u32);
    for step in 0..seconds * SECOND {
        if step.is_multiple_of(15 * 60 * SECOND) {
            let p = &sea.players[&ME];
            let teeth: Vec<f32> = sea.all.iter().filter(|c| c.able.bite > 0.0 && c.owner == 0).map(|c| c.cells.len() as f32).collect();
            println!("WATER {:>4} min: rung {:>2} eaten {:>5.0} crumbs {fed:>5} kills {:>3} deaths {:>3} childless {lone:>3}, no food near {:>3}%; bay {} crowd {} crumbs {} hunters {} of {:.0} cells", step / (60 * SECOND), p.rung, p.eaten, p.kills - kills, p.lives, hungry / (15 * 60 * SECOND / 100), sea.level, sea.all.len(), sea.stock(), teeth.len(), teeth.iter().sum::<f32>() / teeth.len().max(1) as f32);
            (fed, kills, hungry) = (0, p.kills, 0);
        }
        let (lives, me) = (sea.players[&ME].lives, sea.players[&ME].creature);
        let after = sea.find(me).and_then(|c| sea.danger(c)).is_some_and(|(_, after)| after);
        // A hunt is one while it is not lost from sight for more than five seconds; its venom may kill a little after.
        if after {
            if step > last + 5 * SECOND || last == 0 {
                (seen, hunted.chases) = (step, hunted.chases + 1);
            }
            last = step;
        }
        if step.is_multiple_of(2 * SECOND) {
            on = luck.part() < 0.67;
        }
        if step.is_multiple_of(3) {
            let p = &sea.players[&ME];
            let Some(c) = sea.find(p.creature) else { panic!("a player is always somebody") };
            let (at, threat) = (c.go.at, sea.danger(c).filter(|(_, after)| *after).and_then(|(id, _)| sea.find(id)).map(|f| f.go.at));
            let food = sea.crumbs.iter().flatten().map(|c| c.at).filter(|to| to.far(at) < 30.0).min_by(|a, b| a.far(at).total_cmp(&b.far(at)));
            let prey = (p.rung >= 6 && (step / (20 * SECOND)).is_multiple_of(3)).then(|| sea.all.iter().filter(|o| o.owner == 0 && !o.guest && o.cells.len() * 2 < c.cells.len() * 3 && o.go.at.far(at) < 24.0).min_by(|a, b| a.go.at.far(at).total_cmp(&b.go.at.far(at))).map(|o| o.go.at)).flatten();
            let want = match (threat, prey, food) {
                (Some(foe), ..) if luck.part() < 0.7 => (at - foe).unit(),
                (_, Some(prey), _) => (prey - at).unit(),
                (_, _, Some(food)) => (food - at).unit(),
                _ => (V { x: -at.x, y: 12.0 - at.y, z: -at.z }).unit(),
            };
            let wild = (want + luck.way() * 0.5).unit();
            sea.ask(Ask::Steer { who: ME, want: if on || threat.is_some() { wild } else { V::default() } });
            if threat.is_some() && luck.part() < 0.2 {
                sea.ask(Ask::Dash { who: ME });
            }
        }
        chosen = if sea.players[&ME].offer.is_empty() { step } else { chosen };
        if step - chosen > 3 * SECOND {
            sea.ask(Ask::Choose { who: ME, n: luck.below(3), place: [None, None, Some(Place::Sides), Some(Place::Around)][luck.below(4)] });
        }
        let giant = sea.all.iter().find(|c| c.guest).map_or(0, |c| c.id);
        sea.step();
        if let Some(f) = sea.flashes.iter().find(|f| f.what as u8 == 2 && f.a == me && f.b > 0) {
            if f.b == giant {
                hunted.giant += 1;
            } else {
                hunted.wild += 1;
                hunted.least = hunted.least.min(if step < last + 10 * SECOND { step - seen } else { 0 });
            }
        }
        hunted.other += u32::from(sea.flashes.iter().any(|f| f.what as u8 == 2 && f.a == me && f.b == 0));
        let id = sea.players[&ME].creature;
        fed += sea.gone.iter().filter(|(_, by)| *by == id).count() as u32;
        if let Some(c) = sea.find(id) {
            hungry += u32::from(!sea.crumbs.iter().flatten().any(|k| k.at.far(c.go.at) < 15.0));
            lone += u32::from(sea.players[&ME].lives > lives && c.cells.is_empty());
        }
        let rung = sea.players[&ME].rung;
        while best < rung {
            best += 1;
            reached.push(step / SECOND);
        }
        if best == TOP {
            break;
        }
    }
    (reached, sea.players[&ME].lives, hunted)
}

#[test]
fn the_ladder_takes_a_middling_player_as_long_as_it_should() {
    for seed in [3, 8] {
        let (reached, lives, hunted) = climb(seed, 6 * 3600, Fangs::default());
        for (n, at) in reached.iter().enumerate() {
            println!("RISE seed {seed} {:>2} {:12} {:>6.1} min", n + 1, RUNGS[n].name, f64::from(*at) / 60.0);
        }
        let minutes = reached.last().copied().unwrap_or(0) as f32 / 60.0;
        println!("RISE seed {seed} died {lives} times, once in {:.1} min; {hunted:?}, the least warning {:.1} s", minutes / lives.max(1) as f32, hunted.least as f32 / SECOND as f32);
        assert!(hunted.wild == 0 || hunted.least >= 3 * SECOND, "nobody is killed out of nowhere: {hunted:?}");
        // Known and not yet right (28 Dec): this player, who dodges as soon as it is warned, is chased and never caught.
        assert!(hunted.chases > 20 && minutes / lives.max(1) as f32 > 3.5, "hunted, and not hunted down");
        let at = |rung: usize| reached.get(rung - 1).map_or(u32::MAX, |s| *s);
        assert!(at(2) < 20 && at(5) < 4 * 60 && at(8) < 15 * 60);
        assert!(at(10) < 70 * 60, "{reached:?}");
        // Lives are meant to be begun anew often, so the top is an evening's work and not a week's. One sea takes three
        // quarters of an hour and another an hour and three quarters; from what people really do it will be tuned.
        assert!((12 * 60..110 * 60).contains(&at(12)) && (40 * 60..330 * 60).contains(&at(17)), "{reached:?}");
    }
}

/// For tuning: how often the middling player dies in two hours, by how the wild hunt.
#[test]
#[ignore = "a measure for tuning, ten minutes long"]
fn which_teeth_kill_how_often() {
    for (stay, least, most, respite) in [(12, 0.12, 0.25, 75), (12, 0.17, 0.35, 60)] {
        let deaths: Vec<u32> = [3, 8, 13, 21].map(|seed| {
            let (_, lives, hunted) = climb(seed, 2 * 3600, Fangs { stay, least, most, respite });
            println!("  seed {seed}: {lives} {hunted:?}");
            lives
        }).to_vec();
        println!("FANGS stay {stay} s, bite {least} to {most}, respite {respite} s: died {deaths:?} times in two hours, once in {:.1} min", 480.0 / deaths.iter().sum::<u32>().max(1) as f32);
    }
}

#[test]
fn a_death_costs_one_rung_at_most_and_none_when_a_child_goes_on() {
    let mut sea = Sea::new(6);
    sea.ask(Ask::Enter { who: ME, name: "Вася".into(), guest: false });
    let kill = |sea: &mut Sea| {
        let id = sea.players[&ME].creature;
        sea.all.iter_mut().find(|c| c.id == id).unwrap().hp = -50.0;
        sea.step();
    };
    let id = sea.players[&ME].creature;
    sea.all.iter_mut().find(|c| c.id == id).unwrap().raised(1);
    let p = sea.players.get_mut(&ME).unwrap();
    (p.rung, p.eaten) = (8, RUNGS[7].food);
    sea.step();
    assert_eq!(sea.players[&ME].rung, 9, "it goes up, and a child is born");
    kill(&mut sea);
    let p = &sea.players[&ME];
    assert_eq!((p.rung, sea.find(p.creature).unwrap().rung), (9, 9));
    sea.players.get_mut(&ME).unwrap().eaten = 10.0;
    kill(&mut sea);
    let p = &sea.players[&ME];
    assert!(p.rung == 8 && p.eaten > 50.0 && p.eaten < RUNGS[7].food, "one rung down, and some of it behind them");
}

#[test]
fn from_the_top_a_line_goes_round_again_and_eats_better() {
    let mut sea = Sea::new(6);
    sea.ask(Ask::Enter { who: ME, name: "Вася".into(), guest: false });
    let id = sea.players[&ME].creature;
    sea.all.iter_mut().find(|c| c.id == id).unwrap().raised(20);
    sea.ask(Ask::Again { who: ME });
    assert_eq!(sea.players[&ME].rounds, 0, "only from the top");
    sea.players.get_mut(&ME).unwrap().rung = TOP;
    sea.ask(Ask::Again { who: ME });
    let p = &sea.players[&ME];
    assert_eq!((p.rung, p.rounds), (1, 1));
    assert!(p.creature != id && sea.find(id).is_some_and(|c| c.owner == ME && c.rung == 0) && sea_world::rise::round(1) > 1.2);
}

#[test]
fn nobody_loses_a_rung_while_they_are_away() {
    let mut sea = Sea::new(6);
    sea.ask(Ask::Enter { who: ME, name: "Вася".into(), guest: false });
    let id = sea.players[&ME].creature;
    sea.all.iter_mut().find(|c| c.id == id).unwrap().raised(5);
    let p = sea.players.get_mut(&ME).unwrap();
    (p.rung, p.eaten) = (12, 300.0);
    sea.ask(Ask::Leave { who: ME });
    for _ in 0..5 {
        let id = sea.players[&ME].creature;
        sea.all.iter_mut().find(|c| c.id == id).unwrap().hp = -50.0;
        sea.step();
    }
    let p = &sea.players[&ME];
    assert!(p.rung == 12 && p.eaten >= 300.0 && p.lives >= 5, "{} {} {}", p.rung, p.eaten, p.lives);
}
