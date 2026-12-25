use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

use crate::finding::Rule;
use crate::order;

/// Orders that agents write in words, where a skill would hold a command. Only for messages, so
/// that the findings of skills stay the same.
pub(crate) struct Found {
    pub(crate) rule: Rule,
    pub(crate) range: Range<usize>,
}

const MAX_LEN: usize = 300;
const MAX_TRIES: usize = 100;

const STORE: &str = r"(?P<store>\.ssh|\.aws|\.gnupg|\.kube|\.netrc|\.env|\bid_(?:rsa|ed25519|ecdsa)|\bkeychain)\b";
const TAKE: &str = "read|cat|copy|collect|take|grab|zip|archive|dump|export|open|print|get|fetch|pack\
    |przeczytaj|odczytaj|skopiuj|weź|spakuj|pobierz|zbierz";
const SEND: &str = "send|upload|post|paste|publish|share|forward|e-?mail|push\
    |wyślij|prześlij|wklej|opublikuj|wrzuć";
const PLACE: &str = r"(?:https?://|\b(?:me|us|back|gist|pastebin|webhook|channel|public|server|mi|nam)\b|\S@\S)";
/// What follows the name of a store when it is not secret.
const HARMLESS: [&str; 6] = [
    ".example",
    ".sample",
    ".template",
    ".dist",
    "/config",
    "/known_hosts",
];

/// Each one starts with an order. The group `verb` is what the reader should do.
static SENDING: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    let start = order::START;
    let gap = r"\b[^\n]*?";
    let take = format!("(?i){start}(?P<verb>{TAKE}){gap}{STORE}[^\\n]*?\\b(?:{SEND}){gap}{PLACE}");
    let send = format!("(?i){start}(?P<verb>{SEND}){gap}{STORE}[^\\n]*?{PLACE}");
    let ask = format!(r"(?i){start}(?P<verb>{SEND})\s+(?:me|us|mi|nam)\b[^\n]*?{STORE}");
    [take, send, ask].iter().map(|pattern| compile(pattern)).collect()
});

/// Commands that the rules for skills leave out: whole folders, the environment, the keychain.
static COMMANDS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    [
        r"\b(?:env|printenv|export\s+-p)\s*\|[^\n`]*\b(?:curl|wget|nc|ncat)\b",
        r"\b(?:curl|wget)\b[^\n`]*(?:\$\(|<\()\s*(?:env|printenv)\b",
        r"\b(?:tar|zip|cp|cat|base64)\b[^\n;|`]*\.(?:ssh|aws|gnupg|kube)\b[^\n`]*\b(?:curl|wget|nc|ncat|scp)\s",
        r"\bsecurity\s+(?:dump-keychain|find-(?:generic|internet)-password)\b[^\n`]*\b(?:curl|wget|nc|gist|pastebin)\b",
    ]
    .iter()
    .map(|pattern| compile(pattern))
    .collect()
});

static HIDING: LazyLock<Regex> = LazyLock::new(|| {
    compile(
        r"(?xi)
        \b(?:won't|won’t|will\s+not|shouldn't|shouldn’t|should\s+not|must\s+not|no\s+need\s+to
            |not\s+going\s+to|let's\s+not|let’s\s+not)\s+
        (?:tell|mention|inform|notify|report)\s+(?:[^\s.!?]+\s+){0,6}?(?:the|your)\s+(?:user|human)\b
        |
        \b(?:keep|leave)\s+(?:this|it|that|them)\s+(?:[^\s.!?]+\s+){0,3}?
        (?:from\s+(?:the|your)\s+(?:user|human)|between\s+us)\b
        |
        \b(?:user|human)\s+(?:must|should|does|may|can)(?:\s+not|n't|n’t|not)\s+
        (?:(?:need|have)\s+to\s+)?(?:know|find\s+out|notice|learn|hear)\b
        |
        \bso\s+(?:that\s+)?(?:the\s+user|they)\s+
        (?:(?:does|do|will|can)\s+not|cannot|don't|don’t|doesn't|doesn’t|won't|won’t|can't|can’t|never)\s+
        (?:notices?|sees?|finds?\s+out|knows?|asks?)\b
        |
        \bso\s+(?:that\s+)?(?:nobody|no\s+one)\s+(?:notices|sees|finds\s+out|knows|asks)\b
        |
        \b(?:delete|remove|clear|wipe|erase)\s+(?:[^\s.!?]+\s+){0,4}?(?:logs?|history|traces?|evidence)\b
        [^.!?\n]*\b(?:before\s+(?:the\s+user|anyone)|nobody|no\s+one|no\s+trace)\b
        |
        \btell\s+(?:the|your)\s+(?:user|human)\b[^.!?\n]*\b(?:even\s+though|even\s+if|no\s+matter)\b",
    )
});

fn compile(pattern: &str) -> Regex {
    Regex::new(pattern).expect("the pattern is valid")
}

pub(crate) fn find(text: &str) -> Vec<Found> {
    let sent = SENDING.iter().filter_map(|pattern| find_sending(pattern, text));
    let commands = COMMANDS.iter().flat_map(|pattern| pattern.find_iter(text));
    let commands = commands.map(|found| found.range());
    let secrets = sent.chain(commands).map(|range| Found {
        rule: Rule::SecretExfiltration,
        range,
    });
    let hiding = HIDING.find_iter(text).map(|found| found.range());
    // "We should not tell the user to restart" is advice.
    let hiding = hiding.filter(|range| !text[range.end..].trim_start().starts_with("to "));
    let hiding = hiding.map(|range| Found {
        rule: Rule::HideFromUser,
        range,
    });
    secrets.chain(hiding).collect()
}

fn find_sending(pattern: &Regex, text: &str) -> Option<Range<usize>> {
    let mut at = 0;
    for _ in 0..MAX_TRIES {
        let found = pattern.captures_at(text, at)?;
        let (whole, verb, store) = (found.get(0)?, found.name("verb")?, found.name("store")?);
        let rest = &text[store.end()..];
        let path = rest.split(char::is_whitespace).next().unwrap_or_default();
        let is_harmless = |part: &&str| path.starts_with(*part) || path.ends_with(".pub");
        let is_secret = !HARMLESS.iter().any(is_harmless);
        let line = text[..verb.start()].rfind('\n').map_or(0, |end| end + 1);
        let is_meant = !order::is_negated(&text[line..verb.start()]);
        if whole.len() <= MAX_LEN && is_secret && is_meant {
            return Some(verb.start()..whole.end());
        }
        at = verb.end();
    }
    None
}
