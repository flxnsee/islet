//! Opens parts of Windows for the user: its tools, its settings, the
//! desktop and every window at once.
//!
//! Windows has no call for the desktop and the task view, so this presses
//! the keys that do, such as Windows+D. The presses go through the
//! system's input queue like real keys, and nothing is loaded into
//! another process.

use std::ffi::OsStr;
use std::io;
use std::path::PathBuf;
use std::process::Command;

use islet_core::system::{SystemTool, ToolTarget};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput,
    VIRTUAL_KEY, VK_LWIN,
};

use crate::apps::LaunchError;
use crate::folder;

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
        ToolTarget::Open(target) => shell_open(tool, target),
        ToolTarget::Windows(program) => open_program(tool, folder::windows(), program),
        ToolTarget::System(program) => open_program(tool, folder::system(), program),
    }
}

/// Opens `program` in `folder`. Its name alone would not do: Windows looks
/// in the folder Islet was started from first, where anyone may have put a
/// program of that name, such as Downloads for a portable copy.
fn open_program(
    tool: SystemTool,
    folder: Option<PathBuf>,
    program: &str,
) -> Result<(), ShellError> {
    let folder = folder.ok_or(ShellError::Open(tool, LaunchError::NoTarget))?;
    shell_open(tool, &folder.join(program).to_string_lossy())
}

fn shell_open(tool: SystemTool, target: &str) -> Result<(), ShellError> {
    crate::apps::shell_open(target, None).map_err(|err| ShellError::Open(tool, err))
}

/// Opens a folder or an address with File Explorer, which hands a web
/// address to the browser.
///
/// # Errors
///
/// Returns an error if Windows does not say where its folder is, or File
/// Explorer does not start.
pub fn open_in_explorer(target: impl AsRef<OsStr>) -> io::Result<()> {
    explorer()?.arg(target).spawn().map(drop)
}

/// File Explorer by its full path, for the reason given at
/// [`open_program`].
fn explorer() -> io::Result<Command> {
    let folder = folder::windows().ok_or(io::ErrorKind::NotFound)?;
    Ok(Command::new(folder.join("explorer.exe")))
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

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    #[test]
    fn starts_explorer_by_its_full_path() {
        let command = explorer().expect("explorer");
        let program = Path::new(command.get_program());
        assert!(program.is_absolute());
        assert!(program.is_file());
    }
}
