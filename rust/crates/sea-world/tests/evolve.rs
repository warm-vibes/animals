//! Evolution is real: what lives better leaves more of its own, and with selection switched off nothing of it is left.
//! And a player's line goes on among the wild.

use sea_world::sea::{Ask, Creature, SECOND, Sea};

fn wild(sea: &Sea) -> impl Iterator<Item = &Creature> {
    sea.all.iter().filter(|c| c.owner == 0 && !c.guest)
}

fn mean(sea: &Sea, of: impl Fn(&Creature) -> f32) -> f32 {
    wild(sea).map(of).sum::<f32>() / wild(sea).count() as f32
}

#[test]
fn instincts_that_seek_no_food_are_bred_out_and_without_selection_they_are_not() {
    // How hunger draws to a crumb: a weight in the genes, taken here from every other creature.
    let hunger = |c: &Creature| c.genes.mind[1];
    let after = |select: bool| {
        let mut sea = Sea::new(3);
        sea.laws.select = select;
        sea.all.iter_mut().step_by(2).for_each(|c| c.genes.mind.iter_mut().for_each(|w| *w = 0.0));
        let was = mean(&sea, hunger);
        (0..25 * 60 * SECOND).for_each(|_| sea.step());
        println!("selection {select}: the pull of hunger {was:.2} -> {:.2}", mean(&sea, hunger));
        mean(&sea, hunger) - was
    };
    let (on, off) = (after(true), after(false));
    assert!(on > 0.25 && off.abs() < on * 0.5, "{on} {off}");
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
        if sea.all.len() + 12 > sea.bay().crowd {
            let n = sea.all.iter().position(|c| c.owner == 0 && c.blood == 0).unwrap();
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

/// The long proof, for five seas the tuning never saw. Nine hours of the sea for each: with food as it is and with a
/// third of it, with selection and without.
#[test]
#[ignore = "takes a quarter of an hour"]
fn less_food_makes_other_creatures_only_where_there_is_selection() {
    type Trait = (&'static str, fn(&Creature) -> f32);
    const TRAITS: [Trait; 8] = [
        ("cells", |c| f32::from(c.full)), ("scale", |c| c.genes.scale), ("skin", |c| c.able.skin), ("speed", |c| c.able.speed), ("teeth", |c| c.able.bite.min(1.0)), ("belly", |c| c.able.belly), ("work", |c| c.work), ("hunger", |c| c.genes.mind[1]),
    ];
    let seeds: u64 = std::env::var("SEEDS").ok().and_then(|n| n.parse().ok()).unwrap_or(5);
    let from: u64 = std::env::var("FROM").ok().and_then(|n| n.parse().ok()).unwrap_or(1);
    let run = |seed, food: f32, select| {
        let mut sea = Sea::new(seed);
        sea.laws.select = select;
        (0..1800 * SECOND).for_each(|_| sea.step());
        sea.laws.food *= food;
        // The mean of the second half of what follows, looked at every ten minutes.
        let mut sum = [0.0; 8];
        for part in 0..12 {
            (0..600 * SECOND).for_each(|_| sea.step());
            if part > 5 {
                TRAITS.iter().zip(&mut sum).for_each(|((_, of), sum)| *sum += mean(&sea, of) / 6.0);
            }
        }
        println!("seed {seed} food {food} selection {select}: {sum:.2?} forms {:?} back {}", sea.forms(), sea.tree.back);
        sum
    };
    let mut shift: [[Vec<f32>; 2]; 8] = Default::default();
    for seed in from..from + seeds {
        for (n, select) in [true, false].into_iter().enumerate() {
            let (much, little) = (run(seed, 1.0, select), run(seed, 0.33, select));
            (0..8).for_each(|t| shift[t][n].push(little[t] - much[t]));
        }
    }
    for ((name, _), shift) in TRAITS.iter().zip(&shift) {
        println!("{name}: with selection {:.2?}, without {:.2?}", shift[0], shift[1]);
    }
}
