use crate::finding::{Candidate, Kind};
use crate::heuristics::{digits, is_isolated};
use crate::pattern::Pattern;

static PLAIN: Pattern = Pattern::new(r"[0-9]{14,16}");
static BY_FOUR: Pattern = Pattern::new(r"[0-9]{4}(?:[ -][0-9]{4}){3}");
static AMEX_STYLE: Pattern = Pattern::new(r"[0-9]{4}[ -][0-9]{6}[ -][0-9]{4,5}");

pub(crate) fn detect(text: &str, out: &mut Vec<Candidate>) {
    for pattern in [&PLAIN, &BY_FOUR, &AMEX_STYLE] {
        for found in pattern.matches(text) {
            let number = digits(found.as_str());
            if is_isolated(text, &found.range()) && has_issuer(&number) && passes_luhn(&number) {
                out.push(Candidate::new(Kind::PaymentCard, found.range()));
            }
        }
    }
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
