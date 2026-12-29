use std::ops::Range;

use crate::code::{is_expression, is_long_name, is_name};
use crate::heuristics::{distinct, entropy, is_placeholder};
use crate::pattern::Pattern;

const MIN_LEN: usize = 8;
const MAX_LEN: usize = 512;
/// The last letter of the Latin scripts of Europe.
const LAST_LATIN: char = '\u{24f}';
const MAX_PREFIX: usize = 24;
const REFERENCES: [&str; 4] = ["./", "../", "~/", "arn:"];

static NAME: Pattern =
    Pattern::new(r"(?i:pass(?:word|wd|phrase|wort)|pwd|secret|token|credential)");
/// "pass" only as a word of its own: "bypass" and "compass" are no passwords.
static PASS: Pattern = Pattern::new(r"(?:(?-u:\b)|_)(?i:pass)|[a-z]Pass");
static KEY_NAME: Pattern = Pattern::new(concat!(
    r"(?i:(?:api|access|private|auth|account|admin|azure[_a-z]{0,20}|encryption|hmac|jwt|license|master|openai",
    r"|role|service|shared|signing|webhook)[_ -]?key)|(?:/:|(?m:^))_auth",
));
static POLISH_NAME: Pattern = Pattern::new(r"(?i:has[łl](?:o|a|em)|klucz(?:a|em)? api)");
static SUFFIX: Pattern =
    Pattern::new(r"^(?i:[_-]?(?:key|base|value|prod|dev|staging|test|live|[0-9]{1,3})){0,2}");
static EQUALS: Pattern = Pattern::new(r#"^\\?["']?[ \t]{0,8}(?:=>|:=|[:=])[ \t]{0,8}"#);
/// Such as `password: &str = "…"`.
static TYPED: Pattern = Pattern::new(
    r#"^ ?: ?(?:&(?:'static )?str|str|[Ss]tring|SecretStr)(?: \| (?:null|None|undefined))? = "#,
);
/// Such as `{"name": "API_TOKEN", "value": "…"}`, also in YAML and XML.
static PAIR: Pattern =
    Pattern::new(r#"^\\?["']?,?\s{0,40}\\?["']?(?i:value)\\?["']?[ \t]?[:=][ \t]{0,4}"#);
/// Names of tokens that open nothing: they mark a page of results, a form or a style.
static HARMLESS: Pattern = Pattern::new(
    r"(?i:authenticity|continuation|page|next|cursor|sync|csrf|xsrf|csrfmiddleware|cancel(?:lation)?|syntax|design|max)[_-]?$",
);

pub(crate) struct Value<'t> {
    pub(crate) offset: usize,
    pub(crate) text: &'t str,
    pub(crate) quoted: bool,
}

pub(crate) fn find_value(text: &str, name_end: usize) -> Option<Range<usize>> {
    let start = value_start(text, name_end)?;
    let value = read_value(&text[start..])?;
    let from = start + value.offset;
    looks_secret(&value).then(|| from..from + value.text.len())
}

pub(crate) fn name_ends(text: &str) -> impl Iterator<Item = usize> {
    let names = NAME.matches(text).chain(KEY_NAME.matches(text));
    let names = names.chain(POLISH_NAME.matches(text));
    let names = names.chain(PASS.matches(text));
    let secret = names.filter(|name| !is_harmless(&text[..name.start()], name.as_str()));
    secret.map(|name| name.end())
}

pub(crate) fn is_harmless(before: &str, name: &str) -> bool {
    let mut start = before.len().saturating_sub(MAX_PREFIX);
    while !before.is_char_boundary(start) {
        start += 1;
    }
    let regex = HARMLESS
        .get()
        .filter(|_| name.eq_ignore_ascii_case("token"));
    regex.is_some_and(|regex| regex.is_match(&before[start..]))
}

fn value_start(text: &str, name_end: usize) -> Option<usize> {
    let suffix = SUFFIX.get()?.find(&text[name_end..])?;
    let at = name_end + suffix.end();
    let rest = &text[at..];
    for joined in [&TYPED, &PAIR] {
        if let Some(found) = joined.get().and_then(|regex| regex.find(rest)) {
            return Some(at + found.end());
        }
    }
    let equals = EQUALS.get()?.find(rest)?;
    let start = at + equals.end();
    // The default of a shell variable, as in `${TOKEN:-value}`.
    let is_default = equals.as_str() == ":" && text[start..].starts_with('-');
    let start = start + usize::from(is_default);
    // `Token::Name` is a path in code, which gives the token no value.
    let is_path = equals.as_str().ends_with(':') && text[start..].starts_with(':');
    (!is_path).then_some(start)
}

pub(crate) fn read_value(rest: &str) -> Option<Value<'_>> {
    let escape = usize::from(rest.starts_with('\\'));
    let body = &rest[escape..];
    let quote = body.chars().next().filter(|c| is_quote(*c));
    let (offset, len) = match quote {
        Some(quote) => {
            let inner = &body[1..];
            (escape + 1, run_len(inner, |c| c == quote || c == '\n')?)
        }
        None => (escape, run_len(body, ends_bare_value)?),
    };
    let text = &rest[offset..offset + len];
    let text = match quote {
        Some(_) => text.trim_end_matches('\\'),
        None => text.trim_end_matches(['.', ')', '}', '\\']),
    };
    let text = without_next_parameter(text);
    Some(Value {
        offset,
        text,
        quoted: quote.is_some(),
    })
}

