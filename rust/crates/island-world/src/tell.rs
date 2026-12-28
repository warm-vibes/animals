//! The world's news in words, for the banner over the picture.

use crate::animal::Cause;
use crate::lines::Kin;
use crate::lives::called;
use crate::saga::{of_title, Told};
use crate::{words, Event, Stage, World};
use island_core::{Kind, Land, Vec2};

/// The first letter a capital.
#[must_use]
pub fn capital(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}

pub(crate) const fn cause(cause: Cause) -> &'static str {
    match cause {
        Cause::Age => "старость",
        Cause::Hunger => "голод",
        Cause::Thirst => "жажда",
        Cause::Killed => "хищник",
        Cause::Fire => "пожар",
        Cause::Sickness => "мор",
        Cause::Cold => "стужа",
        Cause::Meteor => "метеорит",
        Cause::Heat => "зной",
    }
}

/// Whether an event is of one viewer's line. With hundreds of keepers there are more of these than anyone can read:
/// whoever shows the news shows some of them, and each keeper hears of their own by the key in the event.
#[must_use]
pub const fn of_a_line(event: &Event) -> bool {
    matches!(event, Event::LineBorn { .. } | Event::Obituary(_) | Event::Heir { .. } | Event::Woke { .. } | Event::LineWaits { .. })
}

/// An ending for a female or a male.
const fn by<'a>(female: bool, hers: &'a str, his: &'a str) -> &'a str {
    if female { hers } else { his }
}

/// Several who took animals under their care one after another, in one line: two by name, more by their number.
pub(crate) fn taken(first: &str, second: &str, count: u32) -> String {
    if count == 2 { format!("{first} и {second} взяли зверей под опеку") } else { format!("{first} и ещё {} взяли зверей под опеку", count.saturating_sub(1)) }
}

/// How a legend came to its end: a sentence, not a word in a form.
pub(crate) const fn end(cause: Cause, female: bool) -> &'static str {
    match cause {
        Cause::Age => "годы взяли своё",
        Cause::Hunger => by(female, "не пережила голода", "не пережил голода"),
        Cause::Thirst => by(female, "не дошла до воды", "не дошёл до воды"),
        Cause::Killed => by(female, "её взял хищник", "его взял хищник"),
        Cause::Fire => by(female, "её забрал пожар", "его забрал пожар"),
        Cause::Sickness => by(female, "её забрал мор", "его забрал мор"),
        Cause::Cold => by(female, "её забрала стужа", "его забрала стужа"),
        Cause::Meteor => by(female, "её накрыл метеорит", "его накрыл метеорит"),
        Cause::Heat => by(female, "её сморил зной", "его сморил зной"),
    }
}

