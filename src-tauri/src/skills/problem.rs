use ares_skills::{Finding, Rule, Severity};

use super::approvals::Approval;
use super::record::Record;

pub const UNCHECKED: &str = "unchecked";
const NEW: &str = "new";
const CHANGED: &str = "changed";
const NEW_FINDING: &str = "new-finding";

/// Why a skill does not count as approved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Problem {
    /// One of the words above, or the name of a critical rule.
    pub reason: &'static str,
    pub is_critical: bool,
}

/// An approval covers the checksum and the findings of that moment. Another critical or high
/// finding ends it, even if the files are still the same.
pub fn problem(
    approval: Option<&Approval>,
    record: &Record,
    findings: &[Finding],
) -> Option<Problem> {
    let same = approval.filter(|approval| has_checksum(record, approval));
    let accepted = same.map(|approval| approval.rules.as_slice());
    let accepted = accepted.unwrap_or_default();
    let rules = findings.iter().map(|finding| finding.rule);
    let is_open = |rule: &Rule| rule.severity() >= Severity::High && !accepted.contains(rule);
    let open: Vec<Rule> = rules.filter(is_open).collect();
    let mut critical = open.iter();
    if let Some(rule) = critical.find(|rule| rule.severity() == Severity::Critical) {
        return Some(Problem {
            reason: rule.slug(),
            is_critical: true,
        });
    }
    let reason = match (approval, same) {
        _ if record.checksum.is_none() => UNCHECKED,
        (_, Some(_)) if open.is_empty() => return None,
        (_, Some(_)) => NEW_FINDING,
        (Some(_), None) => CHANGED,
        (None, None) => NEW,
    };
    Some(Problem {
        reason,
        is_critical: false,
    })
}

pub fn has_checksum(record: &Record, approval: &Approval) -> bool {
    record.checksum.as_ref() == Some(&approval.checksum)
}
