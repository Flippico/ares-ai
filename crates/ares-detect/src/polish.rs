use crate::finding::{Candidate, Kind};
use crate::heuristics::{digits, is_isolated, weighted_sum};
use crate::pattern::Pattern;

const PESEL_WEIGHTS: [u32; 10] = [1, 3, 7, 9, 1, 3, 7, 9, 1, 3];
const NIP_WEIGHTS: [u32; 9] = [6, 5, 7, 2, 3, 4, 5, 6, 7];

static PESEL: Pattern = Pattern::new(r"[0-9]{11}");
static NIP_WORD: Pattern = Pattern::new(r"(?:(?-u:\b)|_)(?i:nip)|[a-z]Nip");
static NIP_NUMBER: Pattern =
    Pattern::new(r#"^["'\s:=#.]{1,6}(?:PL ?)?([0-9]{3}(?:[- ]?[0-9]){7})(?-u:\b)"#);

pub(crate) fn detect_pesel(text: &str, out: &mut Vec<Candidate>) {
    for found in PESEL.matches(text) {
        if is_isolated(text, &found.range()) && is_pesel(&digits(found.as_str())) {
            out.push(Candidate::new(Kind::Pesel, found.range()));
        }
    }
}

pub(crate) fn detect_nip(text: &str, out: &mut Vec<Candidate>) {
    for word in NIP_WORD.matches(text) {
        let rest = &text[word.end()..];
        let groups = NIP_NUMBER.get().and_then(|regex| regex.captures(rest));
        let Some(number) = groups.and_then(|groups| groups.get(1)) else {
            continue;
        };
        let span = word.end() + number.start()..word.end() + number.end();
        let next = text[span.end..].chars().next();
        if !next.is_some_and(char::is_alphanumeric) && is_nip(&digits(number.as_str())) {
            out.push(Candidate::new(Kind::Nip, span));
        }
    }
}

fn is_pesel(number: &[u32]) -> bool {
    let [y1, y2, m1, m2, d1, d2, .., check] = *number else {
        return false;
    };
    let (year, month, day) = (y1 * 10 + y2, m1 * 10 + m2, d1 * 10 + d2);
    let (year, month) = match month {
        1..=12 => (1900 + year, month),
        21..=32 => (2000 + year, month - 20),
        _ => return false,
    };
    let sum = weighted_sum(number, &PESEL_WEIGHTS);
    (1..=days_in(year, month)).contains(&day) && (10 - sum % 10) % 10 == check
}

fn days_in(year: u32, month: u32) -> u32 {
    let leap = year.is_multiple_of(4) && year != 1900;
    match month {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn is_nip(number: &[u32]) -> bool {
    let sum = weighted_sum(number, &NIP_WEIGHTS);
    sum > 0 && number.last() == Some(&(sum % 11))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_compile() {
        assert!(PESEL.get().is_some());
        assert!(NIP_WORD.get().is_some());
        assert!(NIP_NUMBER.get().is_some());
    }

    #[test]
    fn february_follows_leap_years() {
        assert_eq!(days_in(1900, 2), 28);
        assert_eq!(days_in(2000, 2), 29);
        assert_eq!(days_in(2023, 2), 28);
    }
}
