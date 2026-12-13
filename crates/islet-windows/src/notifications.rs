//! The notifications in Windows' notification center, through the
//! documented `UserNotificationListener`.
//!
//! The user decides whether apps may read them. Nothing is watched: the
//! island reads them when they are about to show.

use islet_core::notifications::{Notification, NotificationAccess, RawNotification, listed};
use windows::UI::Notifications::Management::{
    UserNotificationListener, UserNotificationListenerAccessStatus,
};
use windows::UI::Notifications::{KnownNotificationBindings, NotificationKinds, UserNotification};

use crate::apps::{AppSource, LaunchError, app_icon, launch};

/// Edge of the app icons, in pixels.
const ICON_SIZE: u32 = 32;

/// Errors from reading or dismissing notifications.
#[derive(Debug, thiserror::Error)]
pub enum NotificationError {
    #[error("windows did not hand out its notifications")]
    Read(#[source] windows::core::Error),
    #[error("windows did not dismiss the notification")]
    Dismiss(#[source] windows::core::Error),
    #[error("the app could not be opened")]
    Open(#[source] LaunchError),
}

/// Whether Islet may read notifications.
#[must_use]
pub fn access() -> NotificationAccess {
    UserNotificationListener::Current()
        .and_then(|listener| listener.GetAccessStatus())
        .map_or(NotificationAccess::Denied, from_status)
}

/// Asks the user to let Islet read notifications. Waits for the answer.
#[must_use]
pub fn ask() -> NotificationAccess {
    UserNotificationListener::Current()
        .and_then(|listener| listener.RequestAccessAsync())
        .and_then(|asking| asking.join())
        .map_or(NotificationAccess::Denied, from_status)
}

fn from_status(status: UserNotificationListenerAccessStatus) -> NotificationAccess {
    match status {
        UserNotificationListenerAccessStatus::Allowed => NotificationAccess::Allowed,
        UserNotificationListenerAccessStatus::Unspecified => NotificationAccess::Unasked,
        _ => NotificationAccess::Denied,
    }
}

/// The notifications to list, the newest first, without their icons.
///
/// # Errors
///
/// Returns an error if Windows does not hand them out.
pub fn list() -> Result<Vec<Notification>, NotificationError> {
    let read = || -> windows::core::Result<Vec<RawNotification>> {
        let all = UserNotificationListener::Current()?
            .GetNotificationsAsync(NotificationKinds::Toast)?
            .join()?;
        // One that went away in between is left out.
        Ok(all
            .into_iter()
            .filter_map(|notification| describe(&notification).ok())
            .collect())
    };
    read().map(listed).map_err(NotificationError::Read)
}

fn describe(notification: &UserNotification) -> windows::core::Result<RawNotification> {
    let app = notification.AppInfo().ok();
    let texts = notification
        .Notification()?
        .Visual()?
        .GetBinding(&KnownNotificationBindings::ToastGeneric()?)
        .and_then(|binding| binding.GetTextElements())
        .map(|elements| {
            elements
                .into_iter()
                .filter_map(|element| element.Text().ok())
                .map(|text| text.to_string_lossy())
                .collect()
        })
        .unwrap_or_default();
    Ok(RawNotification {
        id: notification.Id()?,
        time: notification.CreationTime()?.universal_time,
        app_name: app
            .as_ref()
            .and_then(|app| app.DisplayInfo().ok()?.DisplayName().ok())
            .map(|name| name.to_string_lossy())
            .unwrap_or_default(),
        app_id: app
            .and_then(|app| app.AppUserModelId().ok())
            .map(|id| id.to_string_lossy())
            .filter(|id| !id.is_empty()),
        texts,
    })
}

/// The icon of the app called `app_id`, as a `data:` URL.
///
/// Must be called on a thread with COM initialized.
#[must_use]
pub fn icon(app_id: &str) -> Option<String> {
    app_icon(&source(app_id), ICON_SIZE).map(|icon| icon.data_url())
}

/// Opens the app called `app_id`.
///
/// Must be called on a thread with COM initialized, right after the
/// user's click.
///
/// # Errors
///
/// Returns an error if the app cannot be started.
pub fn open(app_id: &str) -> Result<(), NotificationError> {
    launch(&source(app_id)).map_err(NotificationError::Open)
}

fn source(app_id: &str) -> AppSource {
    AppSource {
        aumid: Some(app_id.to_owned()),
        path: None,
    }
}

/// Dismisses one notification, or with `None` all of them.
///
/// # Errors
///
/// Returns an error if Windows does not take it.
pub fn dismiss(id: Option<u32>) -> Result<(), NotificationError> {
    UserNotificationListener::Current()
        .and_then(|listener| match id {
            Some(id) => listener.RemoveNotification(id),
            None => dismiss_all(&listener),
        })
        .map_err(NotificationError::Dismiss)
}

/// Dismisses the notifications one by one, since `ClearNotifications`
/// was seen to leave them all in place.
fn dismiss_all(listener: &UserNotificationListener) -> windows::core::Result<()> {
    let all = listener
        .GetNotificationsAsync(NotificationKinds::Toast)?
        .join()?;
    // One that cannot be dismissed must not keep the others.
    let mut result = Ok(());
    for notification in all {
        let dismissed = notification
            .Id()
            .and_then(|id| listener.RemoveNotification(id));
        result = result.and(dismissed);
    }
    result
}
