//! Status: forwards the network, sound and input language to the marks
//! beside the clock, and opens the Windows panels behind them.
//!
//! Changes reach the UI as the `status-changed` event. The UI also calls
//! `status_state` once when it loads, since events sent before it
//! listened are lost. Every change gets a higher revision, so the UI can
//! merge the two even when they arrive out of order. The sound comes from
//! the volume watcher in [`crate::level`].

use std::sync::{Mutex, PoisonError};

use islet_core::status::{InputLanguage, NetworkReading, ShellPanel, SoundReading};
use islet_windows::language::LanguageWatcher;
use islet_windows::network::NetworkWatcher;
use serde::Serialize;
use tauri::{AppHandle, Emitter as _, Manager as _, State};

/// Name of the event that carries a [`StatusPayload`] to the UI.
pub const STATUS_CHANGED: &str = "status-changed";

/// What the UI receives about the network, sound and input language.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusPayload {
    /// Increases with every change; the UI ignores anything older than
    /// what it has.
    revision: u64,
    /// `None` until the network is first read, or if it cannot be.
    network: Option<NetworkReading>,
    /// `None` until the volume is first read, or without an output device.
    sound: Option<SoundReading>,
    /// `None` until the language is first read, or while only one
    /// keyboard layout is installed.
    language: Option<InputLanguage>,
}

#[derive(Debug, Default)]
struct Current {
    revision: u64,
    network: Option<NetworkReading>,
    sound: Option<SoundReading>,
    language: Option<InputLanguage>,
}

impl Current {
    fn payload(&self) -> StatusPayload {
        StatusPayload {
            revision: self.revision,
            network: self.network.clone(),
            sound: self.sound,
            language: self.language.clone(),
        }
    }
}

/// Status shared between the watcher threads and Tauri commands.
#[derive(Debug, Default)]
pub struct Status {
    /// Kept so the watcher runs for as long as the app.
    watcher: Mutex<Option<NetworkWatcher>>,
    /// Kept so the watcher runs for as long as the app.
    language: Mutex<Option<LanguageWatcher>>,
    current: Mutex<Current>,
}

impl Status {
    /// Applies `change` and returns the payload announcing it, or `None`
    /// if nothing changed.
    fn record(&self, change: impl FnOnce(&mut Current) -> bool) -> Option<StatusPayload> {
        // Only whole values are ever stored, so a panic elsewhere cannot
        // leave this half written.
        let mut current = self.current.lock().unwrap_or_else(PoisonError::into_inner);
        if !change(&mut current) {
            return None;
        }
        current.revision += 1;
        Some(current.payload())
    }

    fn snapshot(&self) -> StatusPayload {
        self.current
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .payload()
    }
}

/// Starts following the network and the input language. If either cannot
/// be followed, the island keeps working without its mark.
pub fn start(app: &AppHandle) {
    start_network(app);
    start_language(app);
}

fn start_language(app: &AppHandle) {
    let handle = app.clone();
    let result = LanguageWatcher::start(move |language| {
        let payload = handle.state::<Status>().record(|current| {
            let changed = current.language != language;
            current.language = language;
            changed
        });
        send(&handle, payload);
    });

    match result {
        Ok(watcher) => {
            *app.state::<Status>()
                .language
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = Some(watcher);
            tracing::info!("watching the input language");
        }
        Err(err) => tracing::warn!(error = %err, "the input language is unavailable"),
    }
}

fn start_network(app: &AppHandle) {
    let handle = app.clone();
    let result = NetworkWatcher::start(move |reading| {
        let payload = handle.state::<Status>().record(|current| {
            let changed = current.network.as_ref() != Some(&reading);
            current.network = Some(reading);
            changed
        });
        send(&handle, payload);
    });

    match result {
        Ok(watcher) => {
            *app.state::<Status>()
                .watcher
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = Some(watcher);
            tracing::info!("watching the network");
        }
        Err(err) => tracing::warn!(error = %err, "network status is unavailable"),
    }
}

/// Records the master volume for the sound mark.
pub fn record_sound(app: &AppHandle, sound: Option<SoundReading>) {
    let payload = app.state::<Status>().record(|current| {
        let changed = current.sound != sound;
        current.sound = sound;
        changed
    });
    send(app, payload);
}

fn send(app: &AppHandle, payload: Option<StatusPayload>) {
    if let Some(payload) = payload
        && let Err(err) = app.emit(STATUS_CHANGED, payload)
    {
        tracing::warn!(error = %err, "failed to send status change to the ui");
    }
}

/// Returns the latest network and sound.
#[tauri::command]
pub fn status_state(status: State<'_, Status>) -> StatusPayload {
    status.snapshot()
}

/// Opens a Windows panel, such as quick settings.
#[tauri::command]
pub fn open_panel(panel: ShellPanel) -> Result<(), String> {
    islet_windows::shell::open(panel).map_err(|err| {
        tracing::warn!(error = %err, "failed to open a windows panel");
        err.to_string()
    })
}
