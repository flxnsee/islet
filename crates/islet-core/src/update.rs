//! Updating Islet in place: what is known about a newer version, and how
//! far installing it has come.

use serde::Serialize;

/// Where Islet stands with updates.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum UpdateState {
    /// No check has finished yet.
    #[default]
    Unknown,
    /// Looking for a newer version, because the user asked to.
    Checking,
    /// The version running is the newest.
    UpToDate,
    /// `version` is newer and can be installed.
    Available { version: String },
    /// Downloading `version`. `percent` is `None` while the size is not
    /// known.
    Downloading {
        version: String,
        percent: Option<u8>,
    },
    /// The installer of `version` is starting, and Islet quits for it.
    Installing { version: String },
    /// The last check or download failed. `version` is the newer version
    /// that was found, if any, which can still be installed.
    Failed {
        version: Option<String>,
        error: String,
    },
}

impl UpdateState {
    /// The newer version that is known, if any.
    #[must_use]
    pub fn version(&self) -> Option<&str> {
        match self {
            Self::Available { version }
            | Self::Downloading { version, .. }
            | Self::Installing { version } => Some(version),
            Self::Failed { version, .. } => version.as_deref(),
            Self::Unknown | Self::Checking | Self::UpToDate => None,
        }
    }

    /// Whether a check, download or install is under way, so another one
    /// must wait.
    #[must_use]
    pub fn busy(&self) -> bool {
        matches!(
            self,
            Self::Checking | Self::Downloading { .. } | Self::Installing { .. }
        )
    }

    /// Whether an install is under way, which a check must not interrupt.
    fn installing(&self) -> bool {
        matches!(self, Self::Downloading { .. } | Self::Installing { .. })
    }

    /// The state after a check found `newest`, or `None` when the version
    /// running is the newest. An install that started meanwhile goes on.
    #[must_use]
    pub fn checked(&self, newest: Option<String>) -> Self {
        if self.installing() {
            return self.clone();
        }
        match newest {
            Some(version) => Self::Available { version },
            None => Self::UpToDate,
        }
    }

    /// The state after a check failed with `error`. Only a check the user
    /// asked for says so; one Islet made by itself, say while offline,
    /// leaves things as they were.
    #[must_use]
    pub fn check_failed(&self, error: String, asked: bool) -> Self {
        match self {
            _ if self.installing() => self.clone(),
            Self::Checking => Self::Failed {
                version: None,
                error,
            },
            _ if asked => Self::Failed {
                version: self.version().map(str::to_owned),
                error,
            },
            _ => self.clone(),
        }
    }
}

/// How much of a download is done, from 0 to 100, after `done` bytes of
/// `total`. `None` while the total is not known.
#[must_use]
pub fn percent(done: u64, total: Option<u64>) -> Option<u8> {
    let total = total.filter(|total| *total > 0)?;
    let percent = done.min(total).saturating_mul(100) / total;
    // At most 100, since `done` is at most `total`.
    Some(u8::try_from(percent).unwrap_or(100))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn available(version: &str) -> UpdateState {
        UpdateState::Available {
            version: version.to_owned(),
        }
    }

    fn downloading() -> UpdateState {
        UpdateState::Downloading {
            version: "0.3.0".to_owned(),
            percent: Some(40),
        }
    }

    #[test]
    fn a_check_finds_a_newer_version_or_none() {
        let state = UpdateState::Checking;
        assert_eq!(state.checked(Some("0.3.0".to_owned())), available("0.3.0"));
        assert_eq!(state.checked(None), UpdateState::UpToDate);
        assert_eq!(
            available("0.3.0").checked(Some("0.4.0".to_owned())),
            available("0.4.0")
        );
    }

    #[test]
    fn a_check_leaves_an_install_alone() {
        assert_eq!(downloading().checked(None), downloading());
        assert_eq!(
            downloading().check_failed("offline".to_owned(), true),
            downloading()
        );
    }

    #[test]
    fn only_a_check_the_user_asked_for_reports_failing() {
        let error = || "offline".to_owned();
        assert_eq!(
            UpdateState::Checking.check_failed(error(), true),
            UpdateState::Failed {
                version: None,
                error: error()
            }
        );
        assert_eq!(
            available("0.3.0").check_failed(error(), false),
            available("0.3.0")
        );
        assert_eq!(
            UpdateState::UpToDate.check_failed(error(), false),
            UpdateState::UpToDate
        );
        assert_eq!(
            available("0.3.0").check_failed(error(), true),
            UpdateState::Failed {
                version: Some("0.3.0".to_owned()),
                error: error()
            }
        );
    }

    #[test]
    fn knows_the_newer_version_and_whether_it_is_busy() {
        assert_eq!(available("0.3.0").version(), Some("0.3.0"));
        assert_eq!(downloading().version(), Some("0.3.0"));
        assert_eq!(UpdateState::UpToDate.version(), None);
        assert!(downloading().busy());
        assert!(UpdateState::Checking.busy());
        assert!(!available("0.3.0").busy());
    }

    #[test]
    fn counts_the_download_in_percent() {
        assert_eq!(percent(0, Some(200)), Some(0));
        assert_eq!(percent(50, Some(200)), Some(25));
        assert_eq!(percent(200, Some(200)), Some(100));
        assert_eq!(percent(300, Some(200)), Some(100));
        assert_eq!(percent(50, None), None);
        assert_eq!(percent(50, Some(0)), None);
    }

    #[test]
    fn the_ui_reads_the_state_by_its_kind() {
        let json = serde_json::to_value(downloading()).unwrap_or_default();
        assert_eq!(
            json,
            serde_json::json!({ "kind": "downloading", "version": "0.3.0", "percent": 40 })
        );
        let json = serde_json::to_value(UpdateState::UpToDate).unwrap_or_default();
        assert_eq!(json, serde_json::json!({ "kind": "upToDate" }));
    }
}
