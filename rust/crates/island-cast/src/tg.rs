//! Telegram: the bot's calls, and who a Mini App's page says it is.

use hmac::{Hmac, Mac};
use icu_normalizer::ComposingNormalizerBorrowed;
use icu_properties::props::{GeneralCategory, GeneralCategoryGroup};
use icu_properties::CodePointMapData;
use serde_json::{json, Value};
use sha2::Sha256;
use std::time::Duration;

#[derive(Clone)]
pub struct Bot {
    /// Where Telegram is. Never read from outside: whoever is there is given the token and says what was paid.
    api: String,
    token: String,
    http: reqwest::Client,
}

/// A viewer as Telegram vouches for them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    pub id: i64,
    /// As everyone will see it, on every page and in the video: made plain by `plain`.
    pub name: String,
    /// The link they came by just now, as they opened it: the Mini App's `start_param`.
    pub start: Option<String>,
    /// Their @name, when they have one.
    pub username: Option<String>,
    /// They let the bot write to them. False is only "not known": Telegram says it when it is so.
    pub writes: bool,
}

/// The longest link into the island, in letters: a bot's `?start=` takes no more, nor other letters than these.
const START: usize = 64;

/// Where a link into the island was met: "tv" for the video's code, "web" for the plain page, "ch_<post>" for a
/// post in the channel, "r_<code>" for a friend, or any other short word an ad was marked with. A link is that,
/// or that, a dash, and what its follower was about to do ("web-p_rain"), which is the page's to read. None when
/// it is written otherwise: anyone can make a link, and what is kept of one goes before the admins.
#[must_use]
pub fn came_by(start: &str) -> Option<&str> {
    let plain = |text: &str| text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    if start.len() > START || !plain(start) {
        return None;
    }
    let from = start.split_once('-').map_or(start, |(from, _)| from);
    let (word, rest) = from.split_once('_').map_or((from, None), |(word, rest)| (word, Some(rest)));
    let good = match (word, rest) {
        ("r", rest) => rest.is_some_and(|code| code.len() == 10 && code.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))),
        ("ch", rest) => rest.is_some_and(|post| !post.is_empty()),
        (word, _) => (1..=24).contains(&from.len()) && word.starts_with(|c: char| c.is_ascii_lowercase()),
    };
    good.then_some(from)
}

/// The @name in what Telegram tells of somebody.
#[must_use]
pub fn username_of(user: &Value) -> Option<String> {
    user["username"].as_str().and_then(crate::clan::username)
}

/// A viewer's name out of what Telegram tells of them: the one they gave themselves; if nothing of it can be
/// shown, the one Telegram knows them by.
#[must_use]
pub fn name_of(user: &Value) -> String {
    ["first_name", "username"].iter().find_map(|field| plain(user[*field].as_str()?)).unwrap_or_else(|| "Зритель".to_owned())
}

/// The longest name shown, in letters.
const NAME: usize = 32;
/// The most accents one letter of a name carries. A real name has fewer on any letter, in any script; a name made
/// to run over the lines above and below it has dozens.
const MARKS: u8 = 3;

/// Whether a character is a blank that passes for a letter or a sign: by its kind it is one, and it shows nothing.
const fn blank(c: char) -> bool {
    matches!(c, '\u{115f}' | '\u{1160}' | '\u{2800}' | '\u{3164}' | '\u{ffa0}' | '\u{fffc}')
}

/// A name fit to be shown to everyone, or none when nothing of it can be. It goes to every page and is drawn on
/// the video for as long as a ward lives, so what could spoil the lines around it goes: marks that turn the text
/// round, joiners and other characters that show nothing, blanks that are not spaces, accents heaped on one
/// letter. Letters of every script stay, as do signs and emoji: it is the viewer's own name, a page draws all of
/// it, and the video leaves out what its font has no shape for. A letter and its accent written apart are made
/// the one letter first, so that «й» is «й» however it was typed. What is left is cut at `NAME` letters, and is
/// a name only if it has a letter or a digit.
#[must_use]
pub fn plain(name: &str) -> Option<String> {
    let kinds = CodePointMapData::<GeneralCategory>::new();
    let mut kept = String::new();
    // How many more accents the character last kept may carry: none before the first, none after a space.
    let mut room = 0;
    for c in ComposingNormalizerBorrowed::new_nfc().normalize(name).chars() {
        let kind = kinds.get(c);
        if c.is_whitespace() {
            kept.push(' ');
            room = 0;
        } else if GeneralCategoryGroup::Mark.contains(kind) {
            if room > 0 {
                kept.push(c);
                room -= 1;
            }
        } else if !GeneralCategoryGroup::Other.contains(kind) && !blank(c) {
            kept.push(c);
            room = MARKS;
        }
    }
    let cut: String = kept.split(' ').filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ").chars().take(NAME).collect();
    let cut = cut.trim_end();
    cut.chars().any(char::is_alphanumeric).then(|| cut.to_owned())
}

