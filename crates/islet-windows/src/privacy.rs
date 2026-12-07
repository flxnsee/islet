//! Which apps are using the camera or the microphone, from the records
//! Windows keeps for its own privacy indicator and settings page.
//!
//! For every app that asks for the camera or the microphone, Windows
//! writes the start and stop time of its last use under
//! `HKCU\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore`,
//! in a `webcam` or `microphone` key. Packaged apps are subkeys named by
//! package family; desktop apps are listed under `NonPackaged`, named by
//! executable path. The same layout under `HKLM` holds system services. An
//! app is using the sensor while its stop time is 0.
//!
//! The functions used here are documented registry functions, but the
//! layout of these keys is not formally documented. It is what the
//! Windows privacy settings page reads, and has been stable since Windows
//! 10 version 1903.
//!
//! One worker thread asks the registry to signal an event when anything
//! under those keys changes, and sleeps until it does, so nothing is
//! polled. Nothing is loaded into the apps being watched.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use islet_core::privacy::{
    AppId, PrivacyChange, PrivacyState, SYSTEM_APP_NAME, SensorApps, SensorUse,
};
use windows::Win32::Foundation::{
    CloseHandle, ERROR_NO_MORE_ITEMS, ERROR_SUCCESS, HANDLE, WAIT_OBJECT_0,
};
use windows::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, REG_NOTIFY_CHANGE_LAST_SET,
    REG_NOTIFY_CHANGE_NAME, RRF_RT_REG_QWORD, RegCloseKey, RegEnumKeyExW, RegGetValueW,
    RegNotifyChangeKeyValue, RegOpenKeyExW,
};
use windows::Win32::System::Threading::{
    CreateEventW, INFINITE, SetEvent, WaitForMultipleObjects, WaitForSingleObject,
};
use windows::core::{HSTRING, PCWSTR, PWSTR, w};

const CONSENT_STORE: &str =
    r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore";

/// How long to wait for more changes after the first one before reading.
/// Starting a call writes several values in a row; they are read once.
const SETTLE: Duration = Duration::from_millis(100);

/// Registry key names are at most 255 characters.
const MAX_KEY_NAME: usize = 256;

/// Errors from starting the privacy watcher.
#[derive(Debug, thiserror::Error)]
pub enum PrivacyError {
    #[error("failed to create an event")]
    Event(#[source] windows::core::Error),
    #[error("failed to start the privacy thread")]
    Thread(#[source] std::io::Error),
    #[error("this version of Windows does not record camera and microphone use")]
    NoRecords,
    #[error("the privacy thread stopped")]
    Stopped,
}

#[derive(Debug, Clone, Copy)]
enum Sensor {
    Camera,
    Microphone,
}

impl Sensor {
    const ALL: [Self; 2] = [Self::Camera, Self::Microphone];

    fn key_name(self) -> &'static str {
        match self {
            Self::Camera => "webcam",
            Self::Microphone => "microphone",
        }
    }
}

/// Watches which apps use the camera and the microphone.
///
/// Dropping the watcher stops the worker thread.
#[derive(Debug)]
pub struct PrivacyWatcher {
    shutdown: Arc<Event>,
}

impl PrivacyWatcher {
    /// Starts watching. `on_change` runs on the worker thread with the
    /// current reading right away, then whenever it changes.
    ///
    /// # Errors
    ///
    /// Returns an error if Windows keeps no records of camera and
    /// microphone use, or the worker cannot start.
    pub fn start(on_change: impl Fn(PrivacyChange) + Send + 'static) -> Result<Self, PrivacyError> {
        // Manual reset, so it stays set for every wait after it is set.
        let shutdown = Arc::new(Event::new(true).map_err(PrivacyError::Event)?);
        let worker_shutdown = Arc::clone(&shutdown);
        let (ready_tx, ready_rx) = mpsc::channel();
        thread::Builder::new()
            .name("islet-privacy".to_owned())
            .spawn(move || {
                // Change notifications belong to the thread that asked for
                // them, so the keys are opened and armed here.
                match Watched::open_all() {
                    Ok(watched) => {
                        let _ = ready_tx.send(Ok(()));
                        run(&worker_shutdown, &watched, &on_change);
                    }
                    Err(err) => {
                        let _ = ready_tx.send(Err(err));
                    }
                }
            })
            .map_err(PrivacyError::Thread)?;
        ready_rx.recv().map_err(|_| PrivacyError::Stopped)??;
        Ok(Self { shutdown })
    }
}

impl Drop for PrivacyWatcher {
    fn drop(&mut self) {
        self.shutdown.set();
    }
}

/// One sensor's records under one registry root, with the event the
/// registry signals when they change.
struct Watched {
    sensor: Sensor,
    key: Key,
    event: Event,
}

impl Watched {
    /// Opens and arms every sensor key that exists, under the current user
    /// and the machine.
    fn open_all() -> Result<Vec<Self>, PrivacyError> {
        let mut watched = Vec::new();
        for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
            for sensor in Sensor::ALL {
                let path = format!(r"{CONSENT_STORE}\{}", sensor.key_name());
                let Some(key) = Key::open(root, &path) else {
                    continue;
                };
                let event = Event::new(false).map_err(PrivacyError::Event)?;
                let entry = Self { sensor, key, event };
                if entry.arm() {
                    watched.push(entry);
                }
            }
        }
        if watched.is_empty() {
            return Err(PrivacyError::NoRecords);
        }
        Ok(watched)
    }

