//! Opens Windows' own panels: Start, quick settings, the notification
//! center, the tray's hidden icons and the input language switcher.
//!
//! Windows offers no call to open them, so this presses the keys that do,
//! such as Windows+A for quick settings. The presses go through the
//! system's input queue like real keys, and nothing is loaded into
//! another process.
//!
//! The hidden icons take two steps: Windows+B moves the focus to the
//! chevron in the taskbar's notification area, and Enter, pressed once
//! the taskbar is in front, opens it.

use std::sync::OnceLock;
use std::thread;
use std::time::{Duration, Instant};

use islet_core::status::{ShellPanel, ShellShortcut};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput,
    VIRTUAL_KEY, VK_LWIN, VK_RETURN,
};
use windows::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetForegroundWindow};
use windows::core::w;

/// Errors from opening a panel.
#[derive(Debug, thiserror::Error)]
pub enum ShellError {
    #[error("windows did not take the key press that opens {0:?}")]
    Input(ShellPanel),
}

/// Opens `panel`, as its keyboard shortcut would.
///
/// # Errors
///
/// Returns an error if Windows did not take the key press, which happens
/// when another app's window with higher rights is in front.
pub fn open(panel: ShellPanel) -> Result<(), ShellError> {
    let pressed = match panel.shortcut(windows_build()) {
        ShellShortcut::WinKey => press(&[key(VK_LWIN, DOWN), key(VK_LWIN, KEYEVENTF_KEYUP)]),
        ShellShortcut::WinPlus(letter) => win_plus(letter),
        ShellShortcut::WinPlusThenEnter(letter) => {
            let pressed = win_plus(letter);
            if pressed {
                // The taskbar takes the focus a moment later. Waiting for it
                // here would stall the caller, so a short-lived thread does.
                let spawned = thread::Builder::new()
                    .name("islet-shell".to_owned())
                    .spawn(enter_on_taskbar);
                if let Err(err) = spawned {
                    tracing::warn!(error = %err, "failed to wait for the taskbar");
                }
            }
            pressed
        }
    };
    if pressed {
        Ok(())
    } else {
        Err(ShellError::Input(panel))
    }
}

/// How long the taskbar has to take the focus after Windows+B.
const TASKBAR_WAIT: Duration = Duration::from_secs(1);

/// How often the window in front is checked while waiting.
const TASKBAR_POLL: Duration = Duration::from_millis(20);

/// Presses Enter once the taskbar is in front, which opens the button that
/// has the focus. If the taskbar never comes to the front, Enter is not
/// pressed, so it cannot reach the app the user is in.
fn enter_on_taskbar() {
    // Let Windows act on the shortcut first, in case the taskbar was
    // already in front.
    thread::sleep(TASKBAR_POLL);
    let deadline = Instant::now() + TASKBAR_WAIT;
    while !taskbar_in_front() {
        if Instant::now() >= deadline {
            tracing::debug!("the taskbar did not take the focus");
            return;
        }
        thread::sleep(TASKBAR_POLL);
    }
    if !press(&[key(VK_RETURN, DOWN), key(VK_RETURN, KEYEVENTF_KEYUP)]) {
        tracing::debug!("windows did not take the enter key");
    }
}

/// Whether the main taskbar is the window in front.
fn taskbar_in_front() -> bool {
    let mut class = [0u16; 32];
    // SAFETY: `class` outlives the call, which writes at most its length.
    let len = unsafe { GetClassNameW(GetForegroundWindow(), &mut class) };
    let len = usize::try_from(len).unwrap_or(0);
    String::from_utf16_lossy(&class[..len]) == "Shell_TrayWnd"
}

const DOWN: KEYBD_EVENT_FLAGS = KEYBD_EVENT_FLAGS(0);

fn key(vk: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                dwFlags: flags,
                ..KEYBDINPUT::default()
            },
        },
    }
}

/// Presses the Windows key with `letter`.
fn win_plus(letter: char) -> bool {
    // Letter keys and Space have the code of their capital character.
    let Ok(code) = u16::try_from(u32::from(letter.to_ascii_uppercase())) else {
        return false;
    };
    let letter = VIRTUAL_KEY(code);
    press(&[
        key(VK_LWIN, DOWN),
        key(letter, DOWN),
        key(letter, KEYEVENTF_KEYUP),
        key(VK_LWIN, KEYEVENTF_KEYUP),
    ])
}

/// Sends `inputs` and returns whether Windows took all of them.
fn press(inputs: &[INPUT]) -> bool {
    let Ok(size) = i32::try_from(size_of::<INPUT>()) else {
        return false;
    };
    // SAFETY: `inputs` holds plain keyboard events of the size passed.
    let sent = unsafe { SendInput(inputs, size) };
    sent as usize == inputs.len()
}

/// The Windows build number, read once, or 0 if it cannot be read.
pub fn windows_build() -> u32 {
    static BUILD: OnceLock<u32> = OnceLock::new();
    *BUILD.get_or_init(|| {
        let build = read_build();
        if build == 0 {
            tracing::debug!("could not read the windows build");
        }
        build
    })
}

/// Reads `CurrentBuildNumber`, the documented place for the build, which
/// unlike `GetVersionEx` does not depend on the app's manifest.
fn read_build() -> u32 {
    let mut text = [0u16; 32];
    let mut size = u32::try_from(size_of_val(&text)).unwrap_or(0);
    // SAFETY: `text` holds `size` bytes and both outlive the call. The
    // value comes back null-terminated.
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion"),
            w!("CurrentBuildNumber"),
            RRF_RT_REG_SZ,
            None,
            Some(text.as_mut_ptr().cast()),
            Some(&raw mut size),
        )
    };
    if status != ERROR_SUCCESS {
        return 0;
    }
    let len = text.iter().position(|&c| c == 0).unwrap_or(text.len());
    String::from_utf16_lossy(&text[..len])
        .trim()
        .parse()
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_build() {
        // Every Windows this runs on is at least Windows 10's first build.
        assert!(windows_build() >= 10_240);
    }
}
