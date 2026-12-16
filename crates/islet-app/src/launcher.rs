//! The launcher: the installed apps to search, and keyboard focus while it
//! is open.
//!
//! The island never takes focus, so clicks on it leave the app you work in
//! alone. The launcher is the one exception: to type a search the island
//! must take the keyboard. The UI calls `launcher_focus` with `true` when
//! the launcher opens and with `false` when it closes. Closing without
//! starting anything (Escape) gives the focus back to the window that had
//! it before.
//!
//! It also keeps the apps pinned to its top and how much each app was
//! started from it, saved as `launcher.json` in the app's config folder.

use std::sync::{Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use islet_core::apps::WindowId;
use islet_core::launcher::InstalledApp;
use islet_core::launcher_memory::{
    LauncherMemory, LauncherMemoryCommand, LauncherMemoryPayload, LauncherMemoryStore,
};
use islet_windows::apps::{foreground_window, give_front_back};
use tauri::{AppHandle, Manager, State, WebviewWindow};

use crate::apps::Apps;

/// Name of the launcher's file in the app's config folder.
const MEMORY_FILE: &str = "launcher.json";

/// What the launcher remembers.
#[derive(Debug, Default)]
pub struct Launcher {
    /// The window that was in front before the launcher took focus.
    previous: Mutex<Option<WindowId>>,
    memory: Mutex<Memory>,
}

/// The pinned apps and their use, and where they are saved.
#[derive(Debug, Default)]
struct Memory {
    memory: LauncherMemory,
    /// `None` without a config folder, or while the file could not be
    /// read, so saving never destroys what it holds.
    store: Option<LauncherMemoryStore>,
}

/// Reads what the launcher remembers. If that fails, the launcher starts
/// afresh and does not save.
pub fn start(app: &AppHandle) {
    let store = match crate::folders::config(app) {
        Ok(dir) => LauncherMemoryStore::new(dir.join(MEMORY_FILE)),
        Err(err) => {
            tracing::warn!(error = %err, "no config folder: the launcher will not remember apps");
            return;
        }
    };
    let loaded = match store.load() {
        Ok(memory) => Some(memory),
        Err(err) => {
            tracing::warn!(error = %err, "the launcher starts without its pins and most used apps");
            None
        }
    };
    let launcher = app.state::<Launcher>();
    let mut memory = launcher
        .memory
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    if let Some(loaded) = loaded {
        *memory = Memory {
            memory: loaded,
            store: Some(store),
        };
    }
}

/// Today, in days since 1970.
fn today() -> u32 {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    u32::try_from(secs / 86_400).unwrap_or(u32::MAX)
}

/// Returns the launcher's pinned apps and its apps, the most used first.
#[tauri::command]
pub fn launcher_memory(launcher: State<'_, Launcher>) -> LauncherMemoryPayload {
    let memory = launcher
        .memory
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    memory.memory.payload(today())
}

/// Counts a start from the launcher, or pins, unpins or moves an app, and
/// returns what the launcher remembers now.
#[tauri::command]
pub async fn launcher_remember(
    launcher: State<'_, Launcher>,
    command: LauncherMemoryCommand,
) -> Result<LauncherMemoryPayload, String> {
    let today = today();
    let mut memory = launcher
        .memory
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    if memory.memory.apply(command, today)
        && let Some(store) = &memory.store
        && let Err(err) = store.save(&memory.memory)
    {
        tracing::warn!(error = %err, "failed to save the launcher's pins and most used apps");
    }
    Ok(memory.memory.payload(today))
}

/// Wait for the shell to accept the launch before the UI counts it.
#[tauri::command]
pub async fn launcher_launch(
    apps: State<'_, Apps>,
    app: islet_core::apps::AppKey,
) -> Result<(), String> {
    let watcher = apps.watcher()?;
    let started = tauri::async_runtime::spawn_blocking(move || watcher.launch(app))
        .await
        .map_err(|err| err.to_string())?
        .map_err(|err| err.to_string())?;
    if started {
        Ok(())
    } else {
        Err("Windows could not start the app".into())
    }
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
