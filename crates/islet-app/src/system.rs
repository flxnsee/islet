//! The parts of Windows the island leads to: the desktop, tools and
//! settings pages, input languages, files opened lately, and turning the
//! PC off.

use std::sync::{Mutex, PoisonError};

use islet_core::apps::AppKey;
use islet_core::status::InputChoice;
use islet_core::system::{PowerAction, RecentFile, SystemTool};
use tauri::State;

use crate::apps::Apps;

/// The files listed for the app menu last, the only ones it may open.
#[derive(Debug, Default)]
pub struct RecentFiles {
    listed: Mutex<Vec<RecentFile>>,
}

/// Opens one of Windows' tools or settings pages, or shows the desktop.
///
/// This is a quick, synchronous command on purpose: what it opens may
/// only come to the front right after the user's click.
#[tauri::command]
pub fn open_tool(tool: SystemTool) -> Result<(), String> {
    islet_windows::shell::open(tool).map_err(|err| {
        tracing::warn!(error = %err, "failed to open a windows tool");
        err.to_string()
    })
}

/// Locks the PC, puts it to sleep, restarts it or turns it off. Runs off
/// the main thread, since it only returns from sleep once awake.
#[tauri::command(async)]
pub fn power(action: PowerAction) -> Result<(), String> {
    tracing::info!(?action, "power button");
    islet_windows::power::perform(action).map_err(|err| {
        tracing::warn!(error = %err, "the power button failed");
        err.to_string()
    })
}

/// Returns the input languages to switch to.
#[tauri::command]
pub fn input_languages() -> Vec<InputChoice> {
    islet_windows::language::choices()
}

/// Switches the window in front to an input language.
#[tauri::command]
pub fn set_input_language(id: u32) -> Result<(), String> {
    islet_windows::language::switch_to(id).map_err(|err| {
        tracing::warn!(error = %err, "failed to switch the input language");
        err.to_string()
    })
}

/// Returns the files the user opened lately in `app`.
#[tauri::command]
pub async fn recent_files(
    apps: State<'_, Apps>,
    recent: State<'_, RecentFiles>,
    app: AppKey,
) -> Result<Vec<RecentFile>, String> {
    let watcher = apps.watcher()?;
    // Checking that the files still exist can take a moment, so keep it
    // off the async runtime's threads.
    let files = tauri::async_runtime::spawn_blocking(move || watcher.recent(app))
        .await
        .map_err(|err| err.to_string())?
        .map_err(|err| err.to_string())?;
    recent
        .listed
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone_from(&files);
    Ok(files)
}

/// Opens one of the files listed last. Quick and synchronous, like
/// [`open_tool`].
#[tauri::command]
pub fn open_recent(recent: State<'_, RecentFiles>, path: String) -> Result<(), String> {
    let known = recent
        .listed
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .any(|file| file.path == path);
    if !known {
        return Err("the file is not listed".to_owned());
    }
    islet_windows::apps::open_file(&path).map_err(|err| {
        tracing::warn!(error = %err, "failed to open a recent file");
        err.to_string()
    })
}
