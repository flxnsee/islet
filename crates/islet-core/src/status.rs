//! Status: the network and sound marks beside the clock, and the Windows
//! panels the clock's dropdown opens.
//!
//! The Windows layer reads the network connection and the master volume
//! and hands a [`NetworkReading`] or a [`SoundReading`] to the app, which
//! forwards each one to the UI when it changes. The battery has its own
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

/// A Windows panel the island opens for the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ShellPanel {
    Start,
    /// Wi-Fi, sound and the other toggles.
    QuickSettings,
    /// The notification center with the calendar.
    Notifications,
}

/// The letter pressed with the Windows key to open a panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellShortcut {
    /// The Windows key alone.
    WinKey,
    /// The Windows key with this letter, such as `'A'`.
    WinPlus(char),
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
    }
}
