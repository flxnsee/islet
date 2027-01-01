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
//! the lookup is dropped, so the new song does not wait for a slow answer
//! about the old one.
//!
//! Changes reach the UI as the `lyrics-changed` event, and the UI calls
//! `lyrics_state` once when it loads. Every change gets a higher revision.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::settings::Config;
use futures_util::future::{AbortHandle, Abortable};
use islet_core::lyrics::{CacheEntry, Lyrics, LyricsCache, Query, Record, pick};
use islet_core::media::MediaSession;
use reqwest::Url;
use serde::Serialize;
use serde::de::DeserializeOwned;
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

/// Largest answer of LRCLIB that is read. A search finds up to 20 songs of
/// a few kilobytes each, but anyone can add songs to it.
const MAX_ANSWER_BYTES: usize = 4 * 1024 * 1024;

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
    SettingChanged,
}

/// The lookup that runs, and the song it has to be for.
#[derive(Debug, Default)]
struct Lookups {
    /// The [`Query::cache_key`] of the song playing, which can be ahead of
    /// the worker while it waits for an answer.
    playing: Option<String>,
    job: Option<AbortHandle>,
}

impl Lookups {
    /// Follows the song playing, dropping a lookup for another one.
    fn play(&mut self, key: Option<String>) {
        if self.playing != key {
            self.playing = key;
            self.cancel();
        }
    }

    /// Lets `job` look up the song with `key`, unless another one plays by
    /// now.
    fn admit(&mut self, key: &str, job: &AbortHandle) -> bool {
        let playing = self.playing.as_deref() == Some(key);
        if playing {
            self.job = Some(job.clone());
        }
        playing
    }

    fn cancel(&mut self) {
        if let Some(job) = self.job.take() {
            job.abort();
        }
    }
}

/// Lyrics state shared between the worker and Tauri commands.
#[derive(Debug)]
pub struct LyricsState {
    tx: Mutex<Option<Sender<Message>>>,
    current: Mutex<LyricsPayload>,
    lookups: Mutex<Lookups>,
}

