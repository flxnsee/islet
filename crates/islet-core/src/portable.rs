//! Portable Islet: a copy that keeps everything it saves in its own folder.
//!
//! A folder named `data` next to `islet.exe` makes that copy portable, as
//! the portable `.zip` comes. Its settings, pins, themes and the saved
//! taskbar state then go in `data\config`, what it caches in
//! `data\cache`, and the web view's own files in `data\webview`, instead
//! of the user's `%APPDATA%` and `%LOCALAPPDATA%`. Moving the folder moves
//! all of it. Without that folder, as when installed, Islet uses Windows'
//! folders for the user.

use std::path::{Path, PathBuf};

/// The folder next to `islet.exe` that makes it portable.
pub const DATA_DIR: &str = "data";

/// Settings, pins, themes and other files Islet keeps.
const CONFIG_DIR: &str = "config";

/// Files Islet can fetch again, such as song lyrics.
const CACHE_DIR: &str = "cache";

/// The web view's profile: its storage, caches and logs.
const WEBVIEW_DIR: &str = "webview";

/// Where a portable copy keeps its files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortableFolders {
    root: PathBuf,
}

impl PortableFolders {
    /// The folders of the copy whose program is `exe`, or `None` if it is
    /// not portable: there is no `data` folder next to it.
    #[must_use]
    pub fn find(exe: &Path) -> Option<Self> {
        let root = exe.parent()?.join(DATA_DIR);
        root.is_dir().then_some(Self { root })
    }

    /// The `data` folder itself.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Where settings, pins, themes and the saved taskbar state go, as
    /// `%APPDATA%\app.islet.desktop` does when installed.
    #[must_use]
    pub fn config(&self) -> PathBuf {
        self.root.join(CONFIG_DIR)
    }

    /// Where files that can be fetched again go.
    #[must_use]
    pub fn cache(&self) -> PathBuf {
        self.root.join(CACHE_DIR)
    }

    /// Where the web view keeps its profile.
    #[must_use]
    pub fn webview(&self) -> PathBuf {
        self.root.join(WEBVIEW_DIR)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    /// A folder of its own under the system temp folder, removed when
    /// dropped.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("islet-portable-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).expect("dir");
            Self(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_data_folder_next_to_the_program_makes_it_portable() {
        let dir = TempDir::new("data");
        fs::create_dir(dir.0.join("data")).expect("data");
        let folders = PortableFolders::find(&dir.0.join("islet.exe")).expect("portable");
        assert_eq!(folders.root(), dir.0.join("data"));
        assert_eq!(folders.config(), dir.0.join("data").join("config"));
        assert_eq!(folders.cache(), dir.0.join("data").join("cache"));
        assert_eq!(folders.webview(), dir.0.join("data").join("webview"));
    }

    #[test]
    fn without_a_data_folder_it_is_installed() {
        let dir = TempDir::new("none");
        assert_eq!(PortableFolders::find(&dir.0.join("islet.exe")), None);
    }

    #[test]
    fn a_file_named_data_does_not_count() {
        let dir = TempDir::new("file");
        fs::write(dir.0.join("data"), "").expect("file");
        assert_eq!(PortableFolders::find(&dir.0.join("islet.exe")), None);
    }

    #[test]
    fn a_program_without_a_folder_is_not_portable() {
        assert_eq!(PortableFolders::find(Path::new("")), None);
    }
}
