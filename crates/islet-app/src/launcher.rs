//! The launcher: the installed apps to search, and keyboard focus while it
//! is open.
//!
//! The island never takes focus, so clicks on it leave the app you work in
//! alone. The launcher is the one exception: to type a search the island
//! must take the keyboard. The UI calls `launcher_focus` with `true` when
//! the launcher opens and with `false` when it closes. Closing without
//! starting anything (Escape) gives the focus back to the window that had
//! it before.

use std::sync::{Mutex, PoisonError};

use islet_core::apps::WindowId;
use islet_core::launcher::InstalledApp;
use islet_windows::apps::{foreground_window, give_front_back};
use tauri::{State, WebviewWindow};

use crate::apps::Apps;

/// What the launcher remembers while it holds the keyboard.
#[derive(Debug, Default)]
pub struct Launcher {
    /// The window that was in front before the launcher took focus.
    previous: Mutex<Option<WindowId>>,
}

/// Returns the installed apps, sorted by name.
#[tauri::command]
pub async fn launcher_apps(apps: State<'_, Apps>) -> Result<Vec<InstalledApp>, String> {
    let watcher = apps.watcher()?;
    // Reading the Apps folder goes through the shell and takes some tens
    // of milliseconds, so keep it off the async runtime's threads.
    tauri::async_runtime::spawn_blocking(move || watcher.installed())
        .await
        .map_err(|err| err.to_string())?
        .map_err(|err| {
            tracing::warn!(error = %err, "failed to read the installed apps");
            err.to_string()
        })
}

/// Takes the keyboard for the launcher (`focus`), or lets it go. Letting
/// go with `restore` brings back the window that was in front before, or
/// the next one if that window is gone or hid.
///
/// This is a quick, synchronous command on purpose: Windows only lets
/// Islet come to the front right after the user's click.
#[tauri::command]
pub fn launcher_focus(
    window: WebviewWindow,
    launcher: State<'_, Launcher>,
    focus: bool,
    restore: bool,
) -> Result<(), String> {
    let mut previous = launcher
        .previous
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    if focus {
        // Opening again while open keeps the window from the first time,
        // which is not Islet itself.
        if previous.is_none() {
            *previous = foreground_window();
        }
        // Tauri must know the island is shown before `set_focusable`, or
        // after a start behind a fullscreen app it hides the island.
        crate::window::sync_shown(&window).map_err(|err| {
            tracing::warn!(
                error = format!("{err:#}"),
                "the launcher may hide the island"
            );
            format!("{err:#}")
        })?;
        window.set_focusable(true).map_err(|err| err.to_string())?;
        window.set_focus().map_err(|err| {
            tracing::warn!(error = %err, "the launcher could not take focus");
            err.to_string()
        })
    } else {
        let before = previous.take();
        window.set_focusable(false).map_err(|err| err.to_string())?;
        if restore && let Some(before) = before {
            // Islet is in front now, so Windows lets it pass the front on.
            if let Err(err) = give_front_back(before) {
                tracing::debug!(error = %err, "could not give focus back");
            }
        }
        Ok(())
    }
}
