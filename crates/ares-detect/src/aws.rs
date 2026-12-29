use crate::finding::{Candidate, Kind};
use crate::heuristics::is_placeholder;
use crate::pattern::Pattern;

const SECRET_LEN: usize = 40;

static NAMED: Pattern = Pattern::new(r#"(?i:secret[_ -]?access[_ -]?key)["'\s:=>\\]{1,12}"#);
static PAIRED: Pattern = Pattern::new(r#"(?:AKIA|ASIA)[A-Z0-9]{16}[\s,;:"']{1,5}"#);

pub(crate) fn detect(text: &str, out: &mut Vec<Candidate>) {
    for lead in NAMED.matches(text).chain(PAIRED.matches(text)) {
        let start = lead.end();
        if is_secret_key(leading_run(&text[start..])) {
            let span = start..start + SECRET_LEN;
            out.push(Candidate::new(Kind::AwsSecretKey, span));
        }
    }
}

fn leading_run(text: &str) -> &str {
    let run = text.bytes().take(SECRET_LEN + 1);
    let len = run.take_while(|b| is_key_byte(*b)).count();
    &text[..len]
}

fn is_key_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'/' | b'+' | b'=')
}

fn is_secret_key(value: &str) -> bool {
    value.len() == SECRET_LEN
        && value.bytes().any(|b| b.is_ascii_uppercase())
        && value.bytes().any(|b| b.is_ascii_lowercase())
        && !is_placeholder(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_compile() {
        assert!(NAMED.get().is_some());
        assert!(PAIRED.get().is_some());
    }
}
