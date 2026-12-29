use std::cmp::Reverse;
use std::collections::HashMap;
use std::fs::OpenOptions;
use std::io;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

use ares_policy::{Target, TargetKind};
use serde::{Deserialize, Serialize};

use crate::apps::AppId;
use crate::{alerts, files};

const FILE: &str = "usage.json";
const LOCK_FILE: &str = "usage.lock";
const MAX_PER_KIND: usize = 200;

/// Something that an app used. For a service, `origin` says where it was set up.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Use {
    pub target: Target,
    #[serde(default)]
    pub origin: String,
    /// Missing in entries from when Ares AI only supported Claude Code.
    #[serde(default)]
    pub app: AppId,
}

#[derive(Serialize, Deserialize)]
struct Entry {
    #[serde(flatten)]
    used: Use,
    last: u64,
    count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Seen {
    pub target: Target,
    pub last_used: u64,
    pub count: u64,
    pub apps: Vec<AppId>,
}

pub fn record(dir: &Path, uses: Vec<Use>) -> io::Result<()> {
    files::ensure_private_dir(dir)?;
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(false);
    let lock = options.mode(0o600).open(dir.join(LOCK_FILE))?;
    files::lock(&lock)?;

    let mut entries = load(dir)?;
    let last = alerts::now();
    for used in uses {
        match entries.iter_mut().find(|entry| entry.used == used) {
            Some(entry) => {
                entry.last = last;
                entry.count = entry.count.saturating_add(1);
            }
            None => entries.push(Entry {
                used,
                last,
                count: 1,
            }),
        }
    }
    keep_newest(&mut entries);
    files::replace_fast(&dir.join(FILE), &serde_json::to_vec(&entries)?)
}

/// When an app last used something, as far as Ares AI has seen it.
pub fn last_used(dir: &Path, app: AppId) -> Option<u64> {
    let entries = load(dir).unwrap_or_default().into_iter();
    let own = entries.filter(|entry| entry.used.app == app);
    own.map(|entry| entry.last).max()
}

/// An unreadable folder counts as known: a fault in Ares AI must not cause endless questions.
pub fn is_known(dir: &Path, used: &Use) -> bool {
    match load(dir) {
        Ok(entries) => entries.iter().any(|entry| entry.used == *used),
        Err(_) => true,
    }
}

/// The newest first. What several apps used, or a service that was set up in several
/// places, is listed once.
pub fn list(dir: &Path) -> io::Result<Vec<Seen>> {
    let mut seen: Vec<Seen> = Vec::new();
    for entry in load(dir)? {
        let target = entry.used.target;
        match seen.iter_mut().find(|seen| seen.target == target) {
            Some(seen) => {
                seen.last_used = seen.last_used.max(entry.last);
                seen.count = seen.count.saturating_add(entry.count);
                if !seen.apps.contains(&entry.used.app) {
                    seen.apps.push(entry.used.app);
                    seen.apps.sort_unstable();
                }
            }
            None => seen.push(Seen {
                target,
                last_used: entry.last,
                count: entry.count,
                apps: vec![entry.used.app],
            }),
        }
    }
    seen.sort_by_key(|seen| Reverse(seen.last_used));
    Ok(seen)
}

/// Starts again after a damaged file.
fn load(dir: &Path) -> io::Result<Vec<Entry>> {
    let bytes = files::read_if_exists(&dir.join(FILE))?.unwrap_or_default();
    Ok(serde_json::from_slice(&bytes).unwrap_or_default())
}

fn keep_newest(entries: &mut Vec<Entry>) {
    entries.sort_by_key(|entry| Reverse(entry.last));
    let mut counts: HashMap<TargetKind, usize> = HashMap::new();
    entries.retain(|entry| {
        let count = counts.entry(entry.used.target.kind).or_default();
        *count += 1;
        *count <= MAX_PER_KIND
    });
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::thread;

    use tempfile::tempdir;

    use super::*;

    fn used(kind: TargetKind, name: &str, origin: &str) -> Use {
        Use {
            target: Target::new(kind, name),
            origin: origin.to_owned(),
            app: AppId::Claude,
        }
    }

    fn program(name: &str) -> Use {
        used(TargetKind::Command, name, "")
    }

    #[test]
    fn counts_in_parallel() {
        let dir = tempdir().unwrap();
        thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| {
                    for _ in 0..10 {
                        record(dir.path(), vec![program("curl"), program("ls")]).unwrap();
                    }
                });
            }
        });
        let seen = list(dir.path()).unwrap();
        assert_eq!(seen.len(), 2);
        assert!(seen.iter().all(|seen| seen.count == 80));
        let metadata = fs::metadata(dir.path().join(FILE)).unwrap();
        assert_eq!(metadata.permissions().mode() & 0o777, 0o600);
    }

    #[test]
    fn a_service_is_new_in_every_place_but_listed_once() {
        let dir = tempdir().unwrap();
        let user = used(TargetKind::Server, "slack", "user");
        let project = used(TargetKind::Server, "slack", "project");
        assert!(!is_known(dir.path(), &user));
        record(dir.path(), vec![user.clone()]).unwrap();
        assert!(is_known(dir.path(), &user));
        assert!(!is_known(dir.path(), &project));
        record(dir.path(), vec![project]).unwrap();
        let seen = list(dir.path()).unwrap();
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0].count, 2);
    }

    #[test]
    fn remembers_which_apps_used_something() {
        let dir = tempdir().unwrap();
        let old = r#"[{ "target": { "kind": "command", "name": "ls" }, "last": 1, "count": 2 }]"#;
        fs::write(dir.path().join(FILE), old).unwrap();
        assert!(is_known(dir.path(), &program("ls")));
        let mut other = program("ls");
        other.app = AppId::Codex;
        assert!(!is_known(dir.path(), &other));
        record(dir.path(), vec![other]).unwrap();
        let seen = list(dir.path()).unwrap();
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0].count, 3);
        assert_eq!(seen[0].apps, [AppId::Claude, AppId::Codex]);
        assert_eq!(last_used(dir.path(), AppId::Claude), Some(1));
        assert_eq!(last_used(dir.path(), AppId::Kimi), None);
    }

    #[test]
    fn many_programs_do_not_push_out_a_service() {
        let dir = tempdir().unwrap();
        let slack = used(TargetKind::Server, "slack", "user");
        record(dir.path(), vec![slack.clone()]).unwrap();
        let programs = (0..500).map(|n| program(&format!("tool{n}")));
        record(dir.path(), programs.collect()).unwrap();
        assert!(is_known(dir.path(), &slack));
        assert_eq!(list(dir.path()).unwrap().len(), MAX_PER_KIND + 1);
    }

    #[test]
    fn starts_again_after_a_damaged_file() {
        let dir = tempdir().unwrap();
        fs::write(dir.path().join(FILE), "[{").unwrap();
        assert!(list(dir.path()).unwrap().is_empty());
        record(dir.path(), vec![program("ls")]).unwrap();
        assert_eq!(list(dir.path()).unwrap().len(), 1);
    }

    #[test]
    fn serialises_for_the_frontend() {
        let dir = tempdir().unwrap();
        record(dir.path(), vec![program("ls")]).unwrap();
        let value = serde_json::to_value(list(dir.path()).unwrap()).unwrap();
        assert_eq!(value[0]["target"]["kind"], "command");
        assert_eq!(value[0]["target"]["name"], "ls");
        assert_eq!(value[0]["count"], 1);
        assert!(value[0]["lastUsed"].is_u64());
        assert_eq!(value[0]["apps"], serde_json::json!(["claude"]));
    }
}
