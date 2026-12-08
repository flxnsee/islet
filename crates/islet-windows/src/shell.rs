//! Opens Windows' own panels: Start, quick settings and the notification
//! center.
//!
//! Windows offers no call to open them, so this presses the keys that do,
//! such as Windows+A for quick settings. The presses go through the
//! system's input queue like real keys, and nothing is loaded into
//! another process.

use std::sync::OnceLock;

use islet_core::status::{ShellPanel, ShellShortcut};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput,
    VIRTUAL_KEY, VK_LWIN,
};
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
    let key = |vk: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                dwFlags: flags,
                ..KEYBDINPUT::default()
            },
        },
    };
    let down = KEYBD_EVENT_FLAGS::default();
    let inputs = match panel.shortcut(windows_build()) {
        ShellShortcut::WinKey => vec![key(VK_LWIN, down), key(VK_LWIN, KEYEVENTF_KEYUP)],
        ShellShortcut::WinPlus(letter) => {
            // Letter keys have the code of the capital letter.
            let letter = u16::try_from(u32::from(letter.to_ascii_uppercase()))
                .map(VIRTUAL_KEY)
                .map_err(|_| ShellError::Input(panel))?;
            vec![
                key(VK_LWIN, down),
                key(letter, down),
                key(letter, KEYEVENTF_KEYUP),
                key(VK_LWIN, KEYEVENTF_KEYUP),
            ]
        }
    };
    let size = i32::try_from(size_of::<INPUT>()).map_err(|_| ShellError::Input(panel))?;
    // SAFETY: `inputs` holds plain keyboard events of the size passed.
    let sent = unsafe { SendInput(&inputs, size) };
    if sent as usize == inputs.len() {
        Ok(())
    } else {
        Err(ShellError::Input(panel))
    }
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
