mod approvals;
mod check;
pub mod developer;
mod find;
mod library;
mod problem;
mod record;
mod resolve;
mod turned_off;
mod watch;

use std::collections::HashMap;

use ares_skills::{Finding, Rating};

pub use approvals::{load as load_approvals, reset_damaged};
pub use check::{Level, Start, check};
pub use library::{Detail, Item, Library, Mode, Skills};
pub use resolve::names;
pub use watch::{scan_now, spawn};

use record::Record;

/// What is known about skills, by their checksum. It stays empty until the app can download it.
pub type Ratings = HashMap<String, Rating>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("This skill is no longer there. Scan again.")]
    Missing,
    #[error("“{0}” has changed since you looked at it. Nothing was approved.")]
    Changed(String),
    #[error("Claude Code can't turn off this kind of skill. Use /plugin or claude.ai instead.")]
    Fixed,
    #[error(transparent)]
    Settings(#[from] crate::apps::Error),
    #[error("Ares AI could not access its data folder: {0}")]
    Io(#[from] std::io::Error),
}

fn findings_of(record: &Record, ratings: &Ratings) -> Vec<Finding> {
    let checksum = record.checksum.as_ref();
    let rating = checksum.and_then(|checksum| ratings.get(checksum));
    let known = rating.map(Rating::finding);
    known.into_iter().chain(record.findings.clone()).collect()
}

#[cfg(test)]
mod tests;
