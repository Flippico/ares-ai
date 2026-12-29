use serde::Serialize;

use crate::finding::{Finding, Rule};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Malicious,
    Suspicious,
    Safe,
}

/// What the list of known skills says about a checksum.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Rating {
    pub level: Level,
    pub reason: Option<String>,
    /// No person has checked it yet.
    pub is_from_ai: bool,
}

impl Rating {
    /// A person has found it safe, not only an AI.
    pub fn is_trusted(&self) -> bool {
        self.level == Level::Safe && !self.is_from_ai
    }

    pub fn finding(&self) -> Finding {
        Finding::about_skill(match self.level {
            Level::Malicious => Rule::KnownMalicious,
            Level::Suspicious => Rule::KnownSuspicious,
            Level::Safe => Rule::KnownSafe,
        })
    }
}
