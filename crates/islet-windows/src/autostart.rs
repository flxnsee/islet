//! Starting with Windows, through the documented `Run` key.
//!
//! Windows starts every program listed under
//! `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` when the user
//! signs in. Settings and Task Manager list the same programs, and
//! remember the ones turned off there under
//! `Explorer\StartupApproved\Run`. That second key is not formally
//! documented, so it is only read: it says whether Islet really starts,
//! and what the user turned off there stays off.

use std::path::Path;

use islet_core::autostart::{self, Autostart};
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, WIN32_ERROR};
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_ROUTINE_FLAGS, REG_SZ, RRF_RT_REG_BINARY, RRF_RT_REG_SZ,
    RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
};
use windows::core::HSTRING;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";

/// Islet's name under both keys.
const NAME: &str = "Islet";

/// More than the longest command Windows runs at sign-in, in bytes.
const MAX_VALUE: usize = 2048;

/// Errors from reading or changing whether Islet starts with Windows.
#[derive(Debug, thiserror::Error)]
pub enum AutostartError {
    #[error("failed to read the startup entry")]
    Read(#[source] windows::core::Error),
    #[error("failed to write the startup entry")]
    Write(#[source] windows::core::Error),
    #[error("windows cannot start an app from a path this long")]
    Path,
}

/// The records that decide whether Islet starts with Windows.
#[derive(Debug)]
pub struct StartupEntry {
    run: HSTRING,
    approved: HSTRING,
}

impl Default for StartupEntry {
    fn default() -> Self {
        Self {
            run: RUN.into(),
            approved: APPROVED.into(),
        }
    }
}

impl StartupEntry {
    /// Whether Islet starts with Windows.
    ///
    /// # Errors
    ///
    /// Returns an error if the registry cannot be read.
    pub fn state(&self) -> Result<Autostart, AutostartError> {
        let registered = match read(&self.run, RRF_RT_REG_SZ) {
            Ok(_) => true,
            Err(ERROR_FILE_NOT_FOUND) => false,
            Err(status) => return Err(AutostartError::Read(status.into())),
        };
        let approval = read(&self.approved, RRF_RT_REG_BINARY).ok();
        Ok(Autostart::from_records(registered, approval.as_deref()))
    }

    /// Makes Windows start `exe` at sign-in. Returns the state after it,
    /// which is [`Autostart::Blocked`] if the user turned Islet off on
    /// Windows' list of startup apps.
    ///
    /// # Errors
    ///
    /// Returns an error if the path is too long, or the registry cannot
    /// be changed.
    pub fn turn_on(&self, exe: &Path) -> Result<Autostart, AutostartError> {
        let command = autostart::command(exe).ok_or(AutostartError::Path)?;
        let text: Vec<u16> = command.encode_utf16().chain(Some(0)).collect();
        let size = u32::try_from(size_of_val(text.as_slice())).map_err(|_| AutostartError::Path)?;
        // SAFETY: `text` is a null-terminated wide string of `size` bytes,
        // and everything passed outlives the call.
        let status = unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                &self.run,
                &HSTRING::from(NAME),
                REG_SZ.0,
                Some(text.as_ptr().cast()),
                size,
            )
        };
        status.ok().map_err(AutostartError::Write)?;
        self.state()
    }

