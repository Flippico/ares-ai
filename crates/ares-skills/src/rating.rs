use crate::finding::{Finding, Rule};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Malicious,
    Suspicious,
    Safe,
}

/// What the list of known skills says about a checksum.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rating {
    pub level: Level,
    pub reason: String,
}

impl Rating {
    pub fn finding(&self) -> Finding {
        Finding::about_skill(match self.level {
            Level::Malicious => Rule::KnownMalicious,
            Level::Suspicious => Rule::KnownSuspicious,
            Level::Safe => Rule::KnownSafe,
        })
    }
}
