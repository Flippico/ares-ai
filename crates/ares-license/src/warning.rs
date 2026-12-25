use std::fs::File;
use std::path::Path;

use time::OffsetDateTime;

use crate::{Permit, files};

pub(crate) const WARNED: &str = "license-warned";
const LOCK: &str = "license-warned.lock";
const DAY: i64 = 24 * 60 * 60;
/// Somewhere on earth it is a day earlier or later. The named day is over nowhere before the end.
const TIME_ZONES: i64 = 36 * 60 * 60;

/// The message for Claude Code when protection stops soon because Ares AI could not connect.
/// `None` when there is nothing to say, or when it was said in the last 24 hours. Of several
/// hooks at the same moment, only one gets it.
pub fn connect_warning(dir: &Path, permit: &Permit) -> Option<String> {
    let end = permit.connect_before()?;
    let lock = File::create(dir.join(LOCK)).ok()?;
    lock.try_lock().ok()?;
    let path = dir.join(WARNED);
    if last_time(&path).is_some_and(|last| permit.time.abs_diff(last) < DAY.unsigned_abs()) {
        return None;
    }
    files::replace(&path, permit.time.to_string().as_bytes(), false).ok()?;
    let day = OffsetDateTime::from_unix_timestamp(end - TIME_ZONES).ok()?;
    let (day, month, year) = (day.day(), day.month(), day.year());
    Some(format!(
        "Ares AI needs to connect by {day} {month} {year}, or protection stops. Open Ares AI."
    ))
}

fn last_time(path: &Path) -> Option<i64> {
    let bytes = files::read_file(path).ok()??;
    str::from_utf8(&bytes).ok()?.trim().parse().ok()
}
