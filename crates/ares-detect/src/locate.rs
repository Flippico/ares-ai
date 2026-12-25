use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::ops::Range;

use crate::assignment::{Value, looks_secret};
use crate::finding::{Candidate, Finding, Kind};
use crate::resolve;

type Taken = BTreeMap<usize, (usize, Kind)>;

/// The place of a sensitive value, in bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Location {
    pub kind: Kind,
    pub span: Range<usize>,
}

impl Location {
    /// The value itself. `text` must be the text that was searched.
    pub fn value<'t>(&self, text: &'t str) -> &'t str {
        text.get(self.span.clone()).unwrap_or_default()
    }

    pub fn finding(&self, text: &str) -> Finding {
        resolve::finding(self.kind, self.value(text))
    }
}

/// Unlike `resolve`, prefers credentials to personal data, and keeps the uncovered rest of a
/// credential that a more specific one overlaps.
pub(crate) fn locate(text: &str, mut found: Vec<Candidate>) -> Vec<Location> {
    found.sort_by_key(|c| {
        let rank = (c.kind.is_credential(), c.kind.specificity());
        let rank = (rank, c.kind.severity());
        (Reverse(rank), c.value.start, Reverse(c.value.end))
    });

    let mut taken = Taken::new();
    for candidate in &found {
        let free = uncovered(&taken, &candidate.value);
        let whole = free == [candidate.value.clone()];
        for span in free {
            let rest = candidate.kind.is_credential() && is_secret_rest(&text[span.clone()]);
            if whole || rest {
                taken.insert(span.start, (span.end, candidate.kind));
            }
        }
    }

    let places = taken.into_iter();
    places
        .map(|(start, (end, kind))| Location {
            kind,
            span: start..end,
        })
        .collect()
}

fn uncovered(taken: &Taken, span: &Range<usize>) -> Vec<Range<usize>> {
    let before_end = taken.range(..span.end).rev();
    let overlapping = before_end.take_while(|(_, (end, _))| *end > span.start);
    let mut free = Vec::new();
    let mut end = span.end;
    for (start, (stop, _)) in overlapping {
        if *stop < end {
            free.push(*stop..end);
        }
        end = *start;
    }
    if span.start < end {
        free.push(span.start..end);
    }
    free
}

/// In `?token=…&page=2`, the rest after the token is the next parameter, not a secret.
fn is_secret_rest(text: &str) -> bool {
    let value = Value {
        offset: 0,
        text,
        quoted: true,
    };
    !text.starts_with('&') && looks_secret(&value)
}
