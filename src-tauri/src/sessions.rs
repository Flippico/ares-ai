use std::collections::{HashMap, HashSet};
use std::fs::{self, DirEntry, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::time::{Duration, SystemTime};

use ares_detect::Kind;
use hmac::{Hmac, KeyInit, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;

use crate::alerts::{Action, Source};
use crate::files;

const DIR: &str = "sessions";
const NAME_KEY: &[u8] = b"ares-session-name";
const MAX_AGE: Duration = Duration::from_secs(30 * 24 * 60 * 60);

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Entry {
    Key(String),
    Mask {
        value: String,
        kind: Kind,
        number: u32,
    },
    Alerted(String),
}

/// What Ares AI remembers about one Claude Code session: a log of keyed hashes, never values.
/// The file stays locked while this exists, so that parallel hooks agree on the numbers.
pub struct Session {
    file: File,
    key: String,
    masks: HashMap<String, (Kind, u32)>,
    last: HashMap<Kind, u32>,
    alerted: HashSet<String>,
    pending: Vec<u8>,
}

impl Session {
    pub fn open(dir: &Path, id: &str) -> io::Result<Self> {
        let folder = dir.join(DIR);
        files::ensure_private_dir(dir)?;
        files::ensure_private_dir(&folder)?;
        let mut options = OpenOptions::new();
        options.read(true).append(true).create(true).mode(0o600);
        let mut file = options.open(folder.join(file_name(id)))?;
        files::lock(&file)?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        let mut session = Self {
            file,
            key: String::new(),
            masks: HashMap::new(),
            last: HashMap::new(),
            alerted: HashSet::new(),
            pending: Vec::new(),
        };
        session.load(&bytes);
        if session.key.is_empty() {
            session.start()?;
            clean(dir);
        } else if !bytes.ends_with(b"\n") {
            session.pending.push(b'\n');
        }
        Ok(session)
    }

    /// `None` for a session that Ares AI has forgotten.
    pub fn existing(dir: &Path, id: &str) -> io::Result<Option<Self>> {
        match dir.join(DIR).join(file_name(id)).try_exists()? {
            true => Self::open(dir, id).map(Some),
            false => Ok(None),
        }
    }

    /// The kind and number of a value that has been replaced before.
    pub fn known_mask(&self, value: &str) -> Option<(Kind, u32)> {
        let value = digest(self.key.as_bytes(), &["mask", value]);
        self.masks.get(&value).copied()
    }

    /// The same value always gets the same kind and number.
    pub fn mask(&mut self, kind: Kind, value: &str) -> (Kind, u32) {
        let value = digest(self.key.as_bytes(), &["mask", value]);
        if let Some(known) = self.masks.get(&value) {
            return *known;
        }
        let number = self.last.get(&kind).map_or(1, |last| last + 1);
        self.add(Entry::Mask {
            value,
            kind,
            number,
        });
        (kind, number)
    }

    /// True only once for the same value, source and action.
    pub fn is_first_alert(&mut self, source: &Source, action: Action, value: &str) -> bool {
        let context = format!("{:?} {action:?}", source.kind);
        let parts = ["alert", &context, &source.name, value];
        let id = digest(self.key.as_bytes(), &parts);
        let first = !self.alerted.contains(&id);
        if first {
            self.add(Entry::Alerted(id));
        }
        first
    }

    /// True only once for the same message.
    pub fn is_first_message(&mut self, message: &str) -> bool {
        let id = digest(self.key.as_bytes(), &["message", message]);
        let first = !self.alerted.contains(&id);
        if first {
            self.add(Entry::Alerted(id));
        }
        first
    }

    pub fn save(mut self) -> io::Result<()> {
        self.file.write_all(&self.pending)?;
        self.file.set_modified(SystemTime::now())
    }

    fn load(&mut self, bytes: &[u8]) {
        for line in bytes.split(|b| *b == b'\n') {
            if let Ok(entry) = serde_json::from_slice(line) {
                self.apply(entry);
            }
        }
    }

    fn start(&mut self) -> io::Result<()> {
        self.file.set_len(0)?;
        self.masks.clear();
        self.last.clear();
        self.alerted.clear();
        self.add(Entry::Key(random_key()?));
        Ok(())
    }

    fn add(&mut self, entry: Entry) {
        if let Ok(line) = serde_json::to_vec(&entry) {
            self.pending.extend(line);
            self.pending.push(b'\n');
        }
        self.apply(entry);
    }

    fn apply(&mut self, entry: Entry) {
        match entry {
            Entry::Key(key) => self.key = key,
            Entry::Mask {
                value,
                kind,
                number,
            } => {
                let last = self.last.entry(kind).or_default();
                *last = number.max(*last);
                self.masks.insert(value, (kind, number));
            }
            Entry::Alerted(id) => {
                self.alerted.insert(id);
            }
        }
    }
}

fn file_name(id: &str) -> String {
    format!("{}.jsonl", digest(NAME_KEY, &[id]))
}

/// Removes the sessions that have not been used for a month.
pub fn clean(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir.join(DIR)) else {
        return;
    };
    for entry in entries.flatten() {
        if is_old(&entry) {
            let _ = fs::remove_file(entry.path());
        }
    }
}

fn is_old(entry: &DirEntry) -> bool {
    let modified = entry.metadata().and_then(|metadata| metadata.modified());
    let age = modified.ok().and_then(|time| time.elapsed().ok());
    age.is_some_and(|age| age > MAX_AGE)
}

pub fn random_key() -> io::Result<String> {
    let mut bytes = [0; 32];
    File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(hex(&bytes))
}

pub fn digest(key: &[u8], parts: &[&str]) -> String {
    let mac = Hmac::<Sha256>::new_from_slice(key);
    let mut mac = mac.expect("HMAC takes a key of any length");
    for part in parts {
        mac.update(part.as_bytes());
        mac.update(&[0]);
    }
    let code = mac.finalize().into_bytes();
    hex(&code[..])
}

fn hex(bytes: &[u8]) -> String {
    let digits = bytes.iter().map(|b| format!("{b:02x}"));
    digits.collect()
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;
    use std::thread;

    use tempfile::tempdir;

    use super::*;

    fn number(dir: &Path, id: &str, value: &str) -> u32 {
        let mut session = Session::open(dir, id).unwrap();
        let (_, number) = session.mask(Kind::GithubToken, value);
        session.save().unwrap();
        number
    }

    fn session_files(dir: &Path) -> Vec<PathBuf> {
        let entries = fs::read_dir(dir.join(DIR)).unwrap();
        entries.map(|entry| entry.unwrap().path()).collect()
    }

    #[test]
    fn a_value_keeps_its_number_within_a_session() {
        let dir = tempdir().unwrap();
        assert_eq!(number(dir.path(), "a", "first"), 1);
        assert_eq!(number(dir.path(), "a", "second"), 2);
        assert_eq!(number(dir.path(), "a", "first"), 1);
        assert_eq!(number(dir.path(), "b", "second"), 1);
    }

    #[test]
    fn each_kind_is_numbered_on_its_own_and_kept() {
        let dir = tempdir().unwrap();
        let mut session = Session::open(dir.path(), "a").unwrap();
        let first = (Kind::GithubToken, 1);
        assert_eq!(session.mask(Kind::GithubToken, "x"), first);
        assert_eq!(session.mask(Kind::NpmToken, "y"), (Kind::NpmToken, 1));
        assert_eq!(session.mask(Kind::GenericSecret, "x"), first);
    }

    #[test]
    fn parallel_hooks_agree_on_the_numbers() {
        let dir = tempdir().unwrap();
        let run = || ["a", "b", "c", "d"].map(|value| number(dir.path(), "s", value));
        let results: Vec<[u32; 4]> = thread::scope(|scope| {
            let hooks: Vec<_> = (0..8).map(|_| scope.spawn(run)).collect();
            let results = hooks.into_iter().map(|hook| hook.join().unwrap());
            results.collect()
        });
        assert!(results.iter().all(|numbers| *numbers == results[0]));
        let distinct: HashSet<u32> = results[0].iter().copied().collect();
        assert_eq!(distinct, HashSet::from([1, 2, 3, 4]));
    }

    #[test]
    fn stores_no_value_and_no_session_id() {
        let dir = tempdir().unwrap();
        number(dir.path(), "../session-id", "plain-value");
        let files = session_files(dir.path());
        assert_eq!(files.len(), 1);
        let stored = fs::read_to_string(&files[0]).unwrap();
        assert!(!stored.contains("plain-value"));
        assert!(!files[0].to_string_lossy().contains("session-id"));
        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&files[0]), 0o600);
        assert_eq!(mode(&dir.path().join(DIR)), 0o700);
    }

    #[test]
    fn hashes_of_a_value_differ_between_sessions() {
        let dir = tempdir().unwrap();
        number(dir.path(), "a", "value");
        number(dir.path(), "b", "value");
        let files = session_files(dir.path());
        let masks: HashSet<String> = files
            .iter()
            .map(|path| fs::read_to_string(path).unwrap())
            .map(|text| text.lines().nth(1).unwrap().to_owned())
            .collect();
        assert_eq!(masks.len(), 2);
    }

    #[test]
    fn survives_a_torn_last_line() {
        let dir = tempdir().unwrap();
        number(dir.path(), "a", "first");
        let path = session_files(dir.path()).remove(0);
        let mut file = OpenOptions::new().append(true).open(path).unwrap();
        file.write_all(b"{\"mask\":{\"va").unwrap();
        assert_eq!(number(dir.path(), "a", "second"), 2);
        assert_eq!(number(dir.path(), "a", "second"), 2);
        assert_eq!(number(dir.path(), "a", "first"), 1);
    }

    #[test]
    fn starts_again_without_a_key() {
        let dir = tempdir().unwrap();
        number(dir.path(), "a", "first");
        let path = session_files(dir.path()).remove(0);
        fs::write(&path, "garbage").unwrap();
        assert_eq!(number(dir.path(), "a", "second"), 1);
        assert_eq!(number(dir.path(), "a", "first"), 2);
    }

    #[test]
    fn alerts_once_per_source_and_action() {
        let dir = tempdir().unwrap();
        let mut session = Session::open(dir.path(), "a").unwrap();
        let prompt = Source::default();
        let other = Source {
            name: "/a".to_owned(),
            ..Source::default()
        };
        assert!(session.is_first_alert(&prompt, Action::Masked, "x"));
        assert!(session.is_first_alert(&prompt, Action::Masked, "y"));
        assert!(session.is_first_alert(&prompt, Action::Exposed, "x"));
        assert!(session.is_first_alert(&other, Action::Masked, "x"));
        session.save().unwrap();
        let mut session = Session::open(dir.path(), "a").unwrap();
        assert!(!session.is_first_alert(&prompt, Action::Masked, "x"));
    }

    #[test]
    fn cleans_up_old_sessions_only() {
        let dir = tempdir().unwrap();
        number(dir.path(), "old", "value");
        let path = session_files(dir.path()).remove(0);
        let file = OpenOptions::new().append(true).open(&path).unwrap();
        let old = SystemTime::now() - MAX_AGE - Duration::from_secs(60);
        file.set_modified(old).unwrap();
        number(dir.path(), "new", "value");
        let left = session_files(dir.path());
        assert_eq!(left.len(), 1);
        assert_ne!(left[0], path);
    }
}
