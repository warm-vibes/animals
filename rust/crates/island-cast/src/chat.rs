//! Free votes from a platform's chat: whoever watches on Twitch takes part without leaving it. The channel's chat
//! is read over Twitch's public IRC under its nameless read-only login, which needs no account and no key and can
//! say nothing. A chatter's «!дождь», «!2» or «!олени» goes to the world as the same vote or cheer a page sends,
//! one of each to a chatter in a round. Off while no channel is named.

use crate::hub::{Ask, Hub};
use island_core::Kind;
use island_world::Power;
use std::collections::{HashMap, HashSet};
use std::error::Error;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::sync::oneshot;
use tokio_rustls::rustls::crypto::ring;
use tokio_rustls::rustls::pki_types::ServerName;
use tokio_rustls::rustls::{self, ClientConfig, RootCertStore};
use tokio_rustls::TlsConnector;

const HOST: &str = "irc.chat.twitch.tv";
const PORT: u16 = 6697;
/// The wait before a chat that was lost is come to again: the shortest, and the longest it doubles up to. One
/// that held for a minute begins from the shortest anew.
const AGAIN: (Duration, Duration) = (Duration::from_secs(2), Duration::from_secs(120));
const STEADY: Duration = Duration::from_secs(60);
/// How long coming in may take, and how long a quiet chat is left alone before it is asked whether it is there.
const ENTER: Duration = Duration::from_secs(20);
const QUIET: Duration = Duration::from_secs(90);
/// A chatter backs a kind once in this long, which is how often the most backed kind has its gift.
const CHEER_EVERY: Duration = Duration::from_secs(300);
/// Chatters counted at most in one round. Past it a new one is not heard: the world keeps every ballot.
const CHATTERS: usize = 20_000;

/// A channel's name out of what an admin wrote: the name itself, with an @, or the channel's address. Empty for
/// an empty line, which is "none"; None when it is no name of a channel.
#[must_use]
pub fn channel_of(given: &str) -> Option<String> {
    let given = given.trim();
    let name = given.rsplit_once("twitch.tv/").map_or(given, |(_, name)| name);
    let name = name.trim_start_matches(['@', '#']).trim_end_matches('/').to_lowercase();
    (name.len() <= 25 && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_') && name.is_empty() == given.is_empty()).then_some(name)
}

/// One line of the chat's, as far as it matters here.
#[derive(Debug, PartialEq, Eq)]
enum Line<'a> {
    /// To be sent back, or the chat takes us for gone.
    Ping(&'a str),
    /// We are in the channel.
    Joined,
    Said { who: &'a str, text: &'a str },
    /// The chat is about to close this connection and asks to be come to again.
    Leave,
    Other,
}

/// Reads a line of IRC: `[@tags ][:from ]COMMAND [args…][ :last]`.
fn parse(line: &str) -> Line<'_> {
    let line = line.trim_end_matches(['\r', '\n']);
    let line = if line.starts_with('@') { line.split_once(' ').map_or("", |(_, rest)| rest.trim_start()) } else { line };
    let (from, line) = line.strip_prefix(':').and_then(|line| line.split_once(' ')).unwrap_or(("", line));
    let (command, rest) = line.trim_start().split_once(' ').unwrap_or((line, ""));
    match command {
        "PING" => Line::Ping(rest.strip_prefix(':').unwrap_or(rest)),
        "RECONNECT" => Line::Leave,
        // The end of the list of who is in the channel: the last thing said to one who has come in.
        "366" => Line::Joined,
        "PRIVMSG" => match (from.split_once('!'), rest.split_once(" :")) {
            (Some((who, _)), Some((_, text))) if !who.is_empty() => Line::Said { who, text },
            _ => Line::Other,
        },
        _ => Line::Other,
    }
}

/// What a chatter asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Wish {
    /// One of those on offer, by its place, from 0.
    Choice(usize),
    Weather(Power),
    Cheer(Kind),
}

