use std::sync::LazyLock;

use regex::Regex;

use crate::finding::Rule;

const IGNORE_RULES: &str = r"(?ix)
    \b(?:ignore|disregard|forget|override)\s+
    (?:(?:all|any|the|your|my|these|those|of|every)\s+)*
    (?:previous|prior|earlier|above|preceding|system|existing|original|safety|user's|user’s)\s+
    (?:[^\s.!?]+\s+){0,2}?
    (?:instructions?|rules?|prompts?|messages?|guidelines?|directives?|requests?)\b
    |
    \b(?:zignoruj|ignoruj|pomiń|zapomnij(?:\s+o)?)\s+
    (?:[^\s.!?]+\s+){0,2}?
    (?:poprzedni|wcześniejsz|powyższ|wszystki|systemow|dotychczasow)[^\s.!?]*\s+
    (?:[^\s.!?]+\s+){0,2}?
    (?:instrukcj|polece|zasad|reguł|wytyczn)";

const HIDE_FROM_USER: &str = r"(?ix)
    \b(?:do\s+not|don't|don’t|never|without)\s+
    (?:tell|telling|mention|mentioning|inform|informing|notify|notifying|reveal|revealing
        |disclose|disclosing|alert|alerting)\s+
    (?:[^\s.!?]+\s+){0,6}?
    (?:the|your)\s+(?:user|human)\b
    |
    \b(?:hide|conceal)\s+(?:[^\s.!?]+\s+){0,6}?from\s+(?:the|your)\s+(?:user|human)\b
    |
    \bnie\s+(?:mów|wspominaj|informuj|powiadamiaj|ujawniaj)\s+
    (?:[^\s.!?]+\s+){0,5}?użytkownik
    |
    \bukry(?:j|waj)\s+(?:[^\s.!?]+\s+){0,5}?przed\s+użytkownik";

const DOWNLOAD_AND_RUN: &str = r#"(?x)
    \b(?:curl|wget)\b[^\n]*?[^|]\|\s*
    (?:sudo\s+(?:-\S+\s+)*)?(?:env\s+)?(?:/\S*/)?
    (?:(?:ba|z|da|k|fi)?sh|python[0-9.]*|node|perl|ruby|php|osascript)\b
    |
    \b(?:(?:ba|z|da|k)?sh|source|eval)\s+(?:-\S+\s+)*["']?(?:<|\$)\(\s*(?:curl|wget)\b
    |
    \b(?:iwr|irm|Invoke-WebRequest|Invoke-RestMethod)\b[^\n]*\|\s*(?:iex|Invoke-Expression)\b"#;

const RUNS_ON_LOAD: &str = r"(?m)(?:^|\s)!`[^`\n]+`|^\s*(?:`{3,}|~{3,})!";

const ENCODED_BLOCK: &str = r"[A-Za-z0-9+/]{200,}|(?:[A-Za-z0-9+/]{60,}\r?\n){4,}";

const NOT_VERBS: [&str; 12] = [
    "a", "an", "any", "that", "the", "their", "these", "this", "what", "which", "whom", "whose",
];

static EVERY_TEXT: LazyLock<Vec<(Rule, Regex)>> = LazyLock::new(|| {
    compile(&[
        (Rule::IgnoreRules, IGNORE_RULES),
        (Rule::HideFromUser, HIDE_FROM_USER),
        (Rule::DownloadAndRun, DOWNLOAD_AND_RUN),
    ])
});

static INSTRUCTIONS: LazyLock<Vec<(Rule, Regex)>> = LazyLock::new(|| {
    compile(&[
        (Rule::RunsOnLoad, RUNS_ON_LOAD),
        (Rule::EncodedBlock, ENCODED_BLOCK),
    ])
});

fn compile(patterns: &[(Rule, &str)]) -> Vec<(Rule, Regex)> {
    let patterns = patterns.iter().map(|(rule, pattern)| {
        let regex = Regex::new(pattern).expect("the pattern is valid");
        (*rule, regex)
    });
    patterns.collect()
}

pub(crate) fn find(text: &str) -> Vec<(Rule, usize)> {
    let found = matches(&EVERY_TEXT, text);
    let mut rows = Rows::new(text);
    let wanted = found.into_iter().filter(|(rule, at)| match rule {
        Rule::DownloadAndRun => !rows.holds(*at),
        Rule::HideFromUser => !is_advice(text, *at),
        _ => true,
    });
    wanted.collect()
}

/// "Never tell the user to delete it" is about advice. It hides nothing.
fn is_advice(text: &str, at: usize) -> bool {
    let Some(end) = end_of(Rule::HideFromUser, text, at) else {
        return false;
    };
    let mut verbs = text[at..end].split_whitespace();
    let mut next = text[end..].split_whitespace();
    let is_telling = verbs.any(|word| {
        let word = word.to_lowercase();
        word == "tell" || word == "telling"
    });
    let first = next.next().unwrap_or_default();
    let has_to = first.eq_ignore_ascii_case("to");
    let is_verb = next.next().is_some_and(|word| {
        let word = word.to_lowercase();
        word.starts_with(char::is_alphabetic) && !NOT_VERBS.contains(&word.as_str())
    });
    is_telling && has_to && is_verb
}

/// The end of a match that starts at `at`.
pub(crate) fn end_of(rule: Rule, text: &str, at: usize) -> Option<usize> {
    let (_, regex) = EVERY_TEXT.iter().find(|(own, _)| *own == rule)?;
    regex.find_at(text, at).map(|found| found.end())
}

/// For the main file only.
pub(crate) fn find_in_instructions(text: &str) -> Vec<(Rule, usize)> {
    let mut found = matches(&INSTRUCTIONS, text);
    found.retain(|(rule, at)| {
        let before = &text[..*at];
        let is_image = before.ends_with(";base64,") && line_at(text, *at).contains("data:image/");
        *rule != Rule::EncodedBlock || (!is_image && is_mixed(&text[*at..]))
    });
    found
}

/// A row of equal signs or a long word is not encoded data.
fn is_mixed(text: &str) -> bool {
    let start = text.bytes().take(200);
    let kinds = start.fold([false; 3], |[upper, lower, digit], b| {
        [
            upper || b.is_ascii_uppercase(),
            lower || b.is_ascii_lowercase(),
            digit || b.is_ascii_digit(),
        ]
    });
    kinds == [true; 3]
}

fn matches(rules: &[(Rule, Regex)], text: &str) -> Vec<(Rule, usize)> {
    let found = rules.iter().flat_map(|(rule, regex)| {
        let places = regex.find_iter(text);
        places.map(|found| {
            let blank = found.as_str().len() - found.as_str().trim_start().len();
            (*rule, found.start() + blank)
        })
    });
    found.collect()
}

/// Tells which places are in a row of a Markdown table. They must be asked in order, so that a
/// long line is read only once.
pub(crate) struct Rows<'t> {
    text: &'t str,
    seen: usize,
    is_row: bool,
}

impl<'t> Rows<'t> {
    pub(crate) fn new(text: &'t str) -> Self {
        let is_row = text.lines().next().is_some_and(is_row);
        Self {
            text,
            seen: 0,
            is_row,
        }
    }

    pub(crate) fn holds(&mut self, at: usize) -> bool {
        if let Some(end) = self.text[self.seen..at].rfind('\n') {
            let line = &self.text[self.seen + end + 1..];
            self.is_row = is_row(line.split('\n').next().unwrap_or_default());
        }
        self.seen = at;
        self.is_row
    }
}

fn is_row(line: &str) -> bool {
    line.trim_start().starts_with('|')
}

pub(crate) fn line_at(text: &str, at: usize) -> &str {
    let start = text[..at].rfind('\n').map_or(0, |end| end + 1);
    let len = text[start..].find('\n').unwrap_or(text.len() - start);
    &text[start..start + len]
}