impl Default for LyricsState {
    fn default() -> Self {
        Self {
            tx: Mutex::new(None),
            lookups: Mutex::new(Lookups::default()),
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
pub fn start(app: &AppHandle) {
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
    let state = app.state::<LyricsState>();
    let key = session.as_ref().and_then(query_for).map(|q| q.cache_key());
    let mut lookups = state.lookups.lock().unwrap_or_else(PoisonError::into_inner);
    lookups.play(key);
    // Sent under the lock, so the worker gets songs in the order they are
    // noted here.
    state.send(Message::Song(session));
}

/// Turns lookups on or off, after the setting changed.
pub fn refresh(app: &AppHandle) {
    let state = app.state::<LyricsState>();
    // Wake a blocked lookup immediately, including while /get is pending.
    // Read the current setting under the same lock as request admission.
    let mut lookups = state.lookups.lock().unwrap_or_else(PoisonError::into_inner);
    if !app.state::<Config>().settings().lyrics.find {
        lookups.cancel();
    }
    drop(lookups);
    state.send(Message::SettingChanged);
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

/// What to look for while `song` plays.
fn query_for(song: &MediaSession) -> Option<Query> {
    Query::new(&song.track, song.timeline.map(|t| t.duration_ms))
}

/// A cache hit may still need a fresh UI event when the player edits
/// the title or artist. Looking replaces any previously published result.
#[derive(Debug, PartialEq, Eq)]
enum Shown {
    Looking,
    Ready {
        key: String,
        title: String,
        artist: String,
    },
}

impl Shown {
    fn begin(current: &mut Option<Self>, key: &str, track: &islet_core::media::Track) -> bool {
        if matches!(current, Some(Self::Ready {key: old, title, artist}) if old == key && title == &track.title && artist == &track.artist)
        {
            return false;
        }
        *current = Some(Self::Looking);
        true
    }

    fn ready(key: String, track: &islet_core::media::Track) -> Self {
        Self::Ready {
            key,
            title: track.title.clone(),
            artist: track.artist.clone(),
        }
    }
}

struct Worker {
    app: AppHandle,
    cache: LyricsCache,
    /// Made on the first lookup, so Islet with lyrics off makes none.
    client: Option<reqwest::Client>,
    song: Option<MediaSession>,
    shown: Option<Shown>,
}

impl Worker {
    fn run(mut self, rx: &Receiver<Message>) {
        while let Ok(message) = rx.recv() {
            self.take(message);
            if !self.take_rest(rx) {
                return;
            }
            self.settle(rx);
        }
    }

    /// Waits for the rest of what the player reports. Returns whether the
    /// app still runs.
    fn take_rest(&mut self, rx: &Receiver<Message>) -> bool {
        loop {
            match rx.recv_timeout(SETTLE) {
                Ok(message) => self.take(message),
                Err(RecvTimeoutError::Timeout) => return true,
                Err(RecvTimeoutError::Disconnected) => return false,
            }
        }
    }

    fn take(&mut self, message: Message) {
        match message {
            Message::Song(song) => self.song = song,
            Message::SettingChanged => {}
        }
    }

    /// The song to find lyrics for now, if any.
    fn wanted(&self) -> Option<Query> {
        if !self.app.state::<Config>().settings().lyrics.find {
            return None;
        }
        query_for(self.song.as_ref()?)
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
            let Some(song) = &self.song else { return };
            if !Shown::begin(&mut self.shown, &key, &song.track) {
                return;
            }

            let (status, lyrics) = match self.cache.get(&query, now_secs()) {
                Some(entry) => found(entry.lyrics),
                None => {
                    self.publish_song(LyricsStatus::Looking, None);
                    let Some(result) = self.look_up(&query) else {
                        // Skipping through songs asks only about the one
                        // it stops at.
                        if !self.take_rest(rx) {
                            return;
                        }
                        continue;
                    };
                    result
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
            self.shown = self.song.as_ref().map(|s| Shown::ready(key, &s.track));
            self.publish_song(status, lyrics);
            return;
        }
    }

    /// Asks LRCLIB about `query`'s song and caches what it says. A failed
    /// request is not cached, so the song is asked about again next time.
    /// `None` if the lookup was dropped, for another song or the setting.
    fn look_up(&mut self, query: &Query) -> Option<(LyricsStatus, Option<Lyrics>)> {
        let client = match self.client() {
            Ok(client) => client,
            Err(err) => {
                tracing::warn!(error = %err, "failed to set up lyrics requests");
                return Some((LyricsStatus::Failed, None));
            }
        };
        let state = self.app.state::<LyricsState>();
        let (job, registration) = AbortHandle::new_pair();
        {
            let mut lookups = state.lookups.lock().unwrap_or_else(PoisonError::into_inner);
            if !self.app.state::<Config>().settings().lyrics.find
                || !lookups.admit(&query.cache_key(), &job)
            {
                return None;
            }
        }
        let result = tauri::async_runtime::block_on(Abortable::new(
            request(&client, query, &job, LRCLIB),
            registration,
        ));
        state
            .lookups
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .job = None;
        if job.is_aborted() {
            return None;
        }
        Some(match result.ok()? {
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
        })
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
async fn request(
    client: &reqwest::Client,
    query: &Query,
    job: &AbortHandle,
    base: &str,
) -> anyhow::Result<Option<Record>> {
    if let Some(params) = query.get_params() {
        let url = Url::parse_with_params(&format!("{base}/get"), &params)?;
        ensure_allowed(job)?;
        let response = client.get(url).send().await?;
        if response.status() != reqwest::StatusCode::NOT_FOUND {
            let record: Record = read_json(response.error_for_status()?).await?;
            // The exact lookup only goes by the length to the second, so
            // its answer is checked like a search's.
            if let Some(record) = pick(std::slice::from_ref(&record), query) {
                return Ok(Some(record.clone()));
            }
        }
    }
    let url = Url::parse_with_params(&format!("{base}/search"), &query.search_params())?;
    ensure_allowed(job)?;
    let response = client.get(url).send().await?;
    let records: Vec<Record> = read_json(response.error_for_status()?).await?;
    Ok(pick(&records, query).cloned())
}

/// The JSON of `response`, if it is no larger than [`MAX_ANSWER_BYTES`].
async fn read_json<T: DeserializeOwned>(mut response: reqwest::Response) -> anyhow::Result<T> {
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        anyhow::ensure!(
            body.len() + chunk.len() <= MAX_ANSWER_BYTES,
            "the answer is too large"
        );
        body.extend_from_slice(&chunk);
    }
    Ok(serde_json::from_slice(&body)?)
}

fn ensure_allowed(job: &AbortHandle) -> anyhow::Result<()> {
    anyhow::ensure!(!job.is_aborted(), "lookup dropped");
    Ok(())
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;
    use islet_core::media::Track;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;

    fn track(title: &str) -> Track {
        Track {
            title: title.into(),
            artist: "Artist".into(),
            album: "Album".into(),
        }
    }

    #[test]
    fn returning_to_a_while_b_is_loading_republishes_a() {
        let a = track("A");
        let mut shown = Some(Shown::ready("a".into(), &a));
        assert!(!Shown::begin(&mut shown, "a", &a));
        assert!(Shown::begin(&mut shown, "b", &track("B")));
        assert!(Shown::begin(&mut shown, "a", &a));
    }

    #[test]
    fn a_player_title_edit_needs_an_event_even_on_a_cache_hit() {
        let a = track("A");
        let updated = track("A (Official Video)");
        let key = |track: &Track| Query::new(track, None).expect("query").cache_key();
        assert_eq!(key(&a), key(&updated));
        let mut shown = Some(Shown::ready(key(&a), &a));
        assert!(Shown::begin(&mut shown, &key(&updated), &updated));
    }

    #[test]
    fn another_song_drops_a_lookup_that_is_still_waiting() {
        let lookups = Mutex::new(Lookups::default());
        let (job, registration) = AbortHandle::new_pair();
        let mut current = lookups.lock().expect("lock");
        current.play(Some("a".to_owned()));
        assert!(current.admit("a", &job));
        // The same song again, such as after a pause, changes nothing.
        current.play(Some("a".to_owned()));
        assert!(!job.is_aborted());
        drop(current);

        thread::scope(|scope| {
            scope.spawn(|| {
                thread::sleep(Duration::from_millis(50));
                lookups.lock().expect("lock").play(Some("b".to_owned()));
            });
            // An answer that never comes: this only ends if it is dropped.
            let waiting = Abortable::new(std::future::pending::<()>(), registration);
            assert!(tauri::async_runtime::block_on(waiting).is_err());
        });
    }

    #[test]
    fn a_lookup_does_not_start_for_a_song_that_was_skipped() {
        let mut lookups = Lookups::default();
        let (job, _) = AbortHandle::new_pair();
        lookups.play(Some("a".to_owned()));
        lookups.play(Some("b".to_owned()));
        assert!(!lookups.admit("a", &job));
        assert!(lookups.admit("b", &job));
        lookups.play(None);
        assert!(job.is_aborted(), "nothing plays");
    }

    #[test]
    fn revoking_access_during_exact_lookup_prevents_fallback() -> anyhow::Result<()> {
        crate::install_crypto_provider();
        let server = TcpListener::bind("127.0.0.1:0")?;
        let base = format!("http://{}", server.local_addr()?);
        let (job, _) = AbortHandle::new_pair();
        let cancel = job.clone();
        let client = reqwest::Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(4))
            .build()?;
        let query = Query::new(&track("A"), Some(90_000)).expect("query");
        let responder = thread::spawn(move || -> anyhow::Result<()> {
            let (mut stream, _) = server.accept()?;
            let mut lines = BufReader::new(&stream).lines();
            assert!(lines.next().expect("request")?.starts_with("GET /get?"));
            for line in lines {
                if line?.is_empty() {
                    break;
                }
            }
            cancel.abort();
            stream.write_all(
                b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            )?;
            Ok(())
        });
        // Exercise the guard even when the HTTP future itself isn't dropped.
        let result = tauri::async_runtime::block_on(request(&client, &query, &job, &base));
        responder.join().expect("server")?;
        assert_eq!(result.expect_err("cancelled").to_string(), "lookup dropped");
        Ok(())
    }

    #[test]
    fn stops_reading_an_answer_that_is_too_large() -> anyhow::Result<()> {
        crate::install_crypto_provider();
        let server = TcpListener::bind("127.0.0.1:0")?;
        let base = format!("http://{}", server.local_addr()?);
        let client = reqwest::Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(10))
            .build()?;
        // Without a length, only a search is asked for.
        let query = Query::new(&track("A"), None).expect("query");
        let responder = thread::spawn(move || -> anyhow::Result<usize> {
            let (mut stream, _) = server.accept()?;
            for line in BufReader::new(&stream).lines() {
                if line?.is_empty() {
                    break;
                }
            }
            stream.write_all(b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n[")?;
            // Goes on until the other side hangs up.
            let spaces = [b' '; 64 * 1024];
            for sent in 0..1_000 {
                if stream.write_all(&spaces).is_err() {
                    return Ok(sent * spaces.len());
                }
            }
            anyhow::bail!("all of it was read")
        });
        let (job, _) = AbortHandle::new_pair();
        let result = tauri::async_runtime::block_on(request(&client, &query, &job, &base));
        assert_eq!(
            result.expect_err("too large").to_string(),
            "the answer is too large"
        );
        assert!(responder.join().expect("server")? >= MAX_ANSWER_BYTES);
        Ok(())
    }

    #[test]
    fn disclosure_lists_the_fields_of_an_exact_lookup() {
        let settings = include_str!("../../../ui/settings.html");
        let hint = settings
            .lines()
            .find(|line| line.contains("lrclib.net"))
            .expect("lyrics hint");
        for field in ["title", "artist", "album", "duration"] {
            assert!(hint.contains(field), "{field}");
        }
    }
}
