//! Quick settings: the radios, volume, brightness and Wi-Fi networks,
//! read when the UI opens them and changed as it asks.

use islet_core::quick::{QuickCommand, QuickState, WifiNetwork};
use islet_windows::volume::VolumeChange;
use tauri::{AppHandle, Manager as _};

use crate::level::Levels;

/// Returns the quick settings as they are now. Runs off the main thread,
/// since the radios are asked for.
#[tauri::command(async)]
pub fn quick_state() -> QuickState {
    islet_windows::quick::state()
}

/// Changes a quick setting. Runs off the main thread, since a radio takes
/// a moment to switch.
#[tauri::command(async)]
pub fn quick_command(app: AppHandle, command: QuickCommand) -> Result<(), String> {
    let result = match command {
        QuickCommand::Volume { percent } => {
            app.state::<Levels>()
                .set_volume(VolumeChange::Percent(percent));
            Ok(())
        }
        QuickCommand::Mute { on } => {
            app.state::<Levels>().set_volume(VolumeChange::Mute(on));
            Ok(())
        }
        QuickCommand::Brightness { percent } => islet_windows::quick::set_brightness(percent),
        QuickCommand::Radio { kind, on } => islet_windows::quick::set_radio(kind, on),
    };
    result.map_err(|err| {
        tracing::warn!(error = %err, ?command, "a quick setting did not change");
        err.to_string()
    })
}

/// Returns the Wi-Fi networks in reach. Runs off the main thread.
#[tauri::command(async)]
pub fn wifi_networks() -> Result<Vec<WifiNetwork>, String> {
    islet_windows::wifi::networks().map_err(|err| {
        tracing::warn!(error = %err, "failed to list wi-fi networks");
        err.to_string()
    })
}

/// Connects to a Wi-Fi network Windows knows, or an open one. Runs off
/// the main thread.
#[tauri::command(async)]
pub fn wifi_connect(name: String) -> Result<(), String> {
    islet_windows::wifi::connect(&name).map_err(|err| {
        tracing::warn!(error = %err, "failed to connect to wi-fi");
        err.to_string()
    })
}
