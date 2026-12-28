//! Names that can be taken back. The world and all it remembers know a viewer by one letter of nobody's alphabet;
//! what leaves it, to pages and to the video, has the letter turned into the name as it is shown at that moment. So
//! whoever hides is «Аноним» in all that was ever said of them, and no name need be looked for.

use crate::clan::Face;
use crate::pay::Book;
use rusqlite::params;
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::collections::HashMap;
use std::sync::RwLock;

pub const TABLE: &str = "CREATE TABLE IF NOT EXISTS faces (n INTEGER PRIMARY KEY AUTOINCREMENT, uid INTEGER UNIQUE)";

/// The letters set apart for private use beyond the first plane: `tg::plain` lets none of them into a name.
fn letter(n: i64) -> Option<char> {
    const PLANE: i64 = 0xFFFE;
    match n {
        1..PLANE => char::from_u32(0xF_0000 + n as u32),
        PLANE..0x1_FFFC => char::from_u32(0x10_0000 + (n - PLANE) as u32),
        _ => None,
    }
}

const fn ours(c: char) -> bool {
    c >= '\u{f0000}'
}

#[derive(Default)]
pub struct Faces(RwLock<HashMap<char, Face>>, RwLock<HashMap<i64, String>>);

impl Faces {
    /// All whom the book has given a letter.
    pub fn load(&self, book: &Book) {
        let all: Vec<i64> = book.with(|db| db.prepare("SELECT uid FROM faces")?.query_map([], |row| row.get(0))?.collect()).unwrap_or_default();
        all.into_iter().for_each(|uid| {
            self.look(book, uid);
        });
    }

    /// Takes up how a viewer is shown now; the letter the world knows them by, once and for good. None when the book
    /// does not know them.
    pub fn look(&self, book: &Book, uid: i64) -> Option<String> {
        let face = book.face(uid)?;
        let n: i64 = book.with(|db| {
            db.execute("INSERT OR IGNORE INTO faces (uid) SELECT ?1 WHERE NOT EXISTS (SELECT 1 FROM faces WHERE uid=?1)", params![uid])?;
            db.query_row("SELECT n FROM faces WHERE uid=?1", [uid], |row| row.get(0))
        })?;
        let letter = letter(n)?;
        self.0.write().ok()?.insert(letter, face);
        self.1.write().ok()?.insert(uid, letter.to_string());
        Some(letter.to_string())
    }

    /// The letter of one whom the book has given one.
    pub fn of(&self, uid: i64) -> Option<String> {
        self.1.read().ok()?.get(&uid).cloned()
    }

    /// A text with every letter turned into its name; as JSON writes it when `quoted`.
    fn told(&self, text: &str, quoted: bool) -> String {
        let Ok(all) = self.0.read() else { return text.chars().filter(|c| !ours(*c)).collect() };
        let mut out = String::with_capacity(text.len() + 32);
        for c in text.chars() {
            if !ours(c) {
                out.push(c);
                continue;
            }
            let name = all.get(&c).map_or_else(|| crate::clan::HIDDEN.to_owned(), Face::titled);
            if quoted {
                let whole = serde_json::to_string(&name).unwrap_or_default();
                out.push_str(whole.trim_start_matches('"').strip_suffix('"').unwrap_or_default());
            } else {
                out.push_str(&name);
            }
        }
        out
    }

    pub fn reveal(&self, text: &mut String) {
        if text.contains(ours) {
            *text = self.told(text, false);
        }
    }

    /// The same for all the words of a JSON.
    pub fn json(&self, whole: Vec<u8>) -> Vec<u8> {
        match std::str::from_utf8(&whole) {
            Ok(text) if text.contains(ours) => self.told(text, true).into_bytes(),
            _ => whole,
        }
    }

    /// A thing with the names in it, and its JSON.
    pub fn whole<T: Serialize + DeserializeOwned>(&self, thing: T) -> (T, Vec<u8>) {
        let raw = serde_json::to_vec(&thing).unwrap_or_default();
        if !std::str::from_utf8(&raw).is_ok_and(|text| text.contains(ours)) {
            return (thing, raw);
        }
        let told = self.json(raw);
        (serde_json::from_slice(&told).unwrap_or(thing), told)
    }

    /// The rank of whoever's letter begins a text.
    pub fn status(&self, text: &str) -> u8 {
        text.chars().next().filter(|c| ours(*c)).and_then(|c| self.0.read().ok()?.get(&c).map(|face| face.status)).unwrap_or(0)
    }
}

/// The light under an animal whose keeper has a rank, as `Card::aura` has it.
#[must_use]
pub const fn light(status: u8) -> [u8; 3] {
    match status {
        0 => [0; 3],
        1 => [120, 200, 255],
        2 => [110, 255, 150],
        3 => [255, 130, 255],
        _ => [255, 205, 70],
    }
}

/// Puts one name in the place of another wherever it stands as a whole word: for what has been told already.
pub fn renamed(text: &mut String, was: &str, new: &str) {
    if was.is_empty() || !text.contains(was) {
        return;
    }
    let (mut out, mut rest) = (String::with_capacity(text.len()), text.as_str());
    while let Some(at) = rest.find(was) {
        let (before, after) = (&rest[..at], &rest[at + was.len()..]);
        out.push_str(before);
        let whole = !out.ends_with(char::is_alphanumeric) && !after.starts_with(char::is_alphanumeric);
        out.push_str(if whole { new } else { was });
        rest = after;
    }
    out.push_str(rest);
    *text = out;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::people::Seen;
    use serde_json::json;

    #[test]
    fn a_letter_is_a_name_until_its_viewer_hides() {
        let path = std::env::temp_dir().join(format!("faces-{}", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let (book, faces) = (Book::open(&path).unwrap(), Faces::default());
        assert!(faces.look(&book, 7).is_none(), "nobody yet");
        book.seen(&Seen { uid: 7, name: "Ва\"ся", start: None, writes: true, tz: None, opened: true });
        book.tagged(7, Some("vasya"));
        let letter = faces.look(&book, 7).unwrap();
        assert_eq!((letter.chars().count(), faces.look(&book, 7).as_ref()), (1, Some(&letter)), "one letter, for good");
        assert_eq!(crate::tg::plain(&format!("{letter}Аня")).as_deref(), Some("Аня"), "no name can have it");
        let said = json!({"by": letter, "text": format!("Дождь · {letter}!")});
        let (thing, bytes) = faces.whole(said.clone());
        assert_eq!(thing, json!({"by": "Ва\"ся @vasya", "text": "Дождь · Ва\"ся @vasya!"}));
        assert_eq!(serde_json::from_slice::<serde_json::Value>(&bytes).unwrap(), thing);
        book.hide(7, true);
        let anew = Faces::default();
        anew.load(&book);
        assert!(!anew.whole(said).0.to_string().contains("vasya"));
        let mut text = format!("{letter} спасает");
        anew.reveal(&mut text);
        assert_eq!(text, "Аноним спасает");
        let mut old = "Аня: Аняня, Аня".to_owned();
        renamed(&mut old, "Аня", "Аноним");
        assert_eq!(old, "Аноним: Аняня, Аноним");
        let _ = std::fs::remove_file(&path);
    }
}
