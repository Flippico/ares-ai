use serde_json::Value;

use crate::finding::{Candidate, Kind};
use crate::heuristics::distinct;
use crate::pattern::Pattern;

static TOKEN: Pattern =
    Pattern::new(r"(?-u:\b)eyJ[A-Za-z0-9_-]{6,}\.[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{16,}");

pub(crate) fn detect(text: &str, out: &mut Vec<Candidate>) {
    for found in TOKEN.matches(text) {
        let mut parts = found.as_str().split('.');
        let header = parts.next().unwrap_or_default();
        let signature = parts.nth(1).unwrap_or_default();
        if names_an_algorithm(header) && !is_made_up(signature) {
            out.push(Candidate::new(Kind::Jwt, found.range()));
        }
    }
}

fn is_made_up(signature: &str) -> bool {
    distinct(signature) < 3 || signature.to_ascii_lowercase().contains("signature")
}

fn names_an_algorithm(segment: &str) -> bool {
    let header = decode(segment).and_then(|json| serde_json::from_slice::<Value>(&json).ok());
    header.is_some_and(|value| value["alg"].is_string())
}

fn decode(segment: &str) -> Option<Vec<u8>> {
    let mut decoded = Vec::with_capacity(segment.len());
    let mut buffer = 0u32;
    let mut bits = 0;
    for b in segment.bytes() {
        let value = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'-' => 62,
            b'_' => 63,
            _ => return None,
        };
        buffer = (buffer << 6) | u32::from(value);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            decoded.push((buffer >> bits) as u8);
            buffer &= (1 << bits) - 1;
        }
    }
    Some(decoded)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pattern_compiles() {
        assert!(TOKEN.get().is_some());
    }

    #[test]
    fn decodes_base64url() {
        assert_eq!(decode("eyJhIjoxfQ"), Some(br#"{"a":1}"#.to_vec()));
        assert_eq!(decode("-_8"), Some(vec![0xfb, 0xff]));
        assert_eq!(decode("a+b"), None);
    }
}
