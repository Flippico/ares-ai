use crate::finding::{Candidate, Kind};
use crate::heuristics::{distinct, entropy, is_placeholder};
use crate::pattern::Pattern;

const MIN_LEN: usize = 8;
const MAX_LEN: usize = 512;
const REFERENCES: [&str; 4] = ["./", "../", "~/", "arn:"];

static NAME: Pattern = Pattern::new(r"(?i:pass(?:word|wd|phrase)|pwd|secret|token|credential)");
static KEY_NAME: Pattern = Pattern::new(r"(?i:(?:api|access|private|auth)[_ -]?key)");
static POLISH_NAME: Pattern = Pattern::new(r"(?i:has[łl](?:o|a|em)|klucz(?:a|em)? api)");
static SUFFIX: Pattern =
    Pattern::new(r"^(?i:[_-]?(?:key|base|value|prod|dev|staging|test|live|[0-9]{1,3})){0,2}");
static EQUALS: Pattern = Pattern::new(r#"^\\?["']?[ \t]{0,8}(?:=>|:=|[:=])[ \t]{0,8}"#);

pub(crate) struct Value<'t> {
    pub(crate) offset: usize,
    pub(crate) text: &'t str,
    pub(crate) quoted: bool,
}

pub(crate) fn detect(text: &str, out: &mut Vec<Candidate>) {
    for name_end in name_ends(text) {
        let Some(start) = value_start(text, name_end) else {
            continue;
        };
        let Some(value) = read_value(&text[start..]) else {
            continue;
        };
        if looks_secret(&value) {
            let from = start + value.offset;
            let span = from..from + value.text.len();
            out.push(Candidate::new(Kind::GenericSecret, span));
        }
    }
}

pub(crate) fn name_ends(text: &str) -> impl Iterator<Item = usize> {
    let names = NAME.matches(text).chain(KEY_NAME.matches(text));
    let names = names.chain(POLISH_NAME.matches(text));
    names.map(|name| name.end())
}

fn value_start(text: &str, name_end: usize) -> Option<usize> {
    let suffix = SUFFIX.get()?.find(&text[name_end..])?;
    let at = name_end + suffix.end();
    let equals = EQUALS.get()?.find(&text[at..])?;
    Some(at + equals.end())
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
        None => text.trim_end_matches(['.', ')', '\\']),
    };
    Some(Value {
        offset,
        text,
        quoted: quote.is_some(),
    })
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
    if !value.quoted && text.contains(['(', '[', '{', '<']) {
        return false;
    }
    if is_placeholder(text) || is_reference(text) || is_slug(text) {
        return false;
    }
    has_secret_shape(text)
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
    letters || digits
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
        2 => text.len() >= 32 && entropy(text) >= 4.0,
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
    }
}
