//! The living hand: cards come with their reason and go with it, cost what their strength does, and do what they say.

use sea_world::body::Kind;
use sea_world::deck::Why;
use sea_world::deed::{Deed, Verb};
use sea_world::power::Refused;
use sea_world::sea::{Ask, SECOND, Sea};
use sea_world::{Place, V};

/// A sea with one player of the seventh rung in it, whom one wild hunter of our choice is after.
fn hunted() -> (Sea, u16, u16) {
    let mut sea = Sea::new(8);
    // Nothing else is to happen meanwhile.
    sea.laws.doom = false;
    (sea.show.from, sea.show.till) = (u32::MAX - 1, u32::MAX);
    sea.ask(Ask::Enter { who: 7, name: "Вася".into(), guest: false });
    let me = sea.players[&7].creature;
    let p = sea.players.get_mut(&7).unwrap();
    p.rung = 7;
    let c = sea.all.iter_mut().find(|c| c.id == me).unwrap();
    c.raised(12);
    (c.rung, c.tender, c.safe) = (7, 0, 0);
    let foe = sea.all.iter().find(|c| c.owner == 0 && c.able.bite > 0.0).unwrap().id;
    (sea, me, foe)
}

/// Keeps the hunter at the player's side and after them.
fn chase(sea: &mut Sea, me: u16, foe: u16, steps: u32) {
    for _ in 0..steps {
        let at = sea.find(me).unwrap().go.at;
        let k = sea.all.iter_mut().find(|c| c.id == foe).unwrap();
        (k.go.at, k.prey, k.rest, k.jaw, k.hp, k.dies, k.safe) = (at + V { x: 9.0, y: 0.0, z: 0.0 }, me, 0, 50, k.able.life, u32::MAX, 50);
        let c = sea.all.iter_mut().find(|c| c.id == me).unwrap();
        (c.hp, c.jaw) = (c.able.life, 50);
        sea.step();
    }
}

#[test]
fn a_card_comes_with_its_reason_does_what_it_says_and_goes_with_it() {
    let (mut sea, me, foe) = hunted();
    chase(&mut sea, me, foe, 6 * SECOND);
    let card = sea.deck.cards.iter().find(|c| c.why == Why::Hunted && c.deed.acts[0].verb == Verb::Blind && c.deed.acts[0].one == foe).expect("a card about the hunter").clone();
    assert!(card.whose == 7 && card.deed.reason.contains("гонится"));
    let shown = sea.hand(7);
    assert!(shown[0]["hot"] == true && shown.to_string().len() < 2500 && sea.hand(8).as_array().unwrap().is_empty(), "{shown}");
    let id = card.deed.id.clone();
    // The price follows the strength, and so does what is done; nobody else can have it, nor so strong as is not sold.
    let of = |sea: &Sea, strength| sea.card(&id, 7, strength, 0);
    let (one, five) = (of(&sea, 1).unwrap(), of(&sea, 5).unwrap());
    assert_eq!((one.stars() * 5, one.acts[0].times(1) * 5), (five.stars(), five.acts[0].times(5)));
    assert!(five.note().contains("50"), "{}", five.note());
    assert_eq!((sea.card(&id, 8, 1, 0), of(&sea, 3)), (Err(Refused::Gone), Err(Refused::Gone)));
    sea.carry(&five, "Вася").unwrap();
    let k = sea.find(foe).unwrap();
    assert!(k.blind >= 50 * SECOND as u16 && k.prey == 0 && k.rest >= 50 * SECOND as u16);
    // The hunter is gone: so are the cards about it, and what was written into an order is refused.
    sea.all.retain(|c| c.id != foe);
    for _ in 0..90 * SECOND {
        sea.all.iter_mut().filter(|c| c.owner == 0).for_each(|c| c.rest = 100);
        sea.step();
    }
    assert!(!sea.deck.cards.iter().any(|c| c.deed.acts.iter().any(|a| a.one == foe)));
    assert_eq!((sea.carry(&one, "Вася"), sea.payable(&one)), (Err(Refused::Gone), Err(Refused::Gone)));
}

#[test]
fn a_bought_card_has_a_child_and_a_line_nobody_buys_dies_out() {
    let (mut sea, me, foe) = hunted();
    chase(&mut sea, me, foe, 6 * SECOND);
    let id = sea.deck.cards.iter().find(|c| c.why == Why::Hunted).unwrap().deed.id.clone();
    let deed = sea.card(&id, 7, 1, 0).unwrap();
    sea.carry(&deed, "Аня").unwrap();
    assert_eq!(sea.deck.lines.len(), 1);
    chase(&mut sea, me, foe, 60 * SECOND);
    let line = sea.deck.lines[0].id;
    let bred = sea.hand(7).as_array().unwrap().iter().find(|c| c["bred"] == true).cloned().expect("the child is on the table");
    assert!(bred["why"].as_str().unwrap().contains("Аня") && bred["stars"].as_u64().unwrap() >= 5, "{bred}");
    // Shown for its whole time again and again and never bought.
    chase(&mut sea, me, foe, 40 * 60 * SECOND);
    assert!(!sea.deck.lines.iter().any(|l| l.id == line) && sea.deck.fared[2] >= 1);
}

