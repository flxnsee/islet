//! Where Windows looks for the DLLs that it and Islet load while running.

use windows::Win32::System::LibraryLoader::{
    LOAD_LIBRARY_SEARCH_SYSTEM32, SetDefaultDllDirectories,
};

/// Makes this process look for DLLs in System32 only, unless one is loaded
/// by its full path. Windows looks next to the program first otherwise,
/// where anyone may have put a DLL if the program is in a folder such as
/// Downloads.
///
/// Call it first thing. The DLLs a program is linked to are loaded before
/// any of its code runs, so those need `/DEPENDENTLOADFLAG` as well, which
/// the build scripts of the programs set.
///
/// # Errors
///
/// Returns an error if Windows does not take the setting.
pub fn search_system_only() -> windows::core::Result<()> {
    // SAFETY: a plain call that only changes where this process looks.
    unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) }
}