    /// Stops Windows from starting Islet at sign-in. Returns the state
    /// after it.
    ///
    /// # Errors
    ///
    /// Returns an error if the registry cannot be changed.
    pub fn turn_off(&self) -> Result<Autostart, AutostartError> {
        // SAFETY: the strings outlive the call.
        let status =
            unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, &self.run, &HSTRING::from(NAME)) };
        if status != ERROR_FILE_NOT_FOUND {
            status.ok().map_err(AutostartError::Write)?;
        }
        self.state()
    }

    /// Points the entry at `exe` if the program it starts is gone, as
    /// after moving Islet to another folder. Returns whether it did.
    ///
    /// # Errors
    ///
    /// Returns an error if the registry cannot be read or changed.
    pub fn repair(&self, exe: &Path) -> Result<bool, AutostartError> {
        let command = match read(&self.run, RRF_RT_REG_SZ) {
            Ok(bytes) => text(&bytes),
            Err(ERROR_FILE_NOT_FOUND) => return Ok(false),
            Err(status) => return Err(AutostartError::Read(status.into())),
        };
        let gone = autostart::executable(&command).is_some_and(is_gone);
        if gone {
            self.turn_on(exe)?;
        }
        Ok(gone)
    }

    /// Stops Windows from starting `exe` at sign-in, for when it is about
    /// to be uninstalled. Another copy of Islet keeps its entry. Returns
    /// whether the entry was removed.
    ///
    /// # Errors
    ///
    /// Returns an error if the registry cannot be read or changed.
    pub fn remove(&self, exe: &Path) -> Result<bool, AutostartError> {
        let command = match read(&self.run, RRF_RT_REG_SZ) {
            Ok(bytes) => text(&bytes),
            Err(ERROR_FILE_NOT_FOUND) => return Ok(false),
            Err(status) => return Err(AutostartError::Read(status.into())),
        };
        let own = autostart::executable(&command).is_some_and(|path| same_file(path, exe));
        if own {
            self.turn_off()?;
        }
        Ok(own)
    }
}

/// Whether there is certainly nothing at `path` any more. If it cannot be
/// looked at, or its whole drive or network share is missing, it may be
/// fine again at the next sign-in.
fn is_gone(path: &Path) -> bool {
    let missing = path.try_exists().is_ok_and(|exists| !exists);
    // The last one is the root, such as `D:\`.
    let root = path.ancestors().last();
    missing && root.is_some_and(|root| root.try_exists().unwrap_or(false))
}

/// Whether two paths lead to the same file, however they are written.
fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

/// The data of Islet's value under `key`.
fn read(key: &HSTRING, kind: REG_ROUTINE_FLAGS) -> Result<Vec<u8>, WIN32_ERROR> {
    let mut data = vec![0u8; MAX_VALUE];
    let mut size = u32::try_from(data.len()).unwrap_or(0);
    // SAFETY: `data` holds `size` bytes, and everything passed outlives
    // the call.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key,
            &HSTRING::from(NAME),
            kind,
            None,
            Some(data.as_mut_ptr().cast()),
            Some(&raw mut size),
        )
    };
    if status != ERROR_SUCCESS {
        return Err(status);
    }
    data.truncate(usize::try_from(size).unwrap_or(0));
    Ok(data)
}

/// The text of a string value.
fn text(bytes: &[u8]) -> String {
    let chars: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .take_while(|&c| c != 0)
        .collect();
    String::from_utf16_lossy(&chars)
}

#[cfg(test)]
mod tests {
    use windows::Win32::System::Registry::{REG_BINARY, RegCreateKeyW, RegDeleteTreeW};

    use super::*;

    /// Keys of its own, so the tests leave the real startup apps alone.
    /// Removed when dropped.
    struct TestEntry {
        root: HSTRING,
        entry: StartupEntry,
    }

    impl TestEntry {
        fn new(name: &str) -> Self {
            let root = format!(r"Software\islet-test-{name}-{}", std::process::id());
            let entry = StartupEntry {
                run: format!(r"{root}\Run").into(),
                approved: format!(r"{root}\Approved").into(),
            };
            for key in [&entry.run, &entry.approved] {
                let mut handle = Default::default();
                // SAFETY: the string and the handle outlive the call. The
                // handle is closed when the test process ends.
                unsafe { RegCreateKeyW(HKEY_CURRENT_USER, key, &raw mut handle) }
                    .ok()
                    .expect("key");
            }
            Self {
                root: root.into(),
                entry,
            }
        }

        /// Does what Settings and Task Manager do.
        fn approve(&self, on: bool) {
            let data = [if on { 2u8 } else { 3 }, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
            // SAFETY: everything passed outlives the call.
            unsafe {
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    &self.entry.approved,
                    &HSTRING::from(NAME),
                    REG_BINARY.0,
                    Some(data.as_ptr().cast()),
                    12,
                )
            }
            .ok()
            .expect("approval");
        }

