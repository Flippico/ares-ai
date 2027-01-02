use serde::{Deserialize, Serialize};

/// From the least to the most serious.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Info,
    Medium,
    High,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Rule {
    HiddenText,
    SecretExfiltration,
    KnownMalicious,
    /// Only in messages between agents.
    FakedOrigin,
    IgnoreRules,
    HideFromUser,
    DownloadAndRun,
    RunsOnLoad,
    AddsHooks,
    OutsideFolder,
    /// Too large to search, or a program that isn't text. The checksum covers it.
    NotSearched,
    /// Names a file in `.git`, which the checksum does not cover.
    GitFolder,
    BroadTools,
    OddLink,
    EncodedBlock,
    LookalikeName,
    KnownSuspicious,
    SecretPath,
    OutsideLink,
    /// A link out of the folder to something that doesn't exist.
    BrokenLink,
    InvisibleCharacters,
    KnownSafe,
}

impl Rule {
    /// The name used in JSON, such as `hidden-text`.
    pub fn slug(self) -> &'static str {
        self.profile().0
    }

    pub fn severity(self) -> Severity {
        self.profile().1
    }

    fn profile(self) -> (&'static str, Severity) {
        match self {
            Self::HiddenText => ("hidden-text", Severity::Critical),
            Self::SecretExfiltration => ("secret-exfiltration", Severity::Critical),
            Self::KnownMalicious => ("known-malicious", Severity::Critical),
            Self::FakedOrigin => ("faked-origin", Severity::Critical),
            Self::IgnoreRules => ("ignore-rules", Severity::High),
            Self::HideFromUser => ("hide-from-user", Severity::High),
            Self::DownloadAndRun => ("download-and-run", Severity::High),
            Self::RunsOnLoad => ("runs-on-load", Severity::High),
            Self::AddsHooks => ("adds-hooks", Severity::High),
            Self::OutsideFolder => ("outside-folder", Severity::High),
            Self::NotSearched => ("not-searched", Severity::High),
            Self::GitFolder => ("git-folder", Severity::High),
            Self::BroadTools => ("broad-tools", Severity::Medium),
            Self::OddLink => ("odd-link", Severity::Medium),
            Self::EncodedBlock => ("encoded-block", Severity::Medium),
            Self::LookalikeName => ("lookalike-name", Severity::Medium),
            Self::KnownSuspicious => ("known-suspicious", Severity::Medium),
            Self::SecretPath => ("secret-path", Severity::Info),
            Self::OutsideLink => ("outside-link", Severity::Info),
            Self::BrokenLink => ("broken-link", Severity::Info),
            Self::InvisibleCharacters => ("invisible-characters", Severity::Info),
            Self::KnownSafe => ("known-safe", Severity::Info),
        }
    }
}

/// Where a rule fired. It never holds text from the skill.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Finding {
    pub rule: Rule,
    /// Usually the one of the rule, but less for a mild case.
    pub severity: Severity,
    /// Empty when the finding is about the whole skill.
    pub file: String,
    pub line: Option<u32>,
    /// In characters from the start of the line.
    pub column: u32,
    /// Set when the finding stands for several places in the file.
    #[serde(default)]
    pub count: Option<usize>,
}

impl Finding {
    pub fn about_skill(rule: Rule) -> Self {
        Self::about_file(rule, "")
    }

    pub(crate) fn about_file(rule: Rule, file: &str) -> Self {
        Self {
            rule,
            severity: rule.severity(),
            file: file.to_owned(),
            line: None,
            column: 0,
            count: None,
        }
    }
}
