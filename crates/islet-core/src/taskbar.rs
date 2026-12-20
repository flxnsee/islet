//! Taking over from the native taskbar: Islet auto-hides it while it runs
//! and puts back the state it found when it exits.
//!
//! The taskbar's state from before the takeover is saved by
//! [`TaskbarStore`] before anything changes, and the file is removed once
//! that state is back. A file still there at startup means Islet never got
//! to put it back (a crash, a forced kill or a power cut), so the saved
//! state is the user's own and the taskbar's current one is what Islet
//! left behind.
//!
//! Islet only puts the saved state back while the taskbar is still the
//! way Islet set it. If the user changed the taskbar setting in the
//! meantime, their choice stays.
//!
//! The file also says whether Islet hid the taskbar completely, since
//! Windows does not show it again by itself after a crash.
//!
//! Several Islets with config folders of their own can run in one session.
//! A later one takes the user's state from the first one's record, and
//! only the last one to let go puts it back.

use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::file;

/// Version of the saved state file this build writes.
const FILE_VERSION: u32 = 1;

/// The taskbar setting Islet changes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskbarState {
    /// Whether the taskbar hides until the pointer reaches its screen edge.
    pub auto_hide: bool,
}

impl TaskbarState {
    /// The state Islet puts the taskbar in while it runs.
    pub const TAKEN_OVER: Self = Self { auto_hide: true };

    /// The state assumed when the saved one cannot be read: Windows'
    /// default, an always visible taskbar. Guessing wrong this way only
    /// leaves the taskbar visible, never hidden for good.
    pub const FALLBACK: Self = Self { auto_hide: false };
}

/// What a run leaves behind until it has put the taskbar back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SavedTaskbar {
    /// The user's own taskbar state.
    pub original: TaskbarState,
    /// Whether Islet also hid the taskbar's windows.
    pub hidden: bool,
}

impl SavedTaskbar {
    /// What is assumed when the file cannot be read. Showing a taskbar
    /// that was never hidden changes nothing.
    pub const FALLBACK: Self = Self {
        original: TaskbarState::FALLBACK,
        hidden: true,
    };
}

/// What to do with the taskbar at startup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Startup {
    /// Take over the taskbar, and put `original` back at exit.
    TakeOver {
        /// The user's own taskbar state.
        original: TaskbarState,
        /// Whether `original` still has to be saved. It is already saved
        /// when an earlier run did not get to put it back.
        save: bool,
        /// Whether the taskbar has to change. It is already taken over
        /// after such a run, or if the user auto-hides it anyway.
        apply: bool,
    },
    /// Takeover is turned off, but an earlier run did not get to put the
    /// taskbar back. Forget the saved state, and apply `to` if it is set.
    Restore { to: Option<TaskbarState> },
    /// Takeover is turned off and there is nothing to put back.
    Leave,
}

/// Decides what to do at startup from the takeover setting, the state an
/// earlier run saved, if any, and the taskbar's state now.
///
/// `holder` is the user's own state as recorded by another Islet that
/// holds the taskbar right now, such as a second build with its own config
/// folder. The taskbar is auto-hidden because of that Islet, so its record
/// is the user's state, not the auto-hide found now. A state this Islet
/// saved itself is older still, and comes first.
#[must_use]
pub fn startup(
    take_over: bool,
    saved: Option<TaskbarState>,
    current: TaskbarState,
    holder: Option<TaskbarState>,
) -> Startup {
    match (take_over, saved) {
        (true, saved) => Startup::TakeOver {
            original: saved.or(holder).unwrap_or(current),
            save: saved.is_none(),
            apply: current != TaskbarState::TAKEN_OVER,
        },
        // The other Islet puts the taskbar back when it is done with it.
        (false, Some(_)) if holder.is_some() => Startup::Restore { to: None },
        (false, Some(original)) => Startup::Restore {
            to: restore_to(original, current),
        },
        (false, None) => Startup::Leave,
    }
}

/// The state to put the taskbar back in when the takeover ends, or `None`
/// if it should stay as it is: because it already is in `original`, or
/// because the user changed it while Islet was running.
#[must_use]
pub fn restore_to(original: TaskbarState, current: TaskbarState) -> Option<TaskbarState> {
    (current == TaskbarState::TAKEN_OVER && original != current).then_some(original)
}