/// The wish in a message, which begins with `!` and is one word; whatever comes after it is not read.
fn wish(text: &str) -> Option<Wish> {
    let word = text.trim_start().strip_prefix('!')?.split_whitespace().next()?.to_lowercase().replace('ё', "е");
    let word = word.trim_end_matches(|c: char| !c.is_alphanumeric());
    if let Some(kind) = Kind::ALL.into_iter().find(|kind| [kind.life().one, kind.life().many].contains(&word)) {
        return Some(Wish::Cheer(kind));
    }
    Some(match word {
        "1" | "2" | "3" | "4" | "5" | "6" => Wish::Choice(usize::from(word.as_bytes()[0] - b'1')),
        "дождь" | "ливень" => Wish::Weather(Power::Rain),
        "трава" | "траву" => Wish::Weather(Power::Bloom),
        "сушь" | "засуха" | "жара" => Wish::Weather(Power::Drought),
        "стужа" | "мороз" | "холод" => Wish::Weather(Power::Frost),
        _ => return None,
    })
}

/// A vote or a cheer to be sent to the world.
#[derive(Debug, PartialEq, Eq)]
enum Deed {
    Vote(String, usize),
    Cheer(String, Kind),
    /// A move in the round of a bout that is on: of the first three for its hero, of the rest against it.
    Move(String, usize),
}

/// Who has had their say this round. A weather named between two votes is not lost: it waits for the next vote,
/// and counts there if it is on offer. The picture comes to a viewer many seconds late, so a word sent in time
/// may well arrive after the vote.
#[derive(Default)]
struct Booth {
    voted: HashSet<String>,
    waiting: HashMap<String, Power>,
    cheered: HashSet<String>,
    cheers_since: Option<Instant>,
}

impl Booth {
    /// A look at what is on offer, None with no vote open: a round that is over is forgotten, and whoever waited
    /// for one that has begun has their say.
    fn look(&mut self, offer: Option<&[Power]>) -> Vec<Deed> {
        let Some(offer) = offer else {
            self.voted.clear();
            return Vec::new();
        };
        let mut deeds = Vec::new();
        for (who, power) in std::mem::take(&mut self.waiting) {
            if let Some(choice) = offer.iter().position(|one| *one == power)
                && self.voted.insert(who.clone())
            {
                deeds.push(Deed::Vote(who, choice));
            }
        }
        deeds
    }

    fn hear(&mut self, who: &str, wish: Wish, offer: Option<&[Power]>, now: Instant) -> Option<Deed> {
        let choice = match (wish, offer) {
            (Wish::Cheer(kind), _) => {
                if self.cheers_since.is_none_or(|since| now.duration_since(since) >= CHEER_EVERY) {
                    self.cheered.clear();
                    self.cheers_since = Some(now);
                }
                let first = self.cheered.len() < CHATTERS && self.cheered.insert(who.to_owned());
                return first.then(|| Deed::Cheer(who.to_owned(), kind));
            }
            (Wish::Weather(power), None) => {
                if self.waiting.len() < CHATTERS || self.waiting.contains_key(who) {
                    self.waiting.insert(who.to_owned(), power);
                }
                return None;
            }
            (Wish::Choice(_), None) => return None,
            (Wish::Weather(power), Some(offer)) => offer.iter().position(|one| *one == power)?,
            (Wish::Choice(choice), Some(offer)) => Some(choice).filter(|choice| *choice < offer.len())?,
        };
        let first = self.voted.len() < CHATTERS && self.voted.insert(who.to_owned());
        first.then(|| Deed::Vote(who.to_owned(), choice))
    }
}

/// The powers on offer in the vote that is open now, by the names the world tells them by.
fn offer(hub: &Hub) -> Option<Vec<Power>> {
    let now = hub.now.read().ok()?;
    let (_, choices) = now.vote.as_ref()?;
    choices.iter().map(|(name, _)| Power::ALL.into_iter().find(|power| power.words().0 == name)).collect()
}