/// What the saga's news say.
fn saga(told: &Told) -> (String, &'static str) {
    match told {
        Told::Mutant { kind, mark, name, mother, .. } => {
            let bore = if *kind == Kind::Grouse { "вывела" } else { "родила" };
            (format!("{mother} {bore} {}: это {name}", mark.young(*kind)[1]), "good")
        }
        Told::Breed { kind, mark, count, third: true, .. } => (format!("Новая порода: {}, их {count}, и это уже треть", mark.breed(*kind)), "evolve"),
        Told::Breed { kind, mark, count, .. } => (format!("Новая порода: {}, их уже {count}", mark.breed(*kind)), "evolve"),
        Told::Rules { kind, mark, .. } => (format!("{} берут верх: их уже треть", capital(&mark.breed(*kind))), "evolve"),
        Told::BreedGone { kind, mark, last, female } if !last.is_empty() => {
            (format!("{} больше нет. Последн{} {last}", capital(&mark.of_breed(*kind)), by(*female, "ей была", "им был")), "bad")
        }
        Told::BreedGone { kind, mark, .. } => (format!("{} больше нет", capital(&mark.of_breed(*kind))), "bad"),
        Told::Legend { was, title, deed, .. } => (format!("Легенда! {was} теперь {title}: {deed}"), "wonder"),
        Told::LegendDied { title, female, cause: why, .. } => (format!("Не стало {}: {}. Остров {} помнит", of_title(title), end(*why, *female), by(*female, "её", "его")), "wonder"),
        Told::Duel { feud: false, names: [a, b], .. } => (format!("Гон! {a} и {b} бьются за стадо"), "plain"),
        Told::Duel { feud: true, names: [a, b], .. } => (format!("Вражда стай: сошлись {a} и {b}"), "bad"),
        Told::DuelWon { feud, winner: (_, winner, she), loser: (loser, _) } => {
            let after = if *feud { "чужая стая отступает" } else { "стадо за ним" };
            (format!("{winner} {} верх, {loser} бежит: {after}", by(*she, "взяла", "взял")), "good")
        }
        Told::Split { names: [a, b], .. } => (format!("Стая раскололась: {a} и {b} теперь враги"), "bad"),
        Told::Trek { name, count, .. } => (format!("Трава кончилась, стадо снимается с места: оленей {count}, ведёт {name}"), "plain"),
        Told::Arrived { name, female, .. } => (format!("Дошли! {name} {} стадо к свежей траве", by(*female, "привела", "привёл")), "good"),
        Told::Halted { name, .. } => (format!("Стадо остановилось на полпути: {name} и все с ней пасутся здесь"), "plain"),
        Told::Orphan { name, female, mother, .. } => (format!("{} {name}: {mother} не вернулась", by(*female, "Осиротела", "Осиротел")), "bad"),
        Told::Grown { name, female, .. } => (format!("{name} {} без матери и {}", by(*female, "выросла", "вырос"), by(*female, "крепка", "крепок")), "good"),
        Told::Rescue { fawn: (_, fawn, female), fox } => (format!("Олени встали стеной: {fox} бежит, {fawn} {}", by(*female, "цела", "цел")), "good"),
        Told::Last { kind, name, .. } => (format!("{} {}: {name}", if *kind == Kind::Fox { "Осталась последняя" } else { "Остался последний" }, kind.life().one), "bad"),
        Told::Returned { kind, mark, names: [a, b], .. } => (format!("Из тумана вернулись {}: {a} и {b}", mark.breed(*kind)), "good"),
        Told::Strain { name, why, count, .. } => (format!("Новая порода: {name}, их {count}. {}", capital(why)), "evolve"),
        Told::StrainSpread { name, count, .. } => (format!("{} расселились по острову: их уже {count}", capital(name)), "evolve"),
        Told::StrainRules { name, .. } => (format!("{} берут верх: их уже половина", capital(name)), "evolve"),
        Told::StrainWon { kind, name, .. } => (format!("{} победили: теперь все {} такие", capital(name), kind.life().many), "evolve"),
        Told::StrainGone { name, last, female } if !last.is_empty() => (format!("{} больше нет. Последн{} {last}", capital(name), by(*female, "ей была", "им был")), "bad"),
        Told::StrainGone { name, .. } => (format!("{} больше нет", capital(name)), "bad"),
    }
}

