//! Evolution is real: what lives better leaves more of its own, and with selection switched off nothing of it is left.
//! And a player's line goes on among the wild.

use sea_world::sea::{Ask, Creature, SECOND, Sea};

fn wild(sea: &Sea) -> impl Iterator<Item = &Creature> {
    sea.all.iter().filter(|c| c.owner == 0 && !c.guest)
}

#[test]
fn a_players_line_goes_on_among_the_wild_and_is_known_by_name() {
    let mut sea = Sea::new(5);
    sea.ask(Ask::Enter { who: 7, name: "Вася".into(), guest: false });
    let id = sea.players[&7].creature;
    sea.all.iter_mut().find(|c| c.id == id).unwrap().raised(6);
    sea.players.get_mut(&7).unwrap().rung = 5;
    sea.ask(Ask::Leave { who: 7 });
    for _ in 0..240 * SECOND {
        if let Some(c) = sea.all.iter_mut().find(|c| c.id == id) {
            (c.food, c.hp) = (c.need() * 2.0, c.able.life);
        }
        if sea.all.len() + 12 > sea.bay().crowd
            && let Some(n) = sea.all.iter().position(|c| c.owner == 0 && c.blood == 0)
        {
            sea.all.swap_remove(n);
        }
        sea.step();
    }
    let strays: Vec<&Creature> = sea.all.iter().filter(|c| c.owner == 0 && c.blood == 7).collect();
    assert!(!strays.is_empty() && strays.iter().all(|c| c.species > 0 && c.name.is_empty()));
    let tree = sea.tree();
    assert!(tree["blood"][0][0].as_str().unwrap().contains("Вася"), "{tree}");
    // Hidden, they are hidden here too.
    sea.face(7, "Аноним", 0);
    assert!(!sea.tree().to_string().contains("Вася"));
    // And what the page is sent of the tree is small, however long the names are.
    let long = "Ж".repeat(60);
    sea.face(7, &long, 0);
    assert!(sea.tree().to_string().len() <= 1500);
}

#[test]
fn an_empty_water_fills_from_its_own_memory() {
    let mut sea = Sea::new(6);
    sea.laws.doom = false;
    (0..30 * SECOND).for_each(|_| sea.step());
    let mut n = 0;
    sea.all.retain(|c| { n += 1; c.able.bite <= 0.0 && n % 9 == 0 });
    let left = sea.all.len();
    (0..20 * SECOND).for_each(|_| sea.step());
    assert!(sea.tree.back >= 10 && sea.all.len() > left + 9);
    let back = sea.tree.back;
    assert!(sea.tree.species.len() <= 28);
    (0..180 * SECOND).for_each(|_| sea.step());
    assert!(sea.tree.back < back + 30, "nobody more comes from outside once there is life enough: {}", sea.tree.back);
}

#[test]
fn the_bottom_draws_life_to_where_it_is_rich_and_does_not_stand_still() {
    let mut sea = Sea::new(4);
    let (mut rich, mut poor, mut pictures) = ((0.0, 0.0), (0.0, 0.0), std::collections::HashSet::new());
    let mut grown = Vec::new();
    for step in 0..40 * 60 * SECOND {
        sea.step();
        if step.is_multiple_of(60 * SECOND) {
            pictures.insert(sea.silt.picture());
            grown.push(sea.silt.grown.iter().sum::<f32>());
        }
        if step > 600 * SECOND && step.is_multiple_of(10 * SECOND) {
            // Of the squares of the bay: how many creatures over a rich one, and over a poor.
            for n in 0..sea_world::silt::SIDE.pow(2) {
                let one = |n: usize| (n as f32 - 15.5) * 10.0;
                if one(n % 32).hypot(one(n / 32)) < sea.bay().wide - 6.0 {
                    let to = if sea.silt.mud[n] + sea.silt.grown[n] > 0.6 { &mut rich } else { &mut poor };
                    to.0 += 1.0;
                }
            }
            for c in wild(&sea).filter(|c| c.go.at.y < 9.0) {
                let to = if sea.silt.under(c.go.at) > 0.6 { &mut rich } else { &mut poor };
                to.1 += 1.0;
            }
        }
    }
    let (rich, poor) = (rich.1 / f32::max(rich.0, 1.0), poor.1 / f32::max(poor.0, 1.0));
    println!("near the bottom, creatures a square: {rich:.3} where it is rich, {poor:.3} where not; {} pictures of 40; anemones {grown:.0?}", pictures.len());
    assert!(rich > poor * 1.3 && pictures.len() > 25 && pictures.iter().all(|p| p.len() == 1024));
    assert!(grown.iter().copied().fold(0.0, f32::max) > 3.0, "something grows");
}

