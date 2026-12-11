//! Locks the PC, puts it to sleep, restarts it or turns it off.

use islet_core::system::PowerAction;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Security::{
    AdjustTokenPrivileges, LUID_AND_ATTRIBUTES, LookupPrivilegeValueW, SE_PRIVILEGE_ENABLED,
    SE_SHUTDOWN_NAME, TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY,
};
use windows::Win32::System::Power::SetSuspendState;
use windows::Win32::System::Shutdown::{
    EWX_HYBRID_SHUTDOWN, EWX_POWEROFF, EWX_RESTARTAPPS, EXIT_WINDOWS_FLAGS, ExitWindowsEx,
    LockWorkStation, SHTDN_REASON_FLAG_PLANNED, SHTDN_REASON_MAJOR_OTHER,
};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

/// Errors from the power buttons.
#[derive(Debug, thiserror::Error)]
pub enum PowerError {
    #[error("windows did not {0:?}")]
    Refused(PowerAction, #[source] windows::core::Error),
}

/// Does `action`. Apps are asked to close first, and may ask the user to
/// save. Going to sleep only returns once the PC is awake again.
///
/// # Errors
///
/// Returns an error if Windows refuses, as a policy may make it.
pub fn perform(action: PowerAction) -> Result<(), PowerError> {
    let result = match action {
        // SAFETY: a plain call.
        PowerAction::Lock => unsafe { LockWorkStation() },
        PowerAction::Sleep => allow_shutdown().and_then(|()| {
            // SAFETY: a plain call: sleep rather than hibernate, without
            // forcing, and leaving the wake-up timers on.
            if unsafe { SetSuspendState(0, 0, 0) } != 0 {
                Ok(())
            } else {
                Err(windows::core::Error::from_thread())
            }
        }),
        PowerAction::Restart => leave(EWX_RESTARTAPPS),
        PowerAction::ShutDown => leave(EWX_POWEROFF | EWX_HYBRID_SHUTDOWN),
    };
    result.map_err(|err| PowerError::Refused(action, err))
}

fn leave(how: EXIT_WINDOWS_FLAGS) -> windows::core::Result<()> {
    allow_shutdown()?;
    // SAFETY: a plain call.
    unsafe { ExitWindowsEx(how, SHTDN_REASON_MAJOR_OTHER | SHTDN_REASON_FLAG_PLANNED) }
}

/// Turns on the right to shut down, which every user has but no program
/// starts with.
fn allow_shutdown() -> windows::core::Result<()> {
    // SAFETY: `token` and `rights` outlive the calls, and the token is
    // closed once.
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY,
            &raw mut token,
        )?;
        let mut rights = TOKEN_PRIVILEGES {
            PrivilegeCount: 1,
            Privileges: [LUID_AND_ATTRIBUTES {
                Attributes: SE_PRIVILEGE_ENABLED,
                ..LUID_AND_ATTRIBUTES::default()
            }],
        };
        let result =
            LookupPrivilegeValueW(None, SE_SHUTDOWN_NAME, &raw mut rights.Privileges[0].Luid)
                .and_then(|()| {
                    AdjustTokenPrivileges(token, false, Some(&raw const rights), 0, None, None)
                });
        let _ = CloseHandle(token);
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn may_shut_down() {
        allow_shutdown().expect("the right to shut down");
    }
}
