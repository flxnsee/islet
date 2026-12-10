//! Islet's own icon in the system tray: when it shows, and what its menu
//! offers.

use crate::settings::Settings;

/// Whether Islet has an icon in the tray.
///
/// Only while the native taskbar is left alone: the one time its tray is
/// always in sight.
#[must_use]
pub fn shows_icon(settings: &Settings) -> bool {
    !settings.taskbar.take_over
}

/// Something the icon's menu does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayCommand {
    /// Opens the settings window.
    OpenSettings,
    /// Lets Islet take over the native taskbar, which also removes the
    /// icon.
    TakeOver,
    /// Quits Islet.
    Quit,
}

impl TrayCommand {
    /// Every command, in no particular order.
    pub const ALL: [Self; 3] = [Self::OpenSettings, Self::TakeOver, Self::Quit];

    /// What the command's menu item is known as.
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::OpenSettings => "tray-settings",
            Self::TakeOver => "tray-take-over",
            Self::Quit => "tray-quit",
        }
    }

    /// The command whose menu item is known as `id`, if it is one of these.
    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|command| command.id() == id)
    }

    /// What the menu calls it.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::OpenSettings => "Settings",
            Self::TakeOver => "Hide the Windows taskbar",
            Self::Quit => "Quit Islet",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::SettingsChange;

    #[test]
    fn the_icon_shows_only_while_the_taskbar_is_left_alone() {
        let mut settings = Settings::default();
        assert!(!shows_icon(&settings));
        settings.apply(SettingsChange::TakeOver { on: false });
        assert!(shows_icon(&settings));
        settings.apply(SettingsChange::TakeOver { on: true });
        assert!(!shows_icon(&settings));
    }

    #[test]
    fn commands_are_found_by_their_id() {
        for command in TrayCommand::ALL {
            assert_eq!(TrayCommand::from_id(command.id()), Some(command));
        }
        assert_eq!(TrayCommand::from_id("settings"), None);
    }
}
