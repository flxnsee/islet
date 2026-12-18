//! Notifications from Windows' notification center: read when the UI is
//! about to show them, and when Windows shows a banner, for a peek.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, SystemTime};

use islet_core::notifications::{Notification, NotificationAccess, to_peek};
use islet_windows::banner::BannerWatcher;
use islet_windows::com::with_com;
use islet_windows::notifications;
use serde::Serialize;
use tauri::{AppHandle, Emitter as _, Manager as _, State};

use crate::settings::Config;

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
    /// One icon per app in the latest list.
    icons: Mutex<HashMap<String, Option<String>>>,
    /// Opening a notification only needs its app ID.
    listed: Mutex<HashMap<u32, String>>,
    /// The latest notifications that had a peek, the oldest first.
    peeked: Mutex<Vec<u32>>,
    /// Hears Windows' banners while Islet runs.
    banners: Mutex<Option<BannerWatcher>>,
}

/// Name of the event that carries a [`Notification`] to peek at to the UI.
pub const NOTIFICATION_PEEK: &str = "notification-peek";

/// How many peeks are remembered, so none shows twice.
const PEEKS_REMEMBERED: usize = 32;

/// How long after a banner shows the notifications are read, so the new
/// one is surely among them.
const SETTLE: Duration = Duration::from_millis(150);

/// Peeks at each new notification while Windows shows its banner.
pub fn start(app: &AppHandle) {
    let handle = app.clone();
    let started = BannerWatcher::start(move || {
        let app = handle.clone();
        // The watcher's thread only hears banners; reading is slower.
        tauri::async_runtime::spawn_blocking(move || peek(&app));
    });
    match started {
        Ok(watcher) => *lock(&app.state::<Notifications>().banners) = Some(watcher),
        Err(err) => tracing::warn!(error = %err, "notifications get no peek"),
    }
}

/// Reads the notifications after a banner showed, and sends the new one
/// to the UI.
fn peek(app: &AppHandle) {
    if !app.state::<Config>().settings().show.notifications {
        return;
    }
    let access = notifications::access();
    if access != NotificationAccess::Allowed {
        return;
    }
    thread::sleep(SETTLE);
    let Ok(payload) = read(app, access) else {
        return;
    };
    let now = islet_core::notifications::windows_time(SystemTime::now());
    let state = app.state::<Notifications>();
    let found = {
        let mut peeked = lock(&state.peeked);
        let found = to_peek(&payload.list, now, &peeked).cloned();
        if let Some(notification) = &found {
            peeked.push(notification.id);
            let extra = peeked.len().saturating_sub(PEEKS_REMEMBERED);
            peeked.drain(..extra);
        }
        found
    };
    if let Some(notification) = found {
        tracing::debug!(app = notification.app_name, "peeking at a notification");
        if let Err(err) = app.emit(NOTIFICATION_PEEK, notification) {
            tracing::warn!(error = %err, "failed to send a peek to the ui");
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn read(app: &AppHandle, access: NotificationAccess) -> Result<NotificationsPayload, String> {
    let state = app.state::<Notifications>();
    let mut list = Vec::new();
    if access == NotificationAccess::Allowed {
        list = notifications::list().map_err(|err| {
            tracing::warn!(error = %err, "failed to read notifications");
            err.to_string()
        })?;
        let mut icons = lock(&state.icons);
        icons.retain(|id, _| list.iter().any(|note| note.app_id.as_ref() == Some(id)));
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
    } else {
        lock(&state.icons).clear();
    }
    *lock(&state.listed) = list
        .iter()
        .filter_map(|note| note.app_id.as_ref().map(|id| (note.id, id.clone())))
        .collect();
    Ok(NotificationsPayload { access, list })
}

/// Returns the notifications. With `ask`, first asks the user to let
/// Islet read them. Runs off the main thread, since the user may take
/// their time.
#[tauri::command(async)]
pub fn notifications_state(app: AppHandle, ask: bool) -> Result<NotificationsPayload, String> {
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
        .get(&id)
        .cloned()
        .ok_or_else(|| "the notification is gone".to_owned())?;
    notifications::open(&app_id).map_err(|err| {
        tracing::warn!(error = %err, "failed to open a notification's app");
        err.to_string()
    })
}
