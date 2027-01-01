//! Shows a value that Ares AI has reported. Ares AI keeps no values, so this looks in the
//! conversation that Claude Code stores on this Mac, and only when the user asks.

use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

use aho_corasick::AhoCorasick;
use ares_detect::Finding;
use serde::Serialize;
use serde_json::Value;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::alerts::{Action, Alert, SourceKind};
use crate::apps::AppId;
use crate::claude::store;
use crate::files::entries;
use crate::hook;
use crate::json::{millis, strings};
use crate::sessions::Session;

/// An entry is stored right after its alert. A hook of another tool can delay it.
const BEFORE_MS: i128 = 3_000;
const AFTER_MS: i128 = 120_000;
const MINUTE_MS: i128 = 60_000;
const MINUTE_LEN: usize = "2026-01-01T00:00".len();
const MAX_VALUES: usize = 20;
const AROUND: usize = 60;
const MAX_FILE: u64 = 16 * 1024 * 1024;

/// Has no `Debug`, so that it can't end up in a log.
#[derive(Serialize)]
pub struct Revealed {
    pub label: String,
    /// The rest of the line, shortened.
    pub before: String,
    pub value: String,
    pub after: String,
    /// What the AI got instead of the value.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub placeholder: Option<String>,
}

/// The values that were replaced in a file, from the file as it is now. The keyed hashes of the
/// session say which value a placeholder stands for. Empty when the file no longer has them all.
pub fn replaced(data: &Path, alert: &Alert) -> io::Result<Vec<Revealed>> {
    let is_file = alert.source.kind == SourceKind::File;
    if alert.action != Action::Masked || !is_file || alert.placeholders.is_empty() {
        return Ok(Vec::new());
    }
    let Some(session) = Session::existing(data, &alert.session_id)? else {
        return Ok(Vec::new());
    };
    let Some(text) = file_text(Path::new(&alert.source.name))? else {
        return Ok(Vec::new());
    };
    let mut found: Vec<Option<Revealed>> = alert.placeholders.iter().map(|_| None).collect();
    for location in ares_detect::locate(&text) {
        let value = location.value(&text);
        let Some((kind, number)) = session.known_mask(value) else {
            continue;
        };
        let placeholder = hook::format_mask(kind, number);
        let place = alert.placeholders.iter().position(|p| *p == placeholder);
        if let Some(place) = place.filter(|place| found[*place].is_none()) {
            found[place] = Some(Revealed {
                label: location.finding(&text).label,
                before: line_end(&text[..location.span.start]),
                value: value.to_owned(),
                after: line_start(&text[location.span.end..]),
                placeholder: Some(placeholder),
            });
        }
    }
    let found: Option<Vec<Revealed>> = found.into_iter().take(MAX_VALUES).collect();
    Ok(found.unwrap_or_default())
}

/// `None` when the file is gone, too large or no text.
fn file_text(path: &Path) -> io::Result<Option<String>> {
    // A pipe would never end.
    let is_readable = |data: fs::Metadata| data.is_file() && data.len() <= MAX_FILE;
    if !path.is_absolute() || !fs::metadata(path).is_ok_and(is_readable) {
        return Ok(None);
    }
    let mut bytes = Vec::new();
    File::open(path)?.take(MAX_FILE).read_to_end(&mut bytes)?;
    Ok(String::from_utf8(bytes).ok())
}

/// Only for what Claude has seen itself. Empty when the conversation no longer has it.
pub fn values(claude: &Path, alert: &Alert) -> io::Result<Vec<Revealed>> {
    let is_seen = matches!(alert.action, Action::Exposed | Action::Warned);
    if alert.app != AppId::Claude || !is_seen || alert.findings.is_empty() {
        return Ok(Vec::new());
    }
    let minutes = minutes_near(alert.at);
    let Ok(minutes) = AhoCorasick::new(minutes) else {
        return Ok(Vec::new());
    };
    for file in conversations(claude, alert) {
        let mut reader = BufReader::with_capacity(1 << 20, File::open(file)?);
        let mut line = Vec::new();
        while reader.read_until(b'\n', &mut line)? > 0 {
            if minutes.is_match(&line)
                && let Ok(entry) = serde_json::from_slice::<Value>(&line)
                && is_near(&entry, alert.at)
                && let Some(found) = find(&entry, &alert.findings)
            {
                return Ok(found);
            }
            line.clear();
        }
    }
    Ok(Vec::new())
}

