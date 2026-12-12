//! Saying "Updated to" once, the first time a new version starts.
//!
//! Islet keeps the last version that ran in a small file next to the
//! settings. Versions before 0.3.0 did not, so a missing file with
//! settings already there still means an upgrade.

/// Name of the file, in the app's config folder, that holds the last
/// version that ran.
pub const SEEN_FILE: &str = "last-version";

/// The version to announce at this start, if any.
///
/// `seen` is the version that ran last, if Islet kept it, and `ran_before`
/// whether Islet had run on this PC before at all. Nothing is announced on
/// a first install, or when the same or an older version runs again.
#[must_use]
pub fn to_announce(seen: Option<&str>, ran_before: bool, current: &str) -> Option<String> {
    let newer = match seen.map(str::trim) {
        Some(seen) => is_newer(current, seen),
        None => ran_before,
    };
    newer.then(|| current.to_owned())
}

/// Whether version `a` comes after `b`. Versions that do not read as
/// `major.minor.patch` count as newer whenever they differ.
fn is_newer(a: &str, b: &str) -> bool {
    match (parse(a), parse(b)) {
        (Some(a), Some(b)) => a > b,
        _ => a != b,
    }
}

fn parse(version: &str) -> Option<(u64, u64, u64)> {
    // A pre-release or build suffix does not change the order here.
    let core = version.split(['-', '+']).next()?;
    let mut parts = core.split('.').map(|part| part.parse::<u64>().ok());
    let version = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(version)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn announces_an_upgrade_once() {
        assert_eq!(
            to_announce(Some("0.2.0"), true, "0.3.0"),
            Some("0.3.0".to_owned())
        );
        assert_eq!(to_announce(Some("0.3.0"), true, "0.3.0"), None);
        assert_eq!(
            to_announce(Some("0.9.0"), true, "0.10.0"),
            Some("0.10.0".to_owned())
        );
    }

    #[test]
    fn says_nothing_on_a_first_install_or_a_downgrade() {
        assert_eq!(to_announce(None, false, "0.3.0"), None);
        assert_eq!(to_announce(Some("0.4.0"), true, "0.3.0"), None);
    }

    #[test]
    fn an_older_islet_without_the_file_still_counts_as_an_upgrade() {
        assert_eq!(to_announce(None, true, "0.3.0"), Some("0.3.0".to_owned()));
    }

    #[test]
    fn reads_versions_loosely() {
        assert_eq!(parse("1.2.3"), Some((1, 2, 3)));
        assert_eq!(parse("1.2.3-beta.1"), Some((1, 2, 3)));
        assert_eq!(parse("1.2"), None);
        assert_eq!(parse("1.2.3.4"), None);
        assert!(is_newer("weird", "0.3.0"));
        assert_eq!(
            to_announce(Some(" 0.2.0\n"), true, "0.3.0"),
            Some("0.3.0".to_owned())
        );
    }
}
