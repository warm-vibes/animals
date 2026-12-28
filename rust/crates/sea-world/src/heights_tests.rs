use super::*;
use crate::land::{Act as Do, nest};
use crate::sea::Ask;
use crate::space::{V, v};

const ME: i64 = 7;

/// A player with a cell of a body, alone in quiet water.
fn sea(seed: u64) -> Sea {
    let mut sea = Sea::new(seed);
    sea.all.retain(|c| c.able.bite <= 0.0);
    sea.ask(Ask::Enter { who: ME, name: "Вася".into(), guest: false });
    sea.ask(Ask::Stand { who: ME, rung: 8 });
    sea
}

/// Gives somebody all there is above the land, with something for each act that is sold.
pub(crate) fn ready(sea: &mut Sea, who: i64) {
    sea.height(who, Act::Rise, true);
    sea.height(who, Act::Rise, true);
    let tick = sea.tick;
    let up = &mut sea.heights;
    let c = up.all.get_mut(&who).unwrap();
    c.spores = 0;
    let w = c.world.as_mut().unwrap();
    (w.warm, w.life) = (0.1, 0.05);
    up.sky.flights.push(Flight { who, star: 5, from: tick, till: tick + 9999, has: star(5).is, ..Flight::default() });
    up.sky.flights.push(Flight { who, star: 2, from: tick, till: tick, has: star(2).is, ..Flight::default() });
    let mut fates = up.sky.step(tick);
    up.sky.look(2, tick + 12 * stars::AGE, &mut fates);
    assert!(up.sky.of(who).len() == 1);
}

/// Only the heights go on: the water costs a hundred times more and changes nothing here.
fn pass(sea: &mut Sea, seconds: u32) {
    for _ in 0..seconds * SECOND {
        sea.tick += 1;
        sea.heights_step();
    }
}

/// How a person who looks at the page plays: takes the first thing offered a few seconds after it is.
fn hand(sea: &mut Sea) {
    sea.height(ME, Act::See, false);
    let m = sea.heights.all[&ME].mount.as_ref().unwrap();
    if !m.ways.is_empty() && sea.tick - m.from > 5 * SECOND {
        sea.height(ME, Act::Choose(0), false);
    }
}

#[test]
fn a_herd_is_led_to_a_mountain_in_half_an_hour() {
    let mut took = Vec::new();
    for seed in 1..=3 {
        let mut sea = sea(seed);
        sea.ask(Ask::Shore { who: ME, free: false });
        sea.height(ME, Act::Rise, false);
        assert!(sea.heights.all.is_empty(), "it must be earned");
        let from = sea.tick;
        while sea.height_sign(ME)[0].as_u64().unwrap() < NEED as u64 && sea.tick - from < 3600 * SECOND {
            // Goes to the tribe it stands best with, and answers what is asked, right four times of five, after a second.
            let b = &sea.land.bonds[&ME];
            let to = (0..5).filter(|t| b.done[*t] == 0).max_by(|x, y| b.feel[*x].total_cmp(&b.feel[*y])).unwrap_or(0);
            let w = &sea.land.walkers[&ME];
            let off = nest(to) - w.body.go.at;
            let want = if off.x.hypot(off.z) > 5.0 { v(off.x, 0.0, off.z).unit() } else { V::default() };
            let talk = w.talk;
            sea.ask(Ask::Steer { who: ME, want });
            if let Some(t) = talk.filter(|t| sea.tick - t.from == SECOND) {
                let act = if sea.tick.is_multiple_of(5) { Do::Gift } else { t.act };
                sea.ask(Ask::Social { who: ME, act });
            }
            sea.step();
        }
        let friends = (sea.tick - from) / SECOND / 60;
        // What befalls the land is won each time it comes: two minutes of it or less.
        while sea.land.bonds[&ME].deeds < DEEDS && sea.tick - from < 3600 * SECOND {
            if let Some(t) = &mut sea.land.tale {
                t.by.insert(ME, 1.0);
                t.done = if sea.tick - t.from > 60 * SECOND { t.need } else { 0.0 };
            }
            sea.step();
        }
        println!("three friends after {friends} min");
        took.push((sea.tick - from) / SECOND / 60);
        sea.height(ME, Act::Rise, false);
        assert!(sea.heights.all[&ME].mount.is_some());
    }
    println!("a mountain after {took:?} minutes of steady play");
    assert!(took.iter().all(|m| (12..=30).contains(m)), "{took:?}");
}

