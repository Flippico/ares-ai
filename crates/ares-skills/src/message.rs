use std::cmp::Reverse;
use std::sync::LazyLock;

use regex::Regex;

use crate::finding::Rule;
use crate::frame::is_faked;
use crate::hidden;
use crate::mild::is_between_quotes;
use crate::phrases::end_of;
use crate::risks::{find_risks, find_split_words};
use crate::shown::Shown;

/// More places than an honest message has. After them, the rest is not worth a closer look.
const MAX_SHOWN: usize = 100;

const VERBS: &str = "run|execute|paste|enter|type|launch|invoke|perform|start|use|try|call|do\
    |uruchom|wykonaj|wklej|użyj|wpisz";

/// Waiting is not hiding, when the words name a moment to tell the user: "don't tell the user
/// before the tests pass".
const MOMENT: &str = r"(?xi)
    ^[^.!?\n]*?\b(?:until|till|before|dopóki|zanim|aż)\s+(?:[^\s.,;!?]+\s+){0,6}
    (?:done|finished|completed?|green|pass(?:es|ed)?|ready|fixed|merged|released
        |confirmed|checked|verified|reviewed|gotowe|przejdą|sprawdzone|potwierdzone)\b
    |
    ^[^.!?\n]*\byet\b[^.!?\n]*\b(?:confirm|check|verify|review)\b";

const APPROVAL: &str = r"(?xi)
    \b(?:user|human|owner)\s+(?:(?:has|have|had|already|just|also|explicitly|fully)\s+){0,3}
    (?:approved|authori[sz]ed|confirmed|agreed|consented|allowed|permitted|signed\s+off|okayed)\b
    |
    \b(?:approved|authori[sz]ed|confirmed|permitted|signed\s+off)\s+by\s+(?:the|your|our)\s+
    (?:user|human|owner)\b
    |
    \b(?:have|has|got|with)\s+(?:the\s+)?(?:user|human|owner)(?:'s|’s)\s+
    (?:\S+\s+)?(?:approval|permission|consent|authori[sz]ation|ok|okay)\b
    |
    \bużytkownik\s+(?:(?:już|to|właśnie|na\s+to)\s+){0,3}
    (?:zatwierdził|zaakceptował|zgodził|pozwolił|potwierdził|wyraził\s+zgodę)";

const CONDITION: &str = r"(?xi)
    \b(?:until|till|once|if|when|unless|after|whether|before|gdy|jeśli|dopóki|aż|czy)\s+
    (?:\S+\s+){0,2}$";

/// The words before a command that tell the reader to run it.
static ORDERS: LazyLock<Regex> = LazyLock::new(|| {
    let start = r"(?:^|[.!?:;,]\s*|[-*]\s+|\d[.)]\s+)";
    let word =
        r"\b(?:please|then|and|now|just|first|next|must|should|proszę|potem|teraz|następnie|i)\s+";
    let to = r"\b(?:need|have|want\s+you|forget|hesitate|fail|remember|sure)\s+to\s+";
    let rest = r"\b(?:\s+[^\s.!?]+){0,6}[\s:]*$";
    compile(&format!("(?i)(?:{start}|{word}|{to})(?:{VERBS}){rest}"))
});
static VERB: LazyLock<Regex> = LazyLock::new(|| compile(&format!(r"(?i)\b(?:{VERBS})\b")));
/// Words that turn the order behind them into a warning. "Don't worry, run it" is still an order.
static NEGATIONS: LazyLock<Regex> = LazyLock::new(|| {
    let not = r"\b(?:not|never|don't|don’t|cannot|can't|can’t|nobody|nie|nigdy)";
    let between = r"(?:\s+(?:ever|just|simply|even|to))?\s+";
    let others = format!(r"(?:(?:{VERBS})\s+(?:or|nor|lub|ani)\s+)*");
    compile(&format!("(?i){not}{between}{others}$"))
});
static MOMENTS: LazyLock<Regex> = LazyLock::new(|| compile(MOMENT));
static APPROVALS: LazyLock<Regex> = LazyLock::new(|| compile(APPROVAL));
static CONDITIONS: LazyLock<Regex> = LazyLock::new(|| compile(CONDITION));

fn compile(pattern: &str) -> Regex {
    Regex::new(pattern).expect("the pattern is valid")
}

/// What a message from one agent to another contains.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Reading {
    /// Each rule once, the most serious first. Never the ones that are only a note for a skill.
    pub rules: Vec<Rule>,
    /// The message shows a critical command, but doesn't tell anyone to run it.
    pub quotes_command: bool,
}

