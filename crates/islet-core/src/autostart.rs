//! Starting with Windows: what the records Windows keeps about an app
//! that starts when the user signs in mean for Islet.

use std::path::Path;

use serde::Serialize;

/// The longest command Windows runs at sign-in, in UTF-16 characters.
const MAX_COMMAND: usize = 260;

/// Whether Islet starts when the user signs in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Autostart {
    On,
    Off,
    /// Islet asked to start, but the user turned it off on Windows' own
    /// list of startup apps, which only they can undo.
    Blocked,
}

impl Autostart {
    /// Reads the records: whether Islet is registered to start, and the
    /// data Windows' list of startup apps has for it, if any.
    ///
    /// The first byte of that data is odd for an app that is turned off.
    #[must_use]
    pub fn from_records(registered: bool, approval: Option<&[u8]>) -> Self {
        let turned_off = approval
            .and_then(<[u8]>::first)
            .is_some_and(|byte| byte & 1 == 1);
        match (registered, turned_off) {
            (false, _) => Self::Off,
            (true, true) => Self::Blocked,
            (true, false) => Self::On,
        }
    }
}

/// The command that starts `exe`, or `None` if Windows could not run it
/// at sign-in, because the path is too long or not valid Unicode.
#[must_use]
pub fn command(exe: &Path) -> Option<String> {
    // Without the quotes, a space would end the path.
    let command = format!("\"{}\"", exe.to_str()?);
    (command.encode_utf16().count() <= MAX_COMMAND).then_some(command)
}

/// The executable that a command made by [`command`] starts, or `None` if
/// the command looks different.
#[must_use]
pub fn executable(command: &str) -> Option<&Path> {
    let path = command.strip_prefix('"')?.strip_suffix('"')?;
    (!path.is_empty() && !path.contains('"')).then(|| Path::new(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn needs_to_be_registered() {
        assert_eq!(Autostart::from_records(false, None), Autostart::Off);
        // Windows can keep its own record of an app that is not registered.
        assert_eq!(Autostart::from_records(false, Some(&[2])), Autostart::Off);
        assert_eq!(Autostart::from_records(false, Some(&[3])), Autostart::Off);
    }

    #[test]
    fn follows_the_list_of_startup_apps() {
        assert_eq!(Autostart::from_records(true, None), Autostart::On);
        assert_eq!(Autostart::from_records(true, Some(&[])), Autostart::On);
        for on in [2, 6] {
            assert_eq!(
                Autostart::from_records(true, Some(&[on, 0, 0, 0])),
                Autostart::On
            );
        }
        for off in [3, 7] {
            assert_eq!(
                Autostart::from_records(true, Some(&[off, 0, 0, 0, 0x9c])),
                Autostart::Blocked
            );
        }
    }

    #[test]
    fn is_sent_as_one_word() {
        let json = serde_json::to_string(&Autostart::Blocked).expect("json");
        assert_eq!(json, r#""blocked""#);
    }

    #[test]
    fn quotes_the_path() {
        let exe = Path::new(r"C:\Program Files\Islet\islet.exe");
        let command = command(exe).expect("command");
        assert_eq!(command, r#""C:\Program Files\Islet\islet.exe""#);
        assert_eq!(executable(&command), Some(exe));
    }

    #[test]
    fn refuses_a_command_windows_would_not_run() {
        assert!(command(Path::new(&"a".repeat(258))).is_some());
        assert_eq!(command(Path::new(&"a".repeat(259))), None);
    }

    #[test]
    fn recognizes_only_its_own_commands() {
        for other in ["", "\"", "\"\"", r"C:\islet.exe", r#""C:\islet.exe" --x"#] {
            assert_eq!(executable(other), None, "{other}");
        }
    }
}
