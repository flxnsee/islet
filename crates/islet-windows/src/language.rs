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
//! A Store app's window in front is a frame of a shared host process, and
//! the app takes the keyboard on the `CoreWindow` inside it, so its
//! language is read there.
//!
//! Like the taskbar, there is no language mark while only one keyboard
//! layout is installed.

use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread;
use std::time::Duration;

use islet_core::status::{InputChoice, InputLanguage};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Globalization::{
    GetLocaleInfoEx, LCIDToLocaleName, LOCALE_ALLOW_NEUTRAL_NAMES, LOCALE_SISO639LANGNAME2,
    LOCALE_SLOCALIZEDDISPLAYNAME,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardLayout, GetKeyboardLayoutList, HKL};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GetForegroundWindow, GetWindowThreadProcessId, PostMessageW,
    WM_INPUTLANGCHANGEREQUEST,
};
use windows::core::{PCWSTR, w};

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
    #[error("the input language is not installed")]
    Unknown,
    #[error("the window in front does not switch its input language")]
    Refused(#[source] windows::core::Error),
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
        let thread = input_thread(window);
        if thread == 0 {
            return None;
        }
        // The low word of the layout handle is its language identifier.
        let layout = GetKeyboardLayout(thread);
        u16::try_from(layout.0 as usize & 0xFFFF).ok()
    }
}

/// The thread that takes the keyboard for `window`: that of the Store
/// app's `CoreWindow` inside it if there is one, or else its own.
fn input_thread(window: HWND) -> u32 {
    // SAFETY: plain queries. A stale handle makes them fail, and the
    // thread id is then 0, which callers check.
    unsafe {
        let core = FindWindowExW(
            Some(window),
            None,
            w!("Windows.UI.Core.CoreWindow"),
            PCWSTR::null(),
        );
        GetWindowThreadProcessId(core.unwrap_or(window), None)
    }
}

/// How many keyboard layouts are installed.
fn layout_count() -> i32 {
    // SAFETY: with no buffer the call only counts.
    unsafe { GetKeyboardLayoutList(None) }
}

/// The input languages the user can switch to, in Windows' order.
#[must_use]
pub fn choices() -> Vec<InputChoice> {
    // SAFETY: with no buffer the call only counts; then it writes at most
    // the length of the buffer. The queries about the window in front
    // take plain numbers.
    let (layouts, active) = unsafe {
        let mut layouts = vec![HKL::default(); usize::try_from(layout_count()).unwrap_or(0)];
        let count = GetKeyboardLayoutList(Some(&mut layouts));
        layouts.truncate(usize::try_from(count).unwrap_or(0));
        (
            layouts,
            GetKeyboardLayout(input_thread(GetForegroundWindow())),
        )
    };
    layouts
        .into_iter()
        .filter_map(|layout| {
            Some(InputChoice {
                id: layout_id(layout),
                language: describe(u16::try_from(layout.0 as usize & 0xFFFF).ok()?)?,
                active: layout == active,
            })
        })
        .collect()
}

/// Layout handles use only their low 32 bits, sign-extended.
fn layout_id(layout: HKL) -> u32 {
    u32::try_from(layout.0 as usize & 0xFFFF_FFFF).unwrap_or(0)
}

/// Asks the window in front to switch to the input language `id`, one of
/// [`choices`]. This is what Windows' own switcher does.
///
/// # Errors
///
/// Returns an error if there is no such language, or the window runs with
/// higher rights than Islet.
pub fn switch_to(id: u32) -> Result<(), LanguageError> {
    if !choices().iter().any(|choice| choice.id == id) {
        return Err(LanguageError::Unknown);
    }
    // SAFETY: posting plain numbers to the window in front. If it is gone
    // the call fails.
    unsafe {
        PostMessageW(
            Some(GetForegroundWindow()),
            WM_INPUTLANGCHANGEREQUEST,
            WPARAM(0),
            LPARAM(id.cast_signed() as isize),
        )
    }
    .map_err(LanguageError::Refused)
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
