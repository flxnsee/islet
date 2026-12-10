//! The input language of the window in front, as the taskbar's language
//! mark shows it.
//!
//! Windows keeps an input language per thread, and the one that counts is
//! that of the window in front, which `GetKeyboardLayout` reads for its
//! thread. Windows raises no event that another process can follow when
//! the language changes, so one worker thread reads it every
//! [`REFRESH`]. A read is two cheap calls, and the reading is only sent on
//! when the language changes. Nothing is loaded into other processes.
//!
//! Like the taskbar, there is no language mark while only one keyboard
//! layout is installed.

use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread;
use std::time::Duration;

use islet_core::status::InputLanguage;
use windows::Win32::Globalization::{
    GetLocaleInfoEx, LCIDToLocaleName, LOCALE_ALLOW_NEUTRAL_NAMES, LOCALE_SISO639LANGNAME2,
    LOCALE_SLOCALIZEDDISPLAYNAME,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardLayout, GetKeyboardLayoutList};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
use windows::core::PCWSTR;

/// How often the language is read. Fast enough that the mark follows a
/// switch at once.
pub const REFRESH: Duration = Duration::from_millis(250);

/// Locale names are at most 85 characters.
const MAX_LOCALE_NAME: usize = 85;

/// Errors from starting the language watcher.
#[derive(Debug, thiserror::Error)]
pub enum LanguageError {
    #[error("failed to start the language thread")]
    Thread(#[source] std::io::Error),
}

/// Watches the input language of the window in front.
///
/// Dropping the watcher stops the worker thread.
#[derive(Debug)]
pub struct LanguageWatcher {
    /// Dropping it wakes the worker, which then stops.
    _stop: Sender<()>,
}

impl LanguageWatcher {
    /// Starts watching. `on_change` runs on the worker thread with the
    /// current language right away, then whenever it changes. It gets
    /// `None` while only one keyboard layout is installed.
    ///
    /// # Errors
    ///
    /// Returns an error if the worker thread cannot be started.
    pub fn start(
        on_change: impl Fn(Option<InputLanguage>) + Send + 'static,
    ) -> Result<Self, LanguageError> {
        let (stop, stopped) = mpsc::channel::<()>();
        thread::Builder::new()
            .name("islet-language".to_owned())
            .spawn(move || {
                // `None` until the first read, so that one is always sent.
                let mut last: Option<Option<u16>> = None;
                loop {
                    if let Some(id) = read_language_id() {
                        let shown = (layout_count() > 1).then_some(id);
                        if last != Some(shown) {
                            last = Some(shown);
                            on_change(shown.and_then(describe));
                        }
                    }
                    match stopped.recv_timeout(REFRESH) {
                        Err(RecvTimeoutError::Timeout) => {}
                        Ok(()) | Err(RecvTimeoutError::Disconnected) => break,
                    }
                }
            })
            .map_err(LanguageError::Thread)?;
        Ok(Self { _stop: stop })
    }
}

/// The language identifier of the window in front, or `None` while no
/// window is in front, such as while switching.
fn read_language_id() -> Option<u16> {
    // SAFETY: plain queries without pointers. A window closing in between
    // only makes the thread id 0, which is checked.
    unsafe {
        let window = GetForegroundWindow();
        if window.is_invalid() {
            return None;
        }
        let thread = GetWindowThreadProcessId(window, None);
        if thread == 0 {
            return None;
        }
        // The low word of the layout handle is its language identifier.
        let layout = GetKeyboardLayout(thread);
        u16::try_from(layout.0 as usize & 0xFFFF).ok()
    }
}

/// How many keyboard layouts are installed.
fn layout_count() -> i32 {
    // SAFETY: with no buffer the call only counts.
    unsafe { GetKeyboardLayoutList(None) }
}

/// The code and name Windows has for language `id`.
fn describe(id: u16) -> Option<InputLanguage> {
    let mut buffer = [0u16; MAX_LOCALE_NAME];
    // SAFETY: `buffer` outlives the call, which writes at most its length.
    let len =
        unsafe { LCIDToLocaleName(u32::from(id), Some(&mut buffer), LOCALE_ALLOW_NEUTRAL_NAMES) };
    // The length counts the closing null.
    let len = usize::try_from(len).ok()?.checked_sub(1)?;
    let name = PCWSTR(buffer.as_ptr());
    InputLanguage::new(
        &locale_info(name, LOCALE_SISO639LANGNAME2),
        &locale_info(name, LOCALE_SLOCALIZEDDISPLAYNAME),
        &String::from_utf16_lossy(&buffer[..len]),
    )
}

/// One text value about the locale named `name`, or an empty string.
fn locale_info(name: PCWSTR, kind: u32) -> String {
    let mut text = [0u16; 128];
    // SAFETY: `name` points into a null-terminated buffer that outlives
    // the call, and `text` is written at most its length.
    let len = unsafe { GetLocaleInfoEx(name, kind, Some(&mut text)) };
    let len = usize::try_from(len)
        .ok()
        .and_then(|len| len.checked_sub(1))
        .unwrap_or(0);
    String::from_utf16_lossy(&text[..len])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn describes_languages() {
        let english = describe(0x0409).expect("english");
        assert_eq!(english.code, "ENG");
        assert!(!english.name.is_empty());
        let ukrainian = describe(0x0422).expect("ukrainian");
        assert_eq!(ukrainian.code, "UKR");
    }
}