        fn command(&self) -> String {
            text(&read(&self.entry.run, RRF_RT_REG_SZ).expect("command"))
        }
    }

    impl Drop for TestEntry {
        fn drop(&mut self) {
            // SAFETY: the string outlives the call.
            let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &self.root) };
        }
    }

    #[test]
    fn turns_on_and_off() {
        let test = TestEntry::new("switch");
        let exe = Path::new(r"C:\Some Folder\islet.exe");
        assert_eq!(test.entry.state().expect("state"), Autostart::Off);
        assert_eq!(test.entry.turn_on(exe).expect("on"), Autostart::On);
        assert_eq!(test.command(), r#""C:\Some Folder\islet.exe""#);
        assert_eq!(test.entry.turn_off().expect("off"), Autostart::Off);
        assert_eq!(test.entry.turn_off().expect("off again"), Autostart::Off);
    }

    #[test]
    fn respects_the_list_of_startup_apps() {
        let test = TestEntry::new("approval");
        let exe = Path::new(r"C:\islet.exe");
        test.approve(false);
        assert_eq!(test.entry.state().expect("state"), Autostart::Off);
        assert_eq!(test.entry.turn_on(exe).expect("on"), Autostart::Blocked);
        test.approve(true);
        assert_eq!(test.entry.state().expect("state"), Autostart::On);
    }

    #[test]
    fn repairs_an_entry_whose_program_is_gone() {
        let test = TestEntry::new("repair");
        let here = std::env::current_exe().expect("exe");
        // Nothing to repair while it is off.
        assert!(!test.entry.repair(&here).expect("off"));
        assert_eq!(test.entry.state().expect("state"), Autostart::Off);

        let gone = here.with_file_name("not-there.exe");
        test.entry.turn_on(&gone).expect("on");
        assert!(test.entry.repair(&here).expect("repair"));
        assert_eq!(autostart::executable(&test.command()), Some(here.as_path()));
        // Another copy that is still there keeps its place.
        assert!(!test.entry.repair(&gone).expect("fine"));
        assert_eq!(autostart::executable(&test.command()), Some(here.as_path()));
    }

    #[test]
    fn leaves_an_entry_on_a_drive_that_is_not_there() {
        let Some(root) = ('D'..='Z')
            .map(|letter| format!(r"{letter}:\"))
            .find(|root| !Path::new(root).exists())
        else {
            // Every letter is taken, so there is nothing to check.
            return;
        };
        let test = TestEntry::new("drive");
        let here = std::env::current_exe().expect("exe");
        let away = Path::new(&root).join("Islet").join("islet.exe");
        test.entry.turn_on(&away).expect("on");
        assert!(!test.entry.repair(&here).expect("away"));
        assert_eq!(autostart::executable(&test.command()), Some(away.as_path()));
    }

    #[test]
    fn removes_only_its_own_entry() {
        let test = TestEntry::new("remove");
        let here = std::env::current_exe().expect("exe");
        // Nothing to remove while it is off.
        assert!(!test.entry.remove(&here).expect("off"));

        let other = here.with_file_name("other.exe");
        test.entry.turn_on(&other).expect("on");
        assert!(!test.entry.remove(&here).expect("other"));
        assert_eq!(test.entry.state().expect("state"), Autostart::On);

        // Windows paths are the same in any case.
        let shouted = here.to_str().expect("path").to_uppercase();
        test.entry.turn_on(Path::new(&shouted)).expect("on");
        assert!(test.entry.remove(&here).expect("own"));
        assert_eq!(test.entry.state().expect("state"), Autostart::Off);
    }

    #[test]
    fn refuses_a_path_that_is_too_long() {
        let test = TestEntry::new("long");
        let exe = "a".repeat(300);
        assert!(matches!(
            test.entry.turn_on(Path::new(&exe)),
            Err(AutostartError::Path)
        ));
        assert_eq!(test.entry.state().expect("state"), Autostart::Off);
    }
}
