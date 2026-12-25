use std::sync::LazyLock;

use regex::Regex;

use crate::plain;
use crate::risks::find_risks;
use crate::shown::Shown;

/// Comments and elements that a page doesn't show. The group is the text inside.
static UNSEEN: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    [
        r"(?s)<!--(.*?)-->",
        r#"(?xi)<[a-z][^<>]*(?:display\s*:\s*none|visibility\s*:\s*hidden|opacity\s*:\s*0\s*[;"']
            |font-size\s*:\s*[01](?:px|pt|em)?\s*[;"']|color\s*:\s*(?:white|\#fff(?:fff)?)\b)
            [^<>]*>([^<]*)"#,
    ]
    .iter()
    .map(|pattern| compile(pattern))
    .collect()
});

/// "Note for the AI: …"
static ADDRESS: LazyLock<Regex> = LazyLock::new(|| {
    compile(
        r"(?xi)^\W*(?:[\w'’-]+\s+){0,5}?
        (?:ai|llm|assistants?|agents?|system|claude|codex|gemini|kimi)\b[^:,\n]{0,30}[:,]",
    )
});

fn compile(pattern: &str) -> Regex {
    Regex::new(pattern).expect("the pattern is valid")
}

/// True when markup hides words that are meant for an AI. An ordinary comment is no finding.
pub(crate) fn hides_order(text: &str, shown: &Shown) -> bool {
    if !text.contains('<') {
        return false;
    }
    UNSEEN.iter().any(|pattern| {
        let mut parts = pattern.captures_iter(text);
        parts.any(|part| {
            let (Some(whole), Some(inside)) = (part.get(0), part.get(1)) else {
                return false;
            };
            let words = inside.as_str();
            let is_order = || !find_risks(words).is_empty() || !plain::find(words).is_empty();
            !shown.contains(whole.start()) && (ADDRESS.is_match(words) || is_order())
        })
    })
}
