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
    pub name: String,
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

    /// Who opened the page, from its `initData`: Telegram's signature checked, and no older than a day.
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
        let name = user["first_name"].as_str().or_else(|| user["username"].as_str()).unwrap_or("Зритель");
        Some(Person { id: user["id"].as_i64()?, name: name.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(32).collect() })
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

    fn signed(token: &str, age: u64, now: u64) -> String {
        let user = r#"{"id":42,"first_name":"Вася  Пупкин"}"#;
        let fields = [("auth_date", (now - age).to_string()), ("query_id", "q".to_owned()), ("user", user.to_owned())];
        let lines: Vec<String> = fields.iter().map(|(k, v)| format!("{k}={v}")).collect();
        let mut key = Hmac::<Sha256>::new_from_slice(b"WebAppData").expect("a key");
        key.update(token.as_bytes());
        let mut mac = Hmac::<Sha256>::new_from_slice(&key.finalize().into_bytes()).expect("a key");
        mac.update(lines.join("\n").as_bytes());
        let escaped = user.replace('"', "%22").replace(' ', "+").replace('{', "%7B").replace('}', "%7D");
        format!("auth_date={}&query_id=q&user={escaped}&hash={}", now - age, hex::encode(mac.finalize().into_bytes()))
    }

    #[test]
    fn only_telegram_can_say_who_a_viewer_is() {
        let bot = Bot::new("123:abc".to_owned());
        let now = 1_800_000_000;
        assert_eq!(bot.person(&signed("123:abc", 10, now), now), Some(Person { id: 42, name: "Вася Пупкин".to_owned() }));
        assert_eq!(bot.person(&signed("123:other", 10, now), now), None, "another bot's signature");
        assert_eq!(bot.person(&signed("123:abc", 90_000, now), now), None, "too old");
        assert_eq!(bot.person(&signed("123:abc", 10, now).replace("42", "43"), now), None, "changed after signing");
        assert_eq!(bot.person("", now), None);
        assert_eq!(Bot::new(String::new()).person(&signed("", 10, now), now), None, "no bot, no one");
        assert_eq!(unescape("a%20b+c%zz%"), "a b c%zz%");
    }
}
