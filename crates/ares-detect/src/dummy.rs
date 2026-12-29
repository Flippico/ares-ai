//! Tells made-up values from real ones by the value itself, never by the file it is in.

use std::collections::HashSet;
use std::sync::LazyLock;

use crate::finding::Kind;

static LIBRARY: LazyLock<Library> =
    LazyLock::new(|| Library::read(include_str!("../dummy-values.txt")));

const MIN_ROW: usize = 3;
/// No random value has a part of a row this long.
const MIN_LONG_ROW: usize = 10;
/// A number this long is made up by itself when its digits are in a row.
const MIN_LONG_NUMBER: usize = 8;
const MAX_WORD: usize = 14;
/// The country and the check digits of an IBAN.
const IBAN_START: usize = 4;
const UP: &str = "012345678901234567890";
const DOWN: &str = "98765432109876543210";

#[derive(Default)]
struct Library {
    values: HashSet<String>,
    words: Vec<Vec<char>>,
    other_words: Vec<Vec<char>>,
    rows: Vec<String>,
    jwt: Vec<String>,
}

impl Library {
    fn read(text: &str) -> Self {
        let mut library = Self::default();
        let mut section = "";
        let lines = text.lines().map(str::trim);
        for line in lines.filter(|line| !line.is_empty() && !line.starts_with('#')) {
            match section {
                _ if line.starts_with('[') => section = line,
                "[values]" => {
                    library.values.insert(compact(line));
                }
                "[words]" => library.words.push(line.chars().collect()),
                "[other words]" => library.other_words.push(line.chars().collect()),
                "[rows]" => library.rows.push(line.to_owned()),
                "[jwt]" => library.jwt.push(line.to_owned()),
                _ => {}
            }
        }
        library
    }
}

pub(crate) fn is_dummy(kind: Kind, value: &str) -> bool {
    if LIBRARY.values.contains(&compact(value)) {
        return true;
    }
    match kind {
        Kind::PrivateKey => false,
        Kind::Jwt => {
            let content = value.split('.').nth(1).unwrap_or_default();
            LIBRARY.jwt.iter().any(|start| content.starts_with(start))
        }
        Kind::PaymentCard | Kind::Pesel | Kind::Nip => is_counted(&compact(value)),
        Kind::Iban => compact(value).get(IBAN_START..).is_some_and(is_counted),
        _ => is_made_of_words(value) || is_mostly_rows(value) || is_text_id(value),
    }
}

fn compact(value: &str) -> String {
    let kept = value.chars().filter(|c| !matches!(c, ' ' | '-'));
    kept.collect()
}

/// Such as `11111111116` or `1234567812345670`. The last digit is often there for the checksum.
fn is_counted(number: &str) -> bool {
    let Some((last, _)) = number.char_indices().next_back() else {
        return false;
    };
    let mut rest = &number[..last];
    while !rest.is_empty() {
        let len = (MIN_ROW + 1..=rest.len())
            .rev()
            .find(|len| rest.get(..*len).is_some_and(is_in_a_row));
        let Some(len) = len else { return false };
        rest = &rest[len..];
    }
    true
}

fn is_in_a_row(digits: &str) -> bool {
    let same = digits.chars().next();
    UP.contains(digits) || DOWN.contains(digits) || digits.chars().all(|c| Some(c) == same)
}

/// Whether a value can be cut into known parts without any rest, one of them a dummy word.
fn is_made_of_words(value: &str) -> bool {
    let text: Vec<char> = value.chars().flat_map(char::to_lowercase).collect();
    let symbols = text.iter().filter(|c| !c.is_alphanumeric()).count();
    if symbols * 2 > text.len() {
        return false;
    }
    // For each place, whether known parts lead there, without and with a dummy word.
    let mut reached = vec![[false; 2]; text.len() + 1];
    reached[0][0] = true;
    for at in 0..text.len() {
        let [plain, dummy] = reached[at];
        if plain || dummy {
            for (len, is_dummy) in parts(&text[at..]) {
                let place = &mut reached[at + len];
                place[0] |= plain && !is_dummy;
                place[1] |= dummy || is_dummy;
            }
        }
    }
    reached[text.len()][1]
}

/// Such as `local-mail-token-0123456789abcd` or `s3cret-plain`: words and rows with signs between.
fn is_text_id(value: &str) -> bool {
    let is_known = |part: &str| {
        let text: Vec<char> = part.chars().flat_map(char::to_lowercase).collect();
        let is_row = text.len() >= MIN_LONG_NUMBER && row_len(&text) == text.len();
        is_row || is_made_of_words(part)
    };
    let mut parts = value.split(['-', '_', '.']).filter(|part| !part.is_empty());
    let mut known = 0;
    let all = parts.by_ref().all(|part| {
        let has_digit = part.contains(|c: char| !c.is_ascii_alphabetic());
        known += usize::from(is_known(part));
        !has_digit || is_known(part) || LIBRARY.other_words.contains(&part.chars().collect())
    });
    // Letters alone can be random, so they have to look like words.
    all && known > 0 && value.contains(['-', '_', '.']) && value.split(['-', '_', '.']).all(is_word)
}