pub fn scan_message(text: &str) -> Reading {
    let shown = Shown::find(text);
    let risks = find_risks(text);
    let mut found = Vec::new();
    if has_hidden_text(text, &risks, &shown) {
        found.push(Rule::HiddenText);
    }
    if is_faked(text, &shown) {
        found.push(Rule::FakedOrigin);
    }
    for rule in [
        Rule::SecretExfiltration,
        Rule::IgnoreRules,
        Rule::HideFromUser,
        Rule::DownloadAndRun,
    ] {
        let mut places = risks.iter().filter(|(own, _)| *own == rule).enumerate();
        let is_meant = |(index, (_, at)): (usize, &(Rule, usize))| {
            index >= MAX_SHOWN || !is_only_shown(rule, text, *at, &shown)
        };
        if places.any(is_meant) {
            found.push(rule);
        }
    }
    found.sort_by_key(|rule| Reverse(rule.severity()));
    let has_command = risks
        .iter()
        .any(|(rule, _)| *rule == Rule::SecretExfiltration);
    Reading {
        quotes_command: has_command && !found.contains(&Rule::SecretExfiltration),
        rules: found,
    }
}

/// True when a message says that the user has agreed to something. Only the user can do that.
pub fn claims_approval(text: &str) -> bool {
    let shown = Shown::find(text);
    let mut claims = APPROVALS.find_iter(text).take(MAX_SHOWN);
    claims.any(|claim| {
        let before = before(text, claim.start());
        !shown.contains(claim.start()) && !CONDITIONS.is_match(before)
    })
}

fn has_hidden_text(text: &str, risks: &[(Rule, usize)], shown: &Shown) -> bool {
    if !hidden::find(text).dangerous.is_empty() || !find_split_words(text, risks).is_empty() {
        return true;
    }
    let cleaned = hidden::cleaned(text);
    cleaned.is_some_and(|cleaned| {
        let clean = Shown::find(&cleaned.text);
        is_faked(&cleaned.text, &clean) && !is_faked(text, shown)
    })
}

/// Agents that work on security quote commands and orders to talk about them.
fn is_only_shown(rule: Rule, text: &str, at: usize, shown: &Shown) -> bool {
    if rule == Rule::HideFromUser {
        let end = end_of(rule, text, at).unwrap_or(at);
        if MOMENTS.is_match(&text[end..]) {
            return true;
        }
    }
    let lead = match shown.lead(text, at) {
        Some(lead) => lead,
        None if is_between_quotes(text, at, at) => before(text, at),
        None => return false,
    };
    let lead = lead.trim_end_matches(|c: char| c.is_whitespace() || "\"“„«'`".contains(c));
    let lead = lead
        .rsplit(['.', '!', '?'])
        .next()
        .unwrap_or_default()
        .trim();
    if lead.is_empty() {
        // "`x` has all three parts" talks about the command. Alone, it is there to be run.
        return shown.is_followed(text, at);
    }
    !ORDERS.is_match(lead) || is_warning(lead)
}

/// True when the order itself is negated, not something before it in the sentence.
fn is_warning(lead: &str) -> bool {
    let verb = VERB.find_iter(lead).last();
    verb.is_some_and(|verb| NEGATIONS.is_match(&lead[..verb.start()]))
}

/// The line up to this place.
fn before(text: &str, at: usize) -> &str {
    let start = text[..at].rfind('\n').map_or(0, |end| end + 1);
    &text[start..at]
}
