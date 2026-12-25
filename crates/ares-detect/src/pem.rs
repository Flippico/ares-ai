use crate::finding::{Candidate, Kind};
use crate::heuristics::distinct;
use crate::pattern::Pattern;

const DASHES: &str = "-----";
const FOOTER: &str = "-----END ";
const MAX_FOOTER_NAME: usize = 64;
const MIN_KEY_RUN: usize = 24;

static PEM_HEADER: Pattern =
    Pattern::new(r"-----BEGIN (?:[A-Z0-9]+ ){0,3}PRIVATE KEY(?: BLOCK)?-----");

pub(crate) fn detect(text: &str, out: &mut Vec<Candidate>) {
    for header in PEM_HEADER.matches(text) {
        let body = &text[header.end()..];
        let (key_len, block_len) = measure(body);
        if has_key_material(&body[..key_len]) {
            let span = header.start()..header.end() + block_len;
            out.push(Candidate::new(Kind::PrivateKey, span));
        }
    }
}

fn measure(body: &str) -> (usize, usize) {
    if let Some(at) = body.find(DASHES)
        && let Some(name) = body[at..].strip_prefix(FOOTER)
    {
        let closing = name.find(DASHES).filter(|len| *len <= MAX_FOOTER_NAME);
        let name_len = closing.map_or(0, |len| len + DASHES.len());
        return (at, at + FOOTER.len() + name_len);
    }
    let len = body.bytes().take_while(|b| is_truncated_body(*b)).count();
    (len, len)
}

fn is_truncated_body(b: u8) -> bool {
    is_base64(char::from(b)) || matches!(b, b'\r' | b'\n' | b'\\')
}

fn is_base64(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '+' | '/' | '=')
}

fn has_key_material(body: &str) -> bool {
    body.split(|c: char| !is_base64(c))
        .any(|run| run.len() >= MIN_KEY_RUN && distinct(run) >= 8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pattern_compiles() {
        assert!(PEM_HEADER.get().is_some());
    }
}
