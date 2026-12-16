//! Lyrics of the song playing, looked up on LRCLIB while the setting is on.
//!
//! Nothing is sent anywhere while "Find song lyrics" is off. While it is
//! on, the title, artist, album and length of each new song go to
//! lrclib.net, unless the lyrics cache already knows the song.
//!
//! One worker thread does the lookups, so songs are looked up one at a
//! time and in order. It sleeps while nothing changes. A new song waits a
//! moment before it is looked up, since players report the title and the
//! length one after the other. If the song changes while a lookup runs,
//! its answer is cached but not shown.
//!
//! Changes reach the UI as the `lyrics-changed` event, and the UI calls
//! `lyrics_state` once when it loads. Every change gets a higher revision.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use islet_core::lyrics::{CacheEntry, Lyrics, LyricsCache, Query, Record, pick};
use islet_core::media::MediaSession;
use reqwest::Url;
use serde::Serialize;
use tauri::{AppHandle, Emitter as _, Manager as _, State};

/// Name of the event that carries a [`LyricsPayload`] to the UI.
pub const LYRICS_CHANGED: &str = "lyrics-changed";

/// Where the lyrics come from.
const LRCLIB: &str = "https://lrclib.net/api";

/// How long a new song waits before it is looked up, for the rest of what
/// the player reports about it.
const SETTLE: Duration = Duration::from_millis(400);

/// How long one request to LRCLIB may take. Its exact lookup can take a
/// few seconds when it asks other sources first.
const TIMEOUT: Duration = Duration::from_secs(15);

/// How far the search of the current song has come.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LyricsStatus {
    /// The setting is off, or nothing is playing.
    Off,
    /// Looking the song up.
    Looking,
    /// Lyrics found.
    Found,
    /// LRCLIB has none for this song.
    Missing,
    /// The lookup failed, such as without a connection.
    Failed,
}

/// What the UI receives about the lyrics of the song playing.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricsPayload {
    /// Increases with every change; the UI ignores anything older.
    revision: u64,
    status: LyricsStatus,
    /// The title and artist the lyrics are for, as the player names
    /// them, so the UI can tell they belong to the song it shows.
    title: String,
    artist: String,
    lyrics: Option<Lyrics>,
}

impl LyricsPayload {
    fn off(revision: u64) -> Self {
        Self {
            revision,
            status: LyricsStatus::Off,
            title: String::new(),
            artist: String::new(),
            lyrics: None,
        }
    }
}

enum Message {
    /// The song playing changed, or stopped.
    Song(Option<MediaSession>),
    /// The setting changed.
    Enabled(bool),
}

/// Lyrics state shared between the worker and Tauri commands.
#[derive(Debug)]
pub struct LyricsState {
    tx: Mutex<Option<Sender<Message>>>,
    current: Mutex<LyricsPayload>,
}

impl Default for LyricsState {
    fn default() -> Self {
        Self {
            tx: Mutex::new(None),
            current: Mutex::new(LyricsPayload::off(0)),
        }
    }
}

impl LyricsState {
    fn send(&self, message: Message) {
        let tx = self.tx.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(tx) = tx.as_ref() {
            // The worker only goes away with the app.
            let _ = tx.send(message);
        }
    }
}

/// Starts the worker. Lyrics stay off if it cannot start.
pub fn start(app: &AppHandle, enabled: bool) {
    let Ok(dir) = crate::folders::cache(app) else {
        tracing::warn!("no cache folder: song lyrics are off");
        return;
    };
    let (tx, rx) = mpsc::channel();
    let handle = app.clone();
    let worker = Worker {
        app: handle,
        cache: LyricsCache::new(dir.join("lyrics")),
        client: None,
        enabled,
        song: None,
        shown: None,
    };
    let spawned = thread::Builder::new()
        .name("islet-lyrics".to_owned())
        .spawn(move || worker.run(&rx));
    match spawned {
        Ok(_) => {
            *app.state::<LyricsState>()
                .tx
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = Some(tx);
        }
        Err(err) => tracing::warn!(error = %err, "failed to start the lyrics thread"),
    }
}

/// Follows the song playing. Called with every media change.
pub fn follow(app: &AppHandle, session: Option<MediaSession>) {
    app.state::<LyricsState>().send(Message::Song(session));
}

/// Turns lookups on or off, after the setting changed.
pub fn set_enabled(app: &AppHandle, on: bool) {
    app.state::<LyricsState>().send(Message::Enabled(on));
}

