//! What each power costs. The game has a price of its own for each (`Power::stars`); the admins may set another
//! from the page, at once and with no new server, and take it back. Theirs are kept in the book under `prices`.
//! An invoice's price is written into its order as it is made: a change touches only invoices made after it.

use island_world::Power;
use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// The least and the most a power may cost, in Telegram Stars: Telegram makes no invoice for more, and a price of
/// a star or two is a slip of the finger more often than a gift.
pub const LEAST: u32 = 5;
pub const MOST: u32 = 10_000;

/// The admins' own prices, by a power's id. A power not here costs what the game says.
pub type Prices = BTreeMap<String, u32>;

#[must_use]
pub fn price(prices: &Prices, power: Power) -> u32 {
    prices.get(power.id()).copied().unwrap_or_else(|| power.stars())
}

/// The prices as the book keeps them. What makes no sense in them, or is for a power there is not, is passed by.
#[must_use]
pub fn read(saved: &str) -> Prices {
    let kept: Prices = serde_json::from_str(saved).unwrap_or_default();
    kept.into_iter().filter(|(id, stars)| Power::of(id).is_some() && (LEAST..=MOST).contains(stars)).collect()
}

/// The prices with `set` laid over them: a power's id and its new price, or null for the game's own again. All of
/// it or nothing: an error, in words for the admin, names what cannot be taken.
pub fn changed(prices: &Prices, set: &Map<String, Value>) -> Result<Prices, String> {
    let mut new = prices.clone();
    for (id, stars) in set {
        let power = Power::of(id).ok_or_else(|| format!("Такой силы нет: {id}"))?;
        if stars.is_null() {
            new.remove(id);
            continue;
        }
        let stars = stars.as_u64().and_then(|stars| u32::try_from(stars).ok()).filter(|stars| (LEAST..=MOST).contains(stars));
        let stars = stars.ok_or_else(|| format!("{}: цена от {LEAST} до {MOST} звёзд, целым числом", power.words().0))?;
        // A price that is the game's own is not kept as another: it then goes with the game's if that changes.
        if stars == power.stars() {
            new.remove(id);
        } else {
            new.insert(id.clone(), stars);
        }
    }
    Ok(new)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn set(prices: &Prices, body: &Value) -> Result<Prices, String> {
        changed(prices, body.as_object().expect("a table"))
    }

    #[test]
    fn a_price_set_stands_in_for_the_games_own_until_it_is_taken_back() {
        let none = Prices::new();
        assert_eq!(price(&none, Power::Rain), Power::Rain.stars());
        let raised = set(&none, &json!({"rain": 30, "meteor": 500})).expect("two prices");
        assert_eq!((price(&raised, Power::Rain), price(&raised, Power::Meteor), price(&raised, Power::Bloom)), (30, 500, Power::Bloom.stars()));
        // Kept in the book and read again they are the same.
        assert_eq!(read(&serde_json::to_string(&raised).expect("json")), raised);
        let back = set(&raised, &json!({"rain": null})).expect("the game's own");
        assert_eq!((price(&back, Power::Rain), price(&back, Power::Meteor)), (Power::Rain.stars(), 500));
        assert!(set(&back, &json!({"meteor": Power::Meteor.stars()})).expect("the game's own by its number").is_empty());
    }

    #[test]
    fn a_price_that_cannot_be_is_refused_with_all_that_came_with_it() {
        let none = Prices::new();
        for bad in [json!({"rain": 30, "aurora": 30}), json!({"rain": 0}), json!({"rain": LEAST - 1}), json!({"rain": MOST + 1}), json!({"rain": -30}), json!({"rain": 30.5}), json!({"rain": "30"}), json!({"rain": 1_u64 << 40})] {
            assert!(set(&none, &bad).is_err(), "{bad}");
        }
        assert!(set(&none, &json!({"rain": LEAST, "fire": MOST})).is_ok());
        assert_eq!(read(r#"{"rain": 30, "aurora": 40, "fire": 0, "heal": 60}"#), Prices::from([("heal".to_owned(), 60), ("rain".to_owned(), 30)]));
        for spoiled in ["", "[]", "{", r#"{"rain": "x"}"#] {
            assert!(read(spoiled).is_empty(), "{spoiled}");
        }
    }
}