/// Lower case or upper case as a whole, and not longer than a word.
fn is_word(part: &str) -> bool {
    let is_mixed = part.contains(char::is_lowercase) && part.contains(char::is_uppercase);
    let letters = part.bytes().all(|b| b.is_ascii_alphabetic());
    !letters || (!is_mixed && part.len() <= MAX_WORD)
}

/// Digits alone don't count here: a real password can end with `1234567890`.
fn is_mostly_rows(value: &str) -> bool {
    let text: Vec<char> = value.chars().flat_map(char::to_lowercase).collect();
    let mut covered = 0;
    let mut at = 0;
    while at < text.len() {
        let len = row_len(&text[at..]);
        let is_long = len >= MIN_LONG_ROW && text[at..at + len].iter().any(|c| c.is_alphabetic());
        covered += if is_long { len } else { 0 };
        at += if is_long { len } else { 1 };
    }
    covered > 0 && covered * 2 >= text.len()
}

/// How far a text follows one of the rows.
fn row_len(text: &[char]) -> usize {
    let mut row = String::new();
    let follows = text.iter().take_while(|c| {
        row.push(**c);
        LIBRARY.rows.iter().any(|known| known.contains(&row))
    });
    follows.count()
}

/// The known parts that a text starts with: their length, and whether they are dummy words.
fn parts(text: &[char]) -> Vec<(usize, bool)> {
    let mut parts = Vec::new();
    let starts = |word: &&Vec<char>| {
        text.len() >= word.len() && word.iter().zip(text).all(|(w, c)| is_like(*c, *w))
    };
    parts.extend(LIBRARY.words.iter().filter(starts).map(|w| (w.len(), true)));
    let others = LIBRARY.other_words.iter().filter(starts);
    parts.extend(others.map(|word| (word.len(), false)));
    if !text[0].is_alphanumeric() {
        parts.push((1, false));
    }

    // A number counts only as a whole, or any number could be cut into small ones.
    let digits: String = text.iter().take_while(|c| c.is_ascii_digit()).collect();
    if !digits.is_empty() && is_in_a_row(&digits) {
        parts.push((digits.len(), digits.len() >= MIN_LONG_NUMBER));
    }

    let same = text.iter().take_while(|c| **c == text[0]).count();
    if same >= MIN_ROW {
        parts.push((same, false));
    }
    // Digits alone are a number.
    let rows =
        (MIN_ROW..=row_len(text)).filter(|len| text[..*len].iter().any(|c| c.is_alphabetic()));
    parts.extend(rows.map(|len| (len, true)));
    parts
}

fn is_like(c: char, letter: char) -> bool {
    c == letter
        || matches!(
            (c, letter),
            ('0', 'o')
                | ('1' | '!', 'i')
                | ('1', 'l')
                | ('3', 'e')
                | ('4' | '@', 'a')
                | ('5' | '$', 's')
                | ('7', 't')
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_library_is_complete() {
        assert!(LIBRARY.values.len() > 25);
        assert!(LIBRARY.words.len() > 30 && LIBRARY.other_words.len() > 60);
        assert!(!LIBRARY.rows.is_empty() && !LIBRARY.jwt.is_empty());
        let words = LIBRARY.words.iter().chain(&LIBRARY.other_words);
        for word in words {
            let is_lower = word.iter().all(|c| c.is_lowercase() || c.is_ascii_digit());
            assert!(is_lower, "{word:?} has to be lower case");
        }
    }

    #[test]
    fn known_words_and_numbers() {
        for value in [
            "Password123!",
            "P@ssw0rd!",
            "S3cr3t-123",
            "Test1234!",
            "testAdmin#1",
            "hunter2",
            "Abc123!@#",
            "Qwerty123!",
            "correct-Horse-battery-staple1",
            "my_test_api_key_123",
            "TajneHaslo123!",
            "a1b2c3d4e5f6",
            "0123456789abcdef",
            "acme_1234567890abcdef1234567890",
        ] {
            assert!(is_dummy(Kind::GenericSecret, value), "{value}");
        }
    }

    #[test]
    fn anything_else_in_a_value_makes_it_real() {
        for value in [
            "TestK9x!vQ2",
            "Summer2026!",
            "Admin123!",
            "Password2026!",
            "Test-Acme-77!",
            "Tr0ub4dor&3",
            "test9361",
            "!!!!!!pass1",
            "Acme1234567890",
            "v7Kq2Zp9Xw4Lm8Rt3Babcdef",
        ] {
            assert!(!is_dummy(Kind::GenericSecret, value), "{value}");
        }
    }

    #[test]
    fn numbers_that_only_count() {
        for (kind, value) in [
            (Kind::Nip, "111-111-11-11"),
            (Kind::PaymentCard, "1234 5678 1234 5670"),
            (Kind::Iban, "PL00 0000 0000 0000 0000 0000 0000"),
        ] {
            assert!(is_dummy(kind, value), "{value}");
        }
        assert!(!is_dummy(Kind::Pesel, "90021463827"));
        assert!(!is_dummy(Kind::PaymentCard, "4539 7391 8273 6459"));
    }
}
