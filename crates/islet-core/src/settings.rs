//! User settings, saved as `settings.json` in the app's config folder.
//!
//! Every field has a default, so a file that leaves something out, or
//! comes from an older or newer build, still reads. Unknown fields are
//! ignored.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::file;
use crate::layout::{Edge, Place};

/// Version of the settings file this build writes.
const FILE_VERSION: u32 = 1;

/// All user settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    version: u32,
    pub taskbar: TaskbarSettings,
    pub theme: ThemeSettings,
    pub island: IslandSettings,
    pub show: ShowSettings,
    pub launcher: LauncherSettings,
    pub updates: UpdateSettings,
    pub lyrics: LyricsSettings,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: FILE_VERSION,
            taskbar: TaskbarSettings::default(),
            theme: ThemeSettings::default(),
            island: IslandSettings::default(),
            show: ShowSettings::default(),
            launcher: LauncherSettings::default(),
            updates: UpdateSettings::default(),
            lyrics: LyricsSettings::default(),
        }
    }
}

/// How Islet treats the native taskbar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TaskbarSettings {
    /// Whether Islet auto-hides the native taskbar while it runs.
    pub take_over: bool,
    /// Whether it then stays hidden when the pointer reaches its screen
    /// edge, instead of sliding in.
    pub hide_completely: bool,
}

impl TaskbarSettings {
    /// Whether the taskbar never shows. Only while Islet takes over, since
    /// nothing would do its job otherwise.
    #[must_use]
    pub fn hides_completely(&self) -> bool {
        self.take_over && self.hide_completely
    }
}

impl Default for TaskbarSettings {
    fn default() -> Self {
        Self {
            take_over: true,
            hide_completely: false,
        }
    }
}

/// How the island looks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ThemeSettings {
    /// The id of the theme to wear whatever the date, from the `themes`
    /// folder next to the settings, or `None` to let `auto` decide.
    pub id: Option<String>,
    /// Without a chosen theme, whether the island wears the theme in
    /// season. Off means the island's own look.
    pub auto: bool,
}

impl Default for ThemeSettings {
    fn default() -> Self {
        Self {
            id: None,
            auto: true,
        }
    }
}

/// Where the island sits and when it gets out of the way.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct IslandSettings {
    pub edge: Edge,
    /// Horizontal alignment along that edge.
    pub place: Place,
    /// Whether it sits in a strip that Windows keeps free,
    /// so maximized windows stop at it. It never slides away then.
    pub dock: bool,
    /// Whether it slides away when the window in front reaches under it.
    pub slide_away: bool,
    /// Whether it hides while a fullscreen app is in front.
    pub hide_in_fullscreen: bool,
}

impl Default for IslandSettings {
    fn default() -> Self {
        Self {
            edge: Edge::default(),
            place: Place::default(),
            dock: false,
            slide_away: true,
            hide_in_fullscreen: true,
        }
    }
}

/// What the island's line shows besides the apps and the clock.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ShowSettings {
    /// What is playing.
    pub media: bool,
    /// The battery mark and its popups.
    pub battery: bool,
    /// The input language.
    pub language: bool,
    /// The volume and brightness popups.
    pub levels: bool,
    /// The button that shows the icons apps put in the tray. While it is
    /// on, Islet receives those icons the way the taskbar does.
    pub hidden_icons: bool,
    /// The network and sound marks.
    pub status: bool,
    /// The camera and microphone dots and their popups.
    pub privacy: bool,
    /// A short peek at each new notification, while Windows shows its
    /// banner.
    pub notifications: bool,
}

impl Default for ShowSettings {
    fn default() -> Self {
        Self {
            media: true,
            battery: true,
            language: true,
            levels: true,
            hidden_icons: true,
            status: true,
            privacy: true,
            notifications: true,
        }
    }
}

/// How the launcher opens, besides a click on Start.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct LauncherSettings {
    /// Whether Alt+Space opens it from any window.
    pub shortcut: bool,
}