/// In `?token=…&page=2`, the value ends before the next parameter.
fn without_next_parameter(text: &str) -> &str {
    let next = text.match_indices('&').find(|(at, _)| {
        let name = text[at + 1..].split('=').next().unwrap_or_default();
        let is_name = name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        !name.is_empty() && is_name && text[at + 1 + name.len()..].starts_with('=')
    });
    next.map_or(text, |(at, _)| &text[..at])
}

fn is_quote(c: char) -> bool {
    matches!(c, '"' | '\'' | '`')
}

fn ends_bare_value(c: char) -> bool {
    c.is_whitespace() || is_quote(c) || matches!(c, ',' | ';')
}

fn run_len(text: &str, ends: impl Fn(char) -> bool) -> Option<usize> {
    for (count, (at, c)) in text.char_indices().enumerate() {
        if ends(c) {
            return Some(at);
        }
        if count == MAX_LEN {
            return None;
        }
    }
    Some(text.len())
}

pub(crate) fn looks_secret(value: &Value<'_>) -> bool {
    let text = value.text;
    if text.len() < MIN_LEN || text.starts_with('=') || text.contains(char::is_whitespace) {
        return false;
    }
    if !value.quoted && (text.contains(['(', '[', '{', '}', '<']) || is_expression(text)) {
        return false;
    }
    // After a closing quote, as in `split("token=")`, comes code. A shortened value opens nothing.
    if text.starts_with([')', ',']) || text.ends_with("...") || text.contains('…') {
        return false;
    }
    if is_other_text(text) || is_signing_scope(text) {
        return false;
    }
    if is_placeholder(text) || is_reference(text) || is_slug(text) || is_name(text) {
        return false;
    }
    has_secret_shape(text)
}

/// A sentence in a script without spaces, a pattern, a token of a parser, or lines of a header.
fn is_other_text(text: &str) -> bool {
    let is_foreign = |c: char| c.is_alphabetic() && c > LAST_LATIN;
    let is_marked = text.strip_prefix('?');
    text.chars().any(is_foreign)
        || text.contains("(?")
        || text.contains("\\r\\n")
        || is_marked.is_some_and(|name| name.bytes().all(|b| b.is_ascii_alphabetic()))
}

/// AWS puts the name of a key there, a date and a region, but not the key itself.
fn is_signing_scope(text: &str) -> bool {
    text.contains("/aws4_request") || text.contains("%2Faws4_request")
}

fn is_reference(text: &str) -> bool {
    let absolute = text.starts_with('/') && text[1..].contains('/');
    let relative = REFERENCES.iter().any(|p| text.starts_with(p));
    absolute || relative || text.contains("://")
}

fn is_slug(text: &str) -> bool {
    let text = text.trim_start_matches(['^', '~', '=', 'v']);
    text.contains(is_separator) && text.split(is_separator).all(is_word)
}

fn is_word(part: &str) -> bool {
    let letters = part.bytes().all(|b| b.is_ascii_alphabetic());
    let digits = part.bytes().all(|b| b.is_ascii_digit());
    letters || digits || is_version(part)
}

/// Such as `v2` in `app:chat:v2`.
fn is_version(part: &str) -> bool {
    let number = part.strip_prefix('v').unwrap_or_default();
    matches!(number.len(), 1 | 2) && number.bytes().all(|b| b.is_ascii_digit())
}

pub(crate) fn is_separator(c: char) -> bool {
    matches!(c, '-' | '_' | '.' | '/' | ':')
}

fn is_symbol(c: char) -> bool {
    !c.is_alphanumeric() && !is_separator(c)
}

fn has_secret_shape(text: &str) -> bool {
    let digit = text.chars().any(|c| c.is_ascii_digit());
    let lower = text.chars().any(char::is_lowercase);
    let upper = text.chars().any(char::is_uppercase);
    let symbol = text.chars().any(is_symbol);
    let classes = [digit, lower, upper, symbol];
    match classes.into_iter().filter(|present| *present).count() {
        0 | 1 => false,
        2 if digit => text.len() >= 10 && entropy(text) >= 3.0,
        2 => text.len() >= 32 && entropy(text) >= 4.0 && !is_long_name(text),
        _ => distinct(text) >= 5,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_compile() {
        assert!(NAME.get().is_some());
        assert!(KEY_NAME.get().is_some());
        assert!(POLISH_NAME.get().is_some());
        assert!(SUFFIX.get().is_some());
        assert!(EQUALS.get().is_some());
        for pattern in [&PASS, &TYPED, &PAIR, &HARMLESS] {
            assert!(pattern.get().is_some());
        }
    }
}
