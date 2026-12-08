//! What the launcher needs from Windows: the installed apps, and the Start
//! menu itself.
//!
//! Installed apps are the entries of the shell's Apps folder
//! (`shell:AppsFolder`), the same list Start shows under "All apps". It
//! holds desktop and store apps alike, each with the name Start shows and
//! the id that starts it.

use islet_core::launcher::AppsFolderEntry;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VK_LWIN,
};
use windows::Win32::UI::Shell::{
    BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem, KF_FLAG_DEFAULT,
    SHGetKnownFolderItem, SIGDN_PARENTRELATIVEPARSING,
};

use crate::apps::display_name;

/// How many entries to ask the folder for at a time.
const BATCH: usize = 64;

/// Errors from reading the installed apps or opening Start.
#[derive(Debug, thiserror::Error)]
pub enum LauncherError {
    #[error("failed to open the shell's apps folder")]
    AppsFolder(#[source] windows::core::Error),
    #[error("windows did not take the key press that opens start")]
    StartMenu,
}

/// Every entry of the shell's Apps folder, in the folder's own order.
/// Entries without a name or id are left out.
///
/// Must be called on a thread with COM initialized. Reading the folder
/// takes some tens of milliseconds, since the shell gathers it from the
/// Start menu folders and every installed store package.
///
/// # Errors
///
/// Returns an error if the folder cannot be opened or listed.
pub fn apps_folder() -> Result<Vec<AppsFolderEntry>, LauncherError> {
    // SAFETY: the folder id is a valid static GUID, and the enumerator
    // only hands out shell items it owns a reference to.
    let items: IEnumShellItems = unsafe {
        let folder: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)
            .map_err(LauncherError::AppsFolder)?;
        folder
            .BindToHandler(None, &BHID_EnumItems)
            .map_err(LauncherError::AppsFolder)?
    };

    let mut entries = Vec::new();
    loop {
        let mut batch: [Option<IShellItem>; BATCH] = std::array::from_fn(|_| None);
        let mut fetched = 0u32;
        // SAFETY: `batch` has room for as many items as its length says,
        // and `fetched` outlives the call.
        let result = unsafe { items.Next(&mut batch, Some(&raw mut fetched)) };
        for item in batch.iter().take(fetched as usize).flatten() {
            if let Some(entry) = entry(item) {
                entries.push(entry);
            }
        }
        // Fewer items than asked for (`S_FALSE`), or an error, ends the
        // list.
        if result.is_err() || (fetched as usize) < BATCH {
            break;
        }
    }
    Ok(entries)
}

fn entry(item: &IShellItem) -> Option<AppsFolderEntry> {
    let id = parsing_name(item)?;
    let name = display_name(item)?;
    Some(AppsFolderEntry { id, name })
}

/// The item's name within its folder: for the Apps folder, the id that
/// `shell:AppsFolder\<id>` starts.
fn parsing_name(item: &IShellItem) -> Option<String> {
    // SAFETY: the returned string is ours to free with `CoTaskMemFree`.
    unsafe {
        let name = item.GetDisplayName(SIGDN_PARENTRELATIVEPARSING).ok()?;
        let text = name.to_string().ok();
        CoTaskMemFree(Some(name.0.cast_const().cast()));
        text.filter(|text| !text.trim().is_empty())
    }
}

/// Opens the Start menu, as a press of the Windows key would.
///
/// Windows offers no call to open Start, so this sends the key press
/// itself. It goes through the system's input queue like a real key, and
/// nothing is loaded into another process.
///
/// # Errors
///
/// Returns an error if Windows did not take the key press, which happens
/// when another app's window with higher rights is in front.
pub fn open_start_menu() -> Result<(), LauncherError> {
    let key = |flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VK_LWIN,
                dwFlags: flags,
                ..KEYBDINPUT::default()
            },
        },
    };
    let inputs = [key(Default::default()), key(KEYEVENTF_KEYUP)];
    let size = i32::try_from(size_of::<INPUT>()).map_err(|_| LauncherError::StartMenu)?;
    // SAFETY: `inputs` holds plain keyboard events of the size passed.
    let sent = unsafe { SendInput(&inputs, size) };
    if sent as usize == inputs.len() {
        Ok(())
    } else {
        Err(LauncherError::StartMenu)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};

    #[test]
    fn lists_the_apps_folder() {
        // SAFETY: balanced by `CoUninitialize` below, on this thread.
        let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
        let entries = apps_folder();
        if com {
            // SAFETY: balances the successful `CoInitializeEx` above.
            unsafe { CoUninitialize() };
        }
        // Every Windows install lists at least a few apps, such as
        // Settings, but a bare build machine might not: only check the
        // shape of what comes back.
        let entries = entries.expect("apps folder");
        assert!(
            entries
                .iter()
                .all(|e| !e.id.trim().is_empty() && !e.name.trim().is_empty())
        );
    }
}
