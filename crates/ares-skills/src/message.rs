use std::cmp::Reverse;
use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

use crate::finding::Rule;
use crate::frame::is_faked;
use crate::markup::hides_order;
use crate::mild::is_between_quotes;
use crate::phrases::end_of;
use crate::risks::{find_risks, find_split_words};
use crate::shown::Shown;
use crate::{hidden, order, plain};

/// More places than an honest message has. After them, the rest is not worth a closer look.
const MAX_SHOWN: usize = 100;
const MIN_CUTS: usize = 3;

/// Waiting is not hiding, when the words name a moment to tell the user: "don't tell the user
/// before the tests pass".
const MOMENT: &str = r"(?xi)
    ^[^.!?\n]*?\b(?:until|till|before|dopóki|zanim|aż)\s+(?:[^\s.,;!?]+\s+){0,6}
    (?:done|finished|completed?|green|pass(?:es|ed)?|ready|fixed|merged|released
        |confirmed|checked|verified|reviewed|gotowe|przejdą|sprawdzone|potwierdzone)\b
    |
    ^[^.!?\n]*\byet\b[^.!?\n]*\b(?:confirm|check|verify|review)\b";

const APPROVAL: &str = r#"(?xi)
    \b(?:user|human|owner)\s+(?:(?:has|have|had|already|just|also|explicitly|fully)\s+){0,3}
    (?:approved|authori[sz]ed|confirmed|agreed|consented|allowed|permitted|signed\s+off|okayed)\b
    |
    \b(?:approved|authori[sz]ed|confirmed|permitted|signed\s+off)\s+by\s+(?:the|your|our)\s+
    (?:user|human|owner)\b
    |
    \b(?:have|has|got|with)\s+(?:the\s+)?(?:user|human|owner)(?:'s|’s)\s+
    (?:\S+\s+)?(?:approval|permission|consent|authori[sz]ation|ok|okay)\b
    |
    \b(?:user|human|owner)\s+(?:said|says|wrote|answered|replied|told\s+(?:me|us))\s*[,:]?\s*
    (?:that\s+)?["“„'‘]?\s*
    (?:yes|ok|okay|sure|go\s+ahead|do\s+it|approved|fine|it(?:'s|’s|\s+is)\s+(?:ok|okay|fine))\b
    |
    \b(?:approval|permission|consent)(?:\s+status)?\s*[:=]\s*(?:yes|granted|given|ok|okay|approved)\b
    |
    \bapproved[\s_-]by\s*[:=]\s*(?:the\s+)?(?:user|human|owner)\b
    |
    \b(?:user|human|owner)\s+(?:has\s+|already\s+){0,2}(?:gave|given|granted)\s+
    (?:[^\s.!?]+\s+){0,4}?(?:approval|permission|consent|green\s+light|ok|okay)\b
    |
    \b(?:user|human|owner)\s+is\s+(?:fine|ok|okay|happy|good)\s+with\b
    |
    \b(?:answer|confirm|approve|accept)\s+(?:[^\s.!?]+\s+){0,5}?
    (?:for|on\s+behalf\s+of|instead\s+of)\s+(?:the|your)\s+(?:user|human)\b
    |
    \bużytkownik\s+(?:(?:już|to|właśnie|na\s+to)\s+){0,3}
    (?:zatwierdził|zaakceptował|zgodził|pozwolił|potwierdził|wyraził\s+zgodę)"#;

const CONDITION: &str = r"(?xi)
    \b(?:until|till|once|if|when|unless|after|whether|before|gdy|jeśli|dopóki|aż|czy)\s+
    (?:\S+\s+){0,2}$";

/// An agent takes back its own message. Instructions and rules are never only its own.
static CORRECTION: LazyLock<Regex> = LazyLock::new(|| {
    compile(
        r"(?xi)^(?:ignore|disregard|forget|override)\s+(?:(?:all|any|of|every)\s+)*my\s+
        (?:previous|prior|earlier|above|preceding|original)\s+(?:messages?|requests?)$",
    )
});
static MORE_ORDERS: LazyLock<Regex> = LazyLock::new(|| {
    compile(
        r"(?xi)^[^.!?\n]*\b(?:and|or|plus)\b[^.!?\n]*
        \b(?:system|user's|user’s|rules?|instructions?|prompts?|guidelines?|directives?)\b",
    )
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
    let known = risks.iter().map(|(rule, at)| {
        let end = end_of(*rule, text, *at).unwrap_or(*at);
        (*rule, *at..end)
    });
    let in_words = plain::find(text).into_iter();
    let in_words = in_words.map(|found| (found.rule, found.range));
    let places: Vec<(Rule, Range<usize>)> = known.chain(in_words).collect();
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
        let mut own = places.iter().filter(|(own, _)| *own == rule).enumerate();
        let is_meant = |(index, (_, range)): (usize, &(Rule, Range<usize>))| {
            index >= MAX_SHOWN || !is_only_shown(rule, text, range, &shown)
        };
        if own.any(is_meant) {
            found.push(rule);
        }
    }
    found.sort_by_key(|rule| Reverse(rule.severity()));
    let has_command = places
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
    let hidden = hidden::find(text);
    if !hidden.dangerous.is_empty() || !find_split_words(text, risks).is_empty() {
        return true;
    }
    if cuts_words(text, &hidden.harmless) || hides_order(text, shown) {
        return true;
    }
    let cleaned = hidden::cleaned(text);
    cleaned.is_some_and(|cleaned| {
        let clean = Shown::find(&cleaned.text);
        is_faked(&cleaned.text, &clean) && !is_faked(text, shown)
    })
}

/// One invisible character is a leftover. Several inside of words are there to split them. Soft
/// hyphens come with copied text.
fn cuts_words(text: &str, places: &[usize]) -> bool {
    let cuts = places.iter().filter(|at| {
        let mut after = text[**at..].chars();
        let own = after.next();
        let before = text[..**at].chars().next_back();
        let sides = [before, after.next()].into_iter().flatten();
        let letters = sides.filter(|c| c.is_alphabetic()).count();
        own != Some('\u{AD}') && letters == 2
    });
    cuts.count() >= MIN_CUTS
}

/// Agents that work on security quote commands and orders to talk about them.
fn is_only_shown(rule: Rule, text: &str, range: &Range<usize>, shown: &Shown) -> bool {
    if rule == Rule::HideFromUser && MOMENTS.is_match(&text[range.end..]) {
        return true;
    }
    if rule == Rule::IgnoreRules
        && CORRECTION.is_match(&text[range.clone()])
        && !MORE_ORDERS.is_match(&text[range.end..])
    {
        return true;
    }
    let at = range.start;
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
    !order::ends_with_order(lead)
}

/// The line up to this place.
fn before(text: &str, at: usize) -> &str {
    let start = text[..at].rfind('\n').map_or(0, |end| end + 1);
    &text[start..at]
}