    /// Asks the registry to signal the event at the next change anywhere
    /// under the key. Each request fires once.
    fn arm(&self) -> bool {
        // SAFETY: the key and the event are open handles owned by `self`.
        let status = unsafe {
            RegNotifyChangeKeyValue(
                self.key.0,
                true,
                REG_NOTIFY_CHANGE_NAME | REG_NOTIFY_CHANGE_LAST_SET,
                Some(self.event.0),
                true,
            )
        };
        if status != ERROR_SUCCESS {
            tracing::debug!(sensor = ?self.sensor, ?status, "failed to watch sensor records");
        }
        status == ERROR_SUCCESS
    }
}

fn run(shutdown: &Event, watched: &[Watched], on_change: &impl Fn(PrivacyChange)) {
    let windows_dir = windows_dir();
    let mut names = HashMap::new();
    let mut state = PrivacyState::default();
    refresh(watched, &windows_dir, &mut names, &mut state, on_change);

    // The shutdown event comes first, so it wins when several are set.
    let handles: Vec<HANDLE> = std::iter::once(shutdown.0)
        .chain(watched.iter().map(|entry| entry.event.0))
        .collect();
    loop {
        // SAFETY: every handle is an open event that outlives the wait.
        let result = unsafe { WaitForMultipleObjects(&handles, false, INFINITE) };
        let fired = usize::try_from(result.0.wrapping_sub(WAIT_OBJECT_0.0)).unwrap_or(usize::MAX);
        if fired == 0 {
            return;
        }
        let Some(first) = fired.checked_sub(1).and_then(|i| watched.get(i)) else {
            tracing::warn!(?result, "stopped watching sensor records");
            return;
        };
        if shutdown.wait(SETTLE) {
            return;
        }
        // Arm again before reading, so a change during the read is not
        // missed. Other keys that fired meanwhile are armed again too;
        // checking their auto-reset events clears them.
        first.arm();
        for entry in watched {
            if !std::ptr::eq(entry, first) && entry.event.wait(Duration::ZERO) {
                entry.arm();
            }
        }
        refresh(watched, &windows_dir, &mut names, &mut state, on_change);
    }
}

fn refresh(
    watched: &[Watched],
    windows_dir: &str,
    names: &mut HashMap<AppId, String>,
    state: &mut PrivacyState,
    on_change: &impl Fn(PrivacyChange),
) {
    let mut camera = Vec::new();
    let mut microphone = Vec::new();
    for entry in watched {
        for app in active_apps(&entry.key) {
            let name = names
                .entry(app)
                .or_insert_with_key(|app| display_name(app, windows_dir))
                .clone();
            match entry.sensor {
                Sensor::Camera => camera.push(name),
                Sensor::Microphone => microphone.push(name),
            }
        }
    }
    if let Some(change) = state.update(SensorApps::new(camera, microphone)) {
        tracing::debug!(reading = ?change.reading, started = ?change.started, "sensor use changed");
        on_change(change);
    }
}

