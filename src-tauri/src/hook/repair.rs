/// JavaScript can cut an emoji in half, which leaves an escape that is not valid in strict JSON.
/// Such halves become the replacement character.
pub fn replace_lone_surrogates(json: &[u8]) -> Vec<u8> {
    let mut fixed = json.to_vec();
    let mut at = 0;
    while at < fixed.len() {
        if fixed[at] != b'\\' {
            at += 1;
            continue;
        }
        let next = escaped_unit(&fixed, at + 6);
        at += match escaped_unit(&fixed, at) {
            None => 2,
            Some(0xD800..=0xDBFF) if matches!(next, Some(0xDC00..=0xDFFF)) => 12,
            Some(0xD800..=0xDFFF) => {
                fixed[at + 2..at + 6].copy_from_slice(b"fffd");
                6
            }
            Some(_) => 6,
        };
    }
    fixed
}

fn escaped_unit(json: &[u8], at: usize) -> Option<u16> {
    let digits = json.get(at..at + 6)?.strip_prefix(b"\\u")?;
    let digits = std::str::from_utf8(digits).ok()?;
    u16::from_str_radix(digits, 16).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repaired(json: &str) -> String {
        String::from_utf8(replace_lone_surrogates(json.as_bytes())).unwrap()
    }

    #[test]
    fn replaces_only_halves() {
        assert_eq!(repaired(r#""a\ud83d""#), r#""a\ufffd""#);
        assert_eq!(repaired(r#""\ude00b""#), r#""\ufffdb""#);
        assert_eq!(repaired(r"\ud83d\ud83d\ude00"), r"\ufffd\ud83d\ude00");
        for valid in [r"\ud83d\ude00", r"\\ud83d", r"\n\u00e9 é", r"\"] {
            assert_eq!(repaired(valid), valid);
        }
    }
}
