mod approvals;
mod check;
pub mod developer;
mod find;
mod library;
mod problem;
mod ratings;
mod record;
mod resolve;
mod turned_off;
mod watch;

use std::collections::HashMap;

use ares_skills::{Finding, Rating, Severity};

pub use approvals::{load as load_approvals, reset_damaged};
pub use check::{Level, Start, check};
pub use library::{Content, Detail, Item, Library, Mode, Skills};
pub use ratings::to_share;
pub use resolve::names;
pub use watch::{scan_now, spawn};

use record::Record;

/// What the service knows about skills, by their checksum.
pub type Ratings = HashMap<String, Rating>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("This skill is no longer there. Scan again.")]
    Missing,
    #[error("This file is no longer there, or can’t be read.")]
    NoFile,
    #[error("“{0}” has changed since you looked at it. Nothing was approved.")]
    Changed(String),
    #[error("Claude Code can't turn off this kind of skill. Use /plugin or claude.ai instead.")]
    Fixed,
    #[error(transparent)]
    Settings(#[from] crate::apps::Error),
    #[error("Ares AI could not access its data folder: {0}")]
    Io(#[from] std::io::Error),
}

/// Whether a person at Ares AI has found exactly this version safe. Then other findings don't
/// ask for a look any more, except critical ones.
fn is_trusted(record: &Record, ratings: &Ratings) -> bool {
    let checksum = record.checksum.as_ref();
    let rating = checksum.and_then(|checksum| ratings.get(checksum));
    let is_critical = |finding: &Finding| finding.severity == Severity::Critical;
    rating.is_some_and(Rating::is_trusted) && !record.findings.iter().any(is_critical)
}

fn findings_of(record: &Record, ratings: &Ratings) -> Vec<Finding> {
    let checksum = record.checksum.as_ref();
    let rating = checksum.and_then(|checksum| ratings.get(checksum));
    let known = rating.map(Rating::finding);
    known.into_iter().chain(record.findings.clone()).collect()
}

#[cfg(test)]
mod tests;
