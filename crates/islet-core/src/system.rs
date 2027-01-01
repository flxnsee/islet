//! The parts of Windows the island leads to: the desktop, tools and
//! settings pages, and turning the PC off.

use serde::{Deserialize, Serialize};

/// Something of Windows' own the island opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SystemTool {
    /// Moves every window out of the way, or back.
    ShowDesktop,
    /// Every open window and desktop at once.
    TaskView,
    FileExplorer,
    TaskManager,
    Settings,
    WifiSettings,
    BluetoothSettings,
    SoundSettings,
    PowerSettings,
    NotificationSettings,
    LanguageSettings,
}

/// How to open a [`SystemTool`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolTarget {
    /// The Windows key with this key.
    WinPlus(char),
    /// An address the shell opens.
    Open(&'static str),
    /// A program in the Windows folder.
    Windows(&'static str),
    /// A program in Windows' system folder.
    System(&'static str),
}

impl SystemTool {
    #[must_use]
    pub fn target(self) -> ToolTarget {
        match self {
            Self::ShowDesktop => ToolTarget::WinPlus('D'),
            Self::TaskView => ToolTarget::WinPlus('\t'),
            Self::FileExplorer => ToolTarget::Windows("explorer.exe"),
            Self::TaskManager => ToolTarget::System("taskmgr.exe"),
            Self::Settings => ToolTarget::Open("ms-settings:"),
            Self::WifiSettings => ToolTarget::Open("ms-settings:network-wifi"),
            Self::BluetoothSettings => ToolTarget::Open("ms-settings:bluetooth"),
            Self::SoundSettings => ToolTarget::Open("ms-settings:sound"),
            Self::PowerSettings => ToolTarget::Open("ms-settings:powersleep"),
            Self::NotificationSettings => ToolTarget::Open("ms-settings:notifications"),
            Self::LanguageSettings => ToolTarget::Open("ms-settings:regionlanguage"),
        }
    }
}

/// What the power buttons do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PowerAction {
    Lock,
    Sleep,
    Restart,
    ShutDown,
}

/// A file the user opened lately in an app.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentFile {
    pub name: String,
    pub path: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_the_ui_sends() {
        let tool: SystemTool = serde_json::from_str("\"taskView\"").expect("tool");
        assert_eq!(tool.target(), ToolTarget::WinPlus('\t'));
        // A program is never opened by its name alone.
        let program = SystemTool::FileExplorer.target();
        assert_eq!(program, ToolTarget::Windows("explorer.exe"));
        let action: PowerAction = serde_json::from_str("\"shutDown\"").expect("action");
        assert_eq!(action, PowerAction::ShutDown);
    }
}