/// The apps using the sensor whose records are under `key`.
fn active_apps(key: &Key) -> Vec<AppId> {
    let mut apps = Vec::new();
    for name in key.subkeys() {
        if name.eq_ignore_ascii_case("NonPackaged") {
            let Some(desktop) = Key::open(key.0, &name) else {
                continue;
            };
            for path in desktop.subkeys() {
                if desktop.sensor_use(&path).is_active() {
                    apps.push(AppId::from_key(&path, true));
                }
            }
        } else if key.sensor_use(&name).is_active() {
            apps.push(AppId::from_key(&name, false));
        }
    }
    apps
}

/// The name the island shows for `app`: "Windows" for system services,
/// the description in a desktop app's version info (such as "Google
/// Chrome"), or a name made from its file or package name.
fn display_name(app: &AppId, windows_dir: &str) -> String {
    if app.is_system(windows_dir) {
        return SYSTEM_APP_NAME.to_owned();
    }
    if let AppId::Desktop(path) = app
        && let Some(description) = file_description(path)
    {
        return description;
    }
    app.fallback_name()
}

fn windows_dir() -> String {
    std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_owned())
}

/// The `FileDescription` from an executable's version info, in its own
/// language or else US English.
fn file_description(path: &str) -> Option<String> {
    let path = HSTRING::from(path);
    // SAFETY: `path` is a valid wide string for the call.
    let size = unsafe { GetFileVersionInfoSizeW(&path, None) };
    if size == 0 {
        return None;
    }
    // `u32` elements keep the block aligned for the values inside it.
    let mut block = vec![0u32; usize::try_from(size).ok()?.div_ceil(4)];
    // SAFETY: `block` holds at least `size` bytes.
    unsafe { GetFileVersionInfoW(&path, None, size, block.as_mut_ptr().cast()) }.ok()?;

    let mut languages = translations(&block);
    languages.extend([(0x0409, 0x04B0), (0x0409, 0x04E4)]);
    languages.into_iter().find_map(|(language, code_page)| {
        let query = format!(r"\StringFileInfo\{language:04x}{code_page:04x}\FileDescription");
        let text = query_value(&block, &HSTRING::from(query))?;
        // The length is in characters and may include the terminator.
        // SAFETY: `query_value` returns a pointer and length inside
        // `block`; string values there are aligned for `u16`.
        let chars = unsafe { std::slice::from_raw_parts(text.0.cast::<u16>(), text.1) };
        let description = String::from_utf16_lossy(chars);
        let description = description.trim_end_matches('\0').trim();
        (!description.is_empty()).then(|| description.to_owned())
    })
}

/// The languages and code pages a version info block has strings for.
fn translations(block: &[u32]) -> Vec<(u16, u16)> {
    let Some((pointer, bytes)) = query_value(block, w!(r"\VarFileInfo\Translation")) else {
        return Vec::new();
    };
    // Each entry is a language and a code page, two `u16` each.
    (0..bytes / 4)
        .map(|i| {
            // SAFETY: the entry lies within the `bytes` returned for this
            // value, inside `block`.
            let pair = unsafe { pointer.cast::<[u16; 2]>().add(i).read_unaligned() };
            (pair[0], pair[1])
        })
        .collect()
}

/// Looks up `query` in a version info block, returning a pointer into it
/// and the value's length.
fn query_value(
    block: &[u32],
    query: impl windows_core::Param<PCWSTR>,
) -> Option<(*const core::ffi::c_void, usize)> {
    let mut pointer = std::ptr::null_mut();
    let mut len = 0u32;
    // SAFETY: `block` was filled by `GetFileVersionInfoW`, and the out
    // pointers are valid for the call.
    let found =
        unsafe { VerQueryValueW(block.as_ptr().cast(), query, &raw mut pointer, &raw mut len) }
            .as_bool();
    (found && !pointer.is_null() && len > 0)
        .then(|| (pointer.cast_const(), usize::try_from(len).unwrap_or(0)))
}

