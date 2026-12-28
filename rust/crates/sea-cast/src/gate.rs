//! Who is asking. In the Mini App it is whoever Telegram has signed for; those among them named in `ADMIN_IDS` may
//! send what they like as a gift. A preview has a door of its own, its key: with it a person is one of nine
//! developers, each a viewer of their own, and all they send is a gift. With neither a bot nor a key the room can only
//! be watched.

use crate::tg::Bot;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::Mutex;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Person {
    /// Below nought: Telegram gives no such number to anyone.
    pub id: i64,
    pub name: String,
    /// One of a preview's developers: pays for nothing, and may set the pool's clock.
    pub dev: bool,
    /// May send things as gifts.
    pub admin: bool,
    /// What Telegram says besides: the @name, the link the page was opened by, and whether the bot may write.
    pub username: Option<String>,
    pub start: Option<String>,
    pub writes: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// Nobody this server knows.
    Stranger,
    /// The same thing twice in one second.
    Hurry,
}

#[derive(Default)]
pub struct Gate {
    key: String,
    bot: Option<Bot>,
    admins: Vec<i64>,
    last: Mutex<HashMap<(i64, String), u64>>,
}

impl Gate {
    #[must_use]
    pub fn new(key: String) -> Self {
        Self { key, ..Self::default() }
    }

    /// The same gate, open also to whoever this bot's Telegram vouches for.
    #[must_use]
    pub fn with(self, bot: Bot, admins: Vec<i64>) -> Self {
        Self { bot: Some(bot), admins, ..self }
    }

    /// Whether this is a preview: somewhere to try things, where nothing is paid.
    #[must_use]
    pub fn preview(&self) -> bool {
        !self.key.is_empty()
    }

    /// `dev:<key>` or `dev:<key>:<1 to 9>`.
    pub fn known(&self, init: &str, now: u64) -> Option<Person> {
        let Some(given) = init.strip_prefix("dev:") else {
            let person = self.bot.as_ref()?.person(init, now)?;
            return Some(Person { id: person.id, name: person.name, dev: false, admin: self.admins.contains(&person.id), username: person.username, start: person.start, writes: person.writes });
        };
        let (key, number) = given.split_once(':').unwrap_or((given, "1"));
        let number = number.parse::<i64>().ok().filter(|n| (1..=9).contains(n))?;
        // Compared by their hashes, so that the time it takes tells nothing of how much of the key was right.
        let opens = self.preview() && Sha256::digest(key) == Sha256::digest(&self.key);
        opens.then(|| Person { id: -number, name: format!("Разработчик {number}"), dev: true, admin: true, ..Person::default() })
    }

    /// Who asks for `what`, once a second for each thing.
    ///
    /// # Errors
    /// For whoever is not known, and for whoever asks again too soon.
    pub fn person(&self, init: &str, what: &str, now: u64) -> Result<Person, Refusal> {
        let person = self.known(init, now).ok_or(Refusal::Stranger)?;
        let mut last = self.last.lock().map_err(|_| Refusal::Hurry)?;
        if last.len() > 50_000 {
            last.retain(|_, at| *at == now);
        }
        if last.insert((person.id, what.to_owned()), now) == Some(now) {
            return Err(Refusal::Hurry);
        }
        Ok(person)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_key_lets_in_nine_people_and_no_others() {
        let gate = Gate::new("k".into());
        assert_eq!(gate.person("dev:k:3", "me", 1), Ok(Person { id: -3, name: "Разработчик 3".into(), dev: true, admin: true, ..Person::default() }));
        assert_eq!(gate.person("dev:k", "me", 1).map(|p| p.id), Ok(-1));
        for wrong in ["dev:k:0", "dev:k:10", "dev:k:-1", "dev:other:1", "dev:", "dev::1", "", "query_id=1"] {
            assert_eq!(gate.person(wrong, "me", 2), Err(Refusal::Stranger), "{wrong}");
        }
        let shut = Gate::new(String::new());
        assert!(!shut.preview());
        assert_eq!((shut.person("dev:", "me", 1), shut.person("dev::1", "me", 1)), (Err(Refusal::Stranger), Err(Refusal::Stranger)));
    }

    #[test]
    fn telegram_vouches_for_viewers_and_only_the_named_are_admins() {
        let gate = Gate::new(String::new()).with(Bot::new("123:abc".into()), vec![42]);
        let opened = |id: i64| crate::tg::tests::signed("123:abc", 10, 1_800_000_000, &format!(r#"{{"id":{id},"first_name":"Аня"}}"#));
        let person = |id| Person { id, name: "Аня".into(), dev: false, admin: id == 42, ..Person::default() };
        assert_eq!(gate.person(&opened(42), "me", 1_800_000_000), Ok(person(42)));
        assert_eq!(gate.person(&opened(43), "me", 1_800_000_000), Ok(person(43)));
        assert_eq!(gate.person(&opened(43).replace("43", "42"), "x", 1_800_000_000), Err(Refusal::Stranger));
        assert!(!gate.preview() && gate.person("dev:", "me", 1).is_err());
    }

    #[test]
    fn each_thing_is_asked_for_once_a_second() {
        let gate = Gate::new("k".into());
        assert!(gate.person("dev:k:1", "cast", 5).is_ok() && gate.person("dev:k:1", "me", 5).is_ok());
        assert_eq!(gate.person("dev:k:1", "cast", 5), Err(Refusal::Hurry));
        assert!(gate.person("dev:k:2", "cast", 5).is_ok() && gate.person("dev:k:1", "cast", 6).is_ok());
    }
}
