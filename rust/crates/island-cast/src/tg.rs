//! Telegram: the bot's calls, and who a Mini App's page says it is.

use hmac::{Hmac, Mac};
use serde_json::{json, Value};
use sha2::Sha256;
use std::time::Duration;

#[derive(Clone)]
pub struct Bot {
    token: String,
    http: reqwest::Client,
}

/// A viewer as Telegram vouches for them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    pub id: i64,
    /// As everyone will see it, on every page and in the video: made plain by `plain`.
    pub name: String,
}

/// The longest name shown, in letters.
const NAME: usize = 32;

/// Whether a letter is of a script the video's font draws as it stands, left to right: Latin, Greek, Cyrillic.
fn lettered(c: char) -> bool {
    c.is_alphabetic() && matches!(c, 'A'..='Z' | 'a'..='z' | '\u{c0}'..='\u{2af}' | '\u{370}'..='\u{3ff}' | '\u{400}'..='\u{52f}' | '\u{1e00}'..='\u{1eff}')
}

/// Whether a character takes no room of its own: a control, a soft hyphen, a joiner, a mark of direction, a blank
/// that passes for a letter, an accent laid over the letter before it. Such a one is dropped and the letters on
/// its two sides stay together; anything else that is not kept parts them as a space does.
fn unseen(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{ad}' | '\u{300}'..='\u{36f}' | '\u{483}'..='\u{489}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}' | '\u{180b}'..='\u{180f}'
            | '\u{1ab0}'..='\u{1aff}' | '\u{1dc0}'..='\u{1dff}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{20d0}'..='\u{20ff}'
            | '\u{3164}' | '\u{fe00}'..='\u{fe0f}' | '\u{fe20}'..='\u{fe2f}' | '\u{feff}' | '\u{ffa0}' | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e0fff}')
}

/// A name fit to be shown to everyone, or none when nothing of it can be. It goes to every page and is drawn on
/// the video for as long as a ward lives, so only what the video's font draws is kept: letters of its scripts,
/// digits, single spaces and a few marks. Emoji, other scripts, marks that turn the text round and blanks that
/// are not spaces go, and what is left is cut at `NAME` letters.
#[must_use]
pub fn plain(name: &str) -> Option<String> {
    let mut kept = String::new();
    for c in name.chars() {
        if c.is_ascii_digit() || lettered(c) || matches!(c, '-' | '\'' | '\u{2019}' | '.' | '_') {
            kept.push(c);
        } else if c.is_whitespace() || !unseen(c) {
            kept.push(' ');
        }
    }
    let cut: String = kept.split(' ').filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ").chars().take(NAME).collect();
    let cut = cut.trim_end();
    cut.chars().any(char::is_alphanumeric).then(|| cut.to_owned())
}

impl Bot {
    #[must_use]
    pub fn new(token: String) -> Self {
        Self { token, http: reqwest::Client::new() }
    }

    #[must_use]
    pub const fn off(&self) -> bool {
        self.token.is_empty()
    }

    /// One call of the Bot API: its result, or Telegram's words for why not. Never the address, which has the
    /// token in it.
    pub async fn call(&self, method: &str, body: Value, wait: u64) -> Result<Value, String> {
        let url = format!("https://api.telegram.org/bot{}/{method}", self.token);
        let sent = self.http.post(url).json(&body).timeout(Duration::from_secs(wait)).send().await.map_err(|e| if e.is_timeout() { "timeout" } else { "network" }.to_owned())?;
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
        // The name they gave themselves; if nothing of it can be shown, the one Telegram knows them by.
        let name = ["first_name", "username"].iter().find_map(|field| plain(user[*field].as_str()?)).unwrap_or_else(|| "Зритель".to_owned());
        Some(Person { id: user["id"].as_i64()?, name })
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
mod tests {
    use super::*;

    fn signed(token: &str, age: u64, now: u64, user: &str) -> String {
        let fields = [("auth_date", (now - age).to_string()), ("query_id", "q".to_owned()), ("user", user.to_owned())];
        let lines: Vec<String> = fields.iter().map(|(k, v)| format!("{k}={v}")).collect();
        let mut key = Hmac::<Sha256>::new_from_slice(b"WebAppData").expect("a key");
        key.update(token.as_bytes());
        let mut mac = Hmac::<Sha256>::new_from_slice(&key.finalize().into_bytes()).expect("a key");
        mac.update(lines.join("\n").as_bytes());
        let escaped = user.replace('"', "%22").replace(' ', "+").replace('{', "%7B").replace('}', "%7D");
        format!("auth_date={}&query_id=q&user={escaped}&hash={}", now - age, hex::encode(mac.finalize().into_bytes()))
    }

    const VASYA: &str = r#"{"id":42,"first_name":"Вася  Пупкин"}"#;

    #[test]
    fn only_telegram_can_say_who_a_viewer_is() {
        let bot = Bot::new("123:abc".to_owned());
        let now = 1_800_000_000;
        assert_eq!(bot.person(&signed("123:abc", 10, now, VASYA), now), Some(Person { id: 42, name: "Вася Пупкин".to_owned() }));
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
        assert_eq!(name("Анна-Мария O\u{2019}Neil Jr."), "Анна-Мария O\u{2019}Neil Jr.");
        assert_eq!(name("Zoë Ångström 2"), "Zoë Ångström 2");
        assert_eq!(name("🔥Вася🔥"), "Вася", "emoji round a name");
        assert_eq!(name("Вася🔥Пупкин❤️"), "Вася Пупкин", "emoji between two words part them");
        assert_eq!(name("Ва\u{200b}с\u{ad}я\u{202e}"), "Вася", "what takes no room does not part a word");
        assert_eq!(name("Zoe\u{308} И\u{301}ра"), "Zoe Ира", "an accent laid over a letter goes, the letter stays");
        assert_eq!(name("<b>t.me/x</b> @ad"), "b t.me x b ad", "nothing of a tag or an address but its letters");
        assert_eq!(name("Имя 名前 اسم"), "Имя", "a script the video cannot draw");
        assert_eq!(plain("😀😀"), None);
        assert_eq!(plain("\u{3164}\u{115f} \u{200d}"), None, "blanks that pass for letters");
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
        assert_eq!(named(r#"{"id":42,"first_name":"\u200f\u200f"}"#).as_deref(), Some("Зритель"));
        assert_eq!(named(r#"{"id":42}"#).as_deref(), Some("Зритель"));
    }
}
