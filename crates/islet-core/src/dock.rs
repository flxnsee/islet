//! Docked mode: the island as a fixed strip along a screen edge
//! that Windows keeps free, so maximized windows stop at its edge the way
//! they stop at the taskbar.
//!
//! The strip is reserved for the island's window, and given back when
//! Islet exits. Windows also gives it back once that window is gone, but
//! in case it does not, the window holding the strip is recorded in
//! [`DockStore`] while it does. The record is removed once the strip is
//! given back, so one still there at startup names a window an earlier
//! run left docked, whose strip the next launch gives back.

use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::file;
use crate::layout::{Edge, Rect, to_physical};

/// Version of the record file this build writes.
const FILE_VERSION: u32 = 1;

/// A full-width strip on the selected edge, scaled for this monitor.
#[must_use]
pub fn strip(monitor: Rect, scale_factor: f64, thickness: f64, edge: Edge) -> Rect {
    edge.anchored(monitor, to_physical(thickness, scale_factor))
}

/// The window an earlier run left docked, if it is not `own`, the window
/// docking now. Its strip is to be given back.
#[must_use]
pub fn left_behind(recorded: Option<i64>, own: i64) -> Option<i64> {
    recorded.filter(|&window| window != own)
}

#[derive(Debug, Serialize, Deserialize)]
struct RecordFile {
    version: u32,
    /// The handle of the window that holds the strip.
    window: i64,
}

/// Errors from reading or writing the dock record.
#[derive(Debug, thiserror::Error)]
pub enum DockStoreError {
    #[error("failed to read the dock record")]
    Read(#[source] io::Error),
    #[error("the dock record is not valid")]
    Parse(#[source] serde_json::Error),
    #[error("failed to write the dock record")]
    Write(#[source] io::Error),
}

/// Where the window holding the strip is recorded while it does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DockStore {
    path: PathBuf,
}

impl DockStore {
    #[must_use]
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Reads the recorded window, or `None` if no strip is held.
    ///
    /// # Errors
    ///
    /// Returns an error if the file exists but cannot be read or is not
    /// valid.
    pub fn load(&self) -> Result<Option<i64>, DockStoreError> {
        let Some(text) = file::read_optional(&self.path).map_err(DockStoreError::Read)? else {
            return Ok(None);
        };
        let record: RecordFile =
            serde_json::from_str(file::strip_bom(&text)).map_err(DockStoreError::Parse)?;
        Ok(Some(record.window))
    }

    /// Records `window` as the one holding the strip.
    ///
    /// # Errors
    ///
    /// Returns an error if the folder or file cannot be written.
    pub fn save(&self, window: i64) -> Result<(), DockStoreError> {
        let text = serde_json::to_string_pretty(&RecordFile {
            version: FILE_VERSION,
            window,
        })
        .map_err(DockStoreError::Parse)?;
        file::write_atomic(&self.path, &text).map_err(DockStoreError::Write)
    }

    /// Forgets the record once the strip is given back.
    ///
    /// # Errors
    ///
    /// Returns an error if the file exists and cannot be removed.
    pub fn clear(&self) -> Result<(), DockStoreError> {
        file::remove(&self.path).map_err(DockStoreError::Write)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::layout::{Point, Size};

    fn rect(x: i32, y: i32, width: u32, height: u32) -> Rect {
        Rect {
            origin: Point { x, y },
            size: Size { width, height },
        }
    }

    /// A folder of its own under the system temp folder, removed when
    /// dropped.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("islet-dock-{name}-{}", std::process::id()));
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
    fn strip_spans_the_monitor_top_at_its_scale() {
        let monitor = rect(-1920, -200, 1920, 1080);
        assert_eq!(
            strip(monitor, 1.0, 64.0, Edge::Top),
            rect(-1920, -200, 1920, 64)
        );
        assert_eq!(
            strip(monitor, 1.5, 64.0, Edge::Top),
            rect(-1920, -200, 1920, 96)
        );
    }

    #[test]
    fn bottom_strip_releases_at_its_outer_edge() {
        let monitor = rect(-1920, -200, 1920, 1080);
        let bottom = strip(monitor, 1.5, 64.0, Edge::Bottom);
        assert_eq!(bottom, rect(-1920, 784, 1920, 96));
        assert_eq!(Edge::Bottom.anchored(bottom, 0), rect(-1920, 880, 1920, 0));
    }

    #[test]
    fn gives_back_only_what_another_window_left() {
        assert_eq!(left_behind(None, 7), None);
        assert_eq!(left_behind(Some(7), 7), None, "its own, still docked");
        assert_eq!(left_behind(Some(3), 7), Some(3));
    }

    #[test]
    fn store_saves_loads_and_clears() {
        let dir = TempDir::new("store");
        let store = DockStore::new(dir.0.join("nested").join("dock.json"));
        assert_eq!(store.load().expect("no file yet"), None);
        store.save(0x1234).expect("save");
        assert_eq!(store.load().expect("load"), Some(0x1234));
        let text = fs::read_to_string(store.path()).expect("read");
        assert!(text.contains("\"version\": 1"));
        store.clear().expect("clear");
        assert_eq!(store.load().expect("cleared"), None);
        store.clear().expect("clearing twice is fine");
    }

    #[test]
    fn store_reads_its_format() {
        let dir = TempDir::new("format");
        fs::create_dir_all(&dir.0).expect("dir");
        let store = DockStore::new(dir.0.join("dock.json"));
        fs::write(
            store.path(),
            "\u{feff}{ \"version\": 1, \"window\": 42, \"future\": 1 }",
        )
        .expect("write");
        assert_eq!(store.load().expect("bom and unknown fields"), Some(42));
        fs::write(store.path(), "{ broken").expect("write");
        assert!(matches!(store.load(), Err(DockStoreError::Parse(_))));
    }
}