/// What to say of an event and in what tone ("good", "bad", "gold", "hell", "plain", "loss" for a death that is mourned, "evolve" for a breed, "wonder" for a legend); None for the everyday.
#[must_use]
pub fn tell(event: &Event, world: &World) -> Option<(String, &'static str)> {
    Some(match event {
        Event::Cast { power, kind, by, .. } => {
            let of = kind.map_or_else(String::new, |k| format!(" — {}", k.life().many));
            (format!("{by}: {}{of}", power.words().0), if power.good() { "good" } else { "bad" })
        }
        Event::Stage(Stage::Golden) => ("Золотой век: остров цветёт".to_owned(), "gold"),
        Event::Stage(Stage::Hell) => ("Остров в аду: молнии бьют сами".to_owned(), "hell"),
        Event::Stage(Stage::Calm) => ("Остров приходит в себя".to_owned(), "plain"),
        Event::Gone(kind) => (format!("{} вымерли. Ковчег вернёт их сразу", capital(kind.life().many)), "bad"),
        Event::Back(kind) => (format!("{} снова на острове", capital(kind.life().many)), "good"),
        Event::NewLand { by: Some(by), .. } => (format!("{by} открывает новые земли"), "good"),
        Event::NewLand { by: None, .. } => ("Мир вырос: туман отступил".to_owned(), "good"),
        Event::VoteWon(power) => (format!("Голосование: {}", power.words().0), "plain"),
        Event::Gift(kind) => (format!("Болельщики дарят выводок: {}", kind.life().many), "good"),
        Event::Adopted { id, by } => {
            let animal = world.animals.iter().find(|a| a.id == *id)?;
            (format!("{by} берёт под опеку: {} {}", animal.kind.life().one, animal.name()), "plain")
        }
        Event::Obituary(grave) => {
            let keepers = if grave.keepers.is_empty() { String::new() } else { format!(" ({})", grave.keepers) };
            let of = if grave.keepers.is_empty() { format!("{} ", capital(called(grave.kind, grave.female))) } else { String::new() };
            (format!("{of}{}{keepers} {}. {}", grave.name, grave.end(), grave.fact), "loss")
        }
        Event::Heir { shown, kin, name, female, generation, .. } => {
            let kin = if *kin == Kin::Kind { String::new() } else { format!("{} ", kin.word(*female)) };
            (format!("Род продолжает {kin}{name} ({shown}), поколение {generation}"), "good")
        }
        Event::Woke { shown, name, generation, .. } => (format!("{shown} снова на острове. Род продолжает {name}, поколение {generation}"), "good"),
        Event::LineWaits { shown, kind, .. } => (format!("Род ждёт ({shown}): на острове не осталось {}. Их вернёт Ковчег", kind.life().of_many), "bad"),
        Event::LineBorn { name, shown, young, .. } => {
            let (first, more) = (young.iter().take(3).cloned().collect::<Vec<_>>().join(", "), young.len().saturating_sub(3));
            let and = if more > 0 { format!(" и ещё {more}") } else { String::new() };
            let count = match young.len() {
                1 => "малыш",
                2 => "двойня",
                3 => "тройня",
                _ => "большой выводок",
            };
            (format!("Радость в роду ({shown}): {name} и {count}: {first}{and}"), "good")
        }
        Event::Saga(told) => saga(told),
        Event::Turn(turn) => turn.words(),
        Event::Arose { what, kind, first: true, .. } => (what.first(*kind).0.to_owned(), "good"),
        Event::Arose { what, .. } => (what.again().to_owned(), "good"),
        Event::Burnt { .. } => ("Великое дерево сгорело. На острове стало пустынно".to_owned(), "bad"),
        Event::Deed { deed, by, .. } => {
            let tone = match (deed.good, deed.rarity) {
                (true, 3) => "gold",
                (false, 3) => "hell",
                (true, _) => "good",
                (false, _) => "bad",
            };
            (format!("{by}: {}", deed.name), tone)
        }
        Event::Dealt { name, reason, good } => (format!("Новая карта: {name}. {reason}"), if *good { "good" } else { "bad" }),
        Event::Bred { name, by } => (format!("{by} выводит новую карту: {name}"), "plain"),
        Event::Mutant { id, kind, gift, .. } => {
            let animal = world.animals.iter().find(|a| a.id == *id)?;
            (format!("Мутант! {} {} {}", capital(kind.life().one), world.shown_name(animal), words::of_one(*gift)), "good")
        }
        Event::Risen { kind, gift } => (format!("Новая порода: {}", words::breed(*kind, *gift)), "evolve"),
        Event::Faded { kind, gift } => (format!("{} исчезли", capital(&words::breed(*kind, *gift))), "plain"),
        Event::Bout { title, by, lives, .. } => (format!("Схватка: {title}. {by}"), if *lives { "good" } else { "bad" }),
        Event::Died { name, ward: Some(ward), cause: why, .. } => (format!("Погиб подопечный {name} ({ward}): {}", cause(*why)), "loss"),
        Event::End => (if world.title.is_empty() { "Остров погиб".to_owned() } else { world.title.clone() }, "hell"),
        Event::Died { .. } | Event::Slept { .. } | Event::Born { .. } | Event::Chase { .. } | Event::VoteOpen => return None,
    })
}