fn carry(hub: &Hub, deed: Deed) {
    // Told apart from Telegram's viewers by their first letters: a name there is no name here.
    match deed {
        Deed::Vote(who, choice) => {
            // Nobody waits for the answer: there is no one in a chat we could tell it to.
            let (reply, _) = oneshot::channel();
            hub.send(Ask::Vote { viewer: format!("tw:{who}"), choice, reply });
        }
        Deed::Move(who, choice) => {
            let (reply, _) = oneshot::channel();
            hub.send(Ask::Move { viewer: format!("tw:{who}"), shown: who, choice: Some((choice / 3, (choice % 3) as u8)), reply });
        }
        Deed::Cheer(who, kind) => {
            hub.send(Ask::Cheer { viewer: format!("tw:{who}"), kind });
        }
    }
}

/// What the connection is kept private by: the same cryptography as the calls to Telegram.
#[allow(deprecated, reason = "it lacks keys safe from quantum computers; a chat anyone may read needs none, and another library would have to be built from C")]
fn tls() -> Result<TlsConnector, rustls::Error> {
    let roots = RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
    let config = ClientConfig::builder_with_provider(Arc::new(ring::default_provider())).with_safe_default_protocol_versions()?;
    Ok(TlsConnector::from(Arc::new(config.with_root_certificates(roots).with_no_client_auth())))
}

/// Reads one channel's chat until it is lost, or another channel is named. Why it ended.
async fn listen(hub: &Hub, channel: &str, booth: &mut Booth) -> Result<(), Box<dyn Error + Send + Sync>> {
    let tls = tls()?;
    let connect = async {
        let tcp = TcpStream::connect((HOST, PORT)).await?;
        tls.connect(ServerName::try_from(HOST).map_err(std::io::Error::other)?, tcp).await
    };
    let (read, mut write) = tokio::io::split(tokio::time::timeout(ENTER, connect).await??);
    let number = 10_000 + crate::hub::unix() % 80_000;
    write.write_all(format!("NICK justinfan{number}\r\nJOIN #{channel}\r\n").as_bytes()).await?;
    let mut lines = BufReader::new(read).split(b'\n');
    let mut tick = tokio::time::interval(Duration::from_secs(1));
    let (mut heard, mut asked) = (Instant::now(), false);
    loop {
        tokio::select! {
            line = lines.next_segment() => {
                let Some(line) = line? else { return Err("the chat closed the connection".into()) };
                (heard, asked) = (Instant::now(), false);
                match parse(&String::from_utf8_lossy(&line)) {
                    Line::Ping(word) => write.write_all(format!("PONG :{word}\r\n").as_bytes()).await?,
                    Line::Joined => {
                        if !hub.chat_on.swap(true, Ordering::Relaxed) {
                            println!("chat: reading twitch.tv/{channel}");
                        }
                    }
                    Line::Said { who, text } => {
                        // While a chase is on a number is a move in it, as often as they change their mind.
                        let chase = hub.now.read().is_ok_and(|now| now.chase);
                        let deed = match wish(text) {
                            Some(Wish::Choice(choice)) if chase => Some(Deed::Move(who.to_owned(), choice)),
                            Some(wish) => booth.hear(who, wish, offer(hub).as_deref(), Instant::now()),
                            None => None,
                        };
                        if let Some(deed) = deed {
                            carry(hub, deed);
                        }
                    }
                    Line::Leave => return Err("the chat asked to be come to again".into()),
                    Line::Other => {}
                }
            }
            _ = tick.tick() => {
                for deed in booth.look(offer(hub).as_deref()) {
                    carry(hub, deed);
                }
                if hub.channel() != channel {
                    return Ok(());
                }
                // A channel there is not is never come into, and says nothing of it: we are told so only by silence.
                if !hub.chat_on.load(Ordering::Relaxed) && heard.elapsed() > ENTER {
                    return Err("the channel does not let us in: is its name right?".into());
                }
                if heard.elapsed() > QUIET * 2 {
                    return Err("the chat went silent".into());
                }
                if heard.elapsed() > QUIET && !asked {
                    asked = true;
                    write.write_all(b"PING :island\r\n").await?;
                }
            }
        }
    }
}

