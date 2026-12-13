//! Sharing the taskbar takeover with other Islets in the same Windows
//! session.
//!
//! Two builds of Islet with config folders of their own, such as an
//! installed one and one in development, can run at the same time, and the
//! auto-hide setting they change is one and the same. Without knowing
//! about each other, the second one would take the auto-hide the first set
//! for the user's own setting, and put that back when it quits.
//!
//! So the first Islet to take over records the user's own state in a tiny
//! named section of memory. Every Islet that takes over keeps a handle to
//! it, and Windows removes the section once the last handle is closed,
//! crash or not. An Islet whose takeover ends while the section is still
//! there leaves the taskbar to the others. A named mutex lets one Islet at
//! a time decide.
//!
//! Both objects are in the session's `Local\` namespace, like the taskbar
//! itself. Nothing is shared with other processes but these two objects.

use std::ptr;
use std::time::Duration;

use islet_core::taskbar::TaskbarState;
use windows::Win32::Foundation::{
    CloseHandle, HANDLE, INVALID_HANDLE_VALUE, WAIT_ABANDONED, WAIT_OBJECT_0,
};
use windows::Win32::System::Memory::{
    CreateFileMappingW, FILE_MAP, FILE_MAP_READ, FILE_MAP_WRITE, MapViewOfFile, OpenFileMappingW,
    PAGE_READWRITE, UnmapViewOfFile,
};
use windows::Win32::System::Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject};
use windows::core::HSTRING;

const LOCK_NAME: &str = r"Local\app.islet.taskbar.lock";
const RECORD_NAME: &str = r"Local\app.islet.taskbar.original";

/// How long to wait for another Islet that is deciding about the taskbar.
const LOCK_TIMEOUT: Duration = Duration::from_secs(5);

/// Size of the record: one `u32`.
const RECORD_SIZE: u32 = 4;

/// The record before anything was written to it. Windows zeroes a new
/// section.
const EMPTY: u32 = 0;
const VISIBLE: u32 = 1;
const AUTO_HIDDEN: u32 = 2;

