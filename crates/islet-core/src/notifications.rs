//! Notifications waiting in Windows' notification center.

use std::cmp::Reverse;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

/// The most notifications the island lists.
pub const MAX_LISTED: usize = 20;

/// Windows counts time in 100 nanosecond ticks.
const TICKS_PER_SECOND: i64 = 10_000_000;

/// How old a notification may be and still get a peek, in ticks: a
/// banner shows right after its notification comes.
pub const FRESH: i64 = 15 * TICKS_PER_SECOND;

/// Seconds from 1601, where Windows starts counting, to 1970.
const UNIX_EPOCH_IN_WINDOWS: i64 = 11_644_473_600;

/// `time` as Windows counts it: ticks since 1601, in UTC.
#[must_use]
pub fn windows_time(time: SystemTime) -> i64 {
    let since_1970 = time.duration_since(UNIX_EPOCH).map_or(0, |since| {
        i64::try_from(since.as_nanos() / 100).unwrap_or(i64::MAX)
    });
    since_1970.saturating_add(UNIX_EPOCH_IN_WINDOWS * TICKS_PER_SECOND)
}

/// The notification to peek at, if one just came: the newest in `list`
/// (which is the newest first) that is at most [`FRESH`] old at `now`
/// and had no peek yet.
#[must_use]
pub fn to_peek<'a>(list: &'a [Notification], now: i64, peeked: &[u32]) -> Option<&'a Notification> {
    list.iter()
        .take_while(|notification| now.saturating_sub(notification.time) <= FRESH)
        .find(|notification| !peeked.contains(&notification.id))
}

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
    /// When it came, as Windows counts time.
    #[serde(skip)]
    pub time: i64,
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
                time: raw.time,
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
    fn peeks_at_the_newest_that_just_came() {
        let now = 1_000 * TICKS_PER_SECOND;
        let list = listed(vec![
            raw(1, now - 60 * TICKS_PER_SECOND, &["Old"]),
            raw(2, now - 2 * TICKS_PER_SECOND, &["New"]),
            raw(3, now - TICKS_PER_SECOND, &["Newer"]),
        ]);
        assert_eq!(to_peek(&list, now, &[]).map(|n| n.id), Some(3));
        assert_eq!(to_peek(&list, now, &[3]).map(|n| n.id), Some(2));
        // An old one never gets a peek, even if the others had theirs.
        assert_eq!(to_peek(&list, now, &[3, 2]), None);
        assert_eq!(to_peek(&[], now, &[]), None);
    }

    #[test]
    fn counts_time_as_windows_does() {
        assert_eq!(
            windows_time(UNIX_EPOCH),
            UNIX_EPOCH_IN_WINDOWS * TICKS_PER_SECOND
        );
        let later = UNIX_EPOCH + std::time::Duration::from_secs(2);
        assert_eq!(
            windows_time(later) - windows_time(UNIX_EPOCH),
            2 * TICKS_PER_SECOND
        );
    }

    #[test]
    fn lists_only_so_many() {
        let many = (0..50).map(|i| raw(i, i64::from(i), &["Hi"])).collect();
        assert_eq!(listed(many).len(), MAX_LISTED);
    }
}