/// Like [`restore_to`], when this Islet's takeover ends while
/// `others_hold` says whether another Islet still holds the taskbar. The
/// last one to let go puts it back.
#[must_use]
pub fn release_to(
    original: TaskbarState,
    current: TaskbarState,
    others_hold: bool,
) -> Option<TaskbarState> {
    if others_hold {
        None
    } else {
        restore_to(original, current)
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct SavedFile {
    version: u32,
    original: TaskbarState,
    /// Missing in files from before Islet could hide the taskbar.
    #[serde(default)]
    hidden: bool,
}

/// Errors from reading or writing the saved taskbar state.
#[derive(Debug, thiserror::Error)]
pub enum TaskbarStoreError {
    #[error("failed to read the saved taskbar state")]
    Read(#[source] io::Error),
    #[error("the saved taskbar state is not valid")]
    Parse(#[source] serde_json::Error),
    #[error("failed to write the saved taskbar state")]
    Write(#[source] io::Error),
}

/// Where the taskbar's state from before the takeover is saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskbarStore {
    path: PathBuf,
}

impl TaskbarStore {
    #[must_use]
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Reads the saved state, or `None` if no takeover is in progress.
    ///
    /// # Errors
    ///
    /// Returns an error if the file exists but cannot be read or is not
    /// valid. The caller should then assume [`SavedTaskbar::FALLBACK`].
    pub fn load(&self) -> Result<Option<SavedTaskbar>, TaskbarStoreError> {
        let Some(text) = file::read_optional(&self.path).map_err(TaskbarStoreError::Read)? else {
            return Ok(None);
        };
        let saved: SavedFile =
            serde_json::from_str(file::strip_bom(&text)).map_err(TaskbarStoreError::Parse)?;
        Ok(Some(SavedTaskbar {
            original: saved.original,
            hidden: saved.hidden,
        }))
    }

    /// Saves what to put back when the takeover ends.
    ///
    /// # Errors
    ///
    /// Returns an error if the folder or file cannot be written.
    pub fn save(&self, saved: SavedTaskbar) -> Result<(), TaskbarStoreError> {
        let text = serde_json::to_string_pretty(&SavedFile {
            version: FILE_VERSION,
            original: saved.original,
            hidden: saved.hidden,
        })
        .map_err(TaskbarStoreError::Parse)?;
        file::write_atomic(&self.path, &text).map_err(TaskbarStoreError::Write)
    }

    /// Forgets the saved state once it is back.
    ///
    /// # Errors
    ///
    /// Returns an error if the file exists and cannot be removed.
    pub fn clear(&self) -> Result<(), TaskbarStoreError> {
        file::remove(&self.path).map_err(TaskbarStoreError::Write)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    const VISIBLE: TaskbarState = TaskbarState { auto_hide: false };
    const HIDDEN: TaskbarState = TaskbarState { auto_hide: true };

    /// A folder of its own under the system temp folder, removed when
    /// dropped.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("islet-taskbar-{name}-{}", std::process::id()));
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
    fn first_takeover_saves_and_hides_the_taskbar() {
        assert_eq!(
            startup(true, None, VISIBLE, None),
            Startup::TakeOver {
                original: VISIBLE,
                save: true,
                apply: true
            }
        );
    }

    #[test]
    fn takeover_of_an_auto_hidden_taskbar_changes_nothing() {
        assert_eq!(
            startup(true, None, HIDDEN, None),
            Startup::TakeOver {
                original: HIDDEN,
                save: true,
                apply: false
            }
        );
        assert_eq!(restore_to(HIDDEN, HIDDEN), None);
    }

    #[test]
    fn after_a_crash_the_saved_state_is_the_original() {
        assert_eq!(
            startup(true, Some(VISIBLE), HIDDEN, None),
            Startup::TakeOver {
                original: VISIBLE,
                save: false,
                apply: false
            }
        );
        // The user showed the taskbar again before Islet came back.
        assert_eq!(
            startup(true, Some(VISIBLE), VISIBLE, None),
            Startup::TakeOver {
                original: VISIBLE,
                save: false,
                apply: true
            }
        );
    }

    #[test]
    fn turned_off_restores_what_a_crashed_run_left() {
        assert_eq!(
            startup(false, Some(VISIBLE), HIDDEN, None),
            Startup::Restore { to: Some(VISIBLE) }
        );
        assert_eq!(
            startup(false, Some(VISIBLE), VISIBLE, None),
            Startup::Restore { to: None },
            "already back"
        );
        assert_eq!(startup(false, None, HIDDEN, None), Startup::Leave);
        assert_eq!(startup(false, None, VISIBLE, None), Startup::Leave);
    }

    #[test]
    fn restores_only_what_islet_set() {
        assert_eq!(restore_to(VISIBLE, HIDDEN), Some(VISIBLE));
        assert_eq!(
            restore_to(VISIBLE, VISIBLE),
            None,
            "the user showed the taskbar while islet ran"
        );
    }

    #[test]
    fn a_second_islet_takes_the_original_from_the_first() {
        // The first one auto-hid a visible taskbar. The second one finds
        // it hidden, but the user's own state is the visible one.
        assert_eq!(
            startup(true, None, HIDDEN, Some(VISIBLE)),
            Startup::TakeOver {
                original: VISIBLE,
                save: true,
                apply: false
            }
        );
        // A state this Islet saved before the other one started is older.
        assert_eq!(
            startup(true, Some(HIDDEN), HIDDEN, Some(VISIBLE)),
            Startup::TakeOver {
                original: HIDDEN,
                save: false,
                apply: false
            }
        );
    }

    #[test]
    fn turned_off_leaves_a_taskbar_another_islet_holds() {
        assert_eq!(
            startup(false, Some(VISIBLE), HIDDEN, Some(VISIBLE)),
            Startup::Restore { to: None }
        );
        assert_eq!(startup(false, None, HIDDEN, Some(VISIBLE)), Startup::Leave);
    }

    #[test]
    fn only_the_last_islet_puts_the_taskbar_back() {
        assert_eq!(release_to(VISIBLE, HIDDEN, true), None);
        assert_eq!(release_to(VISIBLE, HIDDEN, false), Some(VISIBLE));
        assert_eq!(release_to(VISIBLE, VISIBLE, false), None);
    }

    #[test]
    fn store_saves_loads_and_clears() {
        let dir = TempDir::new("store");
        let store = TaskbarStore::new(dir.0.join("nested").join("taskbar.json"));
        assert_eq!(store.load().expect("no file yet"), None);
        let first = SavedTaskbar {
            original: VISIBLE,
            hidden: false,
        };
        store.save(first).expect("save");
        assert_eq!(store.load().expect("load"), Some(first));
        let second = SavedTaskbar {
            original: HIDDEN,
            hidden: true,
        };
        store.save(second).expect("save again");
        assert_eq!(store.load().expect("load again"), Some(second));
        assert!(!dir.0.join("nested").join("taskbar.json.tmp").exists());
        store.clear().expect("clear");
        assert_eq!(store.load().expect("cleared"), None);
        store.clear().expect("clearing twice is fine");
    }

    #[test]
    fn store_reads_its_format() {
        let dir = TempDir::new("format");
        fs::create_dir_all(&dir.0).expect("dir");
        let store = TaskbarStore::new(dir.0.join("taskbar.json"));
        store
            .save(SavedTaskbar {
                original: VISIBLE,
                hidden: true,
            })
            .expect("save");
        let text = fs::read_to_string(store.path()).expect("read");
        assert!(text.contains("\"version\": 1"));
        assert!(text.contains("\"autoHide\": false"));
        assert!(text.contains("\"hidden\": true"));

        fs::write(
            store.path(),
            "\u{feff}{ \"version\": 1, \"original\": { \"autoHide\": true }, \"future\": 1 }",
        )
        .expect("write");
        assert_eq!(
            store.load().expect("bom, unknown fields and an older file"),
            Some(SavedTaskbar {
                original: HIDDEN,
                hidden: false
            })
        );

        fs::write(store.path(), "{ broken").expect("write");
        assert!(matches!(store.load(), Err(TaskbarStoreError::Parse(_))));
    }
}
