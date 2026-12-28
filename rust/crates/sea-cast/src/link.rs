//! The words of a link into the game, one grammar for both games and for both ways in, a bot's `?start=` and a Mini
//! App's `?startapp=`: parts joined by dashes, in any order. `r_<code>`, or `r<code>`, is the friend whose link it is;
//! one of the page's own places (`p_rain`, `shop`, `friends`) is where it opens; the first of the rest is where the
//! link was met (`tv`, `web`, `bot`, `ch_12`). Anyone can make a link: one written otherwise is no link at all.

/// The longest a bot's `?start=` takes, and it takes no other letters than `plain` ones.
const LONG: usize = 64;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Link {
    pub friend: Option<String>,
    pub thing: Option<String>,
    pub from: Option<String>,
}

/// The places of the page a link may open, by the first word of each: `open` in the page's `people.js` knows them all.
pub const PLACES: [&str; 9] = ["p", "shop", "edit", "kin", "friends", "hall", "me", "land", "up"];

fn friend(part: &str) -> Option<&str> {
    let code = part.strip_prefix("r_").or_else(|| part.strip_prefix('r'))?;
    (code.len() == 10 && code.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))).then_some(code)
}

/// Whether a part names a place of the page; a power must be one there is.
fn thing(part: &str) -> bool {
    match part.split_once('_') {
        Some(("p", power)) => sea_world::power::Power::of(power).is_some(),
        Some(_) => false,
        None => part != "p" && PLACES.contains(&part),
    }
}

/// What a link says; none when it is no link of ours.
#[must_use]
pub fn read(start: &str) -> Option<Link> {
    if start.is_empty() || start.len() > LONG || !start.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-') {
        return None;
    }
    let mut link = Link::default();
    for part in start.split('-') {
        if let Some(code) = friend(part) {
            link.friend.get_or_insert_with(|| code.to_owned());
        } else if thing(part) {
            link.thing.get_or_insert_with(|| part.to_owned());
        } else if (1..=24).contains(&part.len()) && part.starts_with(|c: char| c.is_ascii_lowercase()) {
            link.from.get_or_insert_with(|| part.to_owned());
        } else {
            return None;
        }
    }
    Some(link)
}

/// The beginning of every link into the game: straight into the Mini App when the bot has one of its own, by way of
/// the bot's chat when not.
#[must_use]
pub fn door_of(username: &str, main_app: bool) -> String {
    format!("https://t.me/{username}?{}=", if main_app { "startapp" } else { "start" })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_is_read_whichever_way_round_and_a_hostile_one_is_none() {
        let of = |friend: Option<&str>, thing: Option<&str>, from: Option<&str>| Some(Link { friend: friend.map(Into::into), thing: thing.map(Into::into), from: from.map(Into::into) });
        let code = "0a1b2c3d4e";
        for whole in [format!("r{code}"), format!("r_{code}")] {
            assert_eq!(read(&whole), of(Some(code), None, None));
        }
        assert_eq!(read(&format!("p_rain-r{code}")), of(Some(code), Some("p_rain"), None));
        assert_eq!(read(&format!("r_{code}-friends")), of(Some(code), Some("friends"), None));
        assert_eq!(read("bot-kin"), of(None, Some("kin"), Some("bot")));
        assert_eq!(read("p_nothing"), of(None, None, Some("p_nothing")), "a power there is not opens nothing");
        for hostile in ["", "-", "a--b", "<script>", "p_rain&x=1", "R_0a1b2c3d4e", "../kin", "ы", &"a".repeat(65), &"a".repeat(30)] {
            assert_eq!(read(hostile), None, "{hostile}");
        }
    }

    /// Every place a link of ours can name is in the table by which the page opens it.
    #[test]
    fn the_page_knows_every_place_a_link_can_open() {
        let page = include_str!("../../../web-sea/assets/people.js");
        let table = page.split_once("const PLACES = {").and_then(|(_, rest)| rest.split_once("\n}")).map(|(table, _)| table).unwrap();
        for place in PLACES {
            assert!(table.lines().any(|line| line.trim_start().starts_with(&format!("{place}:"))), "{place}");
        }
        for thing_ in sea_world::people::THINGS {
            assert!(thing(thing_), "{thing_}: a letter's button");
        }
    }

    #[test]
    fn the_door_is_the_mini_app_when_the_bot_has_one() {
        assert_eq!((door_of("b", true).as_str(), door_of("b", false).as_str()), ("https://t.me/b?startapp=", "https://t.me/b?start="));
    }
}
