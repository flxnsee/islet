//! Undoing what Islet changed in Windows, before it is uninstalled.
//!
//! The uninstaller runs `islet.exe --clean-up` (see `wix/clean-up.wxs`)
//! once Islet is closed and before its files go. Afterwards no next launch
//! could put back a taskbar that a crash left auto-hidden, and Windows
//! would go on looking for Islet at sign-in. The user's settings and
//! themes stay, for if they install Islet again.
//!
//! A portable copy has no uninstaller: `islet.exe --clean-up` does the
//! same before its folder is deleted.

use std::ffi::OsString;

use islet_windows::autostart::StartupEntry;

/// The argument that makes Islet clean up instead of showing the island.
const FLAG: &str = "--clean-up";

/// Whether `args`, the command line without the program, ask to clean up.
pub fn requested(args: impl IntoIterator<Item = OsString>) -> bool {
    args.into_iter().any(|arg| arg == FLAG)
}

/// Puts the taskbar back, gives back a strip a crash left docked, and
/// removes the startup entry. Errors are only logged, since they should
/// not keep Islet from being uninstalled.
pub fn run(identifier: &str) {
    match crate::folders::config_without_app(identifier) {
        Some(dir) => {
            crate::taskbar::put_back(&dir);
            crate::dock::put_back(&dir);
        }
        None => tracing::warn!("no config folder: the taskbar is left as it is"),
    }
    let removed = std::env::current_exe()
        .map_err(|err| err.to_string())
        .and_then(|exe| {
            StartupEntry::default()
                .remove(&exe)
                .map_err(|err| err.to_string())
        });
    match removed {
        Ok(removed) => tracing::info!(removed, "checked the startup entry"),
        Err(err) => tracing::warn!(error = %err, "failed to remove the startup entry"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_flag_asks_to_clean_up() {
        let args = |list: &[&str]| list.iter().map(OsString::from).collect::<Vec<_>>();
        assert!(requested(args(&["--clean-up"])));
        assert!(!requested(args(&[])));
        assert!(!requested(args(&["clean-up", "--clean"])));
    }
}
