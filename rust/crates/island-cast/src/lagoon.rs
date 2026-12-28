//! The other world on the same stream: the lagoon's own server is watched as any page watches it, by its open door and
//! as nobody in particular, and what it says is kept here until the video takes it. When that server is away the
//! video shows the island alone, and this comes again by itself.

use crate::hub::Hub;
use futures_util::{SinkExt, StreamExt};
use serde_json::Value;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Message;

pub enum Word {
    Frame(Vec<u8>),
    Text(String),
    /// The beginning of every link into it.
    Door(String),
}

/// What has come and is not taken yet: more than this many words mean that nobody takes them.
const MOST: usize = 200;
/// The server lets go of a page not heard for longer than forty-five seconds; and one that says nothing itself
/// for so long is let go of here.
const HERE: Duration = Duration::from_secs(15);
const DUMB: Duration = Duration::from_secs(8);
const AGAIN: Duration = Duration::from_secs(3);

#[derive(Default)]
pub struct Lagoon(Mutex<VecDeque<Word>>);

impl Lagoon {
    pub fn take(&self) -> VecDeque<Word> {
        self.0.lock().map(|mut all| std::mem::take(&mut *all)).unwrap_or_default()
    }

    /// Fails when nobody takes them: what comes next would mean nothing without what was dropped.
    fn put(&self, word: Word) -> Result<(), &'static str> {
        let Ok(mut all) = self.0.lock() else { return Err("a lock") };
        if all.len() >= MOST {
            all.clear();
            return Err("nobody watches");
        }
        all.push_back(word);
        Ok(())
    }
}

/// Where its links begin, from the first word its server says: the door as its bot keeps it, or by the bot's name.
fn door(said: &str) -> Option<String> {
    let said: Value = serde_json::from_str(said).ok()?;
    let ours = |door: &str| door.starts_with("https://t.me/") && door.ends_with('=');
    said["door"].as_str().filter(|door| ours(door)).map(str::to_owned).or_else(|| said["bot"].as_str().filter(|bot| !bot.is_empty()).map(|bot| format!("https://t.me/{}?startapp=", bot.trim_start_matches('@'))))
}

async fn watch(hub: &Hub, address: &str) -> Result<(), String> {
    let place = address.trim_start_matches("ws://").split('/').next().unwrap_or_default();
    let tcp = tokio::time::timeout(DUMB, TcpStream::connect(place)).await.map_err(|_| "no answer")?.map_err(|e| e.to_string())?;
    let (mut line, _) = tokio::time::timeout(DUMB, tokio_tungstenite::client_async(address, tcp)).await.map_err(|_| "no answer")?.map_err(|e| e.to_string())?;
    let hello = || Message::Text("{\"watch\":1}".into());
    line.send(hello()).await.map_err(|e| e.to_string())?;
    let mut here = tokio::time::interval(HERE);
    let mut met = false;
    loop {
        tokio::select! {
            _ = here.tick() => line.send(hello()).await.map_err(|e| e.to_string())?,
            word = tokio::time::timeout(DUMB, line.next()) => match word.map_err(|_| "it fell silent")? {
                Some(Ok(Message::Binary(frame))) => hub.lagoon.put(Word::Frame(frame.to_vec()))?,
                Some(Ok(Message::Text(text))) => {
                    if !met && let Some(door) = door(&text) {
                        met = true;
                        println!("lagoon: watched");
                        hub.lagoon.put(Word::Door(door))?;
                    }
                    hub.lagoon.put(Word::Text(text.to_string()))?;
                }
                Some(Ok(_)) => {}
                Some(Err(e)) => return Err(e.to_string()),
                None => return Err("it hung up".to_owned()),
            },
        }
    }
}

/// Watches it for good. Never returns.
pub async fn run(hub: Arc<Hub>, address: String) {
    let mut said = String::new();
    loop {
        if let Err(why) = watch(&hub, &address).await
            && why != said
        {
            // The same trouble is told once, however long it lasts.
            eprintln!("lagoon: {why}");
            said = why;
        }
        tokio::time::sleep(AGAIN).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_links_begin_as_its_own_server_says() {
        assert_eq!(door(r#"{"door":"https://t.me/rna_bot?startapp=","bot":"rna_bot"}"#).as_deref(), Some("https://t.me/rna_bot?startapp="));
        assert_eq!(door(r#"{"door":null,"bot":"rna_bot"}"#).as_deref(), Some("https://t.me/rna_bot?startapp="));
        assert_eq!(door(r#"{"door":"https://elsewhere.example/?a=","bot":null}"#), None, "to no other place");
        assert_eq!(door(r#"{"world":{}}"#), None);
    }

    #[test]
    fn words_nobody_takes_are_not_kept_for_ever() {
        let lagoon = Lagoon::default();
        assert!((0..MOST).all(|_| lagoon.put(Word::Text(String::new())).is_ok()));
        assert!(lagoon.put(Word::Text(String::new())).is_err());
        assert!(lagoon.take().is_empty());
    }

    /// A server of the lagoon's kind: what it says arrives, and it is spoken to first.
    #[tokio::test]
    async fn what_the_lagoon_says_reaches_the_video() {
        let door = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let address = format!("ws://127.0.0.1:{}/sea", door.local_addr().unwrap().port());
        tokio::spawn(async move {
            let (tcp, _) = door.accept().await.unwrap();
            let mut line = tokio_tungstenite::accept_async(tcp).await.unwrap();
            assert!(matches!(line.next().await, Some(Ok(Message::Text(_)))));
            line.send(Message::Text(r#"{"bot":"rna_bot"}"#.into())).await.unwrap();
            line.send(Message::Binary(vec![1, 2, 3].into())).await.unwrap();
        });
        let (asks, _asked) = std::sync::mpsc::channel();
        let hub = Hub::new(asks);
        assert!(watch(&hub, &address).await.is_err(), "it hung up");
        let all: Vec<Word> = hub.lagoon.take().into();
        assert!(matches!(&all[..], [Word::Door(door), Word::Text(_), Word::Frame(frame)] if door.ends_with("rna_bot?startapp=") && frame == &[1, 2, 3]));
    }
}
