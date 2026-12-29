use std::ops::Range;

use crate::finding::{Candidate, Kind};
use crate::heuristics::{digits, is_isolated};
use crate::pattern::Pattern;

/// The length of the numbers in such a table.
const MIN_LONG: usize = 12;
const MAX_LONG: usize = 20;

static PLAIN: Pattern = Pattern::new(r"[0-9]{14,16}");
static BY_FOUR: Pattern = Pattern::new(r"[0-9]{4}(?:[ -][0-9]{4}){3}");
static AMEX_STYLE: Pattern = Pattern::new(r"[0-9]{4}[ -][0-9]{6}[ -][0-9]{4,5}");

pub(crate) fn detect(text: &str, out: &mut Vec<Candidate>) {
    for pattern in [&PLAIN, &BY_FOUR, &AMEX_STYLE] {
        for found in pattern.matches(text) {
            let number = digits(found.as_str());
            if is_isolated(text, &found.range())
                && is_card(&number)
                && !is_in_a_table(text, &found.range())
            {
                out.push(Candidate::new(Kind::PaymentCard, found.range()));
            }
        }
    }
}

fn is_card(number: &[u32]) -> bool {
    has_issuer(number) && passes_luhn(number)
}

/// Among other long numbers that are no cards, as in the code of a cipher, it is one by chance.
fn is_in_a_table(text: &str, span: &Range<usize>) -> bool {
    let is_between = |c: char| c.is_whitespace() || matches!(c, ',' | '[' | ']' | '(' | ')');
    let is_digit = |c: char| c.is_ascii_digit();
    let before = text[..span.start].trim_end_matches(is_between);
    let after = text[span.end..].trim_start_matches(is_between);
    let previous = &before[before.trim_end_matches(is_digit).len()..];
    let next = &after[..after.len() - after.trim_start_matches(is_digit).len()];
    [previous, next]
        .iter()
        .any(|other| (MIN_LONG..=MAX_LONG).contains(&other.len()) && !is_card(&digits(other)))
}

fn has_issuer(number: &[u32]) -> bool {
    let prefix = number.iter().take(4).fold(0u32, |acc, d| acc * 10 + d);
    match number.len() {
        14 => matches!(prefix, 3000..=3059 | 3600..=3699 | 3800..=3899),
        15 => matches!(prefix, 3400..=3499 | 3700..=3799),
        16 => is_sixteen_digit_issuer(prefix),
        _ => false,
    }
}

fn is_sixteen_digit_issuer(prefix: u32) -> bool {
    let visa = (4000..=4999).contains(&prefix);
    let mastercard = matches!(prefix, 5100..=5599 | 2221..=2720);
    let discover = matches!(prefix, 6011 | 6440..=6599);
    let jcb = (3528..=3589).contains(&prefix);
    visa || mastercard || discover || jcb
}

fn passes_luhn(number: &[u32]) -> bool {
    let mut sum = 0u32;
    for (index, digit) in number.iter().rev().enumerate() {
        let doubled = digit * 2;
        sum += match index % 2 {
            0 => *digit,
            _ if doubled > 9 => doubled - 9,
            _ => doubled,
        };
    }
    sum.is_multiple_of(10)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_compile() {
        assert!(PLAIN.get().is_some());
        assert!(BY_FOUR.get().is_some());
        assert!(AMEX_STYLE.get().is_some());
    }
}
