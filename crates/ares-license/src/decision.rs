use serde::Serialize;

use crate::{License, State};

/// Whether Ares AI may run, and why not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Decision {
    Allowed,
    /// This build has no settings for a license, so it runs without one.
    NotChecked,
    Ended,
    Suspended,
    NotStarted,
    TooLongOffline,
    NoLicense,
    /// The files are damaged, for another Mac, or say something this version doesn't know.
    Damaged,
}

impl Decision {
    pub fn is_allowed(self) -> bool {
        matches!(self, Self::Allowed | Self::NotChecked)
    }
}

/// What the license says at `time`, in seconds since 1970.
pub fn decide(license: &License, time: i64) -> Decision {
    match license.state {
        State::Suspended => Decision::Suspended,
        // Only the service says when it has started, so the app has to read it again.
        State::Scheduled => Decision::NotStarted,
        State::Ended => Decision::Ended,
        State::Unknown => Decision::Damaged,
        State::Active if license.ends_at.is_some_and(|end| end <= time) => Decision::Ended,
        State::Active if license.starts_at > time => Decision::NotStarted,
        State::Active if license.check_again_before <= time => Decision::TooLongOffline,
        State::Active => Decision::Allowed,
    }
}
