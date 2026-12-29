//! Finds secrets by the words that stand right before them, such as `Bearer` or `--password`.

use crate::assignment::{Value, is_harmless, looks_secret, read_value};
use crate::finding::{Candidate, Kind};
use crate::pattern::Pattern;

const MIN_BEARER: usize = 20;
const SYMBOLS: [char; 9] = ['!', '#', '$', '%', '^', '&', '*', '?', '+'];

static BEARER: Pattern = Pattern::new(r"(?-u:\b)(?i:bearer|basic) +");
static OPTION: Pattern = Pattern::new(concat!(
    r"(?m:^|[\s\x22'(\[])--?(?:[a-z]{1,20}-){0,3}",
    r"(?:password|passwd|passphrase|pass|token|secret|(?:api|access|secret)-?key)[ \t]+",
));
static USER: Pattern =
    Pattern::new(r#"(?-u:\b)curl [^\n|;]{0,400}?(?:-u|--user)[ =]?["']?[^\s:"'/]{1,64}:"#);
static MYSQL: Pattern = Pattern::new(
    r"(?-u:\b)(?:mysql|mysqldump|mysqladmin|mariadb|sshpass) (?:[^\n|;]{0,200}? )?-p ?",
);
static NETRC: Pattern = Pattern::new(r"(?-u:\b)login\s{1,8}\S{1,80}\s{1,8}password\s{1,8}");
static SQL: Pattern =
    Pattern::new(r"(?i:with(?: encrypted)? password|identified(?: with \w{1,40})? by) {1,4}'");
static XML: Pattern = Pattern::new(
    r"<(?:[A-Za-z]{1,20}:)?(?i:[a-z_.-]{0,30}(?:password|passwd|secret|token|api_?key))>",
);
/// Such as "password Xk29!fQz", without a word or a sign between them.
static BARE: Pattern = Pattern::new(r"(?-u:\b)(?i:password|passwort|has[łl]o)(?: [-–])? ");

pub(crate) fn detect(text: &str, out: &mut Vec<Candidate>) {
    for lead in [&OPTION, &USER, &MYSQL, &NETRC] {
        find(text, lead, looks_secret, out);
    }
    find(text, &BEARER, is_bearer, out);
    find(text, &BARE, is_strong, out);
    for lead in SQL.matches(text) {
        push(text, lead.end() - 1, looks_secret, out);
    }
    for tag in XML.matches(text) {
        let name = tag.as_str().trim_end_matches('>');
        let start = name.len().saturating_sub("token".len());
        if is_harmless(&name[..start], &name[start..]) {
            continue;
        }
        let rest = &text[tag.end()..];
        let end = rest.find(['<', '\n']).unwrap_or(rest.len());
        let value = Value {
            offset: 0,
            text: &rest[..end],
            quoted: true,
        };
        if rest[end..].starts_with("</") && looks_secret(&value) {
            let span = tag.end()..tag.end() + end;
            out.push(Candidate::new(Kind::GenericSecret, span));
        }
    }
}

type Check = fn(&Value<'_>) -> bool;

fn find(text: &str, lead: &'static Pattern, check: Check, out: &mut Vec<Candidate>) {
    for found in lead.matches(text) {
        push(text, found.end(), check, out);
    }
}

fn push(text: &str, at: usize, check: Check, out: &mut Vec<Candidate>) {
    if let Some(value) = read_value(&text[at..]).filter(check) {
        let start = at + value.offset;
        let span = start..start + value.text.len();
        out.push(Candidate::new(Kind::GenericSecret, span));
    }
}

fn is_bearer(value: &Value<'_>) -> bool {
    let is_token = |c: char| c.is_ascii_alphanumeric() || "-._~+/=".contains(c);
    value.text.len() >= MIN_BEARER && value.text.chars().all(is_token) && looks_secret(value)
}

fn is_strong(value: &Value<'_>) -> bool {
    let has = |test: fn(char) -> bool| value.text.contains(test);
    has(|c| c.is_ascii_digit())
        && has(char::is_lowercase)
        && has(char::is_uppercase)
        && value.text.contains(SYMBOLS)
        && looks_secret(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_compile() {
        for lead in [&BEARER, &OPTION, &USER, &MYSQL, &NETRC, &SQL, &XML, &BARE] {
            assert!(lead.get().is_some());
        }
    }
}
