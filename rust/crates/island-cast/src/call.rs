//! What the video's viewers are called to do: a line that changes with the world and names the power that would
//! help just now with its price, and a line on taking part from the chat while a chat is read. The world's server
//! tells both at `/call`, so that a server that only makes the video shows the same.

use island_core::Kind;
use island_world::bout::Phase;
use island_world::tell::capital;
use island_world::Power;

/// So many cells burning is a fire worth calling for help with; fewer go out by themselves.
const FIRE: usize = 12;
/// Fewer of a kind than this is its last few: the same number at which its count turns red.
pub const FEW: u32 = 6;
/// A sickness is told of when this share of all has it.
const SICK: f32 = 0.2;

/// The world as the call sees it.
pub struct Sight {
    pub counts: [u32; 5],
    /// 0 calm, 1 a golden age, 2 hell.
    pub stage: u8,
    pub burning: usize,
    /// The share of the living that are sick, of 1.
    pub sick: f32,
    pub ended: bool,
    /// Harmony is low, or a fall has begun.
    pub brink: bool,
}

/// The call to act: the most pressing of what is going on. `price` is what a power costs now.
pub fn act(sight: &Sight, price: impl Fn(Power) -> u32) -> String {
    let kind = |wanted: fn(u32) -> bool| Kind::ALL.into_iter().find(|kind| wanted(sight.counts[kind.index()]));
    if sight.ended {
        return "Рождается новый остров. Будь первым".to_owned();
    }
    if sight.burning >= FIRE || sight.stage == 2 && sight.burning > 0 {
        return format!("Остров горит — потуши: {} ⭐", price(Power::Rain));
    }
    if let Some(kind) = kind(|left| left == 0) {
        return format!("{} исчезли. Верни их: {} ⭐", capital(kind.life().many), price(Power::Ark));
    }
    if let Some(kind) = kind(|left| left < FEW) {
        return format!("Последние {}. Спаси", kind.life().many);
    }
    if sight.sick >= SICK {
        return format!("На острове мор — исцели: {} ⭐", price(Power::Heal));
    }
    match sight.stage {
        2 => format!("Остров в аду — исцели: {} ⭐", price(Power::Heal)),
        1 if !sight.brink => "Золотой век. Сохрани или сожги".to_owned(),
        _ if sight.brink => format!("Остров на краю — спаси: {} ⭐", price(Power::Rain)),
        _ => "Сканируй: спаси остров".to_owned(),
    }
}

/// What to do in a bout, and how to do it from the chat: the numbers stand on the moves themselves.
pub const MOVES: &str = "Ходи в чате Twitch:  !1 !2 !3  или  !4 !5 !6";

#[must_use]
pub const fn bout(phase: Phase) -> &'static str {
    match phase {
        Phase::Omen | Phase::Round | Phase::Reveal => "Наведи камеру и выбери ход",
        Phase::Last => "Наведи камеру: каждое касание это шаг",
        Phase::Outcome => "Следующая погоня через несколько минут",
    }
}

/// How to take part from the chat: the choices of the vote that is open, with the votes each has, so that a
/// chatter sees theirs counted; between votes, how to back a kind.
#[must_use]
pub fn chat(vote: Option<&[(String, usize)]>) -> String {
    match vote {
        Some(choices) => {
            let choices: Vec<String> = choices.iter().enumerate().map(|(n, (name, votes))| format!("!{} {name} {votes}", n + 1)).collect();
            format!("Голосуй в чате Twitch:  {}", choices.join("  ·  "))
        }
        None => format!("Болей в чате Twitch:  {}", Kind::ALL.map(|kind| format!("!{}", kind.life().many)).join("  ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn calm() -> Sight {
        Sight { counts: [40, 9, 7, 30, 20], stage: 0, burning: 0, sick: 0.0, ended: false, brink: false }
    }

    #[test]
    fn the_call_names_the_most_pressing_thing_and_its_price() {
        let says = |sight: Sight| act(&sight, |power| power.stars() + 1);
        assert_eq!(says(calm()), "Сканируй: спаси остров");
        assert_eq!(says(Sight { burning: 3, ..calm() }), "Сканируй: спаси остров", "a few cells are no fire");
        assert_eq!(says(Sight { stage: 1, ..calm() }), "Золотой век. Сохрани или сожги");
        assert_eq!(says(Sight { stage: 2, ..calm() }), "Остров в аду — исцели: 51 ⭐");
        assert_eq!(says(Sight { stage: 2, burning: 1, ..calm() }), "Остров горит — потуши: 26 ⭐");
        assert_eq!(says(Sight { sick: 0.5, ..calm() }), "На острове мор — исцели: 51 ⭐");
        assert_eq!(says(Sight { counts: [40, 9, 3, 30, 20], sick: 0.5, ..calm() }), "Последние волки. Спаси");
        assert_eq!(says(Sight { counts: [40, 2, 0, 30, 20], ..calm() }), "Волки исчезли. Верни их: 151 ⭐");
        assert_eq!(says(Sight { counts: [40, 9, 0, 30, 20], burning: 40, ..calm() }), "Остров горит — потуши: 26 ⭐");
        assert_eq!(says(Sight { counts: [0; 5], burning: 40, ended: true, ..calm() }), "Рождается новый остров. Будь первым");
    }

    #[test]
    fn the_chats_line_tells_how_to_vote_and_how_the_vote_goes() {
        let choices = [("Ливень".to_owned(), 3), ("Буйная трава".to_owned(), 0)];
        assert_eq!(chat(Some(&choices)), "Голосуй в чате Twitch:  !1 Ливень 3  ·  !2 Буйная трава 0");
        assert_eq!(chat(None), "Болей в чате Twitch:  !олени  !лисы  !волки  !зайцы  !тетерева");
    }
}
