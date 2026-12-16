//! Where Islet keeps its files: Windows' folders for the user when it is
//! installed, or its own `data` folder when it is portable (see
//! `islet_core::portable`).
//!
//! Everything Islet saves goes through here, so a portable copy leaves
//! nothing behind in the user's profile.

use std::path::PathBuf;
use std::sync::OnceLock;

use islet_core::portable::PortableFolders;
use islet_windows::folder;
use tauri::{AppHandle, Manager as _};

/// The folders of this copy, if it is portable. Looked up once, since the
/// program does not move while it runs.
pub fn portable() -> Option<&'static PortableFolders> {
    static PORTABLE: OnceLock<Option<PortableFolders>> = OnceLock::new();
    PORTABLE
        .get_or_init(|| match std::env::current_exe() {
            Ok(exe) => PortableFolders::find(&exe),
            Err(err) => {
                tracing::warn!(error = %err, "failed to find the program: running as installed");
                None
            }
        })
        .as_ref()
}

/// Says in the log where this copy keeps its files.
pub fn announce() {
    match portable() {
        Some(folders) => tracing::info!(
            data = %folders.root().display(),
            "portable: keeping everything in the data folder"
        ),
        None => tracing::debug!("installed: keeping files in the user's profile"),
    }
}

/// Where settings, pins, themes and the saved taskbar state go.
pub fn config(app: &AppHandle) -> tauri::Result<PathBuf> {
    match portable() {
        Some(folders) => Ok(folders.config()),
        None => app.path().app_config_dir(),
    }
}

/// The same folder as [`config`], for when no app runs yet. `identifier`
/// is the app's, from `tauri.conf.json`.
pub fn config_without_app(identifier: &str) -> Option<PathBuf> {
    match portable() {
        Some(folders) => Some(folders.config()),
        // Where Tauri's `app_config_dir` is, which needs a running app.
        None => folder::app_data().map(|dir| dir.join(identifier)),
    }
}

/// Where files that can be fetched again go.
pub fn cache(app: &AppHandle) -> tauri::Result<PathBuf> {
    match portable() {
        Some(folders) => Ok(folders.cache()),
        None => app.path().app_cache_dir(),
    }
}

/// Where the web views keep their profile, or `None` for Tauri's own
/// choice, `%LOCALAPPDATA%\app.islet.desktop`. Every window must use the
/// same one, so they share one browser process.
pub fn webview() -> Option<PathBuf> {
    portable().map(PortableFolders::webview)
}