impl Default for LauncherSettings {
    fn default() -> Self {
        Self { shortcut: true }
    }
}

/// How Islet keeps itself up to date.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct UpdateSettings {
    /// Whether Islet looks for a newer version by itself, now and then.
    /// It only installs one when the user asks it to.
    pub check: bool,
}

impl Default for UpdateSettings {
    fn default() -> Self {
        Self { check: true }
    }
}

/// Song lyrics.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct LyricsSettings {
    /// Whether Islet looks up the lyrics of the song playing on LRCLIB.
    /// Off unless the user turns it on, since it sends the song's title
    /// and artist to lrclib.net.
    pub find: bool,
}

/// One of the things the line can show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ShowItem {
    Media,
    Battery,
    Language,
    Levels,
    HiddenIcons,
    Status,
    Privacy,
    Notifications,
}

/// One change made in the settings window.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum SettingsChange {
    /// Whether Islet auto-hides the native taskbar.
    TakeOver { on: bool },
    /// Whether the auto-hidden taskbar never slides in either.
    HideCompletely { on: bool },
    /// Which theme the island wears: both `theme` settings at once, since
    /// choosing one decides the other.
    Theme { id: Option<String>, auto: bool },
    /// Where the island sits.
    Place { place: Place },
    /// The screen edge, independent of horizontal alignment.
    Edge { edge: Edge },
    /// Whether it docks at the chosen edge.
    Dock { on: bool },
    /// Whether it slides away from windows.
    SlideAway { on: bool },
    /// Whether it hides in fullscreen apps.
    HideInFullscreen { on: bool },
    /// Whether the line shows `item`.
    Show { item: ShowItem, on: bool },
    /// Whether Alt+Space opens the launcher.
    Shortcut { on: bool },
    /// Whether Islet looks for updates by itself.
    CheckUpdates { on: bool },
    /// Whether Islet looks up song lyrics.
    Lyrics { on: bool },
}

impl Settings {
    /// Makes `change`.
    pub fn apply(&mut self, change: SettingsChange) {
        match change {
            SettingsChange::TakeOver { on } => self.taskbar.take_over = on,
            SettingsChange::HideCompletely { on } => self.taskbar.hide_completely = on,
            SettingsChange::Theme { id, auto } => self.theme = ThemeSettings { id, auto },
            SettingsChange::Edge { edge } => self.island.edge = edge,
            SettingsChange::Place { place } => self.island.place = place,
            SettingsChange::Dock { on } => self.island.dock = on,
            SettingsChange::SlideAway { on } => self.island.slide_away = on,
            SettingsChange::HideInFullscreen { on } => self.island.hide_in_fullscreen = on,
            SettingsChange::Shortcut { on } => self.launcher.shortcut = on,
            SettingsChange::CheckUpdates { on } => self.updates.check = on,
            SettingsChange::Lyrics { on } => self.lyrics.find = on,
            SettingsChange::Show { item, on } => {
                let show = &mut self.show;
                let shown = match item {
                    ShowItem::Media => &mut show.media,
                    ShowItem::Battery => &mut show.battery,
                    ShowItem::Language => &mut show.language,
                    ShowItem::Levels => &mut show.levels,
                    ShowItem::HiddenIcons => &mut show.hidden_icons,
                    ShowItem::Status => &mut show.status,
                    ShowItem::Privacy => &mut show.privacy,
                    ShowItem::Notifications => &mut show.notifications,
                };
                *shown = on;
            }
        }
    }

    /// The settings as the text of a settings file.
    ///
    /// # Errors
    ///
    /// Returns an error only if serialization itself is broken.
    pub fn to_json(&self) -> Result<String, SettingsError> {
        let file = Self {
            version: FILE_VERSION,
            ..self.clone()
        };
        serde_json::to_string_pretty(&file).map_err(SettingsError::Parse)
    }

