//! The world's news in words, for the banner over the picture.

use crate::animal::Cause;
use crate::saga::{of_title, Told};
use crate::{Event, Stage, World};
use island_core::Kind;

/// The first letter a capital.
#[must_use]
pub fn capital(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}

const fn cause(cause: Cause) -> &'static str {
    match cause {
        Cause::Age => "старость",
        Cause::Hunger => "голод",
        Cause::Thirst => "жажда",
        Cause::Killed => "хищник",
        Cause::Fire => "пожар",
        Cause::Sickness => "мор",
        Cause::Cold => "стужа",
        Cause::Meteor => "метеорит",
    }
}

/// An ending for a female or a male.
const fn by<'a>(female: bool, hers: &'a str, his: &'a str) -> &'a str {
    if female { hers } else { his }
}

/// How a legend came to its end: a sentence, not a word in a form.
const fn end(cause: Cause, female: bool) -> &'static str {
    match cause {
        Cause::Age => "годы взяли своё",
        Cause::Hunger => by(female, "не пережила голода", "не пережил голода"),
        Cause::Thirst => by(female, "не дошла до воды", "не дошёл до воды"),
        Cause::Killed => by(female, "её взял хищник", "его взял хищник"),
        Cause::Fire => by(female, "её забрал пожар", "его забрал пожар"),
        Cause::Sickness => by(female, "её забрал мор", "его забрал мор"),
        Cause::Cold => by(female, "её забрала стужа", "его забрала стужа"),
        Cause::Meteor => by(female, "её накрыл метеорит", "его накрыл метеорит"),
    }
}

/// What the saga's news say.
fn saga(told: &Told) -> (String, &'static str) {
    match told {
        Told::Mutant { kind, mark, name, mother, .. } => {
            let bore = if *kind == Kind::Grouse { "вывела" } else { "родила" };
            (format!("{mother} {bore} {}: это {name}", mark.young(*kind)[1]), "good")
        }
        Told::Breed { kind, mark, count, third: true, .. } => (format!("Новая порода: {}, их {count}, и это уже треть", mark.breed(*kind)), "gold"),
        Told::Breed { kind, mark, count, .. } => (format!("Новая порода: {}, их уже {count}", mark.breed(*kind)), "gold"),
        Told::Rules { kind, mark, .. } => (format!("{} берут верх: их уже треть", capital(&mark.breed(*kind))), "gold"),
        Told::BreedGone { kind, mark, last, female } if !last.is_empty() => {
            (format!("{} больше нет. Последн{} {last}", capital(&mark.of_breed(*kind)), by(*female, "ей была", "им был")), "bad")
        }
        Told::BreedGone { kind, mark, .. } => (format!("{} больше нет", capital(&mark.of_breed(*kind))), "bad"),
        Told::Legend { was, title, deed, .. } => (format!("Легенда! {was} теперь {title}: {deed}"), "gold"),
        Told::LegendDied { title, female, cause: why, .. } => (format!("Не стало {}: {}. Остров {} помнит", of_title(title), end(*why, *female), by(*female, "её", "его")), "gold"),
        Told::Duel { feud: false, names: [a, b], .. } => (format!("Гон! {a} и {b} бьются за стадо"), "plain"),
        Told::Duel { feud: true, names: [a, b], .. } => (format!("Вражда стай: сошлись {a} и {b}"), "bad"),
        Told::DuelWon { feud, winner: (_, winner, she), loser: (loser, _) } => {
            let after = if *feud { "чужая стая отступает" } else { "стадо за ним" };
            (format!("{winner} {} верх, {loser} бежит: {after}", by(*she, "взяла", "взял")), "good")
        }
        Told::Split { names: [a, b], .. } => (format!("Стая раскололась: {a} и {b} теперь враги"), "bad"),
        Told::Trek { name, count, .. } => (format!("Пастбища голы. Великий переход: оленей {count}, ведёт {name}"), "plain"),
        Told::Arrived { name, female, .. } => (format!("Дошли! {name} {} стадо к свежей траве", by(*female, "привела", "привёл")), "good"),
        Told::Halted { name, .. } => (format!("Стадо остановилось на полпути: {name} и все с ней пасутся здесь"), "plain"),
        Told::Orphan { name, female, mother, .. } => (format!("{} {name}: {mother} не вернулась", by(*female, "Осиротела", "Осиротел")), "bad"),
        Told::Grown { name, female, .. } => (format!("{name} {} без матери и {}", by(*female, "выросла", "вырос"), by(*female, "крепка", "крепок")), "good"),
        Told::Rescue { fawn: (_, fawn, female), fox } => (format!("Олени встали стеной: {fox} бежит, {fawn} {}", by(*female, "цела", "цел")), "good"),
        Told::Last { kind, name, .. } => (format!("{} {}: {name}", if *kind == Kind::Fox { "Осталась последняя" } else { "Остался последний" }, kind.life().one), "bad"),
        Told::Returned { kind, mark, names: [a, b], .. } => (format!("Из тумана вернулись {}: {a} и {b}", mark.breed(*kind)), "good"),
    }
}

/// What to say of an event and in what tone ("good", "bad", "gold", "hell", "plain"); None for the everyday.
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
        Event::Died { name, ward: Some(ward), cause: why, .. } => (format!("Погиб подопечный {name} ({ward}): {}", cause(*why)), "bad"),
        Event::Saga(told) => saga(told),
        Event::End => ("Остров погиб. Рождается новый мир".to_owned(), "hell"),
        Event::Died { ward: None, .. } | Event::Born { .. } | Event::Chase { .. } | Event::VoteOpen => return None,
    })
}