/// Where a piece of news happened, and to whom: an animal's number, or 0 for a thing of a place alone. None of what is of
/// the whole world.
#[must_use]
pub fn spot(event: &Event, world: &World) -> (Option<Vec2>, u32) {
    let stands = |id: u32| world.animals.iter().find(|a| a.id == id).map(|a| a.at);
    let of = |id: u32| (stands(id), if stands(id).is_some() { id } else { 0 });
    match event {
        Event::Cast { at, .. } | Event::Deed { at, .. } | Event::Arose { at, .. } | Event::Burnt { at, .. } => (Some(*at), 0),
        Event::NewLand { hex, .. } => (Some(Land::hex_middle(*hex)), 0),
        Event::Mutant { id, at, .. } | Event::Died { id, at, .. } | Event::Bout { hero: id, at, .. } => (Some(*at), *id),
        Event::Obituary(grave) => (Some(grave.place), grave.id),
        Event::Adopted { id, .. } | Event::Heir { to: id, .. } | Event::Woke { to: id, .. } | Event::LineBorn { parent: id, .. } => of(*id),
        Event::Turn(turn) => match turn.view() {
            // A riddle is not answered by a line that leads to it.
            Some(_) if matches!(turn, crate::fate::Turn::Spirit { .. }) => (None, 0),
            Some((Some(id), ..)) => of(id),
            Some((None, at, ..)) => (Some(at), 0),
            None => (None, 0),
        },
        Event::Saga(told) => match told {
            Told::LegendDied { at, .. } => (Some(*at), 0),
            Told::Duel { ids: [id, _], .. } | Told::DuelWon { winner: (id, ..), .. } | Told::Rescue { fawn: (id, ..), .. } => of(*id),
            Told::Mutant { id, .. } | Told::Breed { id, .. } | Told::Rules { id, .. } | Told::Legend { id, .. } | Told::Split { id, .. } | Told::Trek { id, .. } | Told::Arrived { id, .. }
            | Told::Halted { id, .. } | Told::Orphan { id, .. } | Told::Grown { id, .. } | Told::Last { id, .. } | Told::Returned { id, .. } | Told::Strain { id, .. }
            | Told::StrainSpread { id, .. } | Told::StrainRules { id, .. } | Told::StrainWon { id, .. } => of(*id),
            Told::BreedGone { .. } | Told::StrainGone { .. } => (None, 0),
        },
        _ => (None, 0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chronicle::Grave;

    /// Every piece of news of a line and of a death, with a long name in it: whole, and short enough for the banner.
    #[test]
    fn the_news_of_a_family_reads_well() {
        let world = World::new(11, 1);
        let (key, shown) = ("tg:1".to_owned(), "Константин Константинопо и ещё 5".to_owned());
        let mut events = Vec::new();
        for kind in Kind::ALL {
            for female in [true, false] {
                for cause in [Cause::Age, Cause::Hunger, Cause::Thirst, Cause::Killed, Cause::Fire, Cause::Sickness, Cause::Cold, Cause::Meteor, Cause::Heat] {
                    for keepers in ["", "Аня", &shown] {
                        for by in [None, Some("Вася".to_owned())] {
                            events.push(Event::Obituary(Grave {
                                id: 1, kind, female, name: "Лебёдушка".to_owned(), at: 0.0, place: Vec2::ZERO, cause, grown: true, hunter: Some((2, Kind::Wolf)), by,
                                mother: 0, father: 0, fact: "Осталась без матери совсем маленькой: волки, прошлой осенью".to_owned(), keepers: keepers.to_owned(),
                            }));
                        }
                    }
                }
                for kin in [Kin::Child, Kin::Sibling, Kin::Mother, Kin::Father, Kin::Clan, Kin::Kind] {
                    events.push(Event::Heir { from: 1, to: 2, key: key.clone(), shown: shown.clone(), kin, name: "Лебёдушка".to_owned(), female, generation: 121 });
                }
            }
            events.push(Event::LineWaits { key: key.clone(), shown: shown.clone(), kind });
        }
        events.push(Event::Woke { to: 2, key, shown: shown.clone(), name: "Лебёдушка".to_owned(), generation: 121 });
        for n in 1..=6 {
            events.push(Event::LineBorn { parent: 1, name: "Лебёдушка".to_owned(), shown: shown.clone(), young: vec!["Можжевельник".to_owned(); n] });
        }
        for event in &events {
            let (text, _) = tell(event, &world).expect("news");
            assert!(text.chars().count() <= 170 && !text.contains("  ") && !text.contains("()") && !text.contains(" :"), "{text}");
        }
        assert_eq!(tell(&events[0], &world).expect("news").0, "Олениха Лебёдушка умерла от старости. Осталась без матери совсем маленькой: волки, прошлой осенью");
        let ended = |female: bool, cause: Cause, by: Option<String>| crate::chronicle::ending(female, cause, (cause == Cause::Killed).then_some(Kind::Fox), by.as_ref());
        assert_eq!(ended(true, Cause::Thirst, None), "не дошла до воды");
        assert_eq!(ended(false, Cause::Killed, Some("Вася".to_owned())), "не ушёл от лис (Вася)");
        assert_eq!((taken("Аня", "Боря", 2).as_str(), taken("Аня", "Вика", 15).as_str()), ("Аня и Боря взяли зверей под опеку", "Аня и ещё 14 взяли зверей под опеку"));
    }
}