    /// Reads the text of a settings file.
    ///
    /// # Errors
    ///
    /// Returns an error if the text is not a settings file.
    pub fn from_json(text: &str) -> Result<Self, SettingsError> {
        serde_json::from_str(file::strip_bom(text)).map_err(SettingsError::Parse)
    }
}

/// Errors from reading or writing settings.
#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    #[error("failed to read the settings file")]
    Read(#[source] io::Error),
    #[error("the settings file is not valid")]
    Parse(#[source] serde_json::Error),
    #[error("failed to write the settings file")]
    Write(#[source] io::Error),
}

/// Where settings are saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsStore {
    path: PathBuf,
}

impl SettingsStore {
    #[must_use]
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Reads the settings, or `None` if there is no settings file yet.
    ///
    /// # Errors
    ///
    /// Returns an error if the file exists but cannot be read or is not
    /// valid. The caller should use the defaults and leave the file alone,
    /// since the user may be in the middle of editing it.
    pub fn load(&self) -> Result<Option<Settings>, SettingsError> {
        file::read_optional(&self.path)
            .map_err(SettingsError::Read)?
            .map(|text| Settings::from_json(&text))
            .transpose()
    }

    /// Makes `change` and saves it. It is made to the settings in the
    /// file, so edits made there by hand since it was last read are kept,
    /// or to `current` if there is no file that can be read. A file that
    /// is not valid is kept as `settings.json.bak`.
    ///
    /// # Errors
    ///
    /// Returns an error if the file cannot be read or written. Nothing is
    /// saved then.
    pub fn change(
        &self,
        current: &Settings,
        change: SettingsChange,
    ) -> Result<Settings, SettingsError> {
        let mut settings = match self.load() {
            Ok(saved) => saved.unwrap_or_else(|| current.clone()),
            Err(SettingsError::Parse(_)) => {
                fs::copy(&self.path, self.backup_path()).map_err(SettingsError::Write)?;
                current.clone()
            }
            Err(err) => return Err(err),
        };
        settings.apply(change);
        self.save(&settings)?;
        Ok(settings)
    }

    fn backup_path(&self) -> PathBuf {
        let mut path = self.path.as_os_str().to_owned();
        path.push(".bak");
        path.into()
    }

    /// Saves `settings`, replacing the file in one step.
    ///
    /// # Errors
    ///
    /// Returns an error if the folder or file cannot be written.
    pub fn save(&self, settings: &Settings) -> Result<(), SettingsError> {
        file::write_atomic(&self.path, &settings.to_json()?).map_err(SettingsError::Write)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of its own under the system temp folder, removed when
    /// dropped.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("islet-settings-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            Self(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn takes_over_the_taskbar_by_default() {
        assert!(Settings::default().taskbar.take_over);
        assert!(Settings::from_json("{}").expect("empty").taskbar.take_over);
        assert!(
            Settings::from_json(r#"{ "taskbar": {} }"#)
                .expect("empty taskbar")
                .taskbar
                .take_over
        );
    }

    #[test]
    fn reads_the_takeover_switch() {
        let text =
            "\u{feff}{ \"version\": 1, \"taskbar\": { \"takeOver\": false }, \"future\": 2 }";
        assert!(!Settings::from_json(text).expect("parse").taskbar.take_over);
        assert!(Settings::from_json(r#"{ "taskbar": { "takeOver": "no" } }"#).is_err());
        assert!(Settings::from_json("{ broken").is_err());
    }

    #[test]
    fn the_taskbar_slides_in_unless_hidden_completely() {
        assert!(!Settings::default().taskbar.hides_completely());
        // Files from before the setting existed keep it within reach.
        let old = Settings::from_json(r#"{ "taskbar": { "takeOver": true } }"#).expect("old");
        assert!(!old.taskbar.hides_completely());
        let mut on =
            Settings::from_json(r#"{ "taskbar": { "hideCompletely": true } }"#).expect("on");
        assert!(on.taskbar.hides_completely());
        on.apply(SettingsChange::TakeOver { on: false });
        assert!(!on.taskbar.hides_completely(), "nothing stands in for it");
        assert!(on.taskbar.hide_completely, "kept for the next takeover");
    }

    #[test]
    fn floats_unless_docked() {
        assert!(!Settings::default().island.dock);
        // Files from before the setting existed keep the island floating.
        let old = Settings::from_json(r#"{ "island": { "place": "left" } }"#).expect("old");
        assert_eq!(old.island.edge, Edge::Top);
        assert!(!old.island.dock);
        let on = Settings::from_json(r#"{ "island": { "dock": true } }"#).expect("on");
        assert!(on.island.dock);
        assert!(on.island.slide_away, "kept for when it floats again");
    }

    #[test]
    fn finds_no_lyrics_unless_turned_on() {
        assert!(!Settings::default().lyrics.find);
        // Files from before the setting existed send nothing either.
        assert!(
            !Settings::from_json(r#"{ "version": 1 }"#)
                .expect("old")
                .lyrics
                .find
        );
        let on = Settings::from_json(r#"{ "lyrics": { "find": true } }"#).expect("on");
        assert!(on.lyrics.find);
    }

    #[test]
    fn reads_the_chosen_theme() {
        assert_eq!(Settings::default().theme.id, None);
        let text = r#"{ "theme": { "id": "winter" } }"#;
        let settings = Settings::from_json(text).expect("parse");
        assert_eq!(settings.theme.id.as_deref(), Some("winter"));
        assert!(settings.taskbar.take_over);
        let none = Settings::from_json(r#"{ "theme": { "id": null } }"#).expect("null");
        assert_eq!(none.theme.id, None);
    }

    #[test]
    fn follows_the_seasons_unless_turned_off() {
        assert!(Settings::default().theme.auto);
        // Files from before the setting existed follow the seasons too.
        let old = Settings::from_json(r#"{ "version": 1, "theme": { "id": null } }"#).expect("old");
        assert!(old.theme.auto);
        let off = Settings::from_json(r#"{ "theme": { "auto": false } }"#).expect("off");
        assert!(!off.theme.auto);
        assert_eq!(off.theme.id, None);
    }

    #[test]
    fn writes_every_setting() {
        let text = Settings::default().to_json().expect("json");
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&text).expect("value"),
            serde_json::json!({
                "version": 1,
                "taskbar": { "takeOver": true, "hideCompletely": false },
                "theme": { "id": null, "auto": true },
                "island": {
                    "edge": "top",
                    "place": "center",
                    "dock": false,
                    "slideAway": true,
                    "hideInFullscreen": true
                },
                "show": {
                    "media": true,
                    "battery": true,
                    "language": true,
                    "levels": true,
                    "hiddenIcons": true,
                    "status": true,
                    "privacy": true,
                    "notifications": true
                },
                "launcher": { "shortcut": true },
                "updates": { "check": true },
                "lyrics": { "find": false }
            })
        );
    }

    /// The change the settings window sends as `json`.
    fn change(json: &str) -> SettingsChange {
        serde_json::from_str(json).expect("change")
    }

    #[test]
    fn makes_the_changes_the_window_sends() {
        let mut settings = Settings::default();
        for json in [
            r#"{ "type": "takeOver", "on": false }"#,
            r#"{ "type": "hideCompletely", "on": true }"#,
            r#"{ "type": "theme", "id": "winter", "auto": false }"#,
            r#"{ "type": "edge", "edge": "bottom" }"#,
            r#"{ "type": "place", "place": "right" }"#,
            r#"{ "type": "dock", "on": true }"#,
            r#"{ "type": "slideAway", "on": false }"#,
            r#"{ "type": "hideInFullscreen", "on": false }"#,
            r#"{ "type": "show", "item": "hiddenIcons", "on": false }"#,
            r#"{ "type": "shortcut", "on": false }"#,
            r#"{ "type": "checkUpdates", "on": false }"#,
            r#"{ "type": "lyrics", "on": true }"#,
        ] {
            settings.apply(change(json));
        }
        assert_eq!(
            Settings::from_json(&settings.to_json().unwrap()).unwrap(),
            settings
        );
        assert!(!settings.taskbar.take_over);
        assert!(settings.taskbar.hide_completely);
        assert_eq!(settings.theme.id.as_deref(), Some("winter"));
        assert!(!settings.theme.auto);
        assert_eq!(
            settings.island,
            IslandSettings {
                edge: Edge::Bottom,
                place: Place::Right,
                dock: true,
                slide_away: false,
                hide_in_fullscreen: false,
            }
        );
        assert_eq!(
            settings.show,
            ShowSettings {
                hidden_icons: false,
                ..ShowSettings::default()
            }
        );
        assert!(!settings.launcher.shortcut);
        assert!(!settings.updates.check);
        assert!(settings.lyrics.find);
        settings.apply(change(r#"{ "type": "theme", "id": null, "auto": true }"#));
        assert_eq!(settings.theme, ThemeSettings::default());
    }

    #[test]
    fn each_item_can_be_hidden_and_shown_again() {
        use ShowItem::{
            Battery, HiddenIcons, Language, Levels, Media, Notifications, Privacy, Status,
        };
        for item in [
            Media,
            Battery,
            Language,
            Levels,
            HiddenIcons,
            Status,
            Privacy,
            Notifications,
        ] {
            let mut settings = Settings::default();
            settings.apply(SettingsChange::Show { item, on: false });
            assert_ne!(settings, Settings::default(), "{item:?}");
            settings.apply(SettingsChange::Show { item, on: true });
            assert_eq!(settings, Settings::default(), "{item:?}");
        }
    }

    #[test]
    fn changing_keeps_edits_made_by_hand() {
        let dir = TempDir::new("change");
        fs::create_dir_all(&dir.0).expect("dir");
        let store = SettingsStore::new(dir.0.join("settings.json"));
        fs::write(store.path(), r#"{ "taskbar": { "takeOver": false } }"#).expect("write");
        let changed = store
            .change(
                &Settings::default(),
                SettingsChange::SlideAway { on: false },
            )
            .expect("change");
        assert!(!changed.taskbar.take_over);
        assert!(!changed.island.slide_away);
        assert_eq!(store.load().expect("load"), Some(changed));
    }

    #[test]
    fn changing_keeps_a_copy_of_a_broken_file() {
        let dir = TempDir::new("change-broken");
        fs::create_dir_all(&dir.0).expect("dir");
        let store = SettingsStore::new(dir.0.join("settings.json"));
        fs::write(store.path(), "{ broken").expect("write");
        let changed = store
            .change(&Settings::default(), SettingsChange::TakeOver { on: false })
            .expect("change");
        assert!(!changed.taskbar.take_over);
        assert_eq!(store.load().expect("load"), Some(changed));
        assert_eq!(
            fs::read_to_string(dir.0.join("settings.json.bak")).expect("copy"),
            "{ broken"
        );
    }

    #[test]
    fn store_saves_and_loads() {
        let dir = TempDir::new("store");
        let store = SettingsStore::new(dir.0.join("nested").join("settings.json"));
        assert_eq!(store.load().expect("no file yet"), None);
        let mut settings = Settings::default();
        settings.taskbar.take_over = false;
        store.save(&settings).expect("save");
        assert_eq!(store.load().expect("load"), Some(settings));
    }

    #[test]
    fn store_leaves_a_broken_file_alone() {
        let dir = TempDir::new("broken");
        fs::create_dir_all(&dir.0).expect("dir");
        let store = SettingsStore::new(dir.0.join("settings.json"));
        fs::write(store.path(), "{ broken").expect("write");
        assert!(matches!(store.load(), Err(SettingsError::Parse(_))));
        assert_eq!(
            fs::read_to_string(store.path()).expect("still there"),
            "{ broken"
        );
    }
}
