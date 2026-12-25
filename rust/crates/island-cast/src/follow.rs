//! A server that keeps no world of its own: it follows another server's feed as a page does, and makes the video
//! from it. The connection to a platform is then held by a process that is not restarted when the world's server
//! is, so a stream lives through every update of the game: while the feed is away the last of the world stays on
//! the screen with its music, and goes on when the feed is back.
//!
//! Where the video goes and whether a player wants it are read from what the world's server keeps: the book in
//! the folder both share, and its `/now`.

use crate::hub::{unix, Hub, Stretch};
use crate::pay::Book;
use island_core::feed::{Beat, Patch};
use island_core::Sector;
use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

async fn fetch(client: &reqwest::Client, address: &str) -> Result<Option<Vec<u8>>, ()> {
    let answer = client.get(address).send().await.map_err(|_| ())?;
    if answer.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    if !answer.status().is_success() {
        return Err(());
    }
    answer.bytes().await.map(|body| Some(body.to_vec())).map_err(|_| ())
}

/// One stretch of the feed with every patch it has; None while it is not written yet.
async fn stretch(client: &reqwest::Client, from: &str, n: u64) -> Result<Option<Stretch>, ()> {
    let Some(beat_json) = fetch(client, &format!("{from}/live/{n}/beat.json")).await? else { return Ok(None) };
    let beat: Beat = serde_json::from_slice(&beat_json).map_err(|_| ())?;
    let mut asked = tokio::task::JoinSet::new();
    for sector in beat.alive.clone() {
        let (client, address) = (client.clone(), format!("{from}/live/{n}/{}_{}.json", sector.0, sector.1));
        asked.spawn(async move { (sector, fetch(&client, &address).await) });
    }
    let mut patches: Vec<(Sector, Patch)> = Vec::new();
    let mut patch_json = HashMap::new();
    while let Some(had) = asked.join_next().await {
        if let Ok((sector, Ok(Some(body)))) = had
            && let Ok(patch) = serde_json::from_slice::<Patch>(&body)
        {
            patches.push((sector, patch));
            patch_json.insert(sector, body);
        }
    }
    patches.sort_by_key(|(sector, _)| *sector);
    Ok(Some(Stretch { n, beat, patches, beat_json, patch_json }))
}

/// Follows the feed at `from` for good. Never returns.
pub async fn run(hub: Arc<Hub>, book: Arc<Book>, from: String) {
    let from = from.trim_end_matches('/').to_owned();
    let Ok(client) = reqwest::Client::builder().timeout(Duration::from_secs(6)).build() else { return };
    println!("follow: the feed of {from}");
    let (mut next, mut misses, mut asked_now) = (0_u64, 0_u32, 0_u64);
    loop {
        // Where the video goes is the admins' word, kept in the book of the server followed.
        if let (Some(saved), Ok(mut targets)) = (book.get("targets"), hub.targets.write()) {
            let mut told: Vec<String> = serde_json::from_str(&saved).unwrap_or_default();
            told.retain(|target| crate::web::target_ok(target));
            if *targets != told {
                *targets = told;
            }
        }
        if next == 0 || unix() != asked_now {
            asked_now = unix();
            let now: Option<serde_json::Value> = fetch(&client, &format!("{from}/now")).await.ok().flatten().and_then(|body| serde_json::from_slice(&body).ok());
            if let Some(now) = &now {
                if now["tv_want"].as_bool() == Some(true) {
                    hub.tv_wanted.store(unix(), Ordering::Relaxed);
                }
                if next == 0 && now["live"].as_bool() == Some(true) {
                    next = now["seq"].as_u64().unwrap_or(0).saturating_sub(2).max(now["first"].as_u64().unwrap_or(0));
                }
            }
            if next == 0 {
                tokio::time::sleep(Duration::from_secs(1)).await;
                continue;
            }
        }
        match stretch(&client, &from, next).await {
            Ok(Some(found)) => {
                hub.push(found);
                if let Ok(mut state) = hub.now.write() {
                    state.at = unix() as f64;
                }
                (next, misses) = (next + 1, 0);
            }
            // Not written yet, which at the newest of the feed is the usual answer; or the server is away.
            answer => {
                misses += 1;
                if misses > if answer.is_ok() { 20 } else { 6 } {
                    (next, misses) = (0, 0);
                }
                tokio::time::sleep(Duration::from_millis(if answer.is_ok() { 400 } else { 1000 })).await;
            }
        }
    }
}
