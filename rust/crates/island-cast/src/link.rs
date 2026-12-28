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
pub const PLACES: [&str; 14] = ["p", "c", "a", "e", "o", "b", "shop", "friends", "hall", "me", "bout", "vote", "land", "board"];

fn friend(part: &str) -> Option<&str> {
    let code = part.strip_prefix("r_").or_else(|| part.strip_prefix('r'))?;
    (code.len() == 10 && code.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))).then_some(code)
}

/// Whether a part names a place of the page: a power there is, with a kind or without; a kind; a world and an animal
/// or a line of its news; an offer or an auction by its number; or a place that needs no more than its name.
fn thing(part: &str) -> bool {
    let numbers = |rest: &str, many: std::ops::RangeInclusive<usize>| many.contains(&rest.split('_').count()) && rest.split('_').all(|n| !n.is_empty() && n.len() < 12 && n.bytes().all(|b| b.is_ascii_digit()));
    match part.split_once('_') {
        Some(("p", rest)) => {
            let (power, kind) = rest.split_once('_').map_or((rest, None), |(power, kind)| (power, Some(kind)));
            island_world::Power::of(power).is_some() && kind.is_none_or(|kind| numbers(kind, 1..=1))
        }
        Some(("a" | "e", rest)) => numbers(rest, 2..=2),
        Some(("c" | "o" | "b", rest)) => numbers(rest, 1..=1),
        Some(_) => false,
        None => part.len() > 1 && PLACES.contains(&part),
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

/// Where a link was met, as the funnel counts it: a friend, or the place, or nothing.
#[must_use]
pub fn source(start: &str) -> Option<String> {
    let link = read(start)?;
    link.friend.map(|code| format!("r_{code}")).or(link.from)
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
        assert_eq!(read("tv-bout"), of(None, Some("bout"), Some("tv")));
        assert_eq!(read("p_nothing"), of(None, None, Some("p_nothing")), "a power there is not opens nothing");
        for hostile in ["", "-", "a--b", "<script>", "p_rain&x=1", "R_0a1b2c3d4e", "../kin", "ы", "a_1_<b>", &"a".repeat(65), &"a".repeat(30)] {
            assert_eq!(read(hostile), None, "{hostile}");
        }
    }

    /// Every place a link of ours can name is in the table by which the page opens it.
    #[test]
    fn the_page_knows_every_place_a_link_can_open() {
        let page = include_str!("../../../web/assets/door.js");
        let table = page.split_once("const PLACES = {").and_then(|(_, rest)| rest.split_once("\n}")).map(|(table, _)| table).unwrap();
        for place in PLACES {
            assert!(table.lines().any(|line| line.trim_start().starts_with(&format!("{place}:"))), "{place}");
        }
        for made in ["p_rain", "p_litter_2", "a_1_345", "bout", "shop", "land", "friends", "c_3", "e_1_7"] {
            assert!(thing(made) && read(&format!("tv-{made}")).unwrap().thing.as_deref() == Some(made), "{made}: the video's code and a letter's button");
        }
        // Every power there is has a card a link opens.
        assert!(island_world::Power::ALL.iter().all(|power| thing(&format!("p_{}", power.id()))));
    }
}
