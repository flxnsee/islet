//! The launcher's shortcut: Alt+Space opens it from any window.
//!
//! Islet has the shortcut while the setting `launcher.shortcut` is on and
//! the island can be seen. Behind a fullscreen app it is given back, so
//! games get every key. Another app may have it already; the settings
//! window then says so, and each look at the settings tries again.
//!
//! Whether it works reaches the UI as the `shortcut-changed` event, and a
//! press as `launcher-shortcut`. The UI calls `shortcut_state` once when
//! it loads.

use std::cell::RefCell;
use std::sync::{Mutex, MutexGuard, PoisonError};

use islet_windows::hotkey::{Hotkey, HotkeyError};
use serde::Serialize;
use tauri::{AppHandle, Emitter as _, Manager as _};

use crate::settings::Config;

/// Name of the event that carries a [`ShortcutPayload`] to the UI.
pub const SHORTCUT_CHANGED: &str = "shortcut-changed";

/// Name of the event that says the shortcut was pressed.
pub const LAUNCHER_SHORTCUT: &str = "launcher-shortcut";

/// Whether the shortcut opens the launcher.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ShortcutState {
    /// Turned off in the settings, or Windows did not allow it.
    #[default]
    Off,
    On,
    /// Another app has it.
    Taken,
}

/// What the UI receives about the shortcut.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShortcutPayload {
    /// Increases with every change; the UI ignores anything older than
    /// what it has.
    revision: u64,
    state: ShortcutState,
}

/// What the UI was told last.
#[derive(Debug, Default)]
pub struct Shortcut {
    current: Mutex<ShortcutPayload>,
}

impl Shortcut {
    fn lock(&self) -> MutexGuard<'_, ShortcutPayload> {
        // Only whole values are ever stored, so a panic elsewhere cannot
        // leave this half written.
        self.current.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Returns the payload to send if `state` is news.
    fn record(&self, state: ShortcutState) -> Option<ShortcutPayload> {
        let mut current = self.lock();
        if current.state == state {
            return None;
        }
        current.revision += 1;
        current.state = state;
        Some(*current)
    }
}

thread_local! {
    /// The shortcut while Islet has it, on the main thread, which owns the
    /// island window.
    static HOTKEY: RefCell<Option<Hotkey>> = const { RefCell::new(None) };
}

/// Claims the shortcut or gives it back, as the settings and the island's
/// visibility say now. Also tries again if another app had it.
pub fn refresh(app: &AppHandle) {
    let handle = app.clone();
    if let Err(err) = app.run_on_main_thread(move || apply(&handle)) {
        tracing::warn!(error = %err, "failed to schedule the launcher shortcut");
    }
}

fn apply(app: &AppHandle) {
    let shortcut = app.state::<Shortcut>();
    let state = HOTKEY.with_borrow_mut(|hotkey| {
        if !app.state::<Config>().settings().launcher.shortcut {
            *hotkey = None;
            return ShortcutState::Off;
        }
        if crate::fullscreen::hides_island(app) {
            *hotkey = None;
            return while_hidden(shortcut.lock().state);
        }
        if hotkey.is_some() {
            return ShortcutState::On;
        }
        match claim(app) {
            Ok(claimed) => {
                *hotkey = Some(claimed);
                ShortcutState::On
            }
            Err(err) => {
                tracing::info!(error = format!("{err:#}"), "no shortcut for the launcher");
                match err.downcast_ref() {
                    Some(HotkeyError::Taken) => ShortcutState::Taken,
                    _ => ShortcutState::Off,
                }
            }
        }
    });
    if let Some(payload) = shortcut.record(state)
        && let Err(err) = app.emit(SHORTCUT_CHANGED, payload)
    {
        tracing::warn!(error = %err, "failed to send the shortcut to the ui");
    }
}

/// What to say about the shortcut while a fullscreen app has it: that it
/// will work, unless another app turned out to have it before.
fn while_hidden(before: ShortcutState) -> ShortcutState {
    match before {
        ShortcutState::Taken => ShortcutState::Taken,
        ShortcutState::Off | ShortcutState::On => ShortcutState::On,
    }
}

fn claim(app: &AppHandle) -> anyhow::Result<Hotkey> {
    let own = crate::window::island_window(app).and_then(|w| crate::window::own_window(&w))?;
    let handle = app.clone();
    let hotkey = own.claim_hotkey(move || {
        // Only a message to the UI: this runs inside the window procedure.
        if let Err(err) = handle.emit_to(crate::window::ISLAND_LABEL, LAUNCHER_SHORTCUT, ()) {
            tracing::warn!(error = %err, "failed to open the launcher");
        }
    })?;
    Ok(hotkey)
}

/// Returns whether the shortcut works. If another app had it, this tries
/// to claim it again first, since nothing tells when that app lets it go.
#[tauri::command]
pub fn shortcut_state(app: AppHandle) -> ShortcutPayload {
    let state = app.state::<Shortcut>().lock().state;
    if state == ShortcutState::Taken {
        refresh(&app);
    }
    *app.state::<Shortcut>().lock()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_the_ui_only_about_changes() {
        let shortcut = Shortcut::default();
        assert_eq!(shortcut.record(ShortcutState::Off), None);
        assert_eq!(
            shortcut.record(ShortcutState::On),
            Some(ShortcutPayload {
                revision: 1,
                state: ShortcutState::On,
            })
        );
        assert_eq!(shortcut.record(ShortcutState::On), None);
    }

    #[test]
    fn a_fullscreen_app_does_not_count_as_taking_it() {
        assert_eq!(while_hidden(ShortcutState::On), ShortcutState::On);
        assert_eq!(while_hidden(ShortcutState::Off), ShortcutState::On);
        assert_eq!(while_hidden(ShortcutState::Taken), ShortcutState::Taken);
    }

    #[test]
    fn serializes_for_the_ui() {
        let payload = ShortcutPayload {
            revision: 2,
            state: ShortcutState::Taken,
        };
        assert_eq!(
            serde_json::to_value(payload).expect("serialize"),
            serde_json::json!({ "revision": 2, "state": "taken" })
        );
    }
}