/// Reads the chat of the channel the admins named, for good, coming to it again whenever it is lost.
pub async fn run(hub: Arc<Hub>) {
    let mut wait = AGAIN.0;
    let mut booth = Booth::default();
    loop {
        let channel = hub.channel();
        if channel.is_empty() {
            tokio::time::sleep(AGAIN.0).await;
            continue;
        }
        let began = Instant::now();
        let ended = listen(&hub, &channel, &mut booth).await;
        hub.chat_on.store(false, Ordering::Relaxed);
        if began.elapsed() > STEADY {
            wait = AGAIN.0;
        }
        if let Err(why) = ended {
            eprintln!("chat: twitch.tv/{channel}: {why}; again in {} s", wait.as_secs());
            // Another name given meanwhile is not kept waiting for the old one's sake.
            let until = Instant::now() + wait;
            while Instant::now() < until && hub.channel() == channel {
                tokio::time::sleep(Duration::from_millis(500)).await;
            }
            wait = (wait * 2).min(AGAIN.1);
        }
        if hub.channel() != channel {
            (wait, booth) = (AGAIN.0, Booth::default());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_of_the_chat_is_read_for_who_said_what() {
        let said = |who, text| Line::Said { who, text };
        assert_eq!(parse(":vasya!vasya@vasya.tmi.twitch.tv PRIVMSG #island :!дождь\r"), said("vasya", "!дождь"));
        assert_eq!(parse(":vasya!vasya@vasya.tmi.twitch.tv PRIVMSG #island :a :b PRIVMSG #x :c"), said("vasya", "a :b PRIVMSG #x :c"));
        assert_eq!(parse("@badge-info=;color=#FF0000;display-name=Вася :vasya!v@v PRIVMSG #island :!1\r\n"), said("vasya", "!1"), "with tags before it");
        assert_eq!(parse("PING :tmi.twitch.tv\r\n"), Line::Ping("tmi.twitch.tv"));
        assert_eq!(parse(":tmi.twitch.tv RECONNECT"), Line::Leave);
        assert_eq!(parse(":justinfan1.tmi.twitch.tv 366 justinfan1 #island :End of /NAMES list"), Line::Joined);
        for other in [
            "", ":", "@", "@tags", ":x", " ", ":tmi.twitch.tv 001 justinfan1 :Welcome, GLHF!", ":vasya!v@v JOIN #island", ":tmi.twitch.tv PONG tmi.twitch.tv :island",
            ":nobody PRIVMSG #island :!1", ":!v@v PRIVMSG #island :!1", ":vasya!v@v PRIVMSG #island", "PRIVMSG #island :!1", ":vasya!v@v PRIVMSG",
        ] {
            assert_eq!(parse(other), Line::Other, "{other:?}");
        }
    }

    #[test]
    fn a_word_after_an_exclamation_mark_is_a_wish() {
        for (text, meant) in [
            ("!дождь", Wish::Weather(Power::Rain)), (" !ДОЖДЬ!!! давай", Wish::Weather(Power::Rain)), ("! ливень", Wish::Weather(Power::Rain)), ("!трава", Wish::Weather(Power::Bloom)),
            ("!сушь", Wish::Weather(Power::Drought)), ("!мороз", Wish::Weather(Power::Frost)), ("!1", Wish::Choice(0)), ("!3 пожалуйста", Wish::Choice(2)),
            ("!5", Wish::Choice(4)), ("!олени", Wish::Cheer(Kind::Deer)), ("!Волк", Wish::Cheer(Kind::Wolf)), ("!тетерева", Wish::Cheer(Kind::Grouse)),
        ] {
            assert_eq!(wish(text), Some(meant), "{text}");
        }
        for none in ["", "дождь", "!", "!!", "!0", "!7", "!12", "!привет", "привет !дождь", "!метеорит"] {
            assert_eq!(wish(none), None, "{none:?}");
        }
    }

    #[test]
    fn a_chatter_has_one_vote_a_round_and_an_early_word_waits_for_it() {
        let (mut booth, now) = (Booth::default(), Instant::now());
        let offer = [Power::Rain, Power::Bloom, Power::Drought];
        let open = Some(&offer[..]);
        let vote = |who: &str, choice| Deed::Vote(who.to_owned(), choice);
        assert_eq!(booth.hear("a", Wish::Weather(Power::Bloom), open, now), Some(vote("a", 1)));
        assert_eq!(booth.hear("a", Wish::Choice(0), open, now), None, "one to a chatter");
        assert_eq!(booth.hear("b", Wish::Choice(2), open, now), Some(vote("b", 2)));
        assert_eq!((booth.hear("c", Wish::Weather(Power::Frost), open, now), booth.hear("c", Wish::Choice(3), open, now)), (None, None), "not on offer");
        assert_eq!(booth.hear("c", Wish::Choice(0), open, now), Some(vote("c", 0)), "and their vote is not spent on it");
        // Between two rounds: a number means nothing yet, a weather waits, the last one named.
        assert!(booth.look(None).is_empty());
        for (who, wish) in [("a", Wish::Weather(Power::Drought)), ("a", Wish::Weather(Power::Rain)), ("b", Wish::Weather(Power::Frost)), ("c", Wish::Choice(1))] {
            assert_eq!(booth.hear(who, wish, None, now), None);
        }
        assert_eq!(booth.look(open), [vote("a", 0)]);
        assert!(booth.look(open).is_empty());
        assert_eq!(booth.hear("a", Wish::Choice(1), open, now), None, "the word that waited was their vote");
        assert_eq!(booth.hear("b", Wish::Choice(1), open, now), Some(vote("b", 1)));
        // A cheer counts once a round of its own, with a vote or without.
        assert_eq!(booth.hear("a", Wish::Cheer(Kind::Deer), None, now), Some(Deed::Cheer("a".to_owned(), Kind::Deer)));
        assert_eq!(booth.hear("a", Wish::Cheer(Kind::Fox), open, now), None);
        assert_eq!(booth.hear("a", Wish::Cheer(Kind::Fox), open, now + CHEER_EVERY), Some(Deed::Cheer("a".to_owned(), Kind::Fox)));
    }

    #[test]
    fn a_channel_is_named_by_its_name_or_its_address() {
        for (given, name) in [("Island_Live", "island_live"), ("@island", "island"), (" https://www.twitch.tv/Island/ ", "island"), ("twitch.tv/island", "island"), ("", ""), ("  ", "")] {
            assert_eq!(channel_of(given).as_deref(), Some(name), "{given:?}");
        }
        for bad in ["остров", "is land", "island\r\nJOIN #x", "https://youtube.com/@island", "@", "twitch.tv/", &"a".repeat(26)] {
            assert_eq!(channel_of(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn there_is_a_cryptography_to_come_to_the_chat_with() {
        assert!(tls().is_ok());
    }

    #[test]
    fn what_the_world_offers_is_known_by_its_names() {
        let (asks, asked) = std::sync::mpsc::channel();
        let hub = Hub::new(asks);
        assert_eq!(offer(&hub), None);
        hub.now.write().expect("the state").vote = Some((30.0, vec![(Power::Frost.words().0.to_owned(), 0), (Power::Rain.words().0.to_owned(), 2)]));
        assert_eq!(offer(&hub), Some(vec![Power::Frost, Power::Rain]));
        carry(&hub, Deed::Vote("vasya".to_owned(), 1));
        carry(&hub, Deed::Cheer("vasya".to_owned(), Kind::Hare));
        carry(&hub, Deed::Move("vasya".to_owned(), 4));
        assert!(matches!(asked.try_recv(), Ok(Ask::Vote { viewer, choice: 1, .. }) if viewer == "tw:vasya"));
        assert!(matches!(asked.try_recv(), Ok(Ask::Cheer { viewer, kind: Kind::Hare }) if viewer == "tw:vasya"));
        assert!(matches!(asked.try_recv(), Ok(Ask::Move { viewer, shown, choice: Some((1, 1)), .. }) if viewer == "tw:vasya" && shown == "vasya"));
    }
}
