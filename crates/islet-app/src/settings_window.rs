//! The settings window. It is made when it opens and destroyed when it
//! closes, so it costs nothing the rest of the time.

use anyhow::Context as _;
use tauri::{
    AppHandle, LogicalSize, Manager as _, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};

/// Label of the settings window, as in `capabilities/settings.json`.
const SETTINGS_LABEL: &str = "settings";

/// The window's page.
const SETTINGS_PAGE: &str = "settings.html";

/// The window's size in logical pixels: `.window` in `settings.css`. It
/// stays the same from page to page, so nothing jumps between them.
const WIDTH: f64 = 792.0;
const HEIGHT: f64 = 612.0;

/// Opens the settings window, or brings it to the front.
///
/// Asynchronous on purpose: making a window inside a synchronous command
/// would block the event loop the new window waits for.
#[tauri::command]
pub async fn open_settings(app: AppHandle) -> Result<(), String> {
    open(&app).map_err(|err| {
        tracing::warn!(error = format!("{err:#}"), "failed to open the settings");
        format!("{err:#}")
    })
}

fn open(app: &AppHandle) -> anyhow::Result<()> {
    if let Some(window) = app.get_webview_window(SETTINGS_LABEL) {
        return window
            .set_focus()
            .context("failed to bring the settings to the front");
    }
    // It stays hidden until its page calls `show_settings`.
    let mut builder =
        WebviewWindowBuilder::new(app, SETTINGS_LABEL, WebviewUrl::App(SETTINGS_PAGE.into()))
            .title("Islet settings")
            .inner_size(WIDTH, HEIGHT)
            .theme(crate::look::window_theme(app))
            .visible(false)
            .transparent(true)
            .decorations(false)
            .shadow(false)
            .resizable(false)
            .maximizable(false)
            .minimizable(false);
    // The island's, so both share one browser process.
    if let Some(dir) = crate::folders::webview() {
        builder = builder.data_directory(dir);
    }
    let window = builder
        .build()
        .context("failed to make the settings window")?;
    keep_frame_unpainted(app, &window);
    Ok(())
}

/// Keeps Windows from painting a title bar into the margin around the
/// sheet. The window procedure can only be subclassed from the event loop.
fn keep_frame_unpainted(app: &AppHandle, window: &WebviewWindow) {
    let window = window.clone();
    let scheduled = app.run_on_main_thread(move || {
        let kept = crate::window::own_window(&window)
            .and_then(|own| own.keep_frame_unpainted().map_err(anyhow::Error::from));
        if let Err(err) = kept {
            tracing::warn!(
                error = format!("{err:#}"),
                "a title bar may show around the settings"
            );
        }
    });
    if let Err(err) = scheduled {
        tracing::warn!(error = %err, "a title bar may show around the settings");
    }
}

/// Shows the settings window once its page is ready, as large as the
/// screen has room for.
#[tauri::command]
pub fn show_settings(window: WebviewWindow) -> Result<(), String> {
    show(&window).map_err(|err| {
        tracing::warn!(error = format!("{err:#}"), "failed to show the settings");
        format!("{err:#}")
    })
}

fn show(window: &WebviewWindow) -> anyhow::Result<()> {
    anyhow::ensure!(
        window.label() == SETTINGS_LABEL,
        "only the settings window can be shown"
    );
    if window
        .is_visible()
        .context("failed to look at the settings")?
    {
        return Ok(());
    }
    if let Some(monitor) = window
        .current_monitor()
        .context("failed to query the settings' monitor")?
    {
        let room: LogicalSize<f64> = monitor.work_area().size.to_logical(monitor.scale_factor());
        window
            .set_size(fitted(room))
            .context("failed to resize the settings")?;
    }
    window.center().context("failed to center the settings")?;
    window.show().context("failed to show the settings")?;
    window.set_focus().context("failed to focus the settings")
}

/// The window's size on a screen with `room` for it.
fn fitted(room: LogicalSize<f64>) -> LogicalSize<f64> {
    LogicalSize::new(WIDTH.min(room.width), HEIGHT.min(room.height))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_small_screen_makes_the_window_smaller() {
        let full = fitted(LogicalSize::new(1920.0, 1040.0));
        assert_eq!(full, LogicalSize::new(WIDTH, HEIGHT));
        let small = fitted(LogicalSize::new(683.0, 344.0));
        assert_eq!(small, LogicalSize::new(683.0, 344.0));
    }
}
