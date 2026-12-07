//! Privacy indicator: which apps are using the camera or the microphone.
//!
//! Windows records every app's camera and microphone use for its own
//! privacy settings page. The Windows layer reads those records into
//! [`SensorUse`] values, names each app, and hands the active ones to
//! [`PrivacyState::update`] as [`SensorApps`]. The state reports a
//! [`PrivacyChange`] only when something changed, and lists the apps that
//! just started, so the island can pop up and say who is listening.

use serde::Serialize;

/// The start and stop times Windows recorded for an app's last use of a
/// sensor, as raw `FILETIME` values. A missing value reads as 0.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SensorUse {
    pub start: u64,
    pub stop: u64,
}

impl SensorUse {
    /// Whether the app is using the sensor right now: it has started, and
    /// Windows has not yet recorded it stopping.
    #[must_use]
    pub fn is_active(self) -> bool {
        self.start != 0 && self.stop == 0
    }
}

/// An app as Windows names it in its capability records.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum AppId {
    /// A packaged (Store or MSIX) app, by package family name, such as
    /// `Microsoft.WindowsCamera_8wekyb3d8bbwe`.
    Packaged(String),
    /// A desktop app, by the full path of its executable.
    Desktop(String),
}

impl AppId {
    /// Parses a record's key name. Desktop apps are listed under a
    /// `NonPackaged` key, with `#` in place of every `\` in the path, since
    /// key names cannot contain backslashes.
    #[must_use]
    pub fn from_key(name: &str, non_packaged: bool) -> Self {
        if non_packaged {
            Self::Desktop(name.replace('#', "\\"))
        } else {
            Self::Packaged(name.to_owned())
        }
    }

    /// A readable name, for when the app has no better one: the file name
    /// of a desktop app without `.exe`, or the last part of a package
    /// name without its publisher, so `Microsoft.WindowsCamera_8wekyb3d8bbwe`
    /// becomes `WindowsCamera`.
    #[must_use]
    pub fn fallback_name(&self) -> String {
        match self {
            Self::Desktop(path) => {
                let file = path.rsplit(['\\', '/']).next().unwrap_or(path);
                let stem = file
                    .len()
                    .checked_sub(4)
                    .filter(|&dot| file.is_char_boundary(dot))
                    .filter(|&dot| file[dot..].eq_ignore_ascii_case(".exe"))
                    .map_or(file, |dot| &file[..dot]);
                non_empty(stem, path)
            }
            Self::Packaged(family) => {
                let name = family.rsplit_once('_').map_or(family.as_str(), |(n, _)| n);
                let last = name.rsplit('.').next().unwrap_or(name);
                non_empty(last, family)
            }
        }
    }

    /// Whether this is a program shipped with Windows, under
    /// `windows_dir` (such as `C:\Windows`). These are system services,
    /// whose own names (such as "Host Process for Windows Services") mean
    /// nothing to most people.
    #[must_use]
    pub fn is_system(&self, windows_dir: &str) -> bool {
        let Self::Desktop(path) = self else {
            return false;
        };
        let dir = windows_dir.trim_end_matches(['\\', '/']);
        !dir.is_empty()
            && path.len() > dir.len()
            && path.is_char_boundary(dir.len())
            && path[..dir.len()].eq_ignore_ascii_case(dir)
            && path[dir.len()..].starts_with(['\\', '/'])
    }
}

fn non_empty(name: &str, whole: &str) -> String {
    if name.is_empty() { whole } else { name }.to_owned()
}

/// What the island shows for an app that is part of Windows.
pub const SYSTEM_APP_NAME: &str = "Windows";

/// Apps using each sensor, by display name, sorted and without repeats.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SensorApps {
    pub camera: Vec<String>,
    pub microphone: Vec<String>,
}

