//! Forwards Windows' accent color to the UI, for when the settings ask
//! the island to wear it.
//!
//! Changes reach the UI as the `accent-changed` event. Each window also
//! calls `accent_state` once when it loads, since events sent before it
//! listened are lost. Every change gets a higher revision, so the UI can
//! merge the two even when they arrive out of order.

use std::sync::{Mutex, PoisonError};

use islet_core::accent::Rgb;
use islet_windows::accent::AccentWatcher;
use serde::Serialize;
use tauri::{AppHandle, Emitter as _, Manager as _, State};

/// Name of the event that carries an [`AccentPayload`] to the UI.
pub const ACCENT_CHANGED: &str = "accent-changed";

/// What the UI receives about Windows' accent color.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccentPayload {
    /// Increases with every change; the UI ignores anything older than
    /// what it has.
    revision: u64,
    /// `None` if Windows does not say.
    color: Option<Rgb>,
}

/// The accent color shared between the watcher and Tauri commands.
#[derive(Debug, Default)]
pub struct WindowsAccent {
    /// Kept so the watcher runs for as long as the app.
    watcher: Mutex<Option<AccentWatcher>>,
    current: Mutex<AccentPayload>,
}

impl WindowsAccent {
    /// Records `color`. Returns the payload announcing it, or `None` if it
    /// is the one already known: Windows reports each change several times.
    fn record(&self, color: Rgb) -> Option<AccentPayload> {
        let mut current = self.current.lock().unwrap_or_else(PoisonError::into_inner);
        if current.color == Some(color) {
            return None;
        }
        current.revision += 1;
        current.color = Some(color);
        Some(current.clone())
    }
}

/// Starts following Windows' accent color. Without it the island keeps
/// the theme's.
pub fn start(app: &AppHandle) {
    let handle = app.clone();
    let result = AccentWatcher::start(move |color| {
        let Some(payload) = handle.state::<WindowsAccent>().record(color) else {
            return;
        };
        if let Err(err) = handle.emit(ACCENT_CHANGED, payload) {
            tracing::warn!(error = %err, "failed to send the accent color to the ui");
        }
    });
    match result {
        Ok(watcher) => {
            *app.state::<WindowsAccent>()
                .watcher
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = Some(watcher);
        }
        Err(err) => tracing::warn!(error = %err, "windows' accent color is unavailable"),
    }
}

/// Returns Windows' accent color now.
#[tauri::command]
pub fn accent_state(accent: State<'_, WindowsAccent>) -> AccentPayload {
    accent
        .current
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_another_color_is_a_change() {
        let accent = WindowsAccent::default();
        let blue = Rgb {
            r: 0,
            g: 120,
            b: 212,
        };
        let payload = accent.record(blue).expect("first color");
        assert_eq!(
            serde_json::to_value(payload).expect("json"),
            serde_json::json!({ "revision": 1, "color": "#0078d4" })
        );
        assert_eq!(accent.record(blue), None);
        let red = accent.record(Rgb { r: 200, g: 0, b: 0 });
        assert_eq!(red.map(|payload| payload.revision), Some(2));
    }
}
