//! Launch at login, turned on and off in the settings window.
//!
//! The registry is the only place that knows whether it is on, since the
//! user can also turn it off in Windows' own settings. So it is not kept
//! in `settings.json`, where it could say something else.

use std::path::PathBuf;
use std::process::Command;

use islet_core::autostart::Autostart;
use islet_windows::autostart::StartupEntry;

/// The page of Windows' settings that lists the startup apps.
const STARTUP_APPS: &str = "ms-settings:startupapps";

/// Points the startup entry at this copy of Islet if the one it starts is
/// gone.
pub fn start() {
    if tauri::is_dev() {
        return;
    }
    let repaired = exe().and_then(|exe| {
        StartupEntry::default()
            .repair(&exe)
            .map_err(|err| err.to_string())
    });
    match repaired {
        Ok(true) => tracing::info!("islet moved: updated where it starts from"),
        Ok(false) => {}
        Err(err) => tracing::warn!(error = %err, "failed to check the startup entry"),
    }
}

fn exe() -> Result<PathBuf, String> {
    std::env::current_exe().map_err(|err| err.to_string())
}

/// Whether Islet starts when the user signs in, or `None` in a
/// development build, which cannot run without its development server.
#[tauri::command(async)]
pub fn autostart_state() -> Result<Option<Autostart>, String> {
    if tauri::is_dev() {
        return Ok(None);
    }
    StartupEntry::default().state().map(Some).map_err(|err| {
        tracing::warn!(error = %err, "failed to read the startup entry");
        err.to_string()
    })
}

/// Turns launch at login on or off. Returns the state after it.
#[tauri::command(async)]
pub fn set_autostart(on: bool) -> Result<Autostart, String> {
    if tauri::is_dev() {
        return Err("a development build cannot start at login".to_owned());
    }
    let entry = StartupEntry::default();
    let result = if on {
        entry.turn_on(&exe()?)
    } else {
        entry.turn_off()
    };
    result
        .inspect(|state| tracing::info!(?state, "changed launch at login"))
        .map_err(|err| {
            tracing::warn!(error = %err, "failed to change launch at login");
            err.to_string()
        })
}

/// Opens Windows' own list of startup apps, where an app that was turned
/// off there can be turned on again.
#[tauri::command]
pub fn open_startup_apps() -> Result<(), String> {
    Command::new("explorer.exe")
        .arg(STARTUP_APPS)
        .spawn()
        .map(drop)
        .map_err(|err| {
            tracing::warn!(error = %err, "failed to open the startup apps");
            err.to_string()
        })
}