impl SensorApps {
    /// Collects app names, sorting them and dropping repeats, since an
    /// app can appear more than once (for example under each of its
    /// installed versions).
    #[must_use]
    pub fn new(
        camera: impl IntoIterator<Item = String>,
        microphone: impl IntoIterator<Item = String>,
    ) -> Self {
        Self {
            camera: sorted(camera),
            microphone: sorted(microphone),
        }
    }

    /// Whether no app is using either sensor.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.camera.is_empty() && self.microphone.is_empty()
    }

    /// The apps in `self` that are not in `before`, per sensor.
    #[must_use]
    pub fn started_since(&self, before: &Self) -> Self {
        Self {
            camera: added(&self.camera, &before.camera),
            microphone: added(&self.microphone, &before.microphone),
        }
    }
}

fn sorted(names: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut names: Vec<String> = names.into_iter().collect();
    names.sort_by_key(|name| name.to_lowercase());
    names.dedup();
    names
}

fn added(now: &[String], before: &[String]) -> Vec<String> {
    now.iter()
        .filter(|name| !before.contains(name))
        .cloned()
        .collect()
}

/// What changed since the last reported reading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrivacyChange {
    /// The apps using each sensor now.
    pub reading: SensorApps,
    /// The apps that just started using a sensor, when the island should
    /// pop up to say so.
    pub started: Option<SensorApps>,
}

/// The sensor use the island currently knows about.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PrivacyState {
    current: Option<SensorApps>,
}

impl PrivacyState {
    /// The latest reading, once there has been one.
    #[must_use]
    pub fn current(&self) -> Option<&SensorApps> {
        self.current.as_ref()
    }

