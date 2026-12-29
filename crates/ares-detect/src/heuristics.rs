use std::collections::{HashMap, HashSet};
use std::ops::Range;

const FRAGMENTS: [&str; 24] = [
    "mock",
    "fixture",
    "dummy",
    "fake",
    "synthetic",
    "[ares:",
    "example",
    "changeme",
    "change_me",
    "change-me",
    "placeholder",
    "redacted",
    "xxxx",
    "****",
    "••••",
    "your_",
    "your-",
    "process.env",
    "import.meta.env",
    "os.environ",
    "os.getenv",
    "op://",
    "${",
    "{{",
];

const DEFAULTS: [&str; 17] = [
    "admin", "guest", "mysql", "none", "null", "pass", "passwd", "password", "postgres", "pwd",
    "root", "secret", "string", "test", "token", "user", "username",
];

pub(crate) fn is_placeholder(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    value.starts_with(['<', '{'])
        || is_variable(value)
        || lower.starts_with("your")
        || DEFAULTS.contains(&lower.as_str())
        || has_placeholder_fragment(&lower)
        || distinct(value) < 3
}

/// Such as `$TOKEN`, `$(cat key)`, `%TOKEN%`, `%(token)s` or `****`. A password can start so too.
fn is_variable(value: &str) -> bool {
    let is_name = |c: char| c.is_ascii_alphanumeric() || "_{}()[].:-/\"'".contains(c);
    // In `https://x:$TOKEN@github.com`, the name ends at the host.
    let is_constant = |name: &str| name.chars().all(|c| c.is_ascii_uppercase() || c == '_');
    let shell = value.strip_prefix('$');
    let host = shell.and_then(|name| name.split_once('@'));
    let windows = value.strip_prefix('%');
    host.is_some_and(|(name, _)| is_constant(name))
        || shell.is_some_and(|name| name.starts_with(['{', '(']) || name.chars().all(is_name))
        || windows.is_some_and(|name| name.starts_with(['{', '(']) || name.ends_with('%'))
        || value.starts_with("**")
}

pub(crate) fn is_fake_token(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    // No real token has this word in it: `ghp_PersonalAccessToken0123`.
    has_placeholder_fragment(&lower) || lower.contains("token") || distinct(value) < 8
}

fn has_placeholder_fragment(lower: &str) -> bool {
    FRAGMENTS.iter().any(|fragment| lower.contains(fragment))
}

pub(crate) fn distinct(value: &str) -> usize {
    value.chars().collect::<HashSet<_>>().len()
}

pub(crate) fn entropy(value: &str) -> f64 {
    let mut counts: HashMap<char, f64> = HashMap::new();
    for c in value.chars() {
        *counts.entry(c).or_default() += 1.0;
    }
    let total: f64 = counts.values().sum();
    let shares = counts.values().map(|n| n / total);
    shares.map(|p| -p * p.log2()).sum()
}

/// True when a number stands alone rather than inside an identifier, a decimal or a path.
pub(crate) fn is_isolated(text: &str, span: &Range<usize>) -> bool {
    let before = text[..span.start].chars().next_back();
    let mut rest = text[span.end..].chars();
    let after = rest.next();
    let decimal = after == Some('.') && rest.next().is_some_and(|c| c.is_ascii_digit());
    let joined_before = before.is_some_and(|c| c == '.' || is_joiner(c));
    let joined_after = after.is_some_and(is_joiner);
    !(decimal || joined_before || joined_after)
}

fn is_joiner(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '-' | '/' | '+')
}

pub(crate) fn digits(value: &str) -> Vec<u32> {
    value.chars().filter_map(|c| c.to_digit(10)).collect()
}

pub(crate) fn weighted_sum(digits: &[u32], weights: &[u32]) -> u32 {
    digits.iter().zip(weights).map(|(d, w)| d * w).sum()
}
