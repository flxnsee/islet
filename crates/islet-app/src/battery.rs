//! Battery: forwards the system battery to the UI.
//!
//! Changes reach the UI as the `battery-changed` event, with an alert when
//! the island should pop up. The UI also calls `battery_state` once when it
//! loads, since events sent before it listened are lost. Every change gets
//! a higher revision, so the UI can merge the two even when they arrive out
//! of order.

use std::sync::{Mutex, PoisonError};

use islet_core::battery::{BatteryAlert, BatteryChange, BatteryReading};
use islet_windows::battery::BatteryWatcher;
use serde::Serialize;
use tauri::{AppHandle, Emitter as _, Manager as _, State};

/// Name of the event that carries a [`BatteryPayload`] to the UI.
pub const BATTERY_CHANGED: &str = "battery-changed";

/// What the UI receives about the battery.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatteryPayload {
    /// Increases with every change; the UI ignores anything older than
    /// what it has.
    revision: u64,
    /// The latest reading, or `None` if the system has no battery.
    battery: Option<BatteryReading>,
    /// Set when the island should pop up. Never set in `battery_state`.
    alert: Option<BatteryAlert>,
}

#[derive(Debug, Default)]
struct Current {
    revision: u64,
    reading: Option<BatteryReading>,
}

/// Battery state shared between the watcher thread and Tauri commands.
#[derive(Debug, Default)]
pub struct Battery {
    /// Kept so the watcher runs for as long as the app.
    watcher: Mutex<Option<BatteryWatcher>>,
    current: Mutex<Current>,
}

impl Battery {
    /// Records `change` and returns the payload announcing it.
    fn record(&self, change: BatteryChange) -> BatteryPayload {
        // Only whole values are ever stored, so a panic elsewhere cannot
        // leave this half written.
        let mut current = self.current.lock().unwrap_or_else(PoisonError::into_inner);
        current.revision += 1;
        current.reading = change.reading;
        BatteryPayload {
            revision: current.revision,
            battery: current.reading,
            alert: change.alert,
        }
    }

    fn snapshot(&self) -> BatteryPayload {
        let current = self.current.lock().unwrap_or_else(PoisonError::into_inner);
        BatteryPayload {
            revision: current.revision,
            battery: current.reading,
            alert: None,
        }
    }
}

/// Starts following the system battery. If the power API is unavailable,
/// the island keeps working without the battery activity.
pub fn start(app: &AppHandle) {
    let handle = app.clone();
    let result = BatteryWatcher::start(move |change| {
        let payload = handle.state::<Battery>().record(change);
        if let Err(err) = handle.emit(BATTERY_CHANGED, payload) {
            tracing::warn!(error = %err, "failed to send battery change to the ui");
        }
    });

    match result {
        Ok(watcher) => {
            *app.state::<Battery>()
                .watcher
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = Some(watcher);
            tracing::info!("watching the battery");
        }
        Err(err) => tracing::warn!(error = %err, "battery status is unavailable"),
    }
}

/// Returns the latest battery reading.
#[tauri::command]
pub fn battery_state(battery: State<'_, Battery>) -> BatteryPayload {
    battery.snapshot()
}
