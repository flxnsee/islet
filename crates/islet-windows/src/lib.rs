//! Islet Windows integrations.
//!
//! Everything here uses documented Win32 and WinRT APIs. Other apps'
//! windows are only listed and sent the same requests their own title
//! bar buttons send. Nothing is injected into or hooked in other
//! processes.

#[cfg(windows)]
pub mod accent;
#[cfg(windows)]
pub mod apps;
#[cfg(windows)]
pub mod apps_watch;
#[cfg(windows)]
pub mod autostart;
#[cfg(windows)]
pub mod banner;
#[cfg(windows)]
pub mod battery;
#[cfg(windows)]
pub mod brightness;
#[cfg(windows)]
pub mod com;
#[cfg(windows)]
pub mod cover;
#[cfg(windows)]
pub mod display;
#[cfg(windows)]
pub mod dll;
#[cfg(windows)]
pub mod dock;
#[cfg(windows)]
pub mod folder;
#[cfg(windows)]
pub mod frame;
#[cfg(windows)]
pub mod fullscreen;
#[cfg(windows)]
pub mod hotkey;
#[cfg(windows)]
pub mod language;
#[cfg(windows)]
pub mod launcher;
#[cfg(windows)]
pub mod media;
#[cfg(windows)]
pub mod network;
#[cfg(windows)]
pub mod notifications;
#[cfg(windows)]
pub mod power;
#[cfg(windows)]
pub mod privacy;
#[cfg(windows)]
pub mod quick;
#[cfg(windows)]
pub mod region;
#[cfg(windows)]
pub mod shell;
#[cfg(windows)]
pub mod taskbar;
#[cfg(windows)]
pub mod taskbar_hide;
#[cfg(windows)]
pub mod taskbar_share;
#[cfg(windows)]
pub mod thumbnail;
#[cfg(windows)]
pub mod tray_host;
#[cfg(windows)]
pub mod volume;
#[cfg(windows)]
pub mod wifi;
