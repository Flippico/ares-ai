use std::io;
use std::process::Command;

use ares_detect::Kind;

/// Where each provider lets the user replace a token, from its own documentation.
const PAGES: [(Kind, &str); 12] = [
    (Kind::AwsAccessKey, "https://console.aws.amazon.com/iam/"),
    (Kind::AwsSecretKey, "https://console.aws.amazon.com/iam/"),
    (Kind::GithubToken, "https://github.com/settings/tokens"),
    (
        Kind::GitlabToken,
        "https://gitlab.com/-/user_settings/personal_access_tokens",
    ),
    (Kind::SlackToken, "https://api.slack.com/apps"),
    (Kind::SlackWebhook, "https://api.slack.com/apps"),
    (Kind::OpenaiKey, "https://platform.openai.com/api-keys"),
    (
        Kind::AnthropicKey,
        "https://platform.claude.com/settings/keys",
    ),
    (
        Kind::GoogleApiKey,
        "https://console.cloud.google.com/apis/credentials",
    ),
    (Kind::StripeKey, "https://dashboard.stripe.com/apikeys"),
    (Kind::NpmToken, "https://www.npmjs.com/settings/~/tokens"),
    (
        Kind::OnepasswordToken,
        "https://start.1password.com/developer-tools",
    ),
];

pub fn kinds() -> Vec<String> {
    PAGES.iter().map(|(kind, _)| kind.slug()).collect()
}

/// Only takes a kind, so that nothing outside this list can ever be opened.
pub fn page(kind: &str) -> Option<&'static str> {
    let kind = Kind::from_slug(kind)?;
    let page = PAGES.iter().find(|(own, _)| *own == kind);
    page.map(|(_, url)| *url)
}

pub fn open(url: &'static str) -> io::Result<()> {
    let status = Command::new("/usr/bin/open").arg(url).status()?;
    match status.success() {
        true => Ok(()),
        false => Err(io::Error::other("the browser could not be opened")),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn lists_each_kind_once_with_a_safe_page() {
        let kinds = kinds();
        let different: HashSet<&String> = kinds.iter().collect();
        assert_eq!(different.len(), kinds.len());
        assert!(kinds.contains(&"github-token".to_owned()));
        for (kind, url) in PAGES {
            assert!(kind.is_credential());
            assert!(url.starts_with("https://"), "{url}");
            assert_eq!(page(&kind.slug()), Some(url));
        }
    }

    #[test]
    fn knows_no_page_for_anything_else() {
        for kind in ["jwt", "pesel", "private-key", "", "https://a.dev", "x"] {
            assert_eq!(page(kind), None, "{kind}");
        }
    }
}