impl Bot {
    #[must_use]
    pub fn new(token: String) -> Self {
        Self { api: "https://api.telegram.org".to_owned(), token, http: reqwest::Client::new() }
    }

    /// A bot whose Telegram is a test's own.
    #[cfg(test)]
    #[must_use]
    pub fn of_a_test(api: String) -> Self {
        Self { api, ..Self::new("123:abc".to_owned()) }
    }

    #[must_use]
    pub const fn off(&self) -> bool {
        self.token.is_empty()
    }

    /// One call of the Bot API: its result, or Telegram's words for why not. Never the address, which has the
    /// token in it.
    pub async fn call(&self, method: &str, body: Value, wait: u64) -> Result<Value, String> {
        self.answer(self.ask(method).json(&body), wait).await
    }

    /// A call with a file in it: a picture, under the name `photo`. The body's other fields go beside it.
    pub async fn upload(&self, method: &str, body: &Value, picture: Vec<u8>, wait: u64) -> Result<Value, String> {
        // Between two parts stands a line that is in none of them: the picture's own hash, which no picture has
        // written in it.
        let line = format!("island-{}", hex::encode(&<Sha256 as sha2::Digest>::digest(&picture)[..16]));
        let mut form = Vec::with_capacity(picture.len() + 2048);
        for (field, value) in body.as_object().into_iter().flatten() {
            let value = value.as_str().map_or_else(|| value.to_string(), str::to_owned);
            form.extend(format!("--{line}\r\nContent-Disposition: form-data; name=\"{field}\"\r\n\r\n{value}\r\n").bytes());
        }
        form.extend(format!("--{line}\r\nContent-Disposition: form-data; name=\"photo\"; filename=\"photo.png\"\r\nContent-Type: image/png\r\n\r\n").bytes());
        form.extend(picture);
        form.extend(format!("\r\n--{line}--\r\n").bytes());
        self.answer(self.ask(method).header("Content-Type", format!("multipart/form-data; boundary={line}")).body(form), wait).await
    }

    fn ask(&self, method: &str) -> reqwest::RequestBuilder {
        self.http.post(format!("{}/bot{}/{method}", self.api, self.token))
    }

    /// Sends a call and reads what came back. "timeout" is a call that may have been carried out; one that never
    /// reached Telegram is "network", however long it took to find that out.
    async fn answer(&self, call: reqwest::RequestBuilder, wait: u64) -> Result<Value, String> {
        let sent = call.timeout(Duration::from_secs(wait)).send().await.map_err(|e| if e.is_timeout() && !e.is_connect() { "timeout" } else { "network" }.to_owned())?;
        let answer: Value = sent.json().await.map_err(|_| "not json".to_owned())?;
        if answer["ok"] == json!(true) {
            Ok(answer["result"].clone())
        } else {
            Err(answer["description"].as_str().unwrap_or("refused").to_owned())
        }
    }

    /// Who opened the page, from its `initData`: Telegram's signature checked, and no older than a day. Telegram
    /// names no age itself and signs anew only when the Mini App is opened again; a day is kept because the same
    /// words also say who is an admin, and whoever came by them could use them for as long as they are taken.
    #[must_use]
    pub fn person(&self, init: &str, now: u64) -> Option<Person> {
        if self.off() {
            return None;
        }
        let mut fields: Vec<(String, String)> = init.split('&').filter_map(|pair| pair.split_once('=')).map(|(k, v)| (unescape(k), unescape(v))).collect();
        let signed = fields.iter().position(|(k, _)| k == "hash").map(|i| fields.remove(i).1)?;
        fields.sort();
        let lines: Vec<String> = fields.iter().map(|(k, v)| format!("{k}={v}")).collect();
        let mut key = Hmac::<Sha256>::new_from_slice(b"WebAppData").ok()?;
        key.update(self.token.as_bytes());
        let mut mac = Hmac::<Sha256>::new_from_slice(&key.finalize().into_bytes()).ok()?;
        mac.update(lines.join("\n").as_bytes());
        mac.verify_slice(&hex::decode(signed).ok()?).ok()?;
        let field = |name: &str| fields.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str());
        if now.saturating_sub(field("auth_date")?.parse().ok()?) > 86_400 {
            return None;
        }
        let user: Value = serde_json::from_str(field("user")?).ok()?;
        Some(Person { id: user["id"].as_i64()?, name: name_of(&user), username: username_of(&user), start: field("start_param").map(str::to_owned), writes: user["allows_write_to_pm"] == json!(true) })
    }
}

