use std::ops::Range;

use serde::{Deserialize, Serialize};
use serde_json::Value;

const PERSONAL: [Kind; 4] = [Kind::PaymentCard, Kind::Iban, Kind::Pesel, Kind::Nip];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Low,
    Medium,
    High,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    PrivateKey,
    AwsAccessKey,
    AwsSecretKey,
    GithubToken,
    GitlabToken,
    SlackToken,
    SlackWebhook,
    OpenaiKey,
    AnthropicKey,
    GoogleApiKey,
    StripeKey,
    NpmToken,
    OnepasswordToken,
    ServiceToken,
    Jwt,
    ConnectionString,
    UrlCredentials,
    GenericSecret,
    PaymentCard,
    Iban,
    Pesel,
    Nip,
}

impl Kind {
    pub fn label(self) -> &'static str {
        self.profile().0
    }

    pub fn severity(self) -> Severity {
        self.profile().1
    }

    /// The name used in JSON, such as `github-token`.
    pub fn slug(self) -> String {
        let name = serde_json::to_value(self).unwrap_or_default();
        name.as_str().unwrap_or_default().to_owned()
    }

    /// The opposite of [`Kind::slug`].
    pub fn from_slug(slug: &str) -> Option<Self> {
        serde_json::from_value(Value::from(slug)).ok()
    }

    /// Credentials can be rotated; personal and payment data cannot.
    pub fn is_credential(self) -> bool {
        !PERSONAL.contains(&self)
    }

    /// A company's NIP is public and stands on each invoice, so it is only worth a note.
    pub fn is_public(self) -> bool {
        self == Self::Nip
    }

    pub(crate) fn specificity(self) -> u8 {
        match self {
            Self::PrivateKey => 4,
            Self::GenericSecret => 1,
            Self::ConnectionString | Self::UrlCredentials | Self::Jwt => 2,
            _ if !self.is_credential() => 2,
            _ => 3,
        }
    }

    fn profile(self) -> (&'static str, Severity) {
        match self {
            Self::PrivateKey => ("Private key", Severity::Critical),
            Self::AwsAccessKey => ("AWS access key", Severity::High),
            Self::AwsSecretKey => ("AWS secret access key", Severity::Critical),
            Self::GithubToken => ("GitHub token", Severity::Critical),
            Self::GitlabToken => ("GitLab token", Severity::Critical),
            Self::SlackToken => ("Slack token", Severity::Critical),
            Self::SlackWebhook => ("Slack webhook URL", Severity::High),
            Self::OpenaiKey => ("OpenAI API key", Severity::Critical),
            Self::AnthropicKey => ("Anthropic API key", Severity::Critical),
            Self::GoogleApiKey => ("Google API key", Severity::High),
            Self::StripeKey => ("Stripe live secret key", Severity::Critical),
            Self::NpmToken => ("npm token", Severity::Critical),
            Self::OnepasswordToken => ("1Password service account token", Severity::Critical),
            Self::ServiceToken => ("Access token of a service", Severity::Critical),
            Self::Jwt => ("JSON Web Token", Severity::High),
            Self::ConnectionString => ("Connection string with a password", Severity::Critical),
            Self::UrlCredentials => ("URL with a password", Severity::High),
            Self::GenericSecret => ("Password or secret", Severity::Medium),
            Self::PaymentCard => ("Payment card number", Severity::High),
            Self::Iban => ("Bank account number (IBAN)", Severity::Medium),
            Self::Pesel => ("PESEL number", Severity::High),
            Self::Nip => ("NIP number", Severity::Low),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    pub kind: Kind,
    pub label: String,
    pub severity: Severity,
    /// Masked: never the value itself.
    pub preview: String,
}

pub(crate) struct Candidate {
    pub(crate) kind: Kind,
    pub(crate) span: Range<usize>,
    /// The part of `span` that is secret.
    pub(crate) value: Range<usize>,
}

impl Candidate {
    pub(crate) fn new(kind: Kind, span: Range<usize>) -> Self {
        let value = span.clone();
        Self { kind, span, value }
    }

    pub(crate) fn with_value(kind: Kind, span: Range<usize>, value: Range<usize>) -> Self {
        Self { kind, span, value }
    }
}