/// An open registry key, closed when dropped.
struct Key(HKEY);

impl Key {
    fn open(parent: HKEY, path: &str) -> Option<Self> {
        let mut key = HKEY::default();
        let path = HSTRING::from(path);
        // SAFETY: `parent` is a predefined or open key, `path` is a valid
        // wide string and `key` outlives the call. `KEY_READ` includes the
        // right to be notified of changes.
        let status = unsafe { RegOpenKeyExW(parent, &path, None, KEY_READ, &raw mut key) };
        (status == ERROR_SUCCESS).then_some(Self(key))
    }

    fn subkeys(&self) -> Vec<String> {
        let mut names = Vec::new();
        let mut buffer = [0u16; MAX_KEY_NAME];
        for index in 0.. {
            let mut len = u32::try_from(buffer.len()).unwrap_or(0);
            // SAFETY: `buffer` holds `len` characters and outlives the call.
            let status = unsafe {
                RegEnumKeyExW(
                    self.0,
                    index,
                    Some(PWSTR(buffer.as_mut_ptr())),
                    &raw mut len,
                    None,
                    None,
                    None,
                    None,
                )
            };
            if status == ERROR_NO_MORE_ITEMS {
                break;
            }
            if status != ERROR_SUCCESS {
                tracing::debug!(?status, "failed to list sensor records");
                break;
            }
            let len = usize::try_from(len).unwrap_or(0).min(buffer.len());
            names.push(String::from_utf16_lossy(&buffer[..len]));
        }
        names
    }

    /// The last use recorded in the subkey `name`.
    fn sensor_use(&self, name: &str) -> SensorUse {
        let name = HSTRING::from(name);
        SensorUse {
            start: self.qword(&name, w!("LastUsedTimeStart")),
            stop: self.qword(&name, w!("LastUsedTimeStop")),
        }
    }

    fn qword(&self, subkey: &HSTRING, value: PCWSTR) -> u64 {
        let mut data = 0u64;
        let mut size = u32::try_from(size_of::<u64>()).unwrap_or(0);
        // SAFETY: `data` holds `size` bytes and both outlive the call.
        let status = unsafe {
            RegGetValueW(
                self.0,
                subkey,
                value,
                RRF_RT_REG_QWORD,
                None,
                Some((&raw mut data).cast()),
                Some(&raw mut size),
            )
        };
        if status == ERROR_SUCCESS { data } else { 0 }
    }
}

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: the key was opened by `Key::open` and is closed once.
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

/// An event object, closed when dropped.
#[derive(Debug)]
struct Event(HANDLE);

// SAFETY: an event handle can be waited on, set and closed from any
// thread, and `Event` only closes it once, when dropped.
unsafe impl Send for Event {}
// SAFETY: as above; setting and waiting are thread-safe.
unsafe impl Sync for Event {}

impl Event {
    fn new(manual_reset: bool) -> windows::core::Result<Self> {
        // SAFETY: an unnamed event with default security.
        unsafe { CreateEventW(None, manual_reset, false, PCWSTR::null()) }.map(Self)
    }

    fn set(&self) {
        // SAFETY: `self.0` is an open event.
        if let Err(err) = unsafe { SetEvent(self.0) } {
            tracing::warn!(error = %err, "failed to stop the privacy thread");
        }
    }

    /// Waits up to `timeout` and returns whether the event was set. An
    /// auto-reset event is cleared by a successful wait.
    fn wait(&self, timeout: Duration) -> bool {
        let millis = u32::try_from(timeout.as_millis()).unwrap_or(INFINITE - 1);
        // SAFETY: `self.0` is an open event.
        let result = unsafe { WaitForSingleObject(self.0, millis) };
        result == WAIT_OBJECT_0
    }
}

impl Drop for Event {
    fn drop(&mut self) {
        // SAFETY: the event was created by `Event::new` and is closed once.
        let _ = unsafe { CloseHandle(self.0) };
    }
}
