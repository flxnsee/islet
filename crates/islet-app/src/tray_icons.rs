//! The tray's icons: forwards them to the UI, and the UI's clicks back to
//! their apps.
//!
//! They are received while the line shows the button that opens them (see
//! [`islet_windows::tray_host`]). Changes reach the UI as the
//! `tray-changed` event, and the UI calls `tray_state` once when it loads.

use std::sync::{Mutex, MutexGuard, PoisonError};

use islet_core::tray_icons::{TrayClick, TrayIcon};
use islet_windows::tray_host::TrayHost;
use serde::Serialize;
use tauri::{AppHandle, Emitter as _, Manager as _, State};

use crate::settings::Config;

/// Name of the event that carries a [`TrayPayload`] to the UI.
pub const TRAY_CHANGED: &str = "tray-changed";

/// What the UI receives about the tray.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrayPayload {
    /// Increases with every change; the UI ignores anything older than
    /// what it has.
    revision: u64,
    icons: Vec<TrayIcon>,
}

/// The tray's icons, shared between the host's thread and Tauri commands.
#[derive(Debug, Default)]
pub struct TrayIcons {
    /// `None` while the icons are left to Windows.
    host: Mutex<Option<TrayHost>>,
    current: Mutex<TrayPayload>,
}

impl TrayIcons {
    fn record(&self, icons: Vec<TrayIcon>) -> TrayPayload {
        let mut current = lock(&self.current);
        current.revision += 1;
        current.icons = icons;
        current.clone()
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    // Only whole values are ever stored, so a panic elsewhere cannot leave
    // one half written.
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Starts or stops receiving the tray's icons, as the settings say. If
/// they cannot be received, the island keeps working without them.
pub fn refresh(app: &AppHandle) {
    let state = app.state::<TrayIcons>();
    let mut host = lock(&state.host);
    // Read only once it is this call's turn, so that of two quick changes
    // the one that ends last does not act on the older setting.
    let wanted = app.state::<Config>().settings().show.hidden_icons;
    if wanted == host.is_some() {
        return;
    }
    if !wanted {
        *host = None;
        send(app, state.record(Vec::new()));
        return;
    }
    let handle = app.clone();
    match TrayHost::start(move |icons| {
        let payload = handle.state::<TrayIcons>().record(icons);
        send(&handle, payload);
    }) {
        Ok(started) => {
            *host = Some(started);
            tracing::info!("receiving tray icons");
        }
        Err(err) => tracing::warn!(error = %err, "tray icons are unavailable"),
    }
}

/// Leaves the icons to Windows again, before Islet exits. Returns once the
/// tray window is gone.
///
/// While the tray window runs, it is the first window of the taskbar's
/// class, so `SHAppBarMessage` reaches the taskbar through it. Put the
/// taskbar back before this, while that still works.
pub fn end(app: &AppHandle) {
    let state = app.state::<TrayIcons>();
    let mut host = lock(&state.host);
    if host.is_some() {
        // Stop callbacks before invalidating the snapshot, even if restart fails.
        *host = None;
        send(app, state.record(Vec::new()));
    }
}

fn send(app: &AppHandle, payload: TrayPayload) {
    if let Err(err) = app.emit(TRAY_CHANGED, payload) {
        tracing::warn!(error = %err, "failed to send tray icons to the ui");
    }
}

/// Returns the tray's icons as they are now.
#[tauri::command]
pub fn tray_state(tray: State<'_, TrayIcons>) -> TrayPayload {
    lock(&tray.current).clone()
}

/// Tells an icon's app that the user clicked it.
///
/// This is a quick, synchronous command on purpose: the app's menu may
/// only come to the front right after the user's click.
#[tauri::command]
pub fn tray_click(tray: State<'_, TrayIcons>, id: u64, click: TrayClick) -> Result<(), String> {
    lock(&tray.host)
        .as_ref()
        .ok_or_else(|| "tray icons are unavailable".to_owned())?
        .click(id, click)
        .map_err(|err| {
            tracing::warn!(error = %err, "failed to click a tray icon");
            err.to_string()
        })
}
