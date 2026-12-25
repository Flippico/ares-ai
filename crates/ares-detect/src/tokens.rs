use crate::finding::{Candidate, Kind};
use crate::heuristics::is_fake_token;
use crate::pattern::Pattern;

static AWS: Pattern = Pattern::new(r"(?-u:\b)(?:AKIA|ASIA)[A-Z0-9]{16}(?-u:\b)");
static GITHUB: Pattern = Pattern::new(r"(?-u:\b)gh[pousr]_[A-Za-z0-9]{36,}");
static GITHUB_FINE: Pattern = Pattern::new(r"(?-u:\b)github_pat_[A-Za-z0-9_]{50,}");
static GITHUB_APP: Pattern = Pattern::new(r"(?-u:\b)ghs_[0-9]+_eyJ[A-Za-z0-9_.-]{20,}");
static GITLAB: Pattern = Pattern::new(r"(?-u:\b)glpat-[A-Za-z0-9_-]{20,}(?:\.[A-Za-z0-9_-]+)*");
static SLACK: Pattern = Pattern::new(r"(?-u:\b)(?:xoxe\.)?xox[abceoprs]-[A-Za-z0-9-]{20,}");
static SLACK_APP: Pattern = Pattern::new(r"(?-u:\b)xapp-[0-9]-[A-Za-z0-9-]{20,}");
static WEBHOOK: Pattern = Pattern::new(r"https://hooks\.slack\.com/[a-z]+/[A-Za-z0-9/_-]{20,}");
static OPENAI: Pattern = Pattern::new(r"(?-u:\b)sk-[A-Za-z0-9]{40,}");
static OPENAI_PROJECT: Pattern =
    Pattern::new(r"(?-u:\b)sk-(?:proj|svcacct|admin)-[A-Za-z0-9_-]{20,}");
static ANTHROPIC: Pattern = Pattern::new(r"(?-u:\b)sk-ant-[A-Za-z0-9_-]{20,}");
static GOOGLE: Pattern = Pattern::new(r"(?-u:\b)AIza[A-Za-z0-9_-]{35}");
static STRIPE: Pattern = Pattern::new(r"(?-u:\b)[sr]k_live_[A-Za-z0-9]{16,}");
static NPM: Pattern = Pattern::new(r"(?-u:\b)npm_[A-Za-z0-9]{36}");
static ONEPASSWORD: Pattern = Pattern::new(r"(?-u:\b)ops_eyJ[A-Za-z0-9_+/=-]{40,}");

static TOKENS: [(Kind, &Pattern); 15] = [
    (Kind::AwsAccessKey, &AWS),
    (Kind::GithubToken, &GITHUB),
    (Kind::GithubToken, &GITHUB_FINE),
    (Kind::GithubToken, &GITHUB_APP),
    (Kind::GitlabToken, &GITLAB),
    (Kind::SlackToken, &SLACK),
    (Kind::SlackToken, &SLACK_APP),
    (Kind::SlackWebhook, &WEBHOOK),
    (Kind::OpenaiKey, &OPENAI),
    (Kind::OpenaiKey, &OPENAI_PROJECT),
    (Kind::AnthropicKey, &ANTHROPIC),
    (Kind::GoogleApiKey, &GOOGLE),
    (Kind::StripeKey, &STRIPE),
    (Kind::NpmToken, &NPM),
    (Kind::OnepasswordToken, &ONEPASSWORD),
];

pub(crate) fn detect(text: &str, out: &mut Vec<Candidate>) {
    for (kind, pattern) in &TOKENS {
        for found in pattern.matches(text) {
            if !is_fake_token(found.as_str()) {
                out.push(Candidate::new(*kind, found.range()));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_compile() {
        assert!(TOKENS.iter().all(|(_, pattern)| pattern.get().is_some()));
    }
}
