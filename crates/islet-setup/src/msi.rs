//! Windows Installer owns elevation, transactions, upgrades and rollback.
//! The setup window only receives progress and can request cancellation.

use std::ffi::c_void;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Result, bail, ensure};
use windows::Win32::System::ApplicationInstallationAndServicing::*;
use windows::Win32::UI::WindowsAndMessaging::{IDCANCEL, IDOK};
use windows::core::HSTRING;

#[cfg(bundled)]
const PACKAGE: &[u8] = include_bytes!(env!("ISLET_SETUP_MSI"));
#[cfg(not(bundled))]
const PACKAGE: &[u8] = &[];

#[derive(Debug, PartialEq)]
pub enum Outcome {
    Installed,
    Restart,
    Cancelled,
}

fn outcome(code: u32) -> Result<Outcome> {
    match code {
        0 => Ok(Outcome::Installed),
        1641 | 3010 => Ok(Outcome::Restart),
        1602 | 1223 => Ok(Outcome::Cancelled),
        112 => bail!("There’s no room left on this drive. Free up space or choose another folder."),
        1618 => bail!("Another installation is in progress. Wait for it to finish and try again."),
        1638 => {
            bail!("Another version of Islet is already installed. Check Windows Settings → Apps.")
        }
        _ => bail!(
            "Windows Installer returned error {code}. Close Islet if it’s running, check the folder and try again."
        ),
    }
}

// Windows sends progress in ticks. Ignore the initial script costing phase,
// which can reach 100% before Windows even asks for permission.
#[derive(Default)]
struct Progress {
    total: i64,
    position: i64,
    per_action: i64,
    last: u8,
}

impl Progress {
    fn update(&mut self, message: INSTALLMESSAGE, fields: [i32; 4]) -> Option<u8> {
        let [kind, count, flag, script] = fields;
        let amount = i64::from(count.max(0));
        match message {
            INSTALLMESSAGE_PROGRESS => match kind {
                0 => {
                    self.total = if script == 0 && flag == 0 { amount } else { 0 };
                    self.position = 0;
                    self.per_action = 0;
                }
                1 => self.per_action = if flag == 1 { amount } else { 0 },
                2 => self.position += amount,
                3 => self.total += amount,
                _ => return None,
            },
            INSTALLMESSAGE_ACTIONSTART => self.per_action = 0,
            INSTALLMESSAGE_ACTIONDATA => self.position += self.per_action,
            _ => return None,
        }
        if self.total == 0 {
            return None;
        }
        let percent = (self.position * 100 / self.total).min(99) as u8;
        if percent <= self.last {
            return None;
        }
        self.last = percent;
        Some(percent)
    }
}

struct Handler<'a> {
    cancel: &'a AtomicBool,
    notify: &'a (dyn Fn(u8) + Sync),
    progress: Mutex<Progress>,
}

unsafe extern "system" fn callback(context: *mut c_void, kind: u32, record: MSIHANDLE) -> i32 {
    // SAFETY: install registers a live Handler for the synchronous MSI call only.
    let handler = unsafe { &*context.cast::<Handler>() };
    let message = INSTALLMESSAGE((kind & 0xff000000) as i32);
    if message == INSTALLMESSAGE_PROGRESS && handler.cancel.swap(false, Ordering::Relaxed) {
        return IDCANCEL.0;
    }
    let fields = if message == INSTALLMESSAGE_PROGRESS {
        // SAFETY: MSI lends the record for this callback, fields start at one.
        std::array::from_fn(|i| unsafe { MsiRecordGetInteger(record, i as u32 + 1) })
    } else {
        [0; 4]
    };
    if let Ok(mut progress) = handler.progress.lock()
        && let Some(percent) = progress.update(message, fields)
    {
        (handler.notify)(percent);
    }
    IDOK.0
}

