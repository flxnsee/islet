//! Notifications from Windows' notification center, read when the UI is
//! about to show them.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use islet_core::notifications::{Notification, NotificationAccess};
use islet_windows::com::with_com;
use islet_windows::notifications;
use serde::Serialize;
use tauri::{AppHandle, Manager as _, State};

/// What the UI receives about notifications.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NotificationsPayload {
    access: NotificationAccess,
    list: Vec<Notification>,
}

/// What is remembered between two looks at the notifications.
#[derive(Debug, Default)]
pub struct Notifications {
    /// Icons drawn so far, by app.
    icons: Mutex<HashMap<String, Option<String>>>,
    /// The notifications listed last.
    listed: Mutex<Vec<Notification>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn read(app: &AppHandle, access: NotificationAccess) -> NotificationsPayload {
    let state = app.state::<Notifications>();
    let mut list = Vec::new();
    if access == NotificationAccess::Allowed {
        list = notifications::list().unwrap_or_else(|err| {
            tracing::warn!(error = %err, "failed to read notifications");
            Vec::new()
        });
        let mut icons = lock(&state.icons);
        with_com(|| {
            for notification in &mut list {
                if let Some(id) = &notification.app_id {
                    notification.image = icons
                        .entry(id.clone())
                        .or_insert_with(|| notifications::icon(id))
                        .clone();
                }
            }
        });
    }
    lock(&state.listed).clone_from(&list);
    NotificationsPayload { access, list }
}

/// Returns the notifications. With `ask`, first asks the user to let
/// Islet read them. Runs off the main thread, since the user may take
/// their time.
#[tauri::command(async)]
pub fn notifications_state(app: AppHandle, ask: bool) -> NotificationsPayload {
    let access = if ask {
        notifications::ask()
    } else {
        notifications::access()
    };
    read(&app, access)
}

/// Dismisses one notification, or without an `id` all of them. Runs off
/// the main thread.
#[tauri::command(async)]
pub fn dismiss_notification(id: Option<u32>) -> Result<(), String> {
    notifications::dismiss(id).map_err(|err| {
        tracing::warn!(error = %err, "failed to dismiss a notification");
        err.to_string()
    })
}

/// Opens the app a notification came from.
///
/// This is a quick, synchronous command on purpose: the app's window may
/// only come to the front right after the user's click.
#[tauri::command]
pub fn open_notification(state: State<'_, Notifications>, id: u32) -> Result<(), String> {
    let app_id = lock(&state.listed)
        .iter()
        .find(|notification| notification.id == id)
        .and_then(|notification| notification.app_id.clone())
        .ok_or_else(|| "the notification is gone".to_owned())?;
    notifications::open(&app_id).map_err(|err| {
        tracing::warn!(error = %err, "failed to open a notification's app");
        err.to_string()
    })
}
