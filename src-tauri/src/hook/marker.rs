use ares_detect::Kind;
use serde_json::Value;

const NAME: &str = "ares:";

/// Number 0 means that the number could not be stored, so it does not identify the value.
pub fn format(kind: Kind, number: u32) -> String {
    format!("[{NAME}{}:{number}]", kind.slug())
}

pub fn is_in(value: &Value) -> bool {
    match value {
        Value::String(text) => is_in_text(text),
        Value::Array(items) => items.iter().any(is_in),
        Value::Object(fields) => {
            let mut fields = fields.iter();
            fields.any(|(key, item)| is_in_text(key) || is_in(item))
        }
        _ => false,
    }
}

/// Ignores the brackets, because a pattern for `sed` or `grep` escapes them.
fn is_in_text(text: &str) -> bool {
    all_in(text).next().is_some()
}

pub fn count(text: &str) -> usize {
    all_in(text).count()
}

fn all_in(text: &str) -> impl Iterator<Item = usize> {
    let names = text.match_indices(NAME);
    let names = names.map(|(at, name)| at + name.len());
    names.filter(|end| starts_with_kind_and_number(&text[*end..]))
}

fn starts_with_kind_and_number(text: &str) -> bool {
    let is_slug = |b: &u8| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-';
    let len = text.bytes().take_while(is_slug).count();
    let (slug, rest) = text.split_at(len);
    let number = rest.strip_prefix(':').unwrap_or_default();
    number.starts_with(|c: char| c.is_ascii_digit()) && Kind::from_slug(slug).is_some()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn recognises_its_own_masks() {
        let mask = format(Kind::GithubToken, 12);
        assert_eq!(mask, "[ares:github-token:12]");
        assert!(is_in(&json!({ "content": format!("a\nTOKEN={mask}\n") })));
        assert!(is_in(&json!({ "edits": [{ "new_string": mask }] })));
        assert!(is_in(&json!({ mask: 1 })));
        assert!(is_in(&json!(r"sed 's/\[ares:github-token:12\]/x/'")));
    }

    #[test]
    fn ignores_similar_text() {
        for text in [
            "ares:latest:1",
            "[ares:type:number]",
            "ares:github-token",
            "ares:github-token:",
            "ares:",
            "ares:żółć:1",
        ] {
            assert!(!is_in(&json!(text)), "{text}");
        }
        assert!(!is_in(&json!([1, null, true])));
    }
}
