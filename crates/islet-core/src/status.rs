//! Status: the network, sound and input language marks beside the clock,
//! and the Windows panels the island opens.
//!
//! The Windows layer reads the network connection, the master volume and
//! the input language and hands a [`NetworkReading`], a [`SoundReading`]
//! or an [`InputLanguage`] to the app, which forwards each one to the UI
//! when it changes. The battery has its own
//! module, since it also pops up the island.

use serde::{Deserialize, Serialize};

use crate::level::{Level, LevelKind};

/// The most signal bars Windows reports for a wireless connection.
pub const MAX_BARS: u8 = 5;

/// The first Windows 11 build. Earlier builds are Windows 10.
pub const WINDOWS_11_BUILD: u32 = 22_000;

/// How the PC reaches the network.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Connection {
    /// No network at all.
    Offline,
    Wifi,
    Ethernet,
    Cellular,
    /// Any other adapter, such as a VPN or a phone over USB.
    Other,
}

/// One reading of the network connection, as the taskbar shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkReading {
    pub connection: Connection,
    /// Whether the connection reaches the internet. A connection that
    /// only reaches the local network, or waits behind a sign-in page,
    /// does not.
    pub internet: bool,
    /// Signal strength of a wireless connection, from 0 to [`MAX_BARS`].
    pub bars: Option<u8>,
    /// The network's name, such as the Wi-Fi network, if Windows shares it.
    pub name: Option<String>,
}

impl NetworkReading {
    /// No network.
    #[must_use]
    pub fn offline() -> Self {
        Self {
            connection: Connection::Offline,
            internet: false,
            bars: None,
            name: None,
        }
    }

    /// A reading of a connection, with `bars` clamped to [`MAX_BARS`]
    /// and a blank `name` left out.
    #[must_use]
    pub fn new(
        connection: Connection,
        internet: bool,
        bars: Option<u8>,
        name: Option<String>,
    ) -> Self {
        if connection == Connection::Offline {
            return Self::offline();
        }
        let name = name
            .map(|name| name.trim().to_owned())
            .filter(|name| !name.is_empty());
        Self {
            connection,
            internet,
            bars: bars.map(|bars| bars.min(MAX_BARS)),
            name,
        }
    }

    /// Whether the signal strength is worth reading again while nothing
    /// else changes. Windows raises no event when it does.
    #[must_use]
    pub fn has_signal(&self) -> bool {
        self.bars.is_some()
    }
}

/// The master volume, as the sound mark shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SoundReading {
    /// From 0 to 100.
    pub percent: u8,
    pub muted: bool,
}

impl SoundReading {
    /// The sound reading of a volume level, or `None` for brightness.
    #[must_use]
    pub fn from_level(level: Level) -> Option<Self> {
        (level.kind == LevelKind::Volume).then_some(Self {
            percent: level.percent,
            muted: level.muted,
        })
    }
}

/// The input language of the window in front, as the taskbar's language
/// mark shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InputLanguage {
    /// Short code, such as `ENG` or `UKR`.
    pub code: String,
    /// Full name, such as `English (United States)`.
    pub name: String,
}

impl InputLanguage {
    /// The language from what Windows says about its locale: `iso`, the
    /// three-letter ISO 639-2 code such as `eng`, `name`, its display
    /// name, and `tag`, the locale name such as `en-US`.
    ///
    /// Without `iso` the code is the language part of `tag`, and without a
    /// `name` the name is `tag`. Returns `None` if there is no code at all.
    #[must_use]
    pub fn new(iso: &str, name: &str, tag: &str) -> Option<Self> {
        let tag = tag.trim();
        let iso = iso.trim();
        let code = if iso.is_empty() {
            tag.split(['-', '_']).next().unwrap_or_default()
        } else {
            iso
        };
        if code.is_empty() {
            return None;
        }
        let name = name.trim();
        let name = if name.is_empty() { tag } else { name };
        Some(Self {
            code: code.to_uppercase(),
            name: name.to_owned(),
        })
    }
}

/// A Windows panel the island opens for the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ShellPanel {
    Start,
    /// Wi-Fi, sound and the other toggles.
    QuickSettings,
    /// The notification center with the calendar.
    Notifications,
    /// The tray's hidden icons: the flyout behind the taskbar's chevron.
    HiddenIcons,
    /// The input language switcher, which also moves to the next
    /// language.
    InputSwitcher,
}

/// The keys pressed with the Windows key to open a panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellShortcut {
    /// The Windows key alone.
    WinKey,
    /// The Windows key with this key, such as `'A'` or `' '`.
    WinPlus(char),
    /// The Windows key with this letter, which moves the keyboard focus to
    /// the taskbar, then Enter once the taskbar has it, which presses the
    /// focused button.
    WinPlusThenEnter(char),
}

