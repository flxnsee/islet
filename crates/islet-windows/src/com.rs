//! COM for the length of a call, on threads that do not keep it set up.

use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};

/// Runs `work` with COM set up on this thread. Nothing `work` returns may
/// hold on to a COM object.
pub fn with_com<T>(work: impl FnOnce() -> T) -> T {
    // SAFETY: undone below, on the same thread. It fails harmlessly where
    // COM is already set up in another way.
    let ours = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
    let result = work();
    if ours {
        // SAFETY: balances the successful `CoInitializeEx` above.
        unsafe { CoUninitialize() };
    }
    result
}
