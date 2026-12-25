use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use std::{process, thread};

use ares_detect::Finding;
use serde::{Deserialize, Serialize};

use crate::files;

const LOG_FILE: &str = "alerts.jsonl";
const LOCK_FILE: &str = "alerts.lock";
const LOCK_ATTEMPTS: u32 = 20;
const LOCK_PAUSE: Duration = Duration::from_millis(50);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Action {
    Warned,
    Blocked,
    Masked,
    /// Claude saw it.
    Exposed,
    /// A rule blocked the call.
    Denied,
    SkillBlocked,
    SkillWarned,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SourceKind {
    #[default]
    Prompt,
    File,
    Command,
    Tool,
    Skill,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Source {
    pub kind: SourceKind,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Alert {
    pub id: String,
    pub at: u64,
    pub project: String,
    pub session_id: String,
    pub action: Action,
    /// Missing in alerts from version 0.1, which only checked prompts.
    #[serde(default)]
    pub source: Source,
    /// Empty when the input was too large to check, and for a call that a rule blocked.
    pub findings: Vec<Finding>,
    /// Why a skill was blocked: `new`, `changed`, `new-finding`, `unchecked` or a rule.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skill_reason: Option<String>,
}

static SEQUENCE: AtomicU32 = AtomicU32::new(0);

impl Alert {
    pub fn new(source: Source, action: Action, findings: Vec<Finding>) -> Self {
        let at = now();
        let sequence = SEQUENCE.fetch_add(1, Ordering::Relaxed);
        Self {
            id: format!("{at}-{}-{sequence}", process::id()),
            at,
            project: String::new(),
            session_id: String::new(),
            action,
            source,
            findings,
            skill_reason: None,
        }
    }

    /// For a skill that needs attention while no session uses it.
    pub fn about_skill(name: &str, reason: String) -> Self {
        let source = Source {
            kind: SourceKind::Skill,
            name: name.to_owned(),
        };
        let mut alert = Self::new(source, Action::SkillWarned, Vec::new());
        alert.skill_reason = Some(reason);
        alert
    }
}

pub fn now() -> u64 {
    let since_epoch = SystemTime::now().duration_since(UNIX_EPOCH);
    since_epoch.map_or(0, |elapsed| elapsed.as_millis() as u64)
}

pub fn log_path(dir: &Path) -> PathBuf {
    dir.join(LOG_FILE)
}

pub fn append(dir: &Path, alert: &Alert) -> io::Result<()> {
    files::ensure_private_dir(dir)?;
    let mut line = serde_json::to_vec(alert)?;
    line.push(b'\n');
    let _lock = open_lock(dir).inspect(wait_for_app);
    let mut options = OpenOptions::new();
    let mut log = options
        .append(true)
        .create(true)
        .mode(0o600)
        .open(log_path(dir))?;
    log.write_all(&line)
}

pub fn list(dir: &Path, limit: usize) -> io::Result<Vec<Alert>> {
    let bytes = files::read_if_exists(&log_path(dir))?.unwrap_or_default();
    let mut alerts = parse(&bytes);
    alerts.reverse();
    alerts.truncate(limit);
    Ok(alerts)
}

/// Replaces the file rather than truncating it, so that the watcher sees a new inode.
pub fn clear(dir: &Path) -> io::Result<()> {
    files::ensure_private_dir(dir)?;
    let _lock = lock_exclusive(dir)?;
    files::replace(&log_path(dir), b"")
}

pub fn parse(bytes: &[u8]) -> Vec<Alert> {
    let lines = bytes.split(|b| *b == b'\n');
    lines
        .filter_map(|line| serde_json::from_slice(line).ok())
        .collect()
}

pub fn lock_exclusive(dir: &Path) -> io::Result<File> {
    let lock = open_lock(dir)?;
    lock.lock()?;
    Ok(lock)
}

fn open_lock(dir: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(false);
    options.mode(0o600);
    options.open(dir.join(LOCK_FILE))
}

/// Gives up after a second: a stuck app must not cost the user an alert.
fn wait_for_app(lock: &File) {
    for _ in 0..LOCK_ATTEMPTS {
        if lock.try_lock_shared().is_ok() {
            return;
        }
        thread::sleep(LOCK_PAUSE);
    }
}

#[cfg(test)]
pub fn sample(id: &str) -> Alert {
    Alert {
        id: id.to_owned(),
        at: 1,
        project: "shop".to_owned(),
        session_id: "s1".to_owned(),
        action: Action::Warned,
        source: Source::default(),
        findings: ares_detect::scan("PESEL 44051401359"),
        skill_reason: None,
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    use tempfile::tempdir;

    use super::*;

    fn ids(alerts: &[Alert]) -> Vec<&str> {
        alerts.iter().map(|alert| alert.id.as_str()).collect()
    }

    #[test]
    fn lists_newest_first_up_to_the_limit() {
        let dir = tempdir().unwrap();
        for id in ["a", "b", "c"] {
            append(dir.path(), &sample(id)).unwrap();
        }
        let alerts = list(dir.path(), 2).unwrap();
        assert_eq!(ids(&alerts), ["c", "b"]);
    }

    #[test]
    fn skips_corrupt_lines() {
        let dir = tempdir().unwrap();
        append(dir.path(), &sample("a")).unwrap();
        let path = log_path(dir.path());
        let mut bytes = fs::read(&path).unwrap();
        bytes.extend_from_slice(b"{\"id\": 1\n\xff\xfe\n\n");
        fs::write(&path, bytes).unwrap();
        append(dir.path(), &sample("b")).unwrap();
        let alerts = list(dir.path(), 10).unwrap();
        assert_eq!(ids(&alerts), ["b", "a"]);
    }

    #[test]
    fn loads_alerts_without_a_source() {
        let mut line = serde_json::to_value(sample("old")).unwrap();
        line.as_object_mut().unwrap().remove("source").unwrap();
        let alerts = parse(line.to_string().as_bytes());
        assert_eq!(alerts, [sample("old")]);
        let shown = serde_json::to_value(&alerts[0]).unwrap();
        let expected = serde_json::json!({ "kind": "prompt", "name": "" });
        assert_eq!(shown["source"], expected);
    }

    #[test]
    fn log_is_private() {
        let dir = tempdir().unwrap();
        append(dir.path(), &sample("a")).unwrap();
        let metadata = fs::metadata(log_path(dir.path())).unwrap();
        assert_eq!(metadata.permissions().mode() & 0o777, 0o600);
    }

    #[test]
    fn clears_the_log() {
        let dir = tempdir().unwrap();
        append(dir.path(), &sample("a")).unwrap();
        clear(dir.path()).unwrap();
        assert!(list(dir.path(), 10).unwrap().is_empty());
    }

    #[test]
    fn concurrent_appends_do_not_interleave() {
        let dir = tempdir().unwrap();
        thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| {
                    for _ in 0..25 {
                        append(dir.path(), &sample("a")).unwrap();
                    }
                });
            }
        });
        assert_eq!(list(dir.path(), 1000).unwrap().len(), 200);
    }

    #[test]
    fn serialises_for_the_frontend() {
        let value = serde_json::to_value(sample("a")).unwrap();
        assert_eq!(value["sessionId"], "s1");
        assert_eq!(value["action"], "warned");
        assert_eq!(value["source"]["kind"], "prompt");
        assert_eq!(value["source"]["name"], "");
        assert_eq!(value["findings"][0]["kind"], "pesel");
        let exposed = serde_json::to_value(Action::Exposed).unwrap();
        assert_eq!(exposed, "exposed");
        assert!(value.get("skillReason").is_none());
        let mut alert = sample("b");
        alert.action = Action::SkillBlocked;
        alert.skill_reason = Some("new".to_owned());
        let value = serde_json::to_value(alert).unwrap();
        assert_eq!(value["action"], "skill-blocked");
        assert_eq!(value["skillReason"], "new");
    }
}
