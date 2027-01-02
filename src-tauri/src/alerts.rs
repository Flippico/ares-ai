use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use std::{process, thread};

use ares_detect::Finding;
use serde::{Deserialize, Serialize};

use crate::apps::AppId;
use crate::done::{self, Done};
use crate::files;

const LOG_FILE: &str = "alerts.jsonl";
const LOCK_FILE: &str = "alerts.lock";
const CLEARED_FILE: &str = "alerts-cleared.json";
const LOCK_ATTEMPTS: u32 = 20;
const LOCK_PAUSE: Duration = Duration::from_millis(50);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Action {
    Warned,
    Blocked,
    Masked,
    /// The AI saw it.
    Exposed,
    /// A rule blocked the call.
    Denied,
    SkillBlocked,
    SkillWarned,
    /// The app waits for the user's answer. Whether they agreed is not known.
    Asked,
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
    /// A message from one agent to another.
    Message,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Source {
    pub kind: SourceKind,
    pub name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Step {
    Sent,
    /// The result of an agent that the caller waited for.
    Answered,
    Arrived,
}

/// The reasons that are no rule.
pub const SECRET: &str = "secret";
pub const PERSONAL_DATA: &str = "personal-data";
pub const UNREADABLE: &str = "unreadable";

/// Who wrote to whom, and what was found. Never the text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Message {
    pub step: Step,
    /// Unknown for the main agent of a session.
    pub from: Option<String>,
    pub to: Option<String>,
    /// `secret`, `personal-data`, `unreadable` or a rule such as `hidden-text`.
    pub reason: String,
}

impl Message {
    /// Someone may be steering an agent, or an agent has seen a credential. When the user was
    /// asked, they know already.
    fn needs_user(&self, action: Action) -> bool {
        if self.reason == SECRET {
            return self.step == Step::Arrived && action != Action::Blocked;
        }
        let is_rule = ![SECRET, PERSONAL_DATA, UNREADABLE].contains(&self.reason.as_str());
        is_rule && (self.step != Step::Sent || action == Action::Blocked)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Alert {
    pub id: String,
    pub at: u64,
    pub project: String,
    pub session_id: String,
    pub action: Action,
    /// Missing in alerts from when Ares AI only supported Claude Code.
    #[serde(default)]
    pub app: AppId,
    /// Missing in alerts from version 0.1, which only checked prompts.
    #[serde(default)]
    pub source: Source,
    /// Empty when the input was too large to check, and for a call that a rule blocked.
    pub findings: Vec<Finding>,
    /// What the AI got instead, one for each finding. Only for [`Action::Masked`], and missing in
    /// alerts from before version 0.9.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub placeholders: Vec<String>,
    /// Fingerprints of the public numbers that the AI saw, see [`crate::real`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prints: Vec<String>,
    /// Why a skill was blocked or needs a look: `new`, `changed`, `new-finding`, `unchecked` or a
    /// rule.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skill_reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<Message>,
    /// The user has dealt with it. The log never decides this, see [`done`].
    #[serde(skip_deserializing)]
    pub done: bool,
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
            app: AppId::default(),
            source,
            findings,
            placeholders: Vec::new(),
            prints: Vec::new(),
            skill_reason: None,
            message: None,
            done: false,
        }
    }

    /// For a skill that needs attention while no session uses it.
    pub fn about_skill(name: &str, reason: String, app: AppId) -> Self {
        let source = Source {
            kind: SourceKind::Skill,
            name: name.to_owned(),
        };
        let mut alert = Self::new(source, Action::SkillWarned, Vec::new());
        alert.app = app;
        alert.skill_reason = Some(reason);
        alert
    }

    /// The AI saw something that the user should replace or check.
    pub fn needs_user(&self) -> bool {
        let is_seen = self.action == Action::Exposed && !self.findings.is_empty();
        let message = self.message.as_ref();
        let is_risk = message.is_some_and(|message| message.needs_user(self.action));
        (is_seen || is_risk) && !self.done
    }

    /// The app waits for the user. A message that is sent in spite of a rule was asked about.
    pub fn is_question(&self) -> bool {
        let is_rule = |message: &Message| {
            let others = [SECRET, PERSONAL_DATA, UNREADABLE];
            message.step == Step::Sent && !others.contains(&message.reason.as_str())
        };
        let is_message = self.message.as_ref().is_some_and(is_rule);
        self.action == Action::Asked || (self.action == Action::Warned && is_message)
    }

    /// The same finding from the same agent in one session.
    fn repeats(&self, other: &Self) -> bool {
        let (Some(own), Some(others)) = (&self.message, &other.message) else {
            return false;
        };
        let is_same =
            (&own.reason, &own.from, own.step) == (&others.reason, &others.from, others.step);
        is_same && self.app == other.app && self.session_id == other.session_id
    }
}

pub fn now() -> u64 {
    let since_epoch = SystemTime::now().duration_since(UNIX_EPOCH);
    since_epoch.map_or(0, |elapsed| elapsed.as_millis() as u64)
}

/// Only public numbers were found: Activity shows them, but nothing interrupts the user.
pub fn is_quiet(findings: &[Finding]) -> bool {
    !findings.is_empty() && findings.iter().all(|finding| finding.kind.is_public())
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

/// The newest alerts, and all older ones that still need the user or tell what was replaced: the app
/// counts those.
pub fn list(dir: &Path, limit: usize) -> io::Result<Vec<Alert>> {
    let done = done::load(dir);
    let mut alerts = parse(&read_log(dir)?);
    alerts.reverse();
    let mut count = 0;
    alerts.retain_mut(|alert| {
        alert.done = done.contains(&alert.id);
        count += 1;
        count <= limit || alert.needs_user() || alert.action == Action::Masked
    });
    Ok(alerts)
}

/// How many alerts still need the user.
pub fn count_open(dir: &Path) -> usize {
    let alerts = list(dir, 0).unwrap_or_default();
    alerts.iter().filter(|alert| alert.needs_user()).count()
}

/// True when the user still has to deal with the same finding, so that an agent that tries again
/// and again can't flood the list.
pub fn is_open_already(dir: &Path, alert: &Alert) -> bool {
    let open = list(dir, 0).unwrap_or_default();
    open.iter().any(|other| alert.repeats(other))
}

/// Leaves the log alone, because a hook can write to it at any moment.
pub fn mark_done(dir: &Path, ids: Vec<String>) -> io::Result<()> {
    done::update(dir, |done| {
        done.extend(ids);
        keep_known(done, &read_log(dir)?);
        Ok(())
    })
}

/// Removes the history, but not what still needs the user. It replaces the file rather than
/// truncating it, so that the watcher sees a new inode.
pub fn clear(dir: &Path) -> io::Result<()> {
    files::ensure_private_dir(dir)?;
    done::update(dir, |done| {
        let _lock = lock_exclusive(dir)?;
        // First, so that a hook that waits for the lock already knows.
        files::replace(&dir.join(CLEARED_FILE), &serde_json::to_vec(&now())?)?;
        let kept = without_history(&read_log(dir)?, 0, done);
        files::replace(&log_path(dir), &kept)?;
        keep_known(done, &kept);
        Ok(())
    })
}

/// When the user last cleared the history.
pub fn cleared_at(dir: &Path) -> Option<u64> {
    files::read_json(&dir.join(CLEARED_FILE)).ok().flatten()
}

/// Keeps the newest lines, and older ones that still need the user.
pub fn without_history(log: &[u8], newest: usize, done: &Done) -> Vec<u8> {
    let lines = log.split_inclusive(|b| *b == b'\n');
    let lines: Vec<&[u8]> = lines.filter(|line| line.ends_with(b"\n")).collect();
    let first_new = lines.len().saturating_sub(newest);
    let lines = lines.into_iter().enumerate();
    let kept = lines.filter(|(index, line)| *index >= first_new || is_open(line, done));
    kept.flat_map(|(_, line)| line.iter().copied()).collect()
}

fn is_open(line: &[u8], done: &Done) -> bool {
    let alert = serde_json::from_slice::<Alert>(line);
    alert.is_ok_and(|alert| alert.needs_user() && !done.contains(&alert.id))
}

fn keep_known(done: &mut Done, log: &[u8]) {
    let known: Done = parse(log).into_iter().map(|alert| alert.id).collect();
    done.retain(|id| known.contains(id));
}

fn read_log(dir: &Path) -> io::Result<Vec<u8>> {
    Ok(files::read_if_exists(&log_path(dir))?.unwrap_or_default())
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
        app: AppId::Claude,
        source: Source::default(),
        findings: ares_detect::scan("PESEL 90021463827"),
        placeholders: Vec::new(),
        prints: Vec::new(),
        skill_reason: None,
        message: None,
        done: false,
    }
}

#[cfg(test)]
pub fn exposed(id: &str) -> Alert {
    let mut alert = sample(id);
    alert.action = Action::Exposed;
    alert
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
    fn loads_alerts_without_a_source_or_app() {
        let mut line = serde_json::to_value(sample("old")).unwrap();
        for field in ["source", "app"] {
            line.as_object_mut().unwrap().remove(field).unwrap();
        }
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

    fn mark(dir: &Path, ids: &[&str]) {
        let ids = ids.iter().map(|id| (*id).to_owned()).collect();
        mark_done(dir, ids).unwrap();
    }

    fn done_ids(dir: &Path) -> Vec<String> {
        done::load(dir).into_iter().collect()
    }

    #[test]
    fn remembers_what_is_done_without_changing_the_log() {
        let dir = tempdir().unwrap();
        for id in ["a", "b"] {
            append(dir.path(), &exposed(id)).unwrap();
        }
        let log = fs::read(log_path(dir.path())).unwrap();
        mark(dir.path(), &["a", "never existed"]);
        mark(dir.path(), &["a"]);
        assert_eq!(fs::read(log_path(dir.path())).unwrap(), log);
        let alerts = list(dir.path(), 10).unwrap();
        let states = alerts.iter().map(|alert| (alert.id.as_str(), alert.done));
        assert_eq!(states.collect::<Vec<_>>(), [("b", false), ("a", true)]);
        assert_eq!(done_ids(dir.path()), ["a"]);
    }

    #[test]
    fn the_log_cannot_say_that_an_alert_is_done() {
        let mut line = serde_json::to_value(exposed("a")).unwrap();
        assert_eq!(line["done"], false);
        line["done"] = serde_json::json!(true);
        assert!(!parse(line.to_string().as_bytes())[0].done);
        line.as_object_mut().unwrap().remove("done").unwrap();
        assert_eq!(parse(line.to_string().as_bytes()), [exposed("a")]);
    }

    #[test]
    fn a_damaged_done_file_means_not_done() {
        let dir = tempdir().unwrap();
        append(dir.path(), &exposed("a")).unwrap();
        mark(dir.path(), &["a"]);
        fs::write(dir.path().join("alerts-done.json"), "[\"a").unwrap();
        assert!(!list(dir.path(), 10).unwrap()[0].done);
        mark(dir.path(), &["a"]);
        assert!(list(dir.path(), 10).unwrap()[0].done);
    }

    #[test]
    fn open_alerts_are_listed_beyond_the_limit() {
        let dir = tempdir().unwrap();
        let mut too_large = exposed("too large");
        too_large.findings.clear();
        for alert in [exposed("open"), exposed("done"), too_large] {
            append(dir.path(), &alert).unwrap();
        }
        for id in ["x", "y", "z"] {
            append(dir.path(), &sample(id)).unwrap();
        }
        mark(dir.path(), &["done"]);
        let alerts = list(dir.path(), 2).unwrap();
        assert_eq!(ids(&alerts), ["z", "y", "open"]);
    }

    #[test]
    fn replaced_values_are_listed_beyond_the_limit() {
        let dir = tempdir().unwrap();
        let mut replaced = sample("replaced");
        replaced.action = Action::Masked;
        for alert in [replaced, sample("old"), sample("new")] {
            append(dir.path(), &alert).unwrap();
        }
        assert_eq!(ids(&list(dir.path(), 1).unwrap()), ["new", "replaced"]);
        assert_eq!(count_open(dir.path()), 0);
        append(dir.path(), &exposed("open")).unwrap();
        assert_eq!(count_open(dir.path()), 1);
        mark(dir.path(), &["open"]);
        clear(dir.path()).unwrap();
        assert!(list(dir.path(), 1).unwrap().is_empty());
    }

    #[test]
    fn clearing_keeps_what_needs_the_user() {
        let dir = tempdir().unwrap();
        clear(dir.path()).unwrap();
        for alert in [exposed("open"), exposed("done"), sample("old")] {
            append(dir.path(), &alert).unwrap();
        }
        mark(dir.path(), &["done", "old"]);
        clear(dir.path()).unwrap();
        assert_eq!(ids(&list(dir.path(), 10).unwrap()), ["open"]);
        assert!(done_ids(dir.path()).is_empty());
        mark(dir.path(), &["open"]);
        clear(dir.path()).unwrap();
        assert!(list(dir.path(), 10).unwrap().is_empty());
        assert!(done_ids(dir.path()).is_empty());
    }

    #[test]
    fn marking_works_while_hooks_write() {
        let dir = tempdir().unwrap();
        append(dir.path(), &exposed("first")).unwrap();
        thread::scope(|scope| {
            scope.spawn(|| {
                for n in 0..100 {
                    append(dir.path(), &exposed(&n.to_string())).unwrap();
                }
            });
            for _ in 0..20 {
                mark(dir.path(), &["first"]);
            }
        });
        mark(dir.path(), &["99"]);
        let alerts = list(dir.path(), 1000).unwrap();
        assert_eq!(alerts.len(), 101);
        let done = alerts.iter().filter(|alert| alert.done).count();
        assert_eq!(done, 2);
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
        assert_eq!(value["app"], "claude");
        assert_eq!(value["done"], false);
        assert_eq!(value["source"]["kind"], "prompt");
        assert_eq!(value["source"]["name"], "");
        assert_eq!(value["findings"][0]["kind"], "pesel");
        let exposed = serde_json::to_value(Action::Exposed).unwrap();
        assert_eq!(exposed, "exposed");
        assert!(value.get("skillReason").is_none());
        assert!(value.get("message").is_none());
        let mut alert = sample("b");
        alert.action = Action::SkillBlocked;
        alert.skill_reason = Some("new".to_owned());
        let value = serde_json::to_value(alert).unwrap();
        assert_eq!(value["action"], "skill-blocked");
        assert_eq!(value["skillReason"], "new");
    }
}
