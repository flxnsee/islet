//! Running apps: forwards the windows the taskbar would show to the UI,
//! and the UI's clicks back to those windows.
//!
//! Changes reach the UI as the `apps-changed` event, with the app that
//! just asked for attention when the island should pop up. The UI also
//! calls `apps_state` once when it loads, since events sent before it
//! listened are lost. Every change gets a higher revision, so the UI can
//! merge the two even when they arrive out of order.
//!
//! Pinned apps ride along in the same event, in the order the user chose,
//! and are saved as `pins.json` in the app's config folder.
//!
//! Icons are not part of the event, which is sent on every title change.
//! The UI asks for each app's icon once with `app_icon` and keeps it.

use std::sync::{Arc, Mutex, PoisonError};

use islet_core::apps::{AppKey, AppsCommand, RunningApp, WindowId};
use islet_core::pins::{PinStore, PinnedApp};
use islet_windows::apps_watch::{AppsChange, AppsWatcher};
use serde::Serialize;
use tauri::{AppHandle, Emitter as _, Manager as _, State};

/// Name of the event that carries an [`AppsPayload`] to the UI.
pub const APPS_CHANGED: &str = "apps-changed";

/// Name of the pins file in the app's config folder.
const PINS_FILE: &str = "pins.json";

/// What the UI receives about running apps.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppsPayload {
    /// Increases with every change; the UI ignores anything older than
    /// what it has.
    revision: u64,
    apps: Vec<RunningApp>,
    /// The pinned apps, whether they run or not.
    pins: Vec<PinnedApp>,
    /// The app whose window just started asking for attention. Never set
    /// in `apps_state`.
    attention: Option<AppKey>,
}

#[derive(Debug, Default)]
struct Current {
    revision: u64,
    apps: Vec<RunningApp>,
    pins: Vec<PinnedApp>,
}

/// Running apps, shared between the watcher thread and Tauri commands.
#[derive(Debug, Default)]
pub struct Apps {
    /// `None` if windows cannot be followed.
    watcher: Mutex<Option<Arc<AppsWatcher>>>,
    current: Mutex<Current>,
}

impl Apps {
    fn record(&self, change: AppsChange) -> AppsPayload {
        let mut current = self.current.lock().unwrap_or_else(PoisonError::into_inner);
        current.revision += 1;
        current.apps.clone_from(&change.apps);
        current.pins.clone_from(&change.pins);
        AppsPayload {
            revision: current.revision,
            apps: change.apps,
            pins: change.pins,
            attention: change.attention,
        }
    }

    fn snapshot(&self) -> AppsPayload {
        let current = self.current.lock().unwrap_or_else(PoisonError::into_inner);
        AppsPayload {
            revision: current.revision,
            apps: current.apps.clone(),
            pins: current.pins.clone(),
            attention: None,
        }
    }

    /// Whether `window` is one of the running apps' windows the UI was sent.
    pub(crate) fn is_listed(&self, window: WindowId) -> bool {
        let current = self.current.lock().unwrap_or_else(PoisonError::into_inner);
        current
            .apps
            .iter()
            .any(|app| app.windows.iter().any(|w| w.id == window))
    }

    pub(crate) fn watcher(&self) -> Result<Arc<AppsWatcher>, String> {
        self.watcher
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
            .ok_or_else(|| "running apps are unavailable".to_owned())
    }
}

/// Starts following running apps. If that fails, the island keeps
/// working without them.
pub fn start(app: &AppHandle) {
    let store = match crate::folders::config(app) {
        Ok(dir) => Some(PinStore::new(dir.join(PINS_FILE))),
        Err(err) => {
            tracing::warn!(error = %err, "no config folder: pinned apps will not be saved");
            None
        }
    };
    let handle = app.clone();
    let result = AppsWatcher::start(store, move |change| {
        let payload = handle.state::<Apps>().record(change);
        if let Err(err) = handle.emit(APPS_CHANGED, payload) {
            tracing::warn!(error = %err, "failed to send running apps to the ui");
        }
    });

    match result {
        Ok(watcher) => {
            *app.state::<Apps>()
                .watcher
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(watcher));
            tracing::info!("watching running apps");
        }
        Err(err) => tracing::warn!(error = %err, "running apps are unavailable"),
    }
}