/// A sea all of whose creatures are of one mind and body but for one organ, before a disaster and after it.
#[test]
fn a_disaster_is_told_of_before_and_a_body_decides_who_lives_through_it() {
    use sea_world::doom::Doom;
    let lived = |doom: Option<Doom>, marked: &dyn Fn(&mut Creature)| {
        let mut sea = Sea::new(9);
        sea.laws.doom = false;
        (0..60 * SECOND).for_each(|_| sea.step());
        sea.all.iter_mut().enumerate().for_each(|(n, c)| {
            c.dies = u32::MAX;
            if n % 2 == 0 {
                c.genes.other = 222;
                marked(c);
            }
        });
        let born: std::collections::HashMap<u16, bool> = sea.all.iter().map(|c| (c.id, c.genes.other == 222)).collect();
        if let Some(doom) = doom {
            sea.doom(doom);
            assert!(sea.wonder.1.contains("через полторы минуты") && sea.fate()["now"]["on"] == false && sea.deck.dispute.is_some());
        }
        (0..152 * SECOND).for_each(|_| sea.step());
        assert!(sea.fate.coming.is_none());
        let left = |mark: bool| sea.all.iter().filter(|c| born.get(&c.id) == Some(&mark)).count() as f32 / born.values().filter(|m| **m == mark).count() as f32;
        (left(true), left(false))
    };
    let (calm, _) = lived(None, &|_| {});
    let breath = lived(Some(Doom::Sour), &|c| c.genes.ways[2] = 0.75);
    let green = lived(Some(Doom::Ice), &|c| c.genes.ways[1] = 1.0);
    println!("left of all without a disaster {calm:.2}; of the souring, breathers {:.2} and others {:.2}; of the ice, green {:.2} and others {:.2}", breath.0, breath.1, green.0, green.1);
    assert!(breath.0 > breath.1 * 1.5 && green.0 * 1.3 < green.1 && breath.1 < calm * 0.6);
}

#[test]
fn a_disaster_made_far_worse_kills_the_water_and_it_begins_anew_and_a_young_player_is_not_touched() {
    use sea_world::doom::Doom;
    let mut sea = Sea::new(12);
    sea.laws.doom = false;
    (0..60 * SECOND).for_each(|_| sea.step());
    sea.ask(Ask::Enter { who: 7, name: "Вася".into(), guest: false });
    let before = sea.all.len();
    sea.doom(Doom::Sour);
    sea.fate.coming.as_mut().unwrap().hard = 2.2;
    let (mut least, mut sad, mut mine) = (before, String::new(), sea.players[&7].creature);
    for _ in 0..152 * SECOND {
        if sea.struck() {
            let c = sea.find(mine).expect("whoever has just begun does not die of a disaster");
            assert!(c.cells.is_empty() || c.hp > 0.0);
        } else {
            mine = sea.players[&7].creature;
        }
        sea.step();
        least = least.min(sea.all.len());
        if sea.wonder.1.starts_with("Вода умерла") {
            sad.clone_from(&sea.wonder.1);
        }
    }
    println!("{before} -> {least}: {sad}");
    assert!(least * 12 < sea.bay().crowd && sea.fate.deaths == 1);
    assert!(sad.contains("Прощайте") && sad.contains("Скоро проснутся те, кто спал в иле") && sea.fate()["still"].as_u64().unwrap() > 0);
    // It lies still, and then life comes back out of the memory of what lived here.
    let back = sea.tree.back;
    (0..20 * SECOND).for_each(|_| sea.step());
    assert!(sea.tree.back == back, "nobody comes while it is still");
    (0..600 * SECOND).for_each(|_| sea.step());
    println!("ten minutes later {} creatures, {} from memory", sea.all.len(), sea.tree.back - back);
    assert!(sea.tree.back > back + 8 && sea.all.len() * 2 > sea.bay().crowd);
}
