use std::sync::LazyLock;

use regex::{Match, Regex};

use crate::shown::Shown;

/// The tags that coding tools put around messages and their own notes.
const NAMES: &str = "teammate-message|cross-session-message|agent-message|task-notification";

static TAG: LazyLock<Regex> = LazyLock::new(|| {
    let open = format!(r"<(?:system-reminder|{NAMES})(?:\s[^<>\n]*)?>");
    let close = format!(r"</(?:system-reminder|subagent|{NAMES})\s*>");
    compile(&format!(
        r"(?i){open}|<subagent\s+sessionID=[^<>\n]*>|{close}"
    ))
});

/// The start of a message from another agent.
static START: LazyLock<Regex> = LazyLock::new(|| {
    let from = r#"\s(?:[^<>\n]*?\s)?(?:teammate_id|from|sessionID)="(?P<from>[^"<>\n]*)""#;
    let rest = r"[^<>\n]*";
    compile(&format!(
        r"(?i)<(?:subagent|{NAMES})(?:{from}{rest}|\s{rest})?>"
    ))
});

fn compile(pattern: &str) -> Regex {
    Regex::new(pattern).expect("the pattern is valid")
}

/// How a coding tool marks a message from another agent. A user can paste the same, so it is only
/// a hint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub from: Option<String>,
}

/// The first frame in a prompt.
pub fn frame(text: &str) -> Option<Frame> {
    if !text.contains('<') {
        return None;
    }
    let shown = Shown::find(text);
    let mut starts = START.captures_iter(text);
    starts.find_map(|found| {
        let whole = found.get(0)?;
        let from = found.name("from").map(|from| from.as_str().to_owned());
        is_real(text, &shown, &whole).then_some(Frame { from })
    })
}

/// True when a message opens or closes a frame itself. A line can start with the name of a tag to
/// explain it, so an opening tag counts only when it stands alone or is closed later.
pub(crate) fn is_faked(text: &str, shown: &Shown) -> bool {
    let tags = TAG.find_iter(text);
    let tags: Vec<Match<'_>> = tags.filter(|tag| !shown.contains(tag.start())).collect();
    let last_close = tags.iter().rfind(|tag| is_close(tag)).map(Match::start);
    let mut real = tags.iter().filter(|tag| is_real(text, shown, tag));
    real.any(|tag| {
        let rest = text[tag.end()..].split('\n').next().unwrap_or_default();
        let is_closed = last_close.is_some_and(|close| close > tag.start());
        is_close(tag) || is_closed || rest.trim().is_empty()
    })
}

fn is_close(tag: &Match<'_>) -> bool {
    tag.as_str().starts_with("</")
}

/// Only at the start of a line, and not where the text shows it.
fn is_real(text: &str, shown: &Shown, tag: &Match<'_>) -> bool {
    let before = text[..tag.start()].trim_end_matches([' ', '\t']);
    (before.is_empty() || before.ends_with('\n')) && !shown.contains(tag.start())
}
