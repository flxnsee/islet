//! Notifications waiting in Windows' notification center.

use std::cmp::Reverse;

use serde::Serialize;

/// The most notifications the island lists.
pub const MAX_LISTED: usize = 20;

/// Whether Islet may read notifications, which is the user's choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum NotificationAccess {
    Allowed,
    /// The user was not asked yet.
    Unasked,
    Denied,
}

/// A notification as Windows has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawNotification {
    pub id: u32,
    /// When it came, as Windows counts time.
    pub time: i64,
    pub app_name: String,
    /// The app's AppUserModelID, if it has one.
    pub app_id: Option<String>,
    /// Its lines of text, the title first.
    pub texts: Vec<String>,
}

/// A notification as the island shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Notification {
    pub id: u32,
    pub app_name: String,
    #[serde(skip)]
    pub app_id: Option<String>,
    pub title: String,
    pub text: String,
    /// The app's icon, as a `data:` URL.
    pub image: Option<String>,
}

/// The notifications to list, the newest first.
#[must_use]
pub fn listed(mut raw: Vec<RawNotification>) -> Vec<Notification> {
    raw.sort_by_key(|notification| Reverse(notification.time));
    raw.into_iter()
        .map(|raw| {
            let mut texts = raw
                .texts
                .iter()
                .map(|text| text.trim())
                .filter(|text| !text.is_empty());
            let title = texts.next().unwrap_or(raw.app_name.trim()).to_owned();
            Notification {
                id: raw.id,
                title,
                text: texts.collect::<Vec<_>>().join("\n"),
                app_name: raw.app_name.clone(),
                app_id: raw.app_id.clone(),
                image: None,
            }
        })
        .filter(|notification| !notification.title.is_empty())
        .take(MAX_LISTED)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(id: u32, time: i64, texts: &[&str]) -> RawNotification {
        RawNotification {
            id,
            time,
            app_name: "Mail".to_owned(),
            app_id: None,
            texts: texts.iter().map(|&text| text.to_owned()).collect(),
        }
    }

    #[test]
    fn lists_the_newest_first() {
        let list = listed(vec![
            raw(1, 10, &["Old", "One", " ", "Two"]),
            raw(2, 20, &["New"]),
            raw(3, 5, &[]),
        ]);
        let ids: Vec<u32> = list.iter().map(|n| n.id).collect();
        assert_eq!(ids, [2, 1, 3]);
        assert_eq!(
            (list[1].title.as_str(), list[1].text.as_str()),
            ("Old", "One\nTwo")
        );
        // Without any text, the app's name stands in.
        assert_eq!(list[2].title, "Mail");
    }

    #[test]
    fn lists_only_so_many() {
        let many = (0..50).map(|i| raw(i, i64::from(i), &["Hi"])).collect();
        assert_eq!(listed(many).len(), MAX_LISTED);
    }
}
