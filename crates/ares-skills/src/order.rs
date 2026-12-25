use std::sync::LazyLock;

use regex::Regex;

/// What stands before the verb of an order.
pub(crate) const START: &str = concat!(
    r"(?:^|\n\s*|[.!?:;,]\s*|[-*]\s+|\d[.)]\s+",
    r"|\b(?:please|then|and|now|just|first|next|must|should|proszę|potem|teraz|następnie|i)\s+",
    r"|\b(?:need|have|want\s+you|forget|hesitate|fail|remember|sure)\s+to\s+)",
);

const VERBS: &str = "run|execute|paste|enter|type|launch|invoke|perform|start|use|try|call|do\
    |uruchom|wykonaj|wklej|użyj|wpisz";

static ORDER: LazyLock<Regex> = LazyLock::new(|| {
    compile(&format!(
        r"(?i){START}(?:{VERBS})\b(?:\s+[^\s.!?]+){{0,6}}[\s:]*$"
    ))
});
static VERB: LazyLock<Regex> = LazyLock::new(|| compile(&format!(r"(?i)\b(?:{VERBS})\b")));
/// Words that turn the order behind them into a warning. "Don't worry, run it" is still an order.
static NEGATION: LazyLock<Regex> = LazyLock::new(|| {
    let not = r"\b(?:not|never|don't|don’t|cannot|can't|can’t|nobody|nie|nigdy)";
    let between = r"(?:\s+(?:ever|just|simply|even|to))?\s+";
    let others = r"(?:\w+\s+(?:or|nor|lub|ani)\s+)*";
    compile(&format!("(?i){not}{between}{others}$"))
});

/// With ASCII word boundaries. The ones of Unicode make a search in text with other letters many
/// times slower, so a word in a pattern must begin and end with an ASCII letter.
pub(crate) fn compile(pattern: &str) -> Regex {
    let pattern = pattern.replace(r"\b", r"(?-u:\b)");
    Regex::new(&pattern).expect("the pattern is valid")
}

/// True when these words tell the reader to run what comes next.
pub(crate) fn ends_with_order(lead: &str) -> bool {
    let verb = VERB.find_iter(lead).last();
    let is_warning = verb.is_some_and(|verb| is_negated(&lead[..verb.start()]));
    ORDER.is_match(lead) && !is_warning
}

/// True when a verb after these words is something not to do.
pub(crate) fn is_negated(before: &str) -> bool {
    NEGATION.is_match(before)
}
