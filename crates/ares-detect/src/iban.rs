use crate::finding::{Candidate, Kind};
use crate::pattern::Pattern;

static START: Pattern = Pattern::new(r"(?-u:\b)[A-Z]{2}[0-9]{2} ?[A-Z0-9]{4}");

pub(crate) fn detect(text: &str, out: &mut Vec<Candidate>) {
    for found in START.matches(text) {
        let rest = &text[found.start()..];
        if let Some(len) = iban_len(rest) {
            let span = found.start()..found.start() + len;
            out.push(Candidate::new(Kind::Iban, span));
        }
    }
}

fn iban_len(text: &str) -> Option<usize> {
    let expected = country_len(&text[..2])?;
    let mut compact = String::with_capacity(expected);
    let mut end = 0;
    let mut spaced = false;
    for (at, b) in text.bytes().enumerate() {
        if compact.len() == expected {
            break;
        }
        match b {
            b' ' if !spaced => spaced = true,
            b'A'..=b'Z' | b'0'..=b'9' => {
                compact.push(char::from(b));
                spaced = false;
                end = at + 1;
            }
            _ => return None,
        }
    }
    let next = text[end..].chars().next();
    let complete = compact.len() == expected && !next.is_some_and(char::is_alphanumeric);
    (complete && remainder(&compact) == 1).then_some(end)
}

fn remainder(compact: &str) -> u32 {
    let (head, tail) = compact.split_at(4);
    let rotated = tail.chars().chain(head.chars());
    let values = rotated.filter_map(|c| c.to_digit(36));
    values.fold(0, |acc, value| {
        let shift = if value > 9 { 100 } else { 10 };
        (acc * shift + value) % 97
    })
}

fn country_len(country: &str) -> Option<usize> {
    let len = match country {
        "NO" => 15,
        "BE" => 16,
        "DK" | "FI" | "NL" => 18,
        "SI" => 19,
        "AT" | "EE" | "LT" | "LU" => 20,
        "CH" | "HR" | "LI" | "LV" => 21,
        "BG" | "DE" | "GB" | "GE" | "IE" | "ME" | "RS" => 22,
        "AE" | "IL" => 23,
        "AD" | "CZ" | "ES" | "MD" | "RO" | "SA" | "SE" | "SK" => 24,
        "PT" => 25,
        "IS" | "TR" => 26,
        "FR" | "GR" | "IT" | "MC" | "SM" => 27,
        "AL" | "CY" | "HU" | "PL" => 28,
        "UA" => 29,
        "MT" => 31,
        _ => return None,
    };
    Some(len)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pattern_compiles() {
        assert!(START.get().is_some());
    }
}
