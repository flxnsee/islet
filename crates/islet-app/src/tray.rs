//! Islet's own icon in the system tray, there while the native taskbar is
//! not taken over. A click on it opens the settings, and its menu can also
//! take over the taskbar or quit Islet.

use anyhow::Context as _;
use islet_core::settings::SettingsChange;
use islet_core::tray::{self, TrayCommand};
use tauri::menu::{Menu, MenuBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager as _};

use crate::settings::Config;

/// What the icon is known as.
const ICON_ID: &str = "islet";

/// Hide the icon without destroying it in case the installer fails to start.
pub fn hide(app: &AppHandle) {
    if let Some(icon) = app.tray_by_id(ICON_ID)
        && let Err(err) = icon.set_visible(false)
    {
        tracing::warn!(error = %err, "failed to hide the tray icon");
    }
}

/// Shows or hides the icon, as the settings say. May be called from any
/// thread.
pub fn refresh(app: &AppHandle) {
    let handle = app.clone();
    // The icon belongs to the main thread. The settings are read there, so
    // however many changes are still waiting, the last one counts.
    let queued = app.run_on_main_thread(move || {
        let shown = tray::shows_icon(&handle.state::<Config>().settings());
        if let Err(err) = set_shown(&handle, shown) {
            tracing::warn!(error = format!("{err:#}"), "failed to update the tray icon");
        }
    });
    if let Err(err) = queued {
        tracing::warn!(error = %err, "failed to schedule the tray icon");
    }
}

/// Makes the icon the first time it shows, and only hides it after that.
fn set_shown(app: &AppHandle, shown: bool) -> anyhow::Result<()> {
    match app.tray_by_id(ICON_ID) {
        Some(icon) => icon
            .set_visible(shown)
            .context("failed to show or hide the icon"),
        None if shown => add(app),
        None => Ok(()),
    }
}

fn add(app: &AppHandle) -> anyhow::Result<()> {
    TrayIconBuilder::with_id(ICON_ID)
        .icon(tauri::include_image!("icons/tray.png"))
        .tooltip("Islet")
        .menu(&menu(app).context("failed to make the menu")?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| {
            if let Some(command) = TrayCommand::from_id(event.id().as_ref()) {
                run(app, command);
            }
        })
        .on_tray_icon_event(|icon, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                run(icon.app_handle(), TrayCommand::OpenSettings);
            }
        })
        .build(app)
        .context("failed to add the icon")?;
    Ok(())
}

fn menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let [settings, take_over, quit] = [
        TrayCommand::OpenSettings,
        TrayCommand::TakeOver,
        TrayCommand::Quit,
    ];
    MenuBuilder::new(app)
        .text(settings.id(), settings.label())
        .text(take_over.id(), take_over.label())
        .separator()
        .text(quit.id(), quit.label())
        .build()
}

/// Runs `command`. This is called on the event loop, which a new window
/// waits for and a file should not hold up, so those go elsewhere. They
/// log their own errors.
fn run(app: &AppHandle, command: TrayCommand) {
    let app = app.clone();
    match command {
        TrayCommand::OpenSettings => {
            tauri::async_runtime::spawn(crate::settings_window::open_settings(app));
        }
        TrayCommand::TakeOver => {
            tauri::async_runtime::spawn_blocking(move || {
                crate::settings::change_settings(app, SettingsChange::TakeOver { on: true })
            });
        }
        TrayCommand::Quit => crate::window::quit(app),
    }
}
