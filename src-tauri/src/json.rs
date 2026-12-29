//! Picks what is needed out of JSON that other programs have written.

use serde_json::Value;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

/// Every text in a value, apart from those under a skipped key.
pub fn strings<'v>(value: &'v Value, skipped: &[&str], texts: &mut Vec<&'v str>) {
    match value {
        Value::String(text) => texts.push(text),
        Value::Array(items) => {
            for item in items {
                strings(item, skipped, texts);
            }
        }
        Value::Object(fields) => {
            for (key, item) in fields {
                if !skipped.contains(&key.as_str()) {
                    strings(item, skipped, texts);
                }
            }
        }
        _ => {}
    }
}

/// A time such as `2026-01-01T00:00:00Z`, in milliseconds since 1970.
pub fn millis(value: &Value) -> Option<i128> {
    let time = OffsetDateTime::parse(value.as_str()?, &Rfc3339).ok()?;
    Some(time.unix_timestamp_nanos() / 1_000_000)
}
