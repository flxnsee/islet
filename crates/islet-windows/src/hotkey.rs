//! Alt+Space from any window, through `RegisterHotKey`.
//!
//! Windows sends `WM_HOTKEY` to the island window when the keys are
//! pressed, whichever app is in front, and lets Islet come to the front
//! then. No keyboard hook is involved, and other keys are never seen.
//!
//! One app at a time can have a shortcut. While Islet has this one, the
//! app in front does not get it, so it is given back whenever the island
//! cannot use it.

use windows::Win32::Foundation::{ERROR_HOTKEY_ALREADY_REGISTERED, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    MOD_ALT, MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey, VK_SPACE,
};
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{WM_HOTKEY, WM_NCDESTROY};

use crate::region::OwnWindow;

/// Errors from claiming the shortcut.
#[derive(Debug, thiserror::Error)]
pub enum HotkeyError {
    #[error("failed to subclass the window")]
    Subclass,
    #[error("another app has the shortcut")]
    Taken,
    #[error("failed to register the shortcut")]
    Register(#[source] windows::core::Error),
}

type Callback = Box<dyn Fn()>;

/// Identifies Islet's subclass among any others on the same window.
const SUBCLASS_ID: usize = 0x4953_4C48;

/// Identifies the shortcut among any others of the same window.
const HOTKEY_ID: i32 = 1;

/// Alt+Space while Islet has it. Dropping it gives the shortcut back to the
/// app in front.
///
/// It belongs to the thread that created the window, and cannot leave it.
pub struct Hotkey {
    window: HWND,
    /// What the subclass calls. It is only freed once the subclass is gone.
    on_press: *mut Callback,
}

impl OwnWindow {
    /// Claims Alt+Space and calls `on_press` on the window's thread each
    /// time it is pressed, for as long as the returned [`Hotkey`] lives.
    /// Holding the keys counts as one press. A window can have it once.
    ///
    /// Must be called on the thread that created the window. `on_press`
    /// runs inside the window procedure, so it should only schedule work,
    /// and must not drop the [`Hotkey`].
    ///
    /// # Errors
    ///
    /// Returns [`HotkeyError::Taken`] if another app has the shortcut, or
    /// another error if it cannot be claimed.
    pub fn claim_hotkey(self, on_press: impl Fn() + 'static) -> Result<Hotkey, HotkeyError> {
        // SAFETY: a plain call for this thread's own window (see
        // `OwnWindow::from_raw`).
        unsafe {
            RegisterHotKey(
                Some(self.0),
                HOTKEY_ID,
                MOD_ALT | MOD_NOREPEAT,
                u32::from(VK_SPACE.0),
            )
        }
        .map_err(|err| {
            if err.code() == ERROR_HOTKEY_ALREADY_REGISTERED.to_hresult() {
                HotkeyError::Taken
            } else {
                HotkeyError::Register(err)
            }
        })?;

        let callback: Box<Callback> = Box::new(Box::new(on_press));
        // From here on, dropping `hotkey` undoes everything.
        let hotkey = Hotkey {
            window: self.0,
            on_press: Box::into_raw(callback),
        };
        // SAFETY: as above. `on_press` stays valid until `Hotkey` is
        // dropped, which takes the subclass off first.
        let installed = unsafe {
            SetWindowSubclass(
                self.0,
                Some(subclass_proc),
                SUBCLASS_ID,
                hotkey.on_press as usize,
            )
        };
        if installed.as_bool() {
            Ok(hotkey)
        } else {
            Err(HotkeyError::Subclass)
        }
    }
}

impl Drop for Hotkey {
    fn drop(&mut self) {
        // SAFETY: `Hotkey` cannot leave the window's thread. If the window
        // is gone, the first two calls fail and its shortcut went with it.
        // `on_press` was made by `claim_hotkey`, and nothing uses it once
        // the subclass is off.
        unsafe {
            if let Err(err) = UnregisterHotKey(Some(self.window), HOTKEY_ID) {
                tracing::debug!(error = %err, "the shortcut was already gone");
            }
            let _ = RemoveWindowSubclass(self.window, Some(subclass_proc), SUBCLASS_ID);
            drop(Box::from_raw(self.on_press));
        }
    }
}

unsafe extern "system" fn subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    data: usize,
) -> LRESULT {
    match msg {
        WM_HOTKEY if wparam.0 == HOTKEY_ID as usize => {
            // SAFETY: `data` is the `on_press` of a live `Hotkey`, which
            // takes this subclass off before it frees it.
            let callback = unsafe { &*(data as *const Callback) };
            callback();
            return LRESULT(0);
        }
        WM_NCDESTROY => {
            // SAFETY: the window is being destroyed on its own thread. The
            // callback still belongs to its `Hotkey`.
            unsafe {
                let _ = RemoveWindowSubclass(hwnd, Some(subclass_proc), SUBCLASS_ID);
            }
        }
        _ => {}
    }
    // SAFETY: forwarding the message the system just gave us.
    unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, SendMessageW, WINDOW_EX_STYLE, WINDOW_STYLE,
    };
    use windows::core::w;

    /// A private hidden window, destroyed at the end of the test.
    struct Hidden(HWND);

    impl Hidden {
        fn new() -> Self {
            // SAFETY: a hidden window with a system class on this thread.
            let hwnd = unsafe {
                CreateWindowExW(
                    WINDOW_EX_STYLE(0),
                    w!("STATIC"),
                    w!("Hotkey"),
                    WINDOW_STYLE(0),
                    0,
                    0,
                    0,
                    0,
                    None,
                    None,
                    None,
                    None,
                )
            }
            .unwrap();
            Self(hwnd)
        }
    }

    impl Drop for Hidden {
        fn drop(&mut self) {
            // SAFETY: the window belongs to this thread.
            let _ = unsafe { DestroyWindow(self.0) };
        }
    }

    /// One test, since the shortcut belongs to the whole session and tests
    /// run side by side.
    #[test]
    fn one_window_at_a_time_has_the_shortcut() {
        let first = Hidden::new();
        let second = Hidden::new();
        let presses = Rc::new(Cell::new(0));
        let count = Rc::clone(&presses);
        let hotkey = match OwnWindow(first.0).claim_hotkey(move || count.set(count.get() + 1)) {
            Ok(hotkey) => hotkey,
            // An app on this PC has it, such as Islet itself.
            Err(HotkeyError::Taken) => return,
            Err(err) => panic!("{err}"),
        };

        assert!(matches!(
            OwnWindow(second.0).claim_hotkey(|| {}),
            Err(HotkeyError::Taken)
        ));

        // SAFETY: a message to this thread's own window.
        unsafe {
            SendMessageW(
                first.0,
                WM_HOTKEY,
                Some(WPARAM(HOTKEY_ID as usize)),
                Some(LPARAM(0)),
            )
        };
        assert_eq!(presses.get(), 1);

        drop(hotkey);
        assert_eq!(Rc::strong_count(&presses), 1, "the callback is freed");
        assert!(OwnWindow(second.0).claim_hotkey(|| {}).is_ok());
    }
}
