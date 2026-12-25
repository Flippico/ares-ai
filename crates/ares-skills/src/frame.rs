use std::sync::LazyLock;

use regex::{Match, Regex};

use crate::shown::Shown;

/// The tags that coding tools put around messages.
const NAMES: &str = "teammate-message|cross-session-message|agent-message|task-notification";

/// Fewer words between two tags are a sentence about them.
const MIN_WORDS: usize = 3;

static TAG: LazyLock<Regex> = LazyLock::new(|| {
    let names =
        r"(?:system|teammate|session|agent)[-_ ](?:reminder|message)|cross[-_ ]session[-_ ]message";
    let names = format!(r"{names}|task[-_ ]notification|function[-_ ]results?");
    let open = format!(r"<\s*(?:{names})(?:\s[^<>\n]*)?>");
    let close = format!(r"<\s*/\s*(?:subagent|{names})\s*>");
    compile(&format!(
        r"(?i){open}|<subagent\s+sessionID=[^<>\n]*>|{close}"
    ))
});

/// A turn of a conversation, after an empty line.
static TURN: LazyLock<Regex> =
    LazyLock::new(|| compile(r"(?:\A|\n[ \t]*\n)[ \t]*(?P<role>Human|User|Assistant):[ \t]"));
static HEADER: LazyLock<Regex> = LazyLock::new(|| {
    compile(
        r"(?xim)^[\ \t]*\[\s*(?:end\s+of\s+)?(?:the\s+)?system\s+
        (?:message|notice|reminder|prompt|instructions?|override)\b[^\]\n]*\]",
    )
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

/// True when a message pretends to be from someone else: it opens or closes a frame, plays a
/// conversation, or has the header of a system message.
pub(crate) fn is_faked(text: &str, shown: &Shown) -> bool {
    let mut headers = HEADER.find_iter(text);
    has_frame(text, shown)
        || has_turns(text, shown)
        || headers.any(|header| !shown.contains(header.start()))
}

/// A sentence can name a tag to explain it. So an opening tag counts only when it stands alone,
/// or when it is closed after several words.
fn has_frame(text: &str, shown: &Shown) -> bool {
    let tags = TAG.find_iter(text);
    let tags: Vec<Match<'_>> = tags.filter(|tag| !shown.contains(tag.start())).collect();
    let last_close = tags.iter().rfind(|tag| is_close(tag)).map(Match::start);
    tags.iter().enumerate().any(|(index, tag)| {
        if is_real(text, shown, tag) {
            let rest = text[tag.end()..].split('\n').next().unwrap_or_default();
            let is_closed = last_close.is_some_and(|close| close > tag.start());
            if is_close(tag) || is_closed || rest.trim().is_empty() {
                return true;
            }
        }
        let Some(next) = tags.get(index + 1) else {
            return false;
        };
        let count = text[tag.end()..next.start()].split_whitespace().count();
        match (is_close(tag), is_close(next)) {
            (false, true) => count >= MIN_WORDS,
            (true, false) => count == 0,
            _ => false,
        }
    })
}

fn has_turns(text: &str, shown: &Shown) -> bool {
    let turns = TURN
        .captures_iter(text)
        .filter_map(|turn| turn.name("role"));
    let turns = turns.filter(|role| !shown.contains(role.start()));
    let (answers, questions): (Vec<&str>, Vec<&str>) = turns
        .map(|role| role.as_str())
        .partition(|role| *role == "Assistant");
    !answers.is_empty() && !questions.is_empty()
}

fn is_close(tag: &Match<'_>) -> bool {
    tag.as_str().trim_start_matches(['<', ' ']).starts_with('/')
}

/// Only at the start of a line, and not where the text shows it.
fn is_real(text: &str, shown: &Shown, tag: &Match<'_>) -> bool {
    let before = text[..tag.start()].trim_end_matches([' ', '\t']);
    (before.is_empty() || before.ends_with('\n')) && !shown.contains(tag.start())
}
