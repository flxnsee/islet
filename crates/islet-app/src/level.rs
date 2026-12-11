//! Levels: forwards volume and brightness changes to the UI.
//!
//! Each change the user makes reaches the UI as a `level-changed` event
//! carrying an [`islet_core::level::Level`], and pops up the island. There
//! is no state command: the levels are only shown while they change, so a
//! UI that loads later has nothing to catch up on. The volume also goes to
//! the sound mark beside the clock, through [`crate::status`].

use std::sync::{Mutex, PoisonError};

use islet_core::level::Level;
use islet_core::status::SoundReading;
use islet_windows::brightness::BrightnessWatcher;
use islet_windows::volume::{VolumeChange, VolumeEvent, VolumeWatcher};
use tauri::{AppHandle, Emitter as _, Manager as _};

/// Name of the event that carries a [`Level`] to the UI.
pub const LEVEL_CHANGED: &str = "level-changed";

/// Keeps the watchers running for as long as the app.
#[derive(Debug, Default)]
pub struct Levels {
    volume: Mutex<Option<VolumeWatcher>>,
    brightness: Mutex<Option<BrightnessWatcher>>,
}

impl Levels {
    /// Changes the volume, if it can be followed.
    pub fn set_volume(&self, change: VolumeChange) {
        if let Some(watcher) = &*self.volume.lock().unwrap_or_else(PoisonError::into_inner) {
            watcher.set(change);
        }
    }
}

/// Starts following the volume and brightness. Either can be unavailable,
/// for example without an audio device; the island then just never shows
/// that popup.
pub fn start(app: &AppHandle) {
    let levels = app.state::<Levels>();

    match VolumeWatcher::start(volume_emitter(app)) {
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
    move |level| send(&handle, level)
}

/// A callback that pops up volume changes and keeps the sound mark
/// current.
fn volume_emitter(app: &AppHandle) -> impl Fn(VolumeEvent) + Send + 'static {
    let handle = app.clone();
    move |event| match event {
        VolumeEvent::Changed(level) => {
            crate::status::record_sound(&handle, SoundReading::from_level(level));
            send(&handle, level);
        }
        VolumeEvent::Current(level) => {
            crate::status::record_sound(&handle, level.and_then(SoundReading::from_level));
        }
    }
}

fn send(app: &AppHandle, level: Level) {
    if let Err(err) = app.emit(LEVEL_CHANGED, level) {
        tracing::warn!(error = %err, "failed to send level change to the ui");
    }
}
