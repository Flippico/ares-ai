use std::ops::Range;

use crate::assignment::{is_separator, looks_secret, read_value};

const MAX_WORDS: usize = 8;
const MAX_WORD_LEN: usize = 256;
const CONNECTORS: [&str; 3] = ["is", "to", "jest"];
const SYMBOLS: [char; 6] = ['!', '@', '%', '^', '&', '*'];
const ALGORITHMS: [&str; 7] = ["aes", "bit", "es", "hs", "rs", "sha", "utf"];

/// Looks a few words ahead for "is", "to" or "jest" followed by something secret-like.
pub(crate) fn find_value(text: &str, name_end: usize) -> Option<Range<usize>> {
    let mut rest = &text[name_end..];
    for _ in 0..MAX_WORDS {
        let next = rest.trim_start_matches([' ', '\t']);
        if next.len() == rest.len() {
            return None;
        }
        let mut start = next.char_indices().take(MAX_WORD_LEN);
        let (len, _) = start.find(|(_, c)| c.is_whitespace())?;
        let word = &next[..len];
        rest = &next[len..];
        if is_connector(word) {
            let span = secret_at(text, text.len() - rest.len());
            if span.is_some() {
                return span;
            }
        } else if word.ends_with(['.', '!', '?', ';']) {
            return None;
        }
    }
    None
}

fn is_connector(word: &str) -> bool {
    let word = word.trim_end_matches(':');
    CONNECTORS.iter().any(|c| c.eq_ignore_ascii_case(word))
}

fn secret_at(text: &str, at: usize) -> Option<Range<usize>> {
    let body = text[at..].trim_start_matches([' ', '\t']);
    let mut value = read_value(body)?;
    if !value.quoted {
        value.text = value.text.trim_end_matches(['?', ':', '.', ')']);
    }
    if !looks_secret(&value) || !has_prose_shape(value.text) {
        return None;
    }
    let start = text.len() - body.len() + value.offset;
    Some(start..start + value.text.len())
}

/// Stricter than an assignment: ordinary words and code names also follow "is" and "to".
fn has_prose_shape(text: &str) -> bool {
    let core = text.trim_end_matches(['!', '?']);
    if is_email(core) || !core.contains(char::is_alphabetic) {
        return false;
    }
    let ends_in_digit = core.ends_with(|c: char| c.is_ascii_digit());
    let emphatic = text.ends_with('!') && ends_in_digit;
    let has_digit = core.contains(|c: char| c.is_ascii_digit());
    // One of them alone is also in names, such as `Rule#name`.
    let marks = core.matches(['#', '$']).count();
    let has_mark = marks > 1 || (has_digit && marks > 0);
    core.contains(SYMBOLS) || has_mark || (has_digit && (emphatic || !is_name(core)))
}

fn is_email(text: &str) -> bool {
    let host = text.split_once('@').map(|(_, host)| host);
    host.and_then(|host| host.rsplit_once('.'))
        .is_some_and(|(_, tld)| tld.len() >= 2 && tld.chars().all(char::is_alphabetic))
}

/// Matches names such as `AuthService2`, `user.token1`, `base64-encoded` and `k8s-managed`.
fn is_name(text: &str) -> bool {
    text.split(is_separator).all(is_word_with_number)
}

fn is_word_with_number(part: &str) -> bool {
    let digits = part.bytes().filter(u8::is_ascii_digit).count();
    let stem = part.trim_matches(|c: char| c.is_ascii_digit());
    let is_word = stem.chars().all(char::is_alphabetic);
    let is_algorithm = ALGORITHMS.iter().any(|a| a.eq_ignore_ascii_case(stem));
    let is_abbreviation = digits == 1 && part.len() <= 4;
    stem.is_empty() || is_algorithm || is_abbreviation || (is_word && digits <= 2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assignment::name_ends;

    fn value(text: &str) -> Option<&str> {
        let end = name_ends(text).next()?;
        find_value(text, end).map(|span| &text[span])
    }

    #[test]
    fn strips_sentence_punctuation_only() {
        assert_eq!(value("the password is Xk29!fQz."), Some("Xk29!fQz"));
        assert_eq!(value("the password is Summer26!"), Some("Summer26!"));
        assert_eq!(value("the password is Summer26!."), Some("Summer26!"));
        assert_eq!(value("the password is 'Xk29!fQz', ok"), Some("Xk29!fQz"));
    }

    #[test]
    fn stays_within_the_sentence_and_line() {
        assert_eq!(value("reset the password. Host is Xk29!fQz"), None);
        assert_eq!(value("a new password now. Host is Xk29!fQz"), None);
        assert_eq!(value("the password\nhost is Xk29!fQz"), None);
    }
}