/// The numbers of an alert that are public, such as a NIP.
pub fn public_values(claude: &Path, alert: &Alert) -> Vec<String> {
    let mut alert = alert.clone();
    alert.findings.retain(|finding| finding.kind.is_public());
    let values = values(claude, &alert).unwrap_or_default().into_iter();
    values.map(|found| found.value).collect()
}

/// The file of the session, then those of its helper agents.
fn conversations(claude: &Path, alert: &Alert) -> Vec<PathBuf> {
    let id = &alert.session_id;
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Vec::new();
    }
    let start = UNIX_EPOCH + Duration::from_millis(alert.at);
    let start = start - Duration::from_secs(5);
    let mut files = Vec::new();
    for project in store::project_folders(claude) {
        files.push(project.join(format!("{id}.jsonl")));
        files.extend(entries(&store::helper_folder(&project.join(id))));
    }
    files.retain(|file| {
        let is_log = file
            .extension()
            .is_some_and(|extension| extension == "jsonl");
        let changed = fs::metadata(file).and_then(|metadata| metadata.modified());
        is_log && changed.is_ok_and(|changed| changed >= start)
    });
    files.sort_by_key(|file| {
        file.parent()
            .is_some_and(|folder| folder.ends_with(store::HELPERS))
    });
    files
}

/// Most lines are from another time, so this saves reading them as JSON.
fn minutes_near(at: u64) -> Vec<String> {
    let at = i128::from(at);
    let mut minutes = Vec::new();
    let mut minute = (at - BEFORE_MS).div_euclid(MINUTE_MS) * MINUTE_MS;
    while minute <= at + AFTER_MS {
        let time = OffsetDateTime::from_unix_timestamp_nanos(minute * 1_000_000).ok();
        let text = time.and_then(|time| time.format(&Rfc3339).ok());
        minutes.extend(text.and_then(|text| text.get(..MINUTE_LEN).map(str::to_owned)));
        minute += MINUTE_MS;
    }
    minutes
}

fn is_near(entry: &Value, at: u64) -> bool {
    millis(&entry["timestamp"]).is_some_and(|time| {
        let distance = time - i128::from(at);
        (-BEFORE_MS..=AFTER_MS).contains(&distance)
    })
}

/// `None` unless the entry has everything that the alert is about.
fn find(entry: &Value, wanted: &[Finding]) -> Option<Vec<Revealed>> {
    // What the AI wrote itself is not where the value came from.
    if entry["type"] == "assistant" {
        return None;
    }
    let mut texts = Vec::new();
    strings(&entry["message"], &[], &mut texts);
    strings(&entry["attachment"], &[], &mut texts);
    // Has more than the message, such as the changes that a command made to files.
    strings(&entry["toolUseResult"], &[], &mut texts);
    let mut found: Vec<(Finding, Revealed)> = Vec::new();
    for text in texts {
        for location in ares_detect::locate(text) {
            let finding = location.finding(text);
            let value = location.value(text);
            let is_known = found.iter().any(|(_, known)| known.value == value);
            if !is_known && wanted.iter().any(|wanted| is_same(wanted, &finding)) {
                let line = Revealed {
                    label: finding.label.clone(),
                    before: line_end(&text[..location.span.start]),
                    value: value.to_owned(),
                    after: line_start(&text[location.span.end..]),
                    placeholder: None,
                };
                found.push((finding, line));
            }
        }
    }
    let has_all = wanted
        .iter()
        .all(|wanted| found.iter().any(|(finding, _)| is_same(wanted, finding)));
    let found = found.into_iter().map(|(_, line)| line);
    has_all.then(|| found.take(MAX_VALUES).collect())
}

fn is_same(a: &Finding, b: &Finding) -> bool {
    a.kind == b.kind && a.preview == b.preview
}

fn line_end(text: &str) -> String {
    let line = text.rsplit('\n').next().unwrap_or_default();
    let skipped = line.chars().count().saturating_sub(AROUND);
    let rest: String = line.chars().skip(skipped).collect();
    match skipped {
        0 => rest,
        _ => format!("…{rest}"),
    }
}