/// Returns the lyrics of the song playing, as far as they are known.
#[tauri::command]
pub fn lyrics_state(state: State<'_, LyricsState>) -> LyricsPayload {
    state
        .current
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

struct Worker {
    app: AppHandle,
    cache: LyricsCache,
    /// Made on the first lookup, so Islet with lyrics off makes none.
    client: Option<reqwest::Client>,
    enabled: bool,
    song: Option<MediaSession>,
    /// The song whose lyrics the UI has, by cache key.
    shown: Option<String>,
}

impl Worker {
    fn run(mut self, rx: &Receiver<Message>) {
        while let Ok(message) = rx.recv() {
            self.take(message);
            // Wait for the rest of what the player reports.
            loop {
                match rx.recv_timeout(SETTLE) {
                    Ok(message) => self.take(message),
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
            self.settle(rx);
        }
    }

    fn take(&mut self, message: Message) {
        match message {
            Message::Song(song) => self.song = song,
            Message::Enabled(on) => self.enabled = on,
        }
    }

    /// The song to find lyrics for now, if any.
    fn wanted(&self) -> Option<Query> {
        if !self.enabled {
            return None;
        }
        let song = self.song.as_ref()?;
        Query::new(&song.track, song.timeline.map(|t| t.duration_ms))
    }

    /// Brings the UI to the song playing, looking it up if needed.
    fn settle(&mut self, rx: &Receiver<Message>) {
        loop {
            let Some(query) = self.wanted() else {
                if self.shown.take().is_some() {
                    self.publish(LyricsPayload::off);
                }
                return;
            };
            let key = query.cache_key();
            if self.shown.as_deref() == Some(key.as_str()) {
                return;
            }

            let (status, lyrics) = match self.cache.get(&query, now_secs()) {
                Some(entry) => found(entry.lyrics),
                None => {
                    self.publish_song(LyricsStatus::Looking, None);
                    self.look_up(&query)
                }
            };

            // A song that changed meanwhile gets its own turn.
            let mut changed = false;
            while let Ok(message) = rx.try_recv() {
                self.take(message);
                changed = true;
            }
            if changed && self.wanted().map(|q| q.cache_key()).as_deref() != Some(key.as_str()) {
                continue;
            }
            self.shown = Some(key);
            self.publish_song(status, lyrics);
            return;
        }
    }

    /// Asks LRCLIB about `query`'s song and caches what it says. A failed
    /// request is not cached, so the song is asked about again next time.
    fn look_up(&mut self, query: &Query) -> (LyricsStatus, Option<Lyrics>) {
        let client = match self.client() {
            Ok(client) => client,
            Err(err) => {
                tracing::warn!(error = %err, "failed to set up lyrics requests");
                return (LyricsStatus::Failed, None);
            }
        };
        match tauri::async_runtime::block_on(request(&client, query)) {
            Ok(record) => {
                let lyrics = record.as_ref().and_then(Record::lyrics);
                tracing::debug!(found = lyrics.is_some(), "looked up song lyrics");
                let entry = CacheEntry {
                    lyrics,
                    fetched_at: now_secs(),
                };
                if let Err(err) = self.cache.put(query, &entry) {
                    tracing::debug!(error = %err, "failed to cache song lyrics");
                }
                found(entry.lyrics)
            }
            Err(err) => {
                tracing::debug!(error = %err, "failed to look up song lyrics");
                (LyricsStatus::Failed, None)
            }
        }
    }

    fn client(&mut self) -> reqwest::Result<reqwest::Client> {
        if let Some(client) = &self.client {
            return Ok(client.clone());
        }
        let client = reqwest::Client::builder()
            // LRCLIB asks apps to say who they are.
            .user_agent(concat!(
                "Islet/",
                env!("CARGO_PKG_VERSION"),
                " (https://github.com/flxnsee/islet)"
            ))
            .timeout(TIMEOUT)
            .build()?;
        self.client = Some(client.clone());
        Ok(client)
    }

    /// Announces `status` and `lyrics` for the song playing, which is the
    /// one they were looked up for.
    fn publish_song(&self, status: LyricsStatus, lyrics: Option<Lyrics>) {
        let track = self
            .song
            .as_ref()
            .map(|song| song.track.clone())
            .unwrap_or_default();
        self.publish(|revision| LyricsPayload {
            revision,
            status,
            title: track.title,
            artist: track.artist,
            lyrics,
        });
    }

    fn publish(&self, payload: impl FnOnce(u64) -> LyricsPayload) {
        let state = self.app.state::<LyricsState>();
        let payload = {
            let mut current = state.current.lock().unwrap_or_else(PoisonError::into_inner);
            *current = payload(current.revision + 1);
            current.clone()
        };
        if let Err(err) = self.app.emit(LYRICS_CHANGED, payload) {
            tracing::warn!(error = %err, "failed to send lyrics to the ui");
        }
    }
}

fn found(lyrics: Option<Lyrics>) -> (LyricsStatus, Option<Lyrics>) {
    let status = if lyrics.is_some() {
        LyricsStatus::Found
    } else {
        LyricsStatus::Missing
    };
    (status, lyrics)
}

/// The record for `query`'s song: from the exact lookup if it can be used
/// and finds it, else from a search. `Ok(None)` if LRCLIB has none.
async fn request(client: &reqwest::Client, query: &Query) -> anyhow::Result<Option<Record>> {
    if let Some(params) = query.get_params() {
        let url = Url::parse_with_params(&format!("{LRCLIB}/get"), &params)?;
        let response = client.get(url).send().await?;
        if response.status() != reqwest::StatusCode::NOT_FOUND {
            let record: Record = response.error_for_status()?.json().await?;
            // The exact lookup only goes by the length to the second, so
            // its answer is checked like a search's.
            if let Some(record) = pick(std::slice::from_ref(&record), query) {
                return Ok(Some(record.clone()));
            }
        }
    }
    let url = Url::parse_with_params(&format!("{LRCLIB}/search"), &query.search_params())?;
    let records: Vec<Record> = client
        .get(url)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    Ok(pick(&records, query).cloned())
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}
