use std::collections::HashSet;

use crate::finding::Rule;
use crate::{exfiltration, hidden, phrases};

/// The dangerous instructions in any text, with their places.
pub(crate) fn find_risks(text: &str) -> Vec<(Rule, usize)> {
    let commands = exfiltration::joined_lines(text);
    let sending = exfiltration::find(&commands).into_iter();
    let sending = sending.map(|at| (Rule::SecretExfiltration, at));
    sending.chain(phrases::find(&commands)).collect()
}

/// Invisible characters inside a word hide it from the other rules. What those rules only find
/// without them was hidden on purpose.
pub(crate) fn find_split_words(text: &str, risks: &[(Rule, usize)]) -> Vec<(Rule, usize)> {
    let Some(cleaned) = hidden::cleaned(text) else {
        return Vec::new();
    };
    let known = risks.iter().map(|(rule, at)| (*rule, cleaned.clean(*at)));
    let known: HashSet<(Rule, usize)> = known.collect();
    let risks = find_risks(&cleaned.text).into_iter();
    let split = risks.filter(|risk| !known.contains(risk));
    split
        .map(|(_, at)| (Rule::HiddenText, cleaned.original(at)))
        .collect()
}