fn line_start(text: &str) -> String {
    let line = text.split(['\r', '\n']).next().unwrap_or_default();
    let rest: String = line.chars().take(AROUND).collect();
    match rest.len() == line.len() {
        true => rest,
        false => format!("{rest}…"),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use tempfile::{TempDir, tempdir};

    use super::*;
    use crate::alerts::Source;

    // 2026-12-27T13:45:12.214Z
    const AT: u64 = 1_798_379_112_214;
    const PESEL: &str = "90021463827";
    const CARD: &str = "4539 7391 8273 6459";

    fn alert(text: &str) -> Alert {
        let findings = ares_detect::scan(text);
        assert!(!findings.is_empty());
        let mut alert = Alert::new(Source::default(), Action::Exposed, findings);
        alert.at = AT;
        alert.session_id = "s-1".to_owned();
        alert
    }

    fn entry(time: &str, kind: &str, text: &str) -> String {
        let content = json!([{ "type": "tool_result", "content": text }]);
        let entry = json!({ "type": kind, "timestamp": time, "message": { "content": content } });
        format!("{entry}\n")
    }

    fn store(file: &str, lines: &[String]) -> TempDir {
        let dir = tempdir().unwrap();
        let file = dir.path().join("projects/-shop").join(file);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, lines.concat()).unwrap();
        dir
    }

    fn shown(dir: &TempDir, alert: &Alert) -> Vec<String> {
        let found = values(dir.path(), alert).unwrap().into_iter();
        found
            .map(|v| format!("{}[{}]{}", v.before, v.value, v.after))
            .collect()
    }

    #[test]
    fn finds_the_values_of_an_alert() {
        let text = format!("name: Jan\npesel: {PESEL}, ok\ncard {CARD}\n");
        let other = "pesel: 02070803628";
        let lines = [
            entry("2026-12-27T13:20:00.000Z", "user", other),
            entry("2026-12-27T13:45:11.000Z", "assistant", &text),
            entry("2026-12-27T13:45:11.500Z", "user", other),
            entry("2026-12-27T13:45:12.216Z", "user", &text),
        ];
        let expected = [format!("pesel: [{PESEL}], ok"), format!("card [{CARD}]")];
        for file in ["s-1.jsonl", "s-1/subagents/agent-a.jsonl"] {
            assert_eq!(
                shown(&store(file, &lines), &alert(&text)),
                expected,
                "{file}"
            );
        }
    }

    #[test]
    fn also_looks_in_the_details_of_a_result() {
        let text = format!("+const A = {PESEL};");
        let entry = json!({
            "type": "user",
            "timestamp": "2026-12-27T13:45:12.216Z",
            "message": { "content": "ok" },
            "toolUseResult": { "stdout": "ok", "diff": [text] }
        });
        let dir = store("s-1.jsonl", &[entry.to_string()]);
        let expected = [format!("+const A = [{PESEL}];")];
        assert_eq!(shown(&dir, &alert(&format!("a {PESEL}"))), expected);
    }

    #[test]
    fn shows_nothing_when_it_is_not_sure() {
        let text = format!("pesel: {PESEL}");
        let line = |time| [entry(time, "user", &text)];
        let near = store("s-1.jsonl", &line("2026-12-27T13:45:12.216Z"));
        assert_eq!(shown(&near, &alert(&text)).len(), 1);
        let late = store("s-1.jsonl", &line("2026-12-27T13:48:12.216Z"));
        assert!(shown(&late, &alert(&text)).is_empty());
        // Only a part of what was found.
        assert!(shown(&near, &alert(&format!("{text}\ncard {CARD}"))).is_empty());

        let mut other = alert(&text);
        other.session_id = "../-shop/s-1".to_owned();
        assert!(shown(&near, &other).is_empty());
        other = alert(&text);
        other.action = Action::Masked;
        assert!(shown(&near, &other).is_empty());
        other = alert(&text);
        other.app = AppId::Codex;
        assert!(shown(&near, &other).is_empty());
    }

    #[test]
    fn shortens_the_rest_of_the_line() {
        let long = "ż".repeat(70);
        assert_eq!(
            line_end(&format!("x\n{long}")),
            format!("…{}", "ż".repeat(60))
        );
        assert_eq!(
            line_start(&format!("{long}\nx")),
            format!("{}…", "ż".repeat(60))
        );
        assert_eq!(line_start(" a\r\nb"), " a");
    }
}