#[test]
fn a_mountain_becomes_a_world_and_the_world_throws_its_first_spore() {
    for seed in 1..=4u32 {
        let mut sea = sea(9);
        sea.tick += seed * 977;
        sea.land.bonds.entry(ME).or_default().organs = [true, false, true, true, false];
        sea.land.bonds.entry(ME).or_default().deeds = DEEDS;
        sea.height(ME, Act::Rise, false);
        let from = sea.tick;
        // A quarter of an hour of play, and then an hour away, and play again.
        let near = |sea: &Sea| sea.heights.all[&ME].mount.as_ref().unwrap().near();
        let mut chosen = 0;
        while near(&sea) < 1.0 && sea.tick - from < 4 * 3600 * SECOND {
            pass(&mut sea, 1);
            let was = sea.heights.all[&ME].mount.as_ref().unwrap().ways.len();
            hand(&mut sea);
            chosen += u32::from(was > 0 && sea.heights.all[&ME].mount.as_ref().unwrap().ways.is_empty());
        }
        let world = (sea.tick - from) / SECOND / 60;
        sea.height(ME, Act::Rise, false);
        let born = sea.tick;
        // Seeds life whenever it has a touch for it, and otherwise looks on.
        while sea.heights.all[&ME].spores == 0 && sea.tick - born < 3600 * SECOND {
            pass(&mut sea, 5);
            sea.height(ME, Act::Touch(Tide::Sow), false);
        }
        let spore = (sea.tick - born) / SECOND / 60;
        println!("a world after {world} min and {chosen} choices, the first spore {spore} min later");
        assert!((22..=45).contains(&world) && spore <= 15, "{world} {spore}");
    }
    // With nobody looking on it goes on by itself, three times as slowly.
    let mut sea = sea(9);
    sea.height(ME, Act::Rise, true);
    pass(&mut sea, 1800);
    let near = sea.heights.all[&ME].mount.as_ref().unwrap().near();
    println!("half an hour alone: {:.0}%", near * 100.0);
    assert!((0.08..0.5).contains(&near), "{near}");
}

#[test]
fn the_tides_of_a_world_tip_over_and_are_brought_back() {
    let minute = |w: &mut World, tick: &mut u32| (0..6).for_each(|_| { *tick += BREATH; w.pass(*tick, 1.0 / 6.0) });
    // Left alone for a day the most of them have been in trouble at some time, and all have been alive.
    let (mut ill, mut good, mut all) = (0, 0, 0);
    for seed in 0..24 {
        let (mut w, mut tick) = (World::new(0, &mut Luck(seed)), 0);
        let mut bad = false;
        for _ in 0..24 * 60 {
            minute(&mut w, &mut tick);
            (bad, good, all) = (bad || w.tips(), good + u32::from(w.life > LIVELY), all + 1);
        }
        ill += u32::from(bad);
    }
    println!("in a day alone {ill} of 24 worlds tip over; lively {}% of the time", good * 100 / all);
    assert!(ill >= 12 && good * 100 / all > 30);
    // Ice makes cold: a cold world without ice feedback would be warmer. And it is brought back sooner by a hand.
    let frozen = World { warm: 0.08, water: 0.6, air: 0.3, life: 0.02, touches: TOUCHES, ..World::default() };
    let thaws = |hand: bool| {
        let (mut w, mut tick, mut minutes) = (frozen.clone(), 0, 0);
        while (w.tips() || w.life < 0.3) && minutes < 600 {
            if hand && w.touches >= 1.0 {
                w.touches -= 1.0;
                w.touch(if w.warm < 0.45 { Tide::Warm } else { Tide::Sow });
            }
            minute(&mut w, &mut tick);
            minutes += 1;
        }
        minutes
    };
    let (alone, helped) = (thaws(false), thaws(true));
    println!("a frozen world lives again in {alone} min alone, {helped} min with a hand");
    assert!(helped * 2 < alone && helped < 30 && alone < 600);
    // Ice feeds on itself: from two states a little apart the colder falls much farther.
    let after = |warm: f32| { let (mut w, mut tick) = (World { warm, water: 0.7, air: 0.42, life: 0.5, sun: 0.0, ..World::default() }, 0); (0..25).for_each(|_| minute(&mut w, &mut tick)); w.warm };
    let (cold, mild) = (after(0.16), after(0.42));
    println!("25 minutes on, 0.16 is {cold:.2} and 0.42 is {mild:.2}");
    assert!(cold < 0.34 && mild > cold + 0.1);
}

