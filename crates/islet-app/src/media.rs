//! Now-playing media: forwards the system's media session to the UI and
//! the UI's transport buttons back to the media app.
//!
//! Changes reach the UI as the `media-changed` event. The UI also calls
//! `media_state` once when it loads, since events sent before it listened
//! are lost. Every change gets a higher revision, so the UI can merge the
//! two even when they arrive out of order.

use std::sync::{Mutex, PoisonError};

use islet_core::media::{
    Artwork, MediaChange, MediaCommand, MediaControls, MediaSession, PlaybackStatus, Timeline,
};
use islet_windows::media::MediaWatcher;
use serde::Serialize;
use tauri::{AppHandle, Emitter as _, Manager as _, State};

/// Name of the event that carries a [`MediaPayload`] to the UI.
pub const MEDIA_CHANGED: &str = "media-changed";

/// What the UI receives about the current media session.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaPayload {
    /// Increases with every change; the UI ignores anything older than
    /// what it has.
    revision: u64,
    /// The session to show, or `None` to hide the media activity.
    session: Option<SessionView>,
    /// Whether `artwork` replaces the image the UI has. When `false`, the
    /// UI keeps its image and `artwork` is `None` to keep the event small.
    artwork_changed: bool,
    /// Album art as a `data:` URL.
    artwork: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SessionView {
    title: String,
    artist: String,
    album: String,
    status: PlaybackStatus,
    controls: MediaControls,
    /// Where playback is, or `None` if the app does not say.
    timeline: Option<Timeline>,
}

impl MediaPayload {
    fn new(revision: u64, session: Option<&MediaSession>, artwork_changed: bool) -> Self {
        let artwork = if artwork_changed {
            session
                .and_then(|s| s.artwork.as_ref())
                .map(Artwork::data_url)
        } else {
            None
        };
        Self {
            revision,
            session: session.map(|s| SessionView {
                title: s.track.title.clone(),
                artist: s.track.artist.clone(),
                album: s.track.album.clone(),
                status: s.status,
                controls: s.controls,
                timeline: s.timeline,
            }),
            artwork_changed,
            artwork,
        }
    }
}

#[derive(Debug, Default)]
struct Current {
    revision: u64,
    session: Option<MediaSession>,
}

/// Media state shared between the watcher thread and Tauri commands.
#[derive(Debug, Default)]
pub struct Media {
    /// `None` if the system media API is unavailable.
    watcher: Mutex<Option<MediaWatcher>>,
    current: Mutex<Current>,
}

impl Media {
    /// Records `change` and returns the payload announcing it.
    fn record(&self, change: MediaChange) -> MediaPayload {
        // Only whole values are ever stored, so a panic elsewhere cannot
        // leave this half written.
        let mut current = self.current.lock().unwrap_or_else(PoisonError::into_inner);
        current.revision += 1;
        current.session = change.session;
        MediaPayload::new(
            current.revision,
            current.session.as_ref(),
            change.artwork_changed,
        )
    }

    fn snapshot(&self) -> MediaPayload {
        let current = self.current.lock().unwrap_or_else(PoisonError::into_inner);
        MediaPayload::new(current.revision, current.session.as_ref(), true)
    }
}

/// Starts following the system's media session. If the system media API is
/// unavailable, the island keeps working without the media activity.
pub fn start(app: &AppHandle) {
    let handle = app.clone();
    let result = MediaWatcher::start(move |change| {
        crate::lyrics::follow(&handle, change.session.clone());
        let payload = handle.state::<Media>().record(change);
        if let Err(err) = handle.emit(MEDIA_CHANGED, payload) {
            tracing::warn!(error = %err, "failed to send media change to the ui");
        }
    });

    match result {
        Ok(watcher) => {
            *app.state::<Media>()
                .watcher
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = Some(watcher);
            tracing::info!("watching media sessions");
        }
        Err(err) => tracing::warn!(error = %err, "media controls are unavailable"),
    }
}

/// Returns the current media session, including its artwork.
#[tauri::command]
pub fn media_state(media: State<'_, Media>) -> MediaPayload {
    media.snapshot()
}

/// Sends a transport command to the current media session.
#[tauri::command]
pub fn media_command(media: State<'_, Media>, command: MediaCommand) -> Result<(), String> {
    let watcher = media.watcher.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(watcher) = watcher.as_ref() else {
        return Err("media controls are unavailable".to_owned());
    };
    watcher.send(command).map_err(|err| {
        tracing::warn!(error = %err, ?command, "failed to send media command");
        err.to_string()
    })
}