/// Returns the running apps as they are now.
#[tauri::command]
pub fn apps_state(apps: State<'_, Apps>) -> AppsPayload {
    apps.snapshot()
}

/// Switches to, minimizes or closes a window, handles a click on an app's
/// icon, starts an app, or pins, unpins or moves one.
///
/// This is a quick, synchronous command on purpose: Windows only lets
/// Islet bring a window to the front shortly after the user's click, and
/// the same goes for a newly started app's window.
#[tauri::command]
pub fn apps_command(apps: State<'_, Apps>, command: AppsCommand) -> Result<(), String> {
    apps.watcher()?.send(command).map_err(|err| {
        tracing::warn!(error = %err, "failed to send apps command");
        err.to_string()
    })
}

/// Ends a running app at once, without asking it, after the user confirmed
/// it in the app's menu.
#[tauri::command]
pub async fn end_app(apps: State<'_, Apps>, app: AppKey) -> Result<(), String> {
    let watcher = apps.watcher()?;
    let name = app.as_str().to_owned();
    tauri::async_runtime::spawn_blocking(move || watcher.end(app))
        .await
        .map_err(|err| err.to_string())?
        .map(|()| tracing::info!(app = name, "ended an app"))
        .map_err(|err| {
            let reason = format!("{:#}", anyhow::Error::from(err));
            tracing::warn!(error = reason, app = name, "failed to end an app");
            reason
        })
}

/// Returns the app's icon as a PNG `data:` URL, or `None` if it has none.
#[tauri::command]
pub async fn app_icon(apps: State<'_, Apps>, app: AppKey) -> Result<Option<String>, String> {
    let watcher = apps.watcher()?;
    // Drawing an icon the first time goes through the shell and can take
    // tens of milliseconds, so keep it off the async runtime's threads.
    tauri::async_runtime::spawn_blocking(move || watcher.icon(app))
        .await
        .map_err(|err| err.to_string())?
        .map_err(|err| err.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_raise_the_revision_and_snapshots_drop_attention() {
        let apps = Apps::default();
        assert_eq!(apps.snapshot().revision, 0);
        let attention = AppKey::from_path("C:\\a.exe");
        let payload = apps.record(AppsChange {
            apps: Vec::new(),
            pins: Vec::new(),
            attention: attention.clone(),
        });
        assert_eq!(payload.revision, 1);
        assert_eq!(payload.attention, attention);
        let snapshot = apps.snapshot();
        assert_eq!(snapshot.revision, 1);
        assert!(snapshot.attention.is_none());
    }

    #[test]
    fn only_windows_sent_to_the_ui_are_listed() {
        let apps = Apps::default();
        assert!(!apps.is_listed(WindowId(7)));
        let Some(id) = AppKey::from_path("C:\\a.exe") else {
            panic!("a path is a valid app key");
        };
        apps.record(AppsChange {
            apps: vec![RunningApp {
                id,
                name: "A".to_owned(),
                active: false,
                attention: false,
                windows: vec![islet_core::apps::AppWindow {
                    id: WindowId(7),
                    title: "A".to_owned(),
                    minimized: false,
                    active: false,
                    attention: false,
                }],
                can_end: true,
                also_ends: Vec::new(),
            }],
            pins: Vec::new(),
            attention: None,
        });
        assert!(apps.is_listed(WindowId(7)));
        assert!(!apps.is_listed(WindowId(8)));
    }

    #[test]
    fn commands_fail_cleanly_without_a_watcher() {
        let apps = Apps::default();
        assert!(apps.watcher().is_err());
    }
}
