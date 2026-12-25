//! The world's news in words, for the banner over the picture.

use crate::animal::Cause;
use crate::{words, Event, Stage, World};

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
            (format!("Мутант! {} {} {}", capital(kind.life().one), animal.name(), words::of_one(*gift)), "gold")
        }
        Event::Risen { kind, gift } => (format!("Новая порода: {}", words::breed(*kind, *gift)), "gold"),
        Event::Faded { kind, gift } => (format!("{} исчезли", capital(&words::breed(*kind, *gift))), "plain"),
        Event::Died { name, ward: Some(ward), cause: why, .. } => (format!("Погиб подопечный {name} ({ward}): {}", cause(*why)), "bad"),
        Event::End => ("Остров погиб. Рождается новый мир".to_owned(), "hell"),
        Event::Died { ward: None, .. } | Event::Born { .. } | Event::Chase { .. } | Event::VoteOpen => return None,
    })
}
