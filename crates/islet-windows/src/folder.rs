//! Windows' own folders.

use std::path::PathBuf;

use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{FOLDERID_RoamingAppData, KNOWN_FOLDER_FLAG, SHGetKnownFolderPath};

/// The folder that holds the user's app settings, `%APPDATA%`, or `None`
/// if Windows does not say. Unlike the variable, this does not depend on
/// the environment Islet was started with, which the uninstaller chooses.
#[must_use]
pub fn app_data() -> Option<PathBuf> {
    // SAFETY: the id outlives the call, and no token means the user this
    // process runs as.
    let path =
        unsafe { SHGetKnownFolderPath(&FOLDERID_RoamingAppData, KNOWN_FOLDER_FLAG(0), None) }
            .ok()?;
    // SAFETY: the call succeeded, so `path` is a null-terminated wide
    // string.
    let text = unsafe { path.to_string() };
    // SAFETY: `path` was allocated by the call and is not used again.
    unsafe { CoTaskMemFree(Some(path.as_ptr().cast_const().cast())) };
    text.ok().map(PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_app_data_folder() {
        assert!(app_data().expect("folder").is_absolute());
    }
}