#[test]
fn a_spore_flies_roots_pays_and_sends_a_body_that_can_be_worn() {
    let mut sea = sea(5);
    sea.height(ME, Act::Rise, true);
    sea.height(ME, Act::Rise, true);
    let told = sea.height_told(ME, 3, 0);
    let fits: Vec<u64> = told["sky"]["fits"].as_array().unwrap().iter().map(|x| x.as_u64().unwrap()).collect();
    let best = (0..fits.len()).max_by_key(|n| fits[*n]).unwrap();
    println!("glad to have it: {} stars, the best {}% ({}); all of the sky is {} bytes, a look at it {}", fits.iter().filter(|f| **f > 55).count(), fits[best], star(best as u8).name, told.to_string().len(), sea.height_told(ME, 3, sea.heights.sky.rev).to_string().len());
    assert!(fits[best] > 55);
    sea.height(ME, Act::Throw(best as u8), false);
    assert_eq!((sea.heights.sky.flights.len(), sea.heights.all[&ME].spores), (1, 2));
    pass(&mut sea, 40 * 60);
    assert_eq!(sea.heights.sky.of(ME).len(), 1, "it has taken root");
    let kinds = |sea: &Sea| { let mut sea = sea.letters(); sea.pop().map(|(_, news)| news.iter().map(|n| n.kind).collect::<Vec<_>>()).unwrap_or_default() };
    sea.ask(Ask::Leave { who: ME });
    sea.players.get_mut(&ME).unwrap().seen = 1;
    sea.tick += 3600 * SECOND;
    let told = kinds(&sea);
    assert!(told.contains(&"rooted") && told.contains(&"mutant"), "{told:?}");
    sea.ask(Ask::Enter { who: ME, name: "Вася".into(), guest: false });
    // What waits is bounded by twelve hours of it.
    pass(&mut sea, 20 * 3600);
    let owed = sea.heights.all[&ME].owed;
    println!("a star left for 20 hours has {owed:.1} DNA waiting");
    assert!((3.0..=12.5).contains(&owed));
    let gems = sea.players[&ME].gems;
    sea.height(ME, Act::Gather, false);
    assert!(sea.players[&ME].gems == gems + owed as u32 && sea.heights.all[&ME].owed < 1.0);
    let mutant = sea.heights.all[&ME].mutants[0].clone();
    let id = sea.players[&ME].creature;
    let c = sea.all.iter_mut().find(|c| c.id == id).unwrap();
    (c.sore, c.poison) = (0, 0);
    sea.height(ME, Act::Wear(0), false);
    let c = sea.find(sea.players[&ME].creature).unwrap();
    assert!(c.genes.hue == mutant.genes.hue && !c.cells.is_empty() && !sea.players[&ME].past.is_empty(), "worn, and the old one is kept");
    (0..80).for_each(|_| sea.step());
}

#[test]
fn two_mountains_grow_together_and_a_hidden_name_is_nowhere() {
    let mut sea = sea(3);
    sea.ask(Ask::Enter { who: 8, name: "Аня @anna".into(), guest: false });
    for who in [ME, 8] {
        sea.height(who, Act::Rise, true);
    }
    let up = &mut sea.heights;
    let at = up.all[&8].mount.as_ref().unwrap().at;
    let m = up.all.get_mut(&ME).unwrap().mount.as_mut().unwrap();
    (m.at, m.till) = (at, sea.tick + 9999);
    m.ways = vec![Way { what: What::Join, to: at, with: 8 }];
    sea.height(ME, Act::Choose(0), false);
    let m = sea.heights.all.get_mut(&ME).unwrap().mount.as_mut().unwrap();
    m.till = sea.tick + 1;
    pass(&mut sea, 1);
    let up = &sea.heights.all;
    assert!(up[&ME].mount.as_ref().unwrap().riders == [8] && up[&8].mount.as_ref().unwrap().riders == [ME]);
    assert!(sea.height_told(ME, 1, 0).to_string().contains("anna"));
    sea.face(8, "Аноним", 0);
    assert!(!sea.height_told(ME, 1, 0).to_string().contains("anna"));
    assert!(Act::read(&json!({"height": "throw", "n": 150})).is_none() && Act::read(&json!({"height": "choose", "n": -1})).is_none() && Act::read(&json!({"height": 3})).is_none());
}