impl ShellPanel {
    /// The shortcut that opens the panel on Windows `build`.
    ///
    /// Windows 11 has a key for each panel. Windows 10 keeps both in the
    /// Action Center (Windows+A), and Windows+N there can start another
    /// app instead, so both panels open the Action Center.
    #[must_use]
    pub fn shortcut(self, build: u32) -> ShellShortcut {
        match self {
            Self::Start => ShellShortcut::WinKey,
            Self::QuickSettings => ShellShortcut::WinPlus('A'),
            Self::Notifications if build >= WINDOWS_11_BUILD => ShellShortcut::WinPlus('N'),
            Self::Notifications => ShellShortcut::WinPlus('A'),
            // Windows+B focuses the first button of the notification area,
            // the chevron for the hidden icons.
            Self::HiddenIcons => ShellShortcut::WinPlusThenEnter('B'),
            Self::InputSwitcher => ShellShortcut::WinPlus(' '),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamps_bars_and_trims_names() {
        let reading =
            NetworkReading::new(Connection::Wifi, true, Some(9), Some("  Home  ".to_owned()));
        assert_eq!(reading.bars, Some(MAX_BARS));
        assert_eq!(reading.name.as_deref(), Some("Home"));
        assert!(reading.has_signal());

        let blank = NetworkReading::new(Connection::Ethernet, true, None, Some(" ".to_owned()));
        assert_eq!(blank.name, None);
        assert!(!blank.has_signal());
    }

    #[test]
    fn offline_drops_everything_else() {
        let reading =
            NetworkReading::new(Connection::Offline, true, Some(3), Some("Home".to_owned()));
        assert_eq!(reading, NetworkReading::offline());
        assert!(!reading.internet);
    }

    #[test]
    fn sound_comes_from_volume_only() {
        assert_eq!(
            SoundReading::from_level(Level::volume(0.42, true)),
            Some(SoundReading {
                percent: 42,
                muted: true
            })
        );
        assert_eq!(SoundReading::from_level(Level::brightness(70)), None);
    }

    #[test]
    fn picks_the_shortcut_for_each_windows() {
        let win10 = 19_045;
        let win11 = 26_100;
        assert_eq!(ShellPanel::Start.shortcut(win10), ShellShortcut::WinKey);
        assert_eq!(
            ShellPanel::QuickSettings.shortcut(win11),
            ShellShortcut::WinPlus('A')
        );
        assert_eq!(
            ShellPanel::Notifications.shortcut(win11),
            ShellShortcut::WinPlus('N')
        );
        assert_eq!(
            ShellPanel::Notifications.shortcut(win10),
            ShellShortcut::WinPlus('A')
        );
        // An unknown build counts as Windows 10, the safe choice.
        assert_eq!(
            ShellPanel::Notifications.shortcut(0),
            ShellShortcut::WinPlus('A')
        );
    }

    #[test]
    fn opens_the_tray_and_the_language_switcher() {
        for build in [19_045, 26_100] {
            assert_eq!(
                ShellPanel::HiddenIcons.shortcut(build),
                ShellShortcut::WinPlusThenEnter('B')
            );
            assert_eq!(
                ShellPanel::InputSwitcher.shortcut(build),
                ShellShortcut::WinPlus(' ')
            );
        }
    }

    #[test]
    fn names_the_input_language() {
        assert_eq!(
            InputLanguage::new("eng", "English (United States)", "en-US"),
            Some(InputLanguage {
                code: "ENG".to_owned(),
                name: "English (United States)".to_owned()
            })
        );
        // Without an ISO code, the language part of the tag stands in.
        let fallback = InputLanguage::new(" ", "", "uk-UA").expect("language");
        assert_eq!(fallback.code, "UK");
        assert_eq!(fallback.name, "uk-UA");
        assert_eq!(InputLanguage::new("", "Nothing", ""), None);
    }

    #[test]
    fn serializes_for_the_ui() {
        let json = serde_json::to_value(NetworkReading::new(
            Connection::Wifi,
            false,
            Some(3),
            Some("Home".to_owned()),
        ))
        .expect("serialize");
        assert_eq!(
            json,
            serde_json::json!({"connection": "wifi", "internet": false, "bars": 3, "name": "Home"})
        );
        let panel: ShellPanel = serde_json::from_str("\"quickSettings\"").expect("deserialize");
        assert_eq!(panel, ShellPanel::QuickSettings);
        let panel: ShellPanel = serde_json::from_str("\"hiddenIcons\"").expect("deserialize");
        assert_eq!(panel, ShellPanel::HiddenIcons);
        let language = InputLanguage::new("ukr", "Ukrainian (Ukraine)", "uk-UA");
        assert_eq!(
            serde_json::to_value(language).expect("serialize"),
            serde_json::json!({"code": "UKR", "name": "Ukrainian (Ukraine)"})
        );
    }
}