    /// Records the latest reading and returns what changed, or `None` if it
    /// is the same as before.
    ///
    /// The first reading never pops up, so starting Islet during a call
    /// only shows the indicator.
    pub fn update(&mut self, reading: SensorApps) -> Option<PrivacyChange> {
        if self.current.as_ref() == Some(&reading) {
            return None;
        }
        let started = self
            .current
            .as_ref()
            .map(|before| reading.started_since(before))
            .filter(|started| !started.is_empty());
        self.current = Some(reading.clone());
        Some(PrivacyChange { reading, started })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|&name| name.to_owned()).collect()
    }

    fn apps(camera: &[&str], microphone: &[&str]) -> SensorApps {
        SensorApps::new(names(camera), names(microphone))
    }

    #[test]
    fn active_only_between_start_and_stop() {
        assert!(!SensorUse::default().is_active());
        assert!(SensorUse { start: 5, stop: 0 }.is_active());
        assert!(!SensorUse { start: 5, stop: 9 }.is_active());
        assert!(!SensorUse { start: 0, stop: 9 }.is_active());
    }

    #[test]
    fn parses_desktop_paths_from_key_names() {
        assert_eq!(
            AppId::from_key(
                "C:#Program Files#Google#Chrome#Application#chrome.exe",
                true
            ),
            AppId::Desktop(r"C:\Program Files\Google\Chrome\Application\chrome.exe".to_owned())
        );
        assert_eq!(
            AppId::from_key("Microsoft.WindowsCamera_8wekyb3d8bbwe", false),
            AppId::Packaged("Microsoft.WindowsCamera_8wekyb3d8bbwe".to_owned())
        );
    }

    #[test]
    fn falls_back_to_the_file_name() {
        let app = AppId::from_key(
            "C:#Users#me#AppData#Local#Discord#app-1.0#Discord.exe",
            true,
        );
        assert_eq!(app.fallback_name(), "Discord");
        assert_eq!(
            AppId::Desktop(r"D:\Tools\RECORDER.EXE".to_owned()).fallback_name(),
            "RECORDER"
        );
        assert_eq!(
            AppId::Desktop(r"C:\Tools\obs".to_owned()).fallback_name(),
            "obs"
        );
        assert_eq!(
            AppId::Desktop(r"C:\Tools\".to_owned()).fallback_name(),
            r"C:\Tools\"
        );
    }

    #[test]
    fn falls_back_to_the_package_name() {
        let camera = AppId::Packaged("Microsoft.WindowsCamera_8wekyb3d8bbwe".to_owned());
        assert_eq!(camera.fallback_name(), "WindowsCamera");
        let teams = AppId::Packaged("MSTeams_8wekyb3d8bbwe".to_owned());
        assert_eq!(teams.fallback_name(), "MSTeams");
        let odd = AppId::Packaged("Vendor._abc".to_owned());
        assert_eq!(odd.fallback_name(), "Vendor._abc");
    }

    #[test]
    fn recognizes_programs_shipped_with_windows() {
        let svchost = AppId::Desktop(r"C:\Windows\System32\svchost.exe".to_owned());
        assert!(svchost.is_system(r"C:\Windows"));
        assert!(svchost.is_system(r"c:\windows\"));
        let lookalike = AppId::Desktop(r"C:\WindowsApps\app.exe".to_owned());
        assert!(!lookalike.is_system(r"C:\Windows"));
        let chrome = AppId::Desktop(r"C:\Program Files\chrome.exe".to_owned());
        assert!(!chrome.is_system(r"C:\Windows"));
        assert!(!svchost.is_system(""));
        let packaged = AppId::Packaged("Microsoft.WindowsCamera_8wekyb3d8bbwe".to_owned());
        assert!(!packaged.is_system(r"C:\Windows"));
    }

    #[test]
    fn sorts_and_merges_app_names() {
        let reading = apps(&[], &["Zoom", "discord", "Zoom", "Chrome"]);
        assert_eq!(reading.microphone, names(&["Chrome", "discord", "Zoom"]));
        assert!(reading.camera.is_empty());
        assert!(!reading.is_empty());
        assert!(apps(&[], &[]).is_empty());
    }

    #[test]
    fn first_reading_reports_without_popup() {
        let mut state = PrivacyState::default();
        let change = state.update(apps(&["Zoom"], &["Zoom"]));
        assert_eq!(
            change,
            Some(PrivacyChange {
                reading: apps(&["Zoom"], &["Zoom"]),
                started: None,
            })
        );
        assert_eq!(state.current(), Some(&apps(&["Zoom"], &["Zoom"])));
    }

    #[test]
    fn an_empty_first_reading_is_still_reported() {
        let mut state = PrivacyState::default();
        assert!(state.update(SensorApps::default()).is_some());
        assert_eq!(state.update(SensorApps::default()), None);
    }

    #[test]
    fn ignores_identical_readings() {
        let mut state = PrivacyState::default();
        let _ = state.update(apps(&[], &["Discord"]));
        assert_eq!(state.update(apps(&[], &["Discord"])), None);
    }

    #[test]
    fn pops_up_for_the_apps_that_started() {
        let mut state = PrivacyState::default();
        let _ = state.update(apps(&[], &["Discord"]));
        let change = state.update(apps(&["Chrome"], &["Chrome", "Discord"]));
        assert_eq!(
            change.and_then(|change| change.started),
            Some(apps(&["Chrome"], &["Chrome"]))
        );
    }

    #[test]
    fn stopping_reports_quietly() {
        let mut state = PrivacyState::default();
        let _ = state.update(SensorApps::default());
        let _ = state.update(apps(&["Zoom"], &["Zoom"]));
        let change = state.update(apps(&[], &["Zoom"]));
        assert_eq!(
            change,
            Some(PrivacyChange {
                reading: apps(&[], &["Zoom"]),
                started: None,
            })
        );
    }

    #[test]
    fn serializes_for_the_ui() {
        let json = serde_json::to_value(apps(&["Zoom"], &["Discord", "Zoom"])).expect("serialize");
        assert_eq!(
            json,
            serde_json::json!({"camera": ["Zoom"], "microphone": ["Discord", "Zoom"]})
        );
    }
}