#[test]
fn a_dispute_is_won_by_the_larger_sum_and_the_other_side_has_its_smaller_deed() {
    let (mut sea, _, _) = hunted();
    sea.quarrel_about(2);
    let d = sea.dispute();
    let id = |side: u8| format!("s{}-{side}", d["id"]);
    assert_eq!(d["sides"][0]["name"], "Сытая вода");
    let stake = |sea: &mut Sea, side, stars, by: &str| {
        let deed = sea.card(&id(side), 7, 1, stars)?;
        assert_eq!(deed.stars(), stars);
        sea.carry(&deed, by)
    };
    stake(&mut sea, 0, 50, "Аня").unwrap();
    stake(&mut sea, 1, 30, "Боря").unwrap();
    stake(&mut sea, 1, 40, "Боря").unwrap();
    assert_eq!((stake(&mut sea, 0, 4, "Аня"), stake(&mut sea, 0, 9999, "Аня")), (Err(Refused::Gone), Err(Refused::Gone)), "a stake has its bounds");
    assert_eq!((sea.dispute()["sides"][1]["sum"].as_u64(), sea.dispute()["sides"][1]["by"][0][1].as_u64()), (Some(70), Some(70)));
    let paid = sea.card(&id(0), 7, 1, 20).unwrap();
    (0..91 * SECOND).for_each(|_| sea.step());
    assert_eq!(sea.payable(&paid), Err(Refused::Gone), "no new payment is let through");
    let mut late = sea.deck.dispute.clone().unwrap();
    sea.carry(&paid, "Аня").unwrap();
    late.sides[0].sum += 20;
    assert_eq!(sea.deck.dispute.as_ref().unwrap().sides[0].sum, late.sides[0].sum, "one paid in time still counts");
    stake(&mut sea, 1, 5, "Боря").unwrap_err();
    // Seventy against seventy would be a draw; one more star and the famine has it.
    sea.deck.dispute.as_mut().unwrap().sides[1].sum += 1;
    let had = sea.stock();
    (0..12 * SECOND).for_each(|_| sea.step());
    assert!(sea.deck.dispute.is_none() && sea.stock() * 2 < had, "{had} {}", sea.stock());
    assert!(sea.wonder.1.contains("Голод") && sea.wonder.1.contains("71"), "{:?}", sea.wonder);
    (0..16 * SECOND).for_each(|_| sea.step());
    assert!(sea.news.iter().any(|(_, text)| text.contains("проигравшим")), "{:?}", sea.news);
    assert_eq!(sea.carry(&paid, "Аня"), Err(Refused::Gone), "after it is over a stake goes back");
}

#[test]
fn two_world_cards_within_a_minute_join() {
    let (mut sea, _, _) = hunted();
    let deed = |id: &str, verb, much| Deed { id: id.into(), strength: 1, price: 20, name: id.into(), until: u32::MAX, acts: vec![sea_world::deed::Atom::of(verb, much)], ..Deed::default() };
    sea.carry(&deed("a", Verb::Lull, 24), "Аня").unwrap();
    assert!(!sea.deck.cards.iter().any(|c| c.why == Why::Joined));
    sea.carry(&deed("b", Verb::Wake, 2), "Боря").unwrap();
    let card = sea.deck.cards.iter().find(|c| c.why == Why::Joined).unwrap().deed.clone();
    assert!(card.acts.len() == 2 && card.reason.contains("Аня и Боря") && card.price < 40);
    let bought = sea.card(&card.id, 7, 2, 0).unwrap();
    sea.carry(&bought, "Вася").unwrap();
}

#[test]
fn every_act_does_something_and_none_goes_beyond_its_bounds() {
    use sea_world::deed::Atom;
    let (mut sea, me, _) = hunted();
    (0..11 * SECOND).for_each(|_| sea.step());
    let species = sea.tree.species.iter().max_by_key(|s| s.now).unwrap().id;
    let own = Atom::of(Verb::Guard, 42).to(sea.find(me).unwrap());
    let with = |acts: Vec<Atom>| Deed { id: "x".into(), who: 7, strength: 1, price: 20, until: u32::MAX, acts, ..Deed::default() };
    let organ = |sea: &Sea| sea.all.iter().filter(|c| c.owner == 0 && c.genes.parts.iter().any(|p| p.kind == Kind::Gas)).count();
    let had = (organ(&sea), sea.stock());
    sea.carry(&with(vec![Atom { organ: Kind::Gas, ..Atom::of(Verb::Grant, 6) }]), "А").unwrap();
    assert_eq!(organ(&sea), had.0 + 6);
    sea.carry(&with(vec![own, Atom::of(Verb::Fury, 20), Atom::of(Verb::Feast, 64)]), "А").unwrap();
    let c = sea.find(me).unwrap();
    assert!(c.safe >= 42 * 8 && c.fury >= 160);
    let near = sea.crumbs.iter().flatten().filter(|k| k.at.far(c.go.at) < 24.0).count();
    assert!(near >= 50, "{near}");
    let many = |sea: &Sea| sea.all.iter().filter(|c| c.species == species && c.owner == 0).count();
    let was = many(&sea);
    sea.carry(&with(vec![Atom::of(Verb::Brood, 5).about(species)]), "А").unwrap();
    assert!(many(&sea) >= was + 2, "{was} {}", many(&sea));
    sea.carry(&with(vec![Atom::of(Verb::Sicken, 100).about(species)]), "А").unwrap();
    assert!(sea.all.iter().filter(|c| c.species == species && c.owner == 0).all(|c| c.poison > 0));
    for bad in [vec![], vec![Atom::of(Verb::Wake, 26)], vec![Atom::of(Verb::Feast, 0)], vec![Atom::of(Verb::Lull, 5); 4], vec![Atom::of(Verb::Brood, 3).about(60_000)], vec![Atom { line: 9, ..own }]] {
        assert_eq!(sea.carry(&with(bad.clone()), "А"), Err(Refused::Gone), "{bad:?}");
    }
    assert!(sea.able_to(&Deed { price: 1, ..with(vec![own]) }).is_err() && Place::ALL.len() == 4);
}
