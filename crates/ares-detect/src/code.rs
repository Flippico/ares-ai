//! Tells the names and expressions of program code from secrets.

/// Digits that belong to a word, not to a secret.
const TERMS: [&str; 16] = [
    "x25519", "ec2", "base64", "base32", "b64", "oauth2", "sha256", "sha512", "sha2", "e2e", "md5",
    "ed25519", "k8s", "x509", "d3d", "utf8",
];
const CONSTANT_ENDS: [&str; 6] = ["KEY", "PASS", "PASSWORD", "PWD", "SECRET", "TOKEN"];
/// The names of types and variables have few digits, and secrets many.
const MAX_DIGITS: usize = 3;
const MIN_WORD: usize = 4;

/// The name of a variable, also in quotes: `E2E_USER_PASSWORD`, `secret_base32`, `env(API_KEY)`.
pub(crate) fn is_name(text: &str) -> bool {
    let inner = text.strip_prefix("env(").and_then(|t| t.strip_suffix(')'));
    let name = inner.unwrap_or(text);
    let mut rest = name.to_ascii_lowercase();
    for term in TERMS {
        rest = rest.replace(term, "");
    }
    let is_plain = |c: char| c.is_ascii_alphabetic() || matches!(c, '_' | '-');
    let is_changed = inner.is_some() || rest.len() < name.len();
    let last = name.rsplit_once('_').map(|(_, last)| last);
    let has_known_end = last.is_some_and(|last| CONSTANT_ENDS.contains(&last));
    (is_changed && rest.chars().all(is_plain)) || (has_known_end && is_constant(name))
}

/// A value without quotes that is an expression, such as `!!node.isNot` or `x.TOKEN=x.LWS`.
pub(crate) fn is_expression(text: &str) -> bool {
    if text.contains("?.") {
        return true;
    }
    let whole = text;
    let text = whole.trim_end_matches([')', ']', '}', '>', ':', '|']);
    // Such as `customLabel:))]`, or `this.key?this.key:` in shortened code.
    let is_label = whole[text.len()..].starts_with(':');
    let is_choice = |c: char| c == '=' || (c == '?' && text.contains('.'));
    let is_joined = is_label || text.contains(is_choice);
    let mut parts = text.split(is_choice).filter(|part| !part.is_empty());
    let is_code = |part: &str| {
        let name = part.trim_start_matches(['!', '&', '*']);
        let is_marked = is_joined || name.len() < part.len();
        is_path(name) || is_type(name) || (is_marked && is_letters(name)) || is_switch(part)
    };
    parts.all(is_code)
}

/// `!0` and `!1` are true and false in shortened code.
fn is_switch(part: &str) -> bool {
    matches!(part, "!0" | "!1" | "void" | "null")
}

fn is_letters(name: &str) -> bool {
    let is_part = |c: char| c.is_ascii_alphabetic() || matches!(c, '_' | '.' | ':');
    !name.is_empty() && name.chars().all(is_part)
}

/// Such as `result?.access_token`, `node.if1_token` or `crate::__u32`.
fn is_path(name: &str) -> bool {
    let is_part = |part: &str| {
        let part = part.trim_end_matches(['?', '!']);
        let starts = part.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_');
        starts && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    };
    let last = name.rsplit(['.', ':']).next().unwrap_or_default();
    let ends_in_name = last.contains('_') || !last.contains(|c: char| c.is_ascii_digit());
    if name.contains("::") {
        return name.split("::").all(is_part);
    }
    name.contains('.') && digits(name) <= MAX_DIGITS && ends_in_name && name.split('.').all(is_part)
}

/// Such as `D3D12_ALLOCATION_TYPE`.
fn is_type(name: &str) -> bool {
    let is_long =
        |part: &str| part.len() >= MIN_WORD && part.bytes().all(|b| b.is_ascii_uppercase());
    is_constant(name) && name.split('_').any(is_long)
}

fn is_constant(name: &str) -> bool {
    let is_part = |c: char| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_';
    name.contains('_') && digits(name) <= MAX_DIGITS + 1 && name.chars().all(is_part)
}

fn digits(name: &str) -> usize {
    name.bytes().filter(u8::is_ascii_digit).count()
}

/// Letters of long names change their case at the start of a word, random ones all the time.
pub(crate) fn is_long_name(text: &str) -> bool {
    let upper = text.bytes().filter(u8::is_ascii_uppercase).count();
    let is_letters = text.bytes().all(|b| b.is_ascii_alphabetic());
    is_letters && upper * 10 < text.len() * 3
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_expressions_from_passwords() {
        for code in [
            "!!node.isNot",
            "!checkWithString",
            "x.TOKEN=x.LWS=x.TEXT",
            "e.compile=void",
            "node.if1_token",
            "result?.access_token",
            "customLabel:))]",
            "this.key?this.key:",
            "&p256::ecdsa::SigningKey",
            "D3D12_ALLOCATION_TYPE",
        ] {
            assert!(is_expression(code), "{code}");
        }
        for secret in [
            "Kx9vTq2Lm",
            "&Kx9vTq2Lm",
            "aB3.dE5fG7",
            "xK9#mQ2$vL7p",
            "kZpQvTqw",
        ] {
            assert!(!is_expression(secret), "{secret}");
        }
    }
}
