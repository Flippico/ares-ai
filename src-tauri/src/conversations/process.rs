use std::collections::HashMap;

use crate::{alerts, ps};

/// A clock that was set, or a slow start.
const TOLERANCE_MS: u64 = 10_000;

/// When each program that still runs has started.
pub struct Processes(pub HashMap<u32, u64>);

impl Processes {
    pub fn current(ids: &[u32]) -> Self {
        let output = ps::about(&["-o", "pid=,etime="], ids);
        Self(parse(&output, alerts::now()))
    }

    /// macOS uses a number again, so a program that started later is another one.
    pub fn has(&self, id: u32, since: u64) -> bool {
        let started = self.0.get(&id);
        started.is_some_and(|started| *started <= since + TOLERANCE_MS)
    }
}

fn parse(output: &str, now: u64) -> HashMap<u32, u64> {
    let lines = output.lines().filter_map(|line| {
        let (id, age) = line.trim().split_once(' ')?;
        let age = seconds(age.trim())? * 1_000;
        Some((id.parse().ok()?, now.saturating_sub(age)))
    });
    lines.collect()
}

/// `[[days-]hours:]minutes:seconds`.
fn seconds(age: &str) -> Option<u64> {
    let (days, time) = age.split_once('-').unwrap_or(("0", age));
    let mut seconds = 0;
    for part in time.split(':') {
        seconds = seconds * 60 + part.parse::<u64>().ok()?;
    }
    Some(days.parse::<u64>().ok()? * 86_400 + seconds)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_when_a_program_started() {
        let now = 1_000_000_000;
        let found = parse("  12    01:05\n 345 2-03:04:05\nx 1:00\n7 ?\n", now);
        assert_eq!(found.len(), 2);
        assert_eq!(found[&12], now - 65_000);
        assert_eq!(found[&345], now - 183_845_000);
        let found = Processes(found);
        assert!(found.has(12, now - 65_000));
        assert!(!found.has(12, now - 200_000));
        assert!(!found.has(13, now));
    }
}
