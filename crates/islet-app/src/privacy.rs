//! Privacy indicator: forwards camera and microphone use to the UI.
//!
//! Changes reach the UI as the `privacy-changed` event, with the apps that
//! just started when the island should pop up. The UI also calls
//! `privacy_state` once when it loads, since events sent before it listened
//! are lost. Every change gets a higher revision, so the UI can merge the
//! two even when they arrive out of order.

use std::sync::{Mutex, PoisonError};

use islet_core::privacy::{PrivacyChange, SensorApps};
use islet_windows::privacy::PrivacyWatcher;
use serde::Serialize;
use tauri::{AppHandle, Emitter as _, Manager as _, State};

/// Name of the event that carries a [`PrivacyPayload`] to the UI.
pub const PRIVACY_CHANGED: &str = "privacy-changed";

/// What the UI receives about camera and microphone use.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrivacyPayload {
    /// Increases with every change; the UI ignores anything older than
    /// what it has.
    revision: u64,
    /// The apps using each sensor now.
    apps: SensorApps,
    /// The apps that just started, when the island should pop up. Never
    /// set in `privacy_state`.
    started: Option<SensorApps>,
}

#[derive(Debug, Default)]
struct Current {
    revision: u64,
    apps: SensorApps,
}

/// Sensor use shared between the watcher thread and Tauri commands.
#[derive(Debug, Default)]
pub struct Privacy {
    /// Kept so the watcher runs for as long as the app.
    watcher: Mutex<Option<PrivacyWatcher>>,
    current: Mutex<Current>,
}

impl Privacy {
    /// Records `change` and returns the payload announcing it.
    fn record(&self, change: PrivacyChange) -> PrivacyPayload {
        // Only whole values are ever stored, so a panic elsewhere cannot
        // leave this half written.
        let mut current = self.current.lock().unwrap_or_else(PoisonError::into_inner);
        current.revision += 1;
        current.apps = change.reading;
        PrivacyPayload {
            revision: current.revision,
            apps: current.apps.clone(),
            started: change.started,
        }
    }

    fn snapshot(&self) -> PrivacyPayload {
        let current = self.current.lock().unwrap_or_else(PoisonError::into_inner);
        PrivacyPayload {
            revision: current.revision,
            apps: current.apps.clone(),
            started: None,
        }
    }
}

/// Starts following camera and microphone use. If Windows keeps no
/// records of it, the island keeps working without the indicator.
pub fn start(app: &AppHandle) {
    let handle = app.clone();
    let result = PrivacyWatcher::start(move |change| {
        let payload = handle.state::<Privacy>().record(change);
        if let Err(err) = handle.emit(PRIVACY_CHANGED, payload) {
            tracing::warn!(error = %err, "failed to send sensor use to the ui");
        }
    });

    match result {
        Ok(watcher) => {
            *app.state::<Privacy>()
                .watcher
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = Some(watcher);
            tracing::info!("watching camera and microphone use");
        }
        Err(err) => tracing::warn!(error = %err, "privacy indicator is unavailable"),
    }
}

/// Returns the apps using the camera and the microphone now.
#[tauri::command]
pub fn privacy_state(privacy: State<'_, Privacy>) -> PrivacyPayload {
    privacy.snapshot()
}
