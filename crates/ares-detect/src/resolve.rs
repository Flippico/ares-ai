use std::borrow::Cow;
use std::cmp::Reverse;
use std::collections::{BTreeMap, HashSet};
use std::ops::Range;

use crate::finding::{Candidate, Finding, Kind};
use crate::mask;

pub(crate) fn resolve(text: &str, mut found: Vec<Candidate>) -> Vec<Finding> {
    found.sort_by_key(|c| {
        let rank = (c.kind.specificity(), c.kind.severity());
        (Reverse(rank), c.span.start, Reverse(c.span.end))
    });

    let mut taken = BTreeMap::new();
    found.retain(|c| {
        let free = is_free(&taken, &c.span);
        if free {
            taken.insert(c.span.start, c.span.end);
        }
        free
    });

    found.sort_by_key(|c| (Reverse(c.kind.severity()), c.span.start));

    let mut seen = HashSet::new();
    found.retain(|c| seen.insert(identity(c.kind, &text[c.span.clone()])));
    let findings = found.iter();
    findings
        .map(|c| finding(c.kind, &text[c.span.clone()]))
        .collect()
}

fn is_free(taken: &BTreeMap<usize, usize>, span: &Range<usize>) -> bool {
    let previous = taken.range(..span.end).next_back();
    previous.is_none_or(|(_, end)| *end <= span.start)
}

fn identity(kind: Kind, value: &str) -> Cow<'_, str> {
    if kind.is_credential() {
        return Cow::Borrowed(value);
    }
    let compact = value.chars().filter(|c| c.is_ascii_alphanumeric());
    Cow::Owned(compact.collect())
}

pub(crate) fn finding(kind: Kind, value: &str) -> Finding {
    Finding {
        kind,
        label: kind.label().to_owned(),
        severity: kind.severity(),
        preview: mask::preview(kind, value),
    }
}
