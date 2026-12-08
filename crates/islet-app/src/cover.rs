//! Auto-hide: tells the UI when the window in front reaches under the
//! island, so the line tucks away to a sliver at the top edge, and when it
//! leaves. Other windows are never moved or resized.
//!
//! Changes reach the UI as the `island-covered` event. The UI also calls
//! `cover_state` once when it loads, since events sent before it listened
//! are lost. Every change gets a higher revision, so the UI can merge the
//! two even when they arrive out of order.

use std::sync::{Mutex, PoisonError};

use islet_core::layout::Rect;
use islet_windows::cover::CoverWatcher;
use serde::Serialize;
use tauri::{AppHandle, Emitter as _, Manager as _, State};

/// Name of the event that carries a [`CoverPayload`] to the UI.
pub const ISLAND_COVERED: &str = "island-covered";

/// What the UI receives about the window in front.
#[derive(Debug, Clone, Copy, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CoverPayload {
    /// Increases with every change; the UI ignores anything older than
    /// what it has.
    revision: u64,
    /// Whether the window in front reaches under the island.
    covered: bool,
}

/// Whether the island is covered, shared between the watcher thread and
/// Tauri commands.
#[derive(Debug, Default)]
pub struct Cover {
    /// Kept so the watcher runs for as long as the app.
    watcher: Mutex<Option<CoverWatcher>>,
    current: Mutex<CoverPayload>,
}

impl Cover {
    fn record(&self, covered: bool) -> CoverPayload {
        let mut current = self.current.lock().unwrap_or_else(PoisonError::into_inner);
        current.revision += 1;
        current.covered = covered;
        *current
    }
}

/// Starts following the window in front, checked against `zone`, the
/// part of the screen the island's line can take up. If that fails, the
/// island simply stays out.
pub fn start(app: &AppHandle, zone: Rect) {
    let handle = app.clone();
    let watcher = CoverWatcher::start(move |covered| {
        let payload = handle.state::<Cover>().record(covered);
        if let Err(err) = handle.emit(ISLAND_COVERED, payload) {
            tracing::warn!(error = %err, "failed to send the cover state to the UI");
        }
    });
    match watcher {
        Ok(watcher) => {
            watcher.set_zone(zone);
            *app.state::<Cover>()
                .watcher
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = Some(watcher);
        }
        Err(err) => tracing::warn!(
            error = format!("{err:#}"),
            "the island does not tuck away from windows under it"
        ),
    }
}

/// Checks against a new `zone`, after the island moved to another monitor
/// or scale.
pub fn set_zone(app: &AppHandle, zone: Rect) {
    if let Some(watcher) = app
        .state::<Cover>()
        .watcher
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .as_ref()
    {
        watcher.set_zone(zone);
    }
}

/// The current state, for the UI when it loads.
#[tauri::command]
pub fn cover_state(state: State<'_, Cover>) -> CoverPayload {
    *state.current.lock().unwrap_or_else(PoisonError::into_inner)
}