pub fn install(path: &str, cancel: &AtomicBool, notify: impl Fn(u8) + Sync) -> Result<Outcome> {
    validate(path)?;
    let properties = HSTRING::from(format!(r#"INSTALLDIR="{path}" REBOOT=ReallySuppress"#));
    execute(properties, cancel, notify)
}

fn execute(
    properties: HSTRING,
    cancel: &AtomicBool,
    notify: impl Fn(u8) + Sync,
) -> Result<Outcome> {
    let handler = Handler {
        cancel,
        notify: &notify,
        progress: Mutex::default(),
    };
    with_package(|msi| {
        if cancel.load(Ordering::Relaxed) {
            return Ok(Outcome::Cancelled);
        }
        let filter =
            INSTALLLOGMODE_ACTIONSTART.0 | INSTALLLOGMODE_ACTIONDATA.0 | INSTALLLOGMODE_PROGRESS.0;
        // SAFETY: only one install can run in this process. Both strings, the
        // callback and its context outlive the call. Unregister before returning.
        let code = unsafe {
            let registered = MsiSetExternalUIRecord(
                Some(callback),
                filter as u32,
                Some(std::ptr::from_ref(&handler).cast()),
                None,
            );
            ensure!(
                registered == 0,
                "Cannot start Windows Installer ({registered})."
            );
            let level = MsiSetInternalUI(
                INSTALLUILEVEL(INSTALLUILEVEL_NONE.0 | INSTALLUILEVEL_UACONLY.0),
                None,
            );
            let result = MsiInstallProductW(msi, &properties);
            MsiSetExternalUIRecord(None, 0, None, None);
            MsiSetInternalUI(level, None);
            result
        };
        outcome(code)
    })
}

// The ordinary MSI wizard can bootstrap WebView2 when no web view is available.
pub fn wizard() -> Result<Outcome> {
    with_package(|msi| {
        // SAFETY: the temporary file and string live through the synchronous call.
        outcome(unsafe { MsiInstallProductW(msi, windows::core::w!("REBOOT=ReallySuppress")) })
    })
}

fn with_package(run: impl FnOnce(&HSTRING) -> Result<Outcome>) -> Result<Outcome> {
    use std::io::Read;
    use std::os::windows::fs::OpenOptionsExt;
    use windows::Win32::Storage::FileSystem::FILE_SHARE_READ;

    ensure!(
        !PACKAGE.is_empty(),
        "This build has no MSI. Run npm run setup."
    );
    let dir = tempfile::Builder::new().prefix("Islet-").tempdir()?;
    let path = dir.path().join("Islet.msi");
    std::fs::write(&path, PACKAGE)?;
    // Keep the verified payload open without write or delete sharing until MSI returns.
    let mut locked = std::fs::File::options()
        .read(true)
        .share_mode(FILE_SHARE_READ.0)
        .open(&path)?;
    let mut bytes = Vec::new();
    (&mut locked)
        .take(PACKAGE.len() as u64 + 1)
        .read_to_end(&mut bytes)?;
    ensure!(
        bytes == PACKAGE,
        "Could not verify the extracted installer."
    );
    drop(bytes);
    run(&HSTRING::from(path.as_os_str()))
}

fn validate(path: &str) -> Result<()> {
    // INSTALLDIR is quoted as a single public MSI property. Never accept a
    // quote, device prefix, drive root, or a relative component from the UI.
    let bytes = path.as_bytes();
    ensure!(
        bytes.len() > 3
            && bytes[0].is_ascii_alphabetic()
            && &bytes[1..3] == b":\\"
            && path.encode_utf16().count() <= 220
            && path[3..].split('\\').all(|part| !part.is_empty()
                && !part.ends_with([' ', '.'])
                && !part.contains(['"', '<', '>', '|', '?', '*', '/', ':'])
                && !part.contains(char::is_control))
            && !Path::new(path).is_file(),
        "Choose a local install folder such as C:\\Program Files\\Islet."
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    // Exercise the same extraction, file lock, callback and Windows Installer
    // call as setup. ADMIN only creates a source image in the temporary folder.
    #[cfg(bundled)]
    #[test]
    fn extract_embedded_package() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let source_image = |name: &str| {
            HSTRING::from(format!(
                r#"ACTION=ADMIN TARGETDIR="{}" REBOOT=ReallySuppress"#,
                dir.path().join(name).display()
            ))
        };
        let cancel = AtomicBool::new(false);
        let cancelled = execute(source_image("Cancelled"), &cancel, |_| {
            cancel.store(true, Ordering::Relaxed);
        })?;
        assert_eq!(cancelled, Outcome::Cancelled);

        let events = Mutex::new(Vec::new());
        let result = execute(
            source_image("Source image"),
            &AtomicBool::new(false),
            |value| {
                if let Ok(mut events) = events.lock() {
                    events.push(value);
                }
            },
        )?;
        assert_eq!(result, Outcome::Installed);
        assert!(dir.path().join("Source image/Islet.msi").is_file());
        let events = events.into_inner().unwrap();
        assert!(!events.is_empty());
        assert!(events.windows(2).all(|pair| pair[0] < pair[1]));
        Ok(())
    }

    #[test]
    fn accepts_spaces_but_never_another_property() {
        assert!(validate(r"C:\Program Files\Islet").is_ok());
        for path in [
            "",
            "C:\\",
            "D:folder",
            r"C:\..\foo",
            r"\\server\share",
            "D:\\a\0b",
            r#"C:\x" FOO="bar"#,
        ] {
            assert!(validate(path).is_err(), "{path}");
        }
    }

    #[test]
    fn progress_skips_costing_and_reserves_completion_for_success() {
        let mut p = Progress::default();
        let tick = INSTALLMESSAGE_PROGRESS;
        assert_eq!(p.update(tick, [0, 200, 0, 1]), None);
        assert_eq!(p.update(tick, [2, 100, 0, 0]), None);
        p.update(tick, [0, 200, 0, 0]);
        p.update(tick, [1, 40, 1, 0]);
        assert_eq!(p.update(INSTALLMESSAGE_ACTIONDATA, [0; 4]), Some(20));
        p.update(INSTALLMESSAGE_ACTIONSTART, [0; 4]);
        assert_eq!(p.update(INSTALLMESSAGE_ACTIONDATA, [0; 4]), None);
        assert_eq!(p.update(tick, [2, 160, 0, 0]), Some(99));
    }

    #[test]
    fn distinguishes_cancel_reboot_and_failure() {
        assert_eq!(outcome(1602).unwrap(), Outcome::Cancelled);
        assert_eq!(outcome(3010).unwrap(), Outcome::Restart);
        assert!(outcome(1603).is_err());
    }
}
