//! Opens parts of Windows for the user: its tools, its settings, the
//! desktop and every window at once.
//!
//! Windows has no call for the desktop and the task view, so this presses
//! the keys that do, such as Windows+D. The presses go through the
//! system's input queue like real keys, and nothing is loaded into
//! another process.

use islet_core::system::{SystemTool, ToolTarget};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput,
    VIRTUAL_KEY, VK_LWIN,
};

use crate::apps::LaunchError;

/// Errors from opening something.
#[derive(Debug, thiserror::Error)]
pub enum ShellError {
    #[error("windows did not take the key press for {0:?}")]
    Input(SystemTool),
    #[error("failed to open {0:?}")]
    Open(SystemTool, #[source] LaunchError),
}

/// Opens `tool`.
///
/// Must be called on a thread with COM initialized, right after the
/// user's click, so what opens may come to the front.
///
/// # Errors
///
/// Returns an error if Windows did not take the key press, which happens
/// when another app's window with higher rights is in front, or could not
/// open the tool.
pub fn open(tool: SystemTool) -> Result<(), ShellError> {
    match tool.target() {
        ToolTarget::WinPlus(key) if win_plus(key) => Ok(()),
        ToolTarget::WinPlus(_) => Err(ShellError::Input(tool)),
        ToolTarget::Open(target) => {
            crate::apps::shell_open(target, None).map_err(|err| ShellError::Open(tool, err))
        }
    }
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

/// Presses the Windows key with another one.
fn win_plus(with: char) -> bool {
    // Letter keys and Tab have the code of their character.
    let Ok(code) = u16::try_from(u32::from(with)) else {
        return false;
    };
    let other = VIRTUAL_KEY(code);
    press(&[
        key(VK_LWIN, DOWN),
        key(other, DOWN),
        key(other, KEYEVENTF_KEYUP),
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
