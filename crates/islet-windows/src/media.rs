//! Now-playing media through the system media transport controls.
//!
//! Windows keeps a list of media sessions (music players, browsers, video
//! apps) and picks a current one, the same one its own media flyout shows.
//! `GlobalSystemMediaTransportControlsSessionManager` exposes it as a
//! documented WinRT API, so this reads metadata and sends play, pause and
//! skip commands without touching the media app's process.
//!
//! All WinRT calls run on one worker thread. System events only post a
//! message to it, so nothing is polled and the thread sleeps while nothing
//! changes. Bursts of events, which apps send while a new track loads, are
//! merged into one refresh.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use islet_core::media::{
    Artwork, MAX_ARTWORK_BYTES, MediaChange, MediaCommand, MediaControls, MediaSession, MediaState,
    PlaybackStatus, Track,
};
use windows::Foundation::TypedEventHandler;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session,
    GlobalSystemMediaTransportControlsSessionManager as SessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as SystemStatus,
};
use windows::Storage::Streams::{Buffer, DataReader, InputStreamOptions};
use windows::core::HSTRING;

/// How long to wait for more events after the first one before refreshing.
const SETTLE: Duration = Duration::from_millis(60);

/// Errors from starting the media watcher.
#[derive(Debug, thiserror::Error)]
pub enum MediaError {
    #[error("the system media session manager is unavailable")]
    Unavailable(#[source] windows::core::Error),
    #[error("failed to subscribe to media session changes")]
    Subscribe(#[source] windows::core::Error),
    #[error("failed to start the media thread")]
    Thread(#[source] std::io::Error),
    #[error("the media thread stopped")]
    Stopped,
}

enum Message {
    SessionChanged,
    PropertiesChanged,
    PlaybackChanged,
    Command(MediaCommand),
    Shutdown,
}

/// Watches the system's current media session and controls it.
///
/// Dropping the watcher stops the worker thread and unsubscribes from all
/// system events.
#[derive(Debug)]
pub struct MediaWatcher {
    tx: Sender<Message>,
}

impl MediaWatcher {
    /// Starts watching. `on_change` runs on the worker thread with the
    /// current state right away, then whenever what the island shows
    /// changes.
    ///
    /// # Errors
    ///
    /// Returns an error if the system media API is unavailable or its
    /// events cannot be subscribed to.
    pub fn start(on_change: impl Fn(MediaChange) + Send + 'static) -> Result<Self, MediaError> {
        let (tx, rx) = mpsc::channel();
        let (ready_tx, ready_rx) = mpsc::channel();
        let worker_tx = tx.clone();
        thread::Builder::new()
            .name("islet-media".to_owned())
            .spawn(move || match Worker::new(worker_tx, on_change) {
                Ok(worker) => {
                    let _ = ready_tx.send(Ok(()));
                    worker.run(&rx);
                }
                Err(err) => {
                    let _ = ready_tx.send(Err(err));
                }
            })
            .map_err(MediaError::Thread)?;
        ready_rx.recv().map_err(|_| MediaError::Stopped)??;
        Ok(Self { tx })
    }

    /// Sends `command` to the current media session. It runs on the worker
    /// thread; failures are logged, since media apps may refuse commands.
    ///
    /// # Errors
    ///
    /// Returns an error if the worker thread has stopped.
    pub fn send(&self, command: MediaCommand) -> Result<(), MediaError> {
        self.tx
            .send(Message::Command(command))
            .map_err(|_| MediaError::Stopped)
    }
}

impl Drop for MediaWatcher {
    fn drop(&mut self) {
        let _ = self.tx.send(Message::Shutdown);
    }
}

/// Event subscriptions on one session, removed when dropped.
struct SessionHooks {
    session: Session,
    properties: i64,
    playback: i64,
}

impl SessionHooks {
    fn attach(session: Session, tx: &Sender<Message>) -> windows::core::Result<Self> {
        let properties =
            session.MediaPropertiesChanged(&notify(tx, || Message::PropertiesChanged))?;
        let playback = match session.PlaybackInfoChanged(&notify(tx, || Message::PlaybackChanged)) {
            Ok(token) => token,
            Err(err) => {
                let _ = session.RemoveMediaPropertiesChanged(properties);
                return Err(err);
            }
        };
        Ok(Self {
            session,
            properties,
            playback,
        })
    }
}

impl Drop for SessionHooks {
    fn drop(&mut self) {
        let _ = self.session.RemoveMediaPropertiesChanged(self.properties);
        let _ = self.session.RemovePlaybackInfoChanged(self.playback);
    }
}

/// An event handler that only posts `message()` to the worker.
fn notify<S, A>(
    tx: &Sender<Message>,
    message: impl Fn() -> Message + Send + Sync + 'static,
) -> TypedEventHandler<S, A>
where
    S: windows::core::RuntimeType + 'static,
    A: windows::core::RuntimeType + 'static,
{
    let tx = tx.clone();
    TypedEventHandler::new(move |_, _| {
        // The worker is gone only while shutting down; nothing to do then.
        let _ = tx.send(message());
        Ok(())
    })
}

/// Which parts of the session to read again.
#[derive(Debug, Default, Clone, Copy)]
struct Pending {
    session: bool,
    properties: bool,
    playback: bool,
}

impl Pending {
    fn any(self) -> bool {
        self.session || self.properties || self.playback
    }
}

struct Worker<F> {
    tx: Sender<Message>,
    manager: SessionManager,
    manager_token: i64,
    hooks: Option<SessionHooks>,
    state: MediaState,
    track: Option<(Track, Option<Artwork>)>,
    on_change: F,
}

impl<F: Fn(MediaChange)> Worker<F> {
    fn new(tx: Sender<Message>, on_change: F) -> Result<Self, MediaError> {
        let manager = SessionManager::RequestAsync()
            .and_then(|op| op.join())
            .map_err(MediaError::Unavailable)?;
        let manager_token = manager
            .CurrentSessionChanged(&notify(&tx, || Message::SessionChanged))
            .map_err(MediaError::Subscribe)?;
        Ok(Self {
            tx,
            manager,
            manager_token,
            hooks: None,
            state: MediaState::default(),
            track: None,
            on_change,
        })
    }

    fn run(mut self, rx: &Receiver<Message>) {
        self.refresh(Pending {
            session: true,
            properties: true,
            playback: true,
        });

        while let Ok(message) = rx.recv() {
            let mut pending = Pending::default();
            if !self.handle(message, &mut pending) {
                return;
            }
            if !pending.any() {
                continue;
            }
            // Wait briefly for the rest of a burst, still running commands
            // right away so buttons feel instant.
            let deadline = Instant::now() + SETTLE;
            loop {
                let left = deadline.saturating_duration_since(Instant::now());
                match rx.recv_timeout(left) {
                    Ok(message) => {
                        if !self.handle(message, &mut pending) {
                            return;
                        }
                    }
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
            self.refresh(pending);
        }
    }

    /// Records or runs one message. Returns `false` on shutdown.
    fn handle(&self, message: Message, pending: &mut Pending) -> bool {
        match message {
            Message::SessionChanged => pending.session = true,
            Message::PropertiesChanged => pending.properties = true,
            Message::PlaybackChanged => pending.playback = true,
            Message::Command(command) => self.command(command),
            Message::Shutdown => return false,
        }
        true
    }

    fn command(&self, command: MediaCommand) {
        let Some(hooks) = &self.hooks else {
            tracing::debug!(?command, "no media session to control");
            return;
        };
        let session = &hooks.session;
        let request = match command {
            MediaCommand::Play => session.TryPlayAsync(),
            MediaCommand::Pause => session.TryPauseAsync(),
            MediaCommand::TogglePlayPause => session.TryTogglePlayPauseAsync(),
            MediaCommand::Next => session.TrySkipNextAsync(),
            MediaCommand::Previous => session.TrySkipPreviousAsync(),
        };
        match request.and_then(|op| op.join()) {
            Ok(true) => tracing::debug!(?command, "media command sent"),
            Ok(false) => tracing::debug!(?command, "media app declined the command"),
            Err(err) => tracing::warn!(?command, error = %err, "media command failed"),
        }
    }

    fn refresh(&mut self, pending: Pending) {
        let mut pending = pending;
        if pending.session {
            self.rehook();
            pending.properties = true;
        }

        let session = self.hooks.as_ref().map(|hooks| hooks.session.clone());
        let snapshot = match session {
            None => {
                self.track = None;
                None
            }
            Some(session) => match self.read(&session, pending.properties) {
                Ok(snapshot) => Some(snapshot),
                Err(err) => {
                    // Apps briefly fail these calls while switching tracks.
                    // The event that follows will refresh again.
                    tracing::debug!(error = %err, "failed to read the media session");
                    return;
                }
            },
        };

        if let Some(change) = self.state.update(snapshot) {
            tracing::debug!(
                title = change.session.as_ref().map(|s| s.track.title.as_str()),
                status = ?change.session.as_ref().map(|s| s.status),
                artwork_changed = change.artwork_changed,
                "media changed"
            );
            (self.on_change)(change);
        }
    }

    /// Moves the event subscriptions to the system's current session.
    fn rehook(&mut self) {
        self.hooks = None;
        let session = match self.manager.GetCurrentSession() {
            Ok(session) => session,
            // A null session (no media app) comes back as an empty error.
            Err(err) if err.code().is_ok() => return,
            Err(err) => {
                tracing::warn!(error = %err, "failed to get the current media session");
                return;
            }
        };
        if let Ok(app) = session.SourceAppUserModelId() {
            tracing::debug!(app = %app.display(), "media session changed");
        }
        match SessionHooks::attach(session, &self.tx) {
            Ok(hooks) => self.hooks = Some(hooks),
            Err(err) => tracing::warn!(error = %err, "failed to watch the media session"),
        }
    }

    /// Reads a snapshot of `session`. Track text and artwork are only read
    /// again when `properties` changed, since that is the expensive part.
    fn read(&mut self, session: &Session, properties: bool) -> windows::core::Result<MediaSession> {
        if properties {
            // If reading it fails, the old track must not stand in for the
            // new one: it may even be from another app.
            self.track = None;
        }
        if self.track.is_none() {
            let props = session.TryGetMediaPropertiesAsync()?.join()?;
            let track = Track {
                title: text(props.Title()),
                artist: text(props.Artist()),
                album: text(props.AlbumTitle()),
            };
            let artwork = match props.Thumbnail() {
                Ok(thumbnail) => read_artwork(&thumbnail).unwrap_or_else(|err| {
                    tracing::debug!(error = %err, "failed to read album art");
                    None
                }),
                Err(_) => None,
            };
            self.track = Some((track, artwork));
        }

        let info = session.GetPlaybackInfo()?;
        let status = match info.PlaybackStatus()? {
            SystemStatus::Playing => PlaybackStatus::Playing,
            SystemStatus::Paused => PlaybackStatus::Paused,
            _ => PlaybackStatus::Stopped,
        };
        let controls = info
            .Controls()
            .map(|c| MediaControls {
                play: c.IsPlayEnabled().unwrap_or(false),
                pause: c.IsPauseEnabled().unwrap_or(false),
                next: c.IsNextEnabled().unwrap_or(false),
                previous: c.IsPreviousEnabled().unwrap_or(false),
            })
            .unwrap_or_default();

        let (track, artwork) = self.track.clone().unwrap_or_default();
        Ok(MediaSession {
            track,
            status,
            controls,
            artwork,
        })
    }
}

impl<F> Drop for Worker<F> {
    fn drop(&mut self) {
        self.hooks = None;
        let _ = self.manager.RemoveCurrentSessionChanged(self.manager_token);
    }
}

fn text(value: windows::core::Result<HSTRING>) -> String {
    value.map(|s| s.to_string_lossy()).unwrap_or_default()
}

/// Reads the thumbnail into memory. Returns `Ok(None)` if it is too large
/// or not a supported image.
fn read_artwork(
    thumbnail: &windows::Storage::Streams::IRandomAccessStreamReference,
) -> windows::core::Result<Option<Artwork>> {
    let stream = thumbnail.OpenReadAsync()?.join()?;
    let size = stream.Size()?;
    let Ok(size) = u32::try_from(size) else {
        return Ok(None);
    };
    if size == 0 || size as usize > MAX_ARTWORK_BYTES {
        return Ok(None);
    }
    let buffer = Buffer::Create(size)?;
    let filled = stream
        .ReadAsync(&buffer, size, InputStreamOptions::None)?
        .join()?;
    let reader = DataReader::FromBuffer(&filled)?;
    let mut bytes = vec![0; reader.UnconsumedBufferLength()? as usize];
    reader.ReadBytes(&mut bytes)?;
    Ok(Artwork::from_bytes(bytes))
}