/// Errors from sharing the takeover.
#[derive(Debug, thiserror::Error)]
pub enum ShareError {
    #[error("failed to open the shared taskbar lock")]
    Lock(#[source] windows::core::Error),
    #[error("another Islet held the shared taskbar lock for too long")]
    Busy,
    #[error("failed to share the taskbar takeover")]
    Record(#[source] windows::core::Error),
}

/// One Islet's turn to decide about the taskbar, given back when dropped.
///
/// It must be dropped on the thread that took it, since a mutex belongs to
/// a thread. The thread may take it again while it holds it.
#[derive(Debug)]
pub struct TakeoverLock {
    mutex: HANDLE,
    record: HSTRING,
}

impl TakeoverLock {
    /// Waits for the other Islets in the session to finish deciding.
    ///
    /// # Errors
    ///
    /// Returns an error if the lock cannot be opened, or if another Islet
    /// holds it for longer than a few seconds.
    pub fn acquire() -> Result<Self, ShareError> {
        Self::acquire_named(LOCK_NAME, RECORD_NAME, LOCK_TIMEOUT)
    }

    fn acquire_named(lock: &str, record: &str, timeout: Duration) -> Result<Self, ShareError> {
        // SAFETY: opens or creates a named mutex with default security,
        // without taking it yet.
        let mutex =
            unsafe { CreateMutexW(None, false, &HSTRING::from(lock)) }.map_err(ShareError::Lock)?;
        let millis = u32::try_from(timeout.as_millis()).unwrap_or(u32::MAX - 1);
        // SAFETY: `mutex` was opened above.
        let waited = unsafe { WaitForSingleObject(mutex, millis) };
        // An Islet that ended while it held the lock leaves it abandoned,
        // which hands it over all the same.
        if waited != WAIT_OBJECT_0 && waited != WAIT_ABANDONED {
            // SAFETY: closed once, here, since `Self` was not made.
            let _ = unsafe { CloseHandle(mutex) };
            return Err(ShareError::Busy);
        }
        Ok(Self {
            mutex,
            record: HSTRING::from(record),
        })
    }

    /// The user's own taskbar state, as recorded by the Islets that hold
    /// the taskbar now, or `None` if none does. This Islet's own hold
    /// counts too, so drop it before asking about the others.
    #[must_use]
    pub fn holder(&self) -> Option<TaskbarState> {
        // SAFETY: opens an existing section by name, if there is one.
        let mapping = unsafe { OpenFileMappingW(FILE_MAP_READ.0, false, &self.record) }.ok()?;
        let section = Section(mapping);
        match section.read() {
            Ok(state) => state,
            Err(err) => {
                tracing::warn!(error = %err, "failed to read the shared taskbar state");
                // Held all the same. Windows' default is the safe guess.
                Some(TaskbarState::FALLBACK)
            }
        }
    }

    /// Holds the taskbar for this Islet until the hold is dropped. The
    /// first Islet to hold it records `original`, and later ones keep that.
    ///
    /// # Errors
    ///
    /// Returns an error if the section cannot be made or written.
    pub fn hold(&self, original: TaskbarState) -> Result<TakeoverHold, ShareError> {
        // SAFETY: opens or creates a named section backed by the paging
        // file, with default security.
        let mapping = unsafe {
            CreateFileMappingW(
                INVALID_HANDLE_VALUE,
                None,
                PAGE_READWRITE,
                0,
                RECORD_SIZE,
                &self.record,
            )
        }
        .map_err(ShareError::Record)?;
        let section = Section(mapping);
        if section.read().map_err(ShareError::Record)?.is_none() {
            section.write(original).map_err(ShareError::Record)?;
        }
        Ok(TakeoverHold { _section: section })
    }
}

impl Drop for TakeoverLock {
    fn drop(&mut self) {
        // SAFETY: the mutex is owned by this thread (see the type's docs)
        // and its handle is closed once.
        unsafe {
            let _ = ReleaseMutex(self.mutex);
            let _ = CloseHandle(self.mutex);
        }
    }
}

/// This Islet's hold on the taskbar. Dropping it lets go.
#[derive(Debug)]
pub struct TakeoverHold {
    _section: Section,
}

/// An open handle to the record, closed when dropped.
#[derive(Debug)]
struct Section(HANDLE);

// SAFETY: a section handle may be used and closed from any thread, and
// `Section` closes it once, when dropped.
unsafe impl Send for Section {}

impl Section {
    fn read(&self) -> windows::core::Result<Option<TaskbarState>> {
        // SAFETY: the view is at least `RECORD_SIZE` bytes and page
        // aligned, and the record is only changed under the lock.
        let raw = self.with_view(FILE_MAP_READ, |record| unsafe {
            ptr::read_volatile(record)
        })?;
        Ok(decode(raw))
    }

    fn write(&self, state: TaskbarState) -> windows::core::Result<()> {
        // SAFETY: as in `read`.
        self.with_view(FILE_MAP_WRITE, |record| unsafe {
            ptr::write_volatile(record, encode(state));
        })
    }

    fn with_view<R>(
        &self,
        access: FILE_MAP,
        use_record: impl FnOnce(*mut u32) -> R,
    ) -> windows::core::Result<R> {
        // SAFETY: maps the whole section, which is unmapped below.
        let view = unsafe { MapViewOfFile(self.0, access, 0, 0, 0) };
        if view.Value.is_null() {
            return Err(windows::core::Error::from_thread());
        }
        let result = use_record(view.Value.cast::<u32>());
        // SAFETY: `view` was mapped above and is not used after this.
        let _ = unsafe { UnmapViewOfFile(view) };
        Ok(result)
    }
}

impl Drop for Section {
    fn drop(&mut self) {
        // SAFETY: the handle was opened for this `Section` and is closed
        // once.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

fn encode(state: TaskbarState) -> u32 {
    if state.auto_hide {
        AUTO_HIDDEN
    } else {
        VISIBLE
    }
}

fn decode(raw: u32) -> Option<TaskbarState> {
    match raw {
        VISIBLE => Some(TaskbarState { auto_hide: false }),
        AUTO_HIDDEN => Some(TaskbarState { auto_hide: true }),
        EMPTY => None,
        // Written by a newer Islet. It holds the taskbar all the same.
        _ => Some(TaskbarState::FALLBACK),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::thread;

    use super::*;

    const SHOWN: TaskbarState = TaskbarState { auto_hide: false };
    const HIDDEN: TaskbarState = TaskbarState { auto_hide: true };
    const SHORT: Duration = Duration::from_millis(50);

    /// Names of this test's own, so tests and a running Islet never meet.
    fn names(test: &str) -> (String, String) {
        let id = std::process::id();
        (
            format!(r"Local\islet-test.{id}.{test}.lock"),
            format!(r"Local\islet-test.{id}.{test}.original"),
        )
    }

    #[test]
    fn the_first_hold_records_the_original_and_the_last_one_removes_it() {
        let (lock, record) = names("hold");
        let session = TakeoverLock::acquire_named(&lock, &record, SHORT).unwrap();
        assert_eq!(session.holder(), None);

        let first = session.hold(SHOWN).unwrap();
        let second = session.hold(HIDDEN).unwrap();
        assert_eq!(session.holder(), Some(SHOWN), "the first record stays");

        drop(first);
        assert_eq!(session.holder(), Some(SHOWN), "the second still holds");
        drop(second);
        assert_eq!(session.holder(), None);
    }

    #[test]
    fn one_islet_decides_at_a_time() {
        let (lock, record) = names("lock");
        let session = TakeoverLock::acquire_named(&lock, &record, SHORT).unwrap();
        let (lock_b, record_b) = (lock.clone(), record.clone());
        let waited =
            thread::spawn(move || TakeoverLock::acquire_named(&lock_b, &record_b, SHORT).map(drop))
                .join()
                .unwrap();
        assert!(matches!(waited, Err(ShareError::Busy)));

        drop(session);
        let (lock_c, record_c) = (lock.clone(), record.clone());
        thread::spawn(move || TakeoverLock::acquire_named(&lock_c, &record_c, SHORT).map(drop))
            .join()
            .unwrap()
            .unwrap();
    }

    #[test]
    fn a_lock_left_by_an_islet_that_ended_is_handed_over() {
        let (lock, record) = names("abandoned");
        let (done_tx, done) = mpsc::channel();
        let (lock_b, record_b) = (lock.clone(), record.clone());
        thread::spawn(move || {
            let session = TakeoverLock::acquire_named(&lock_b, &record_b, SHORT).unwrap();
            // Ends without letting go, as a crash would.
            std::mem::forget(session);
            done_tx.send(()).unwrap();
        })
        .join()
        .unwrap();
        done.recv().unwrap();
        TakeoverLock::acquire_named(&lock, &record, SHORT).unwrap();
    }

    #[test]
    fn records_round_trip() {
        for state in [SHOWN, HIDDEN] {
            assert_eq!(decode(encode(state)), Some(state));
        }
        assert_eq!(decode(EMPTY), None);
        assert_eq!(decode(7), Some(TaskbarState::FALLBACK));
    }
}
