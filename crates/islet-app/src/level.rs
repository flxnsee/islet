//! Levels: forwards volume and brightness changes to the UI.
//!
//! Each change the user makes reaches the UI as a `level-changed` event
//! carrying an [`islet_core::level::Level`], and pops up the island. There
//! is no state command: the levels are only shown while they change, so a
//! UI that loads later has nothing to catch up on.

use std::sync::{Mutex, PoisonError};

use islet_core::level::Level;
use islet_windows::brightness::BrightnessWatcher;
use islet_windows::volume::VolumeWatcher;
use tauri::{AppHandle, Emitter as _, Manager as _};

/// Name of the event that carries a [`Level`] to the UI.
pub const LEVEL_CHANGED: &str = "level-changed";

/// Keeps the watchers running for as long as the app.
#[derive(Debug, Default)]
pub struct Levels {
    volume: Mutex<Option<VolumeWatcher>>,
    brightness: Mutex<Option<BrightnessWatcher>>,
}

/// Starts following the volume and brightness. Either can be unavailable,
/// for example without an audio device; the island then just never shows
/// that popup.
pub fn start(app: &AppHandle) {
    let levels = app.state::<Levels>();

    match VolumeWatcher::start(emitter(app)) {
        Ok(watcher) => {
            *levels.volume.lock().unwrap_or_else(PoisonError::into_inner) = Some(watcher);
            tracing::info!("watching the volume");
        }
        Err(err) => tracing::warn!(error = %err, "volume changes are unavailable"),
    }

    match BrightnessWatcher::start(emitter(app)) {
        Ok(watcher) => {
            *levels
                .brightness
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = Some(watcher);
            tracing::info!("watching the brightness");
        }
        Err(err) => tracing::warn!(error = %err, "brightness changes are unavailable"),
    }
}

/// A callback that sends each level change to the UI.
fn emitter(app: &AppHandle) -> impl Fn(Level) + Send + 'static {
    let handle = app.clone();
    move |level| {
        if let Err(err) = handle.emit(LEVEL_CHANGED, level) {
            tracing::warn!(error = %err, "failed to send level change to the ui");
        }
    }
}
