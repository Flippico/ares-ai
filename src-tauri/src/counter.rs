//! How many values an AI got placeholders for. Only numbers, so clearing the history keeps them.

use std::collections::BTreeMap;
use std::fs::OpenOptions;
use std::io;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::alerts::{self, Action};
use crate::files;

const FILE: &str = "replaced.json";
const LOCK_FILE: &str = "replaced.lock";
const HOUR_MS: u64 = 60 * 60 * 1000;
const DAY: u64 = 24;

#[derive(Default, Serialize, Deserialize)]
struct Counts {
    total: u64,
    /// By the hour since 1970, for the last day.
    hours: BTreeMap<u64, u64>,
}

impl Counts {
    fn add(&mut self, hour: u64, number: u64) {
        self.total += number;
        *self.hours.entry(hour).or_default() += number;
    }
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Replaced {
    total: u64,
    /// In the last 24 hours.
    day: u64,
}

pub fn replaced(dir: &Path) -> io::Result<Replaced> {
    let counts = load(dir)?;
    let first = this_hour().saturating_sub(DAY - 1);
    Ok(Replaced {
        total: counts.total,
        day: counts.hours.range(first..).map(|(_, number)| number).sum(),
    })
}

/// Counts each different value of one output.
pub fn add(dir: &Path, number: usize) -> io::Result<()> {
    files::ensure_private_dir(dir)?;
    let mut options = OpenOptions::new();
    let lock = options.append(true).create(true).mode(0o600);
    let lock = lock.open(dir.join(LOCK_FILE))?;
    files::lock(&lock)?;
    let mut counts = load(dir)?;
    let hour = this_hour();
    counts.hours.retain(|at, _| *at + DAY > hour);
    counts.add(hour, u64::try_from(number).unwrap_or_default());
    files::replace_fast(&dir.join(FILE), &serde_json::to_vec(&counts)?)
}

/// Starts with what the alerts say, for values that were replaced before there was a counter.
fn load(dir: &Path) -> io::Result<Counts> {
    if let Some(bytes) = files::read_if_exists(&dir.join(FILE))? {
        return Ok(serde_json::from_slice(&bytes).unwrap_or_default());
    }
    let mut counts = Counts::default();
    for alert in alerts::list(dir, usize::MAX)? {
        if alert.action == Action::Masked {
            let number = u64::try_from(alert.findings.len()).unwrap_or_default();
            counts.add(alert.at / HOUR_MS, number);
        }
    }
    Ok(counts)
}

fn this_hour() -> u64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.map_or(0, |now| now.as_secs() / 3600)
}

#[cfg(test)]
mod tests {
    use std::{fs, thread};

    use tempfile::tempdir;

    use super::*;

    #[test]
    fn counts_from_several_hooks_at_once() {
        let dir = tempdir().unwrap();
        thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| add(dir.path(), 2).unwrap());
            }
        });
        let expected = Replaced { total: 16, day: 16 };
        assert_eq!(replaced(dir.path()).unwrap(), expected);
    }

    #[test]
    fn old_values_count_only_in_the_total() {
        let dir = tempdir().unwrap();
        let old = this_hour() - DAY;
        let text = format!("{{\"total\":5,\"hours\":{{\"{old}\":5}}}}");
        fs::write(dir.path().join(FILE), text).unwrap();
        assert_eq!(replaced(dir.path()).unwrap(), Replaced { total: 5, day: 0 });
        add(dir.path(), 1).unwrap();
        assert_eq!(replaced(dir.path()).unwrap(), Replaced { total: 6, day: 1 });
    }

    #[test]
    fn starts_with_the_alerts_and_outlives_them() {
        let dir = tempdir().unwrap();
        let mut alert = alerts::sample("a");
        alert.action = Action::Masked;
        alerts::append(dir.path(), &alert).unwrap();
        add(dir.path(), 1).unwrap();
        alerts::clear(dir.path()).unwrap();
        assert_eq!(replaced(dir.path()).unwrap(), Replaced { total: 2, day: 1 });
    }
}