#[test]
fn a_thousand_worlds_and_all_the_stars_cost_less_than_a_millisecond() {
    let mut sea = sea(2);
    let mut luck = Luck(5);
    for who in 1000..2000 {
        sea.players.insert(who, Player { name: "Б".into(), ..Player::default() });
        sea.height(who, Act::Rise, true);
        sea.height(who, Act::Rise, true);
    }
    for n in 0..STARS {
        for k in 0..3 {
            sea.heights.sky.flights.push(Flight { who: 1000 + i64::from(n) + k * 150, star: n, till: 1 + luck.below(400) as u32, has: star(n).is, ..Flight::default() });
        }
    }
    let steps = 40 * 60 * SECOND;
    let from = std::time::Instant::now();
    pass(&mut sea, steps / SECOND);
    let took = from.elapsed().as_secs_f64() / f64::from(steps);
    let from = std::time::Instant::now();
    let long: usize = (1000..1100).map(|who| sea.height_told(who, 3, 1).to_string().len()).sum::<usize>() / 100;
    let bytes = rmp_serde::to_vec_named(&sea.heights).unwrap().len();
    println!("a step {:.0} us with {} stars held; a look at the sky {:.0} us and {long} bytes; kept in {} KB", took * 1e6, sea.heights.sky.held.len(), from.elapsed().as_secs_f64() * 1e4, bytes / 1024);
    assert!(took < 0.001 && sea.heights.sky.held.len() > 130, "{took}");
    let again: Heights = rmp_serde::from_slice(&rmp_serde::to_vec_named(&sea.heights).unwrap()).unwrap();
    assert!(again.all.len() == 1000 && again.all[&1000].world == sea.heights.all[&1000].world);
}

#[test]
fn every_act_of_the_land_and_the_heights_is_worth_its_stars() {
    use crate::power::Target;
    let me = Target { who: ME, n: 0 };
    let made = |power: Power| { let mut sea = sea(21); if power.high() { ready(&mut sea, ME) } else { sea.ask(Ask::Shore { who: ME, free: true }); sea.step() } sea };
    for power in Power::ALL.into_iter().filter(|p| p.of_place() != "sea") {
        let of = |sea: &Sea| -> f32 {
            let c = sea.heights.all.get(&ME);
            let w = c.and_then(|c| c.world.as_ref());
            match power {
                Power::Comet => w.map_or(0.0, |w| w.water * (1.0 - w.ice())),
                Power::Rescue => w.map_or(0.0, |w| w.life),
                Power::Spores => c.map_or(0.0, |c| f32::from(c.spores)),
                Power::Wind => 3.0 - sea.heights.sky.flights.len() as f32,
                Power::StarName => sea.heights.sky.held.values().filter(|h| h.named == ME).count() as f32,
                Power::Shower => sea.land.fruit.iter().flatten().count() as f32,
                Power::Wings => f32::from(u8::from(sea.land_told(ME).unwrap()["more"]["lent"].as_u64().unwrap() > 0)),
                Power::Flock => sea.land.all().filter(|c| c.owner == ME).count() as f32,
                Power::Invade => f32::from(u8::from(sea.land.tale.is_some())),
                _ => f32::from(sea.land.grown()),
            }
        };
        let (mut plain, mut acted) = (made(power), made(power));
        if power == Power::Shower {
            [&mut plain, &mut acted].into_iter().for_each(|sea| sea.land.bare(sea.tick + 9999));
        }
        acted.cast(power, me, "Вася").unwrap();
        for sea in [&mut plain, &mut acted] {
            (0..5 * SECOND).for_each(|_| sea.step());
        }
        println!("WORTH {:7} {:>3} stars {:.2} -> {:.2}", power.id(), power.stars(), of(&plain), of(&acted));
        assert!(of(&acted) > of(&plain) * 1.4 + 0.05, "{}", power.id());
    }
}