/// A form's value as it was before it was written into an address.
fn unescape(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                let byte = std::str::from_utf8(&bytes[i + 1..i + 3]).ok().and_then(|pair| u8::from_str_radix(pair, 16).ok());
                if let Some(byte) = byte {
                    out.push(byte);
                    i += 3;
                    continue;
                }
                out.push(b'%');
            }
            b'+' => out.push(b' '),
            other => out.push(other),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn signed(token: &str, age: u64, now: u64, user: &str) -> String {
        signed_from(token, age, now, user, None)
    }

    /// The words Telegram gives a page opened by a link with this `start_param`.
    pub(crate) fn signed_from(token: &str, age: u64, now: u64, user: &str, start: Option<&str>) -> String {
        let mut fields = vec![("auth_date", (now - age).to_string()), ("query_id", "q".to_owned())];
        fields.extend(start.map(|start| ("start_param", start.to_owned())));
        fields.push(("user", user.to_owned()));
        let lines: Vec<String> = fields.iter().map(|(k, v)| format!("{k}={v}")).collect();
        let mut key = Hmac::<Sha256>::new_from_slice(b"WebAppData").expect("a key");
        key.update(token.as_bytes());
        let mut mac = Hmac::<Sha256>::new_from_slice(&key.finalize().into_bytes()).expect("a key");
        mac.update(lines.join("\n").as_bytes());
        let escaped = user.replace('"', "%22").replace(' ', "+").replace('{', "%7B").replace('}', "%7D");
        let start = start.map(|start| format!("&start_param={start}")).unwrap_or_default();
        format!("auth_date={}&query_id=q{start}&user={escaped}&hash={}", now - age, hex::encode(mac.finalize().into_bytes()))
    }

    #[test]
    fn a_link_tells_where_it_was_met_and_nothing_it_should_not() {
        for (start, from) in [
            ("tv", "tv"), ("web", "web"), ("web-p_rain", "web"), ("web-a_3_1204", "web"), ("tv-", "tv"), ("ch_154", "ch_154"), ("ch_154-p_ark_2", "ch_154"),
            ("r_0a1b2c3d4e", "r_0a1b2c3d4e"), ("r_0a1b2c3d4e-c_0", "r_0a1b2c3d4e"), ("ad_vk_december", "ad_vk_december"), ("abcdefghijklmnopqrstuvwx", "abcdefghijklmnopqrstuvwx"),
        ] {
            assert_eq!(came_by(start), Some(from), "{start}");
        }
        for start in ["", "-p_rain", "_x", "9", "Tv", "tv ", "тв", "tv?x", "<b>", "ch", "ch_", "r", "r_", "r_short", "r_0A1B2C3D4E", "r_0a1b2c3d4e5", &"a".repeat(25), &format!("tv-{}", "a".repeat(62))] {
            assert_eq!(came_by(start), None, "{start:?}");
        }
        assert_eq!(came_by(&format!("tv-{}", "a".repeat(61))), Some("tv"), "as long as a link may be");
    }

    #[test]
    fn the_link_a_viewer_came_by_is_read_only_from_what_telegram_signed() {
        let bot = Bot::new("123:abc".to_owned());
        let now = 1_800_000_000;
        let opened = signed_from("123:abc", 10, now, r#"{"id":42,"first_name":"Аня","allows_write_to_pm":true}"#, Some("tv"));
        assert_eq!(bot.person(&opened, now), Some(Person { id: 42, name: "Аня".to_owned(), username: None, start: Some("tv".to_owned()), writes: true }));
        assert_eq!(bot.person(&opened.replace("start_param=tv", "start_param=ch_1"), now), None, "changed after signing");
        assert_eq!(bot.person(&format!("{}&start_param=tv", signed("123:abc", 10, now, VASYA)), now), None, "added after signing");
    }

    const VASYA: &str = r#"{"id":42,"first_name":"Вася  Пупкин"}"#;

    #[test]
    fn only_telegram_can_say_who_a_viewer_is() {
        let bot = Bot::new("123:abc".to_owned());
        let now = 1_800_000_000;
        assert_eq!(bot.person(&signed("123:abc", 10, now, VASYA), now), Some(Person { id: 42, name: "Вася Пупкин".to_owned(), username: None, start: None, writes: false }));
        assert_eq!(bot.person(&signed("123:other", 10, now, VASYA), now), None, "another bot's signature");
        assert_eq!(bot.person(&signed("123:abc", 86_400, now, VASYA), now).map(|p| p.id), Some(42), "a day old, to the second");
        assert_eq!(bot.person(&signed("123:abc", 86_401, now, VASYA), now), None, "too old");
        assert_eq!(bot.person(&signed("123:abc", 10, now, VASYA).replace("42", "43"), now), None, "changed after signing");
        assert_eq!(bot.person("", now), None);
        assert_eq!(Bot::new(String::new()).person(&signed("", 10, now, VASYA), now), None, "no bot, no one");
        assert_eq!(unescape("a%20b+c%zz%"), "a b c%zz%");
    }

    #[test]
    fn a_name_shown_to_everyone_is_plain() {
        let name = |given: &str| plain(given).unwrap_or_default();
        assert_eq!(name("  Вася \t Пупкин\n"), "Вася Пупкин");
        for whole in ["Анна-Мария O\u{2019}Neil Jr.", "Zo\u{eb} \u{c5}ngstr\u{f6}m 2", "🔥Вася🔥", "❤\u{fe0f} Вася", "<b>t.me/x</b> @ad"] {
            assert_eq!(name(whole), whole, "a name, its signs and its emoji as they are");
        }
        // A viewer is named in their own letters, whatever the script, with the marks those letters are written with.
        let (david, muhammad) = ("\u{5d3}\u{5b8}\u{5bc}\u{5d5}\u{5b4}\u{5d3}", "\u{645}\u{62d}\u{645}\u{651}\u{62f}");
        for whole in ["გიორგი", "Դավիթ", david, muhammad, "名前 なまえ", "สมชาย น\u{e49}ำ", "राजेश कृष्ण", "Nguy\u{1ec5}n Th\u{1ecb}"] {
            assert_eq!(name(whole), whole);
        }
        // A letter and its accent typed apart are the one letter.
        assert_eq!(name("Андреи\u{306} Семе\u{308}н Zoe\u{308}"), "Андре\u{439} Сем\u{451}н Zo\u{eb}");
        assert_eq!(name("И\u{301}ра"), "И\u{301}ра", "an accent with no letter made for the two stays on its letter");
        assert_eq!(name(&format!("Z{}a\u{301}", "\u{301}".repeat(40))), "\u{179}\u{301}\u{301}\u{301}\u{e1}", "accents heaped on one letter");
        assert_eq!(name(&format!("น{}", "\u{e49}".repeat(30))), "น\u{e49}\u{e49}\u{e49}", "in any script");
        assert_eq!(name("\u{301}\u{fe0f}Вася \u{308}"), "Вася", "an accent on no letter");
        // What shows nothing goes, and the letters on its two sides stay together.
        assert_eq!(name("Ва\u{200b}с\u{ad}я\u{202e}"), "Вася");
        assert_eq!(name("\u{202e}Вася\u{2066} \u{200f}Пупкин\u{2069}\u{feff}"), "Вася Пупкин", "marks that turn the text round");
        assert_eq!(name("\u{e000}Ва\u{7}ся\u{f8ff}\u{fffc}"), "Вася", "letters that are nobody's, a bell, a blank sign");
        assert_eq!(name("Вася\u{a0}\u{3000}\u{2028}Пупкин"), "Вася Пупкин", "every kind of space is one space");
        assert_eq!(plain("😀😀"), None, "no letter and no digit is no name");
        assert_eq!(plain("\u{3164}\u{115f} \u{200d}\u{2800}"), None, "blanks that pass for letters");
        assert_eq!(plain("-_-"), None, "marks alone are no name");
        assert_eq!(plain(""), None);
        let long = name(&"Абвгдежзик ".repeat(9));
        assert_eq!(long.chars().count(), 32);
        assert_eq!(name(&format!("{} я", "б".repeat(31))), "б".repeat(31), "cut at a space, the space goes too");
    }

    #[test]
    fn a_viewer_with_no_name_to_show_is_still_someone() {
        let bot = Bot::new("123:abc".to_owned());
        let now = 1_800_000_000;
        let named = |user: &str| bot.person(&signed("123:abc", 10, now, user), now).map(|p| p.name);
        assert_eq!(named(r#"{"id":42,"first_name":"🔥🔥","username":"vasya_p"}"#).as_deref(), Some("vasya_p"));
        assert_eq!(named(r#"{"id":42,"first_name":"名前"}"#).as_deref(), Some("名前"), "their own letters are a name");
        assert_eq!(named(r#"{"id":42,"first_name":"\u200f\u200f"}"#).as_deref(), Some("Зритель"));
        assert_eq!(named(r#"{"id":42}"#).as_deref(), Some("Зритель"));
    }
}
