use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::files;

const FILE: &str = "protection.json";
/// At the start of the app a license can be renewed, and an update can change settings. Neither
/// is worth a notification.
const PATIENCE: Duration = Duration::from_secs(25);

static CHANGING: Mutex<()> = Mutex::new(());

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Memory {
    protected: bool,
    /// macOS asks for permission with the first notification of an app. That must not happen
    /// because of the menu bar.
    has_notified: bool,
}

/// Notices when protection stops, also while Ares AI was not open.
pub struct Stopped {
    file: PathBuf,
    since: Option<Instant>,
}

impl Stopped {
    pub fn new(dir: &Path) -> Self {
        Self {
            file: dir.join(FILE),
            since: None,
        }
    }

    /// True once after protection has stopped, unless the user wanted that or macOS would first
    /// ask whether Ares AI may send notifications.
    pub fn is_news(&mut self, is_protecting: bool, is_wanted: bool, now: Instant) -> bool {
        let _guard = CHANGING.lock().unwrap_or_else(PoisonError::into_inner);
        let memory = load(&self.file);
        if is_protecting || is_wanted || !memory.protected {
            self.since = None;
            self.remember(memory, is_protecting);
            return false;
        }
        let since = *self.since.get_or_insert(now);
        if now.duration_since(since) < PATIENCE {
            return false;
        }
        self.since = None;
        // Better no notification than one every time.
        self.remember(memory, false) && memory.has_notified
    }

    fn remember(&self, memory: Memory, protected: bool) -> bool {
        let next = Memory {
            protected,
            ..memory
        };
        next == memory || save(&self.file, next).is_ok()
    }
}

/// Remembers that macOS has asked the user already.
pub fn has_notified(dir: &Path) {
    let _guard = CHANGING.lock().unwrap_or_else(PoisonError::into_inner);
    let file = dir.join(FILE);
    let memory = load(&file);
    if !memory.has_notified {
        let next = Memory {
            has_notified: true,
            ..memory
        };
        let _ = save(&file, next);
    }
}

fn load(file: &Path) -> Memory {
    files::read_json(file).unwrap_or_default()
}

fn save(file: &Path, memory: Memory) -> io::Result<()> {
    if let Some(dir) = file.parent() {
        files::ensure_private_dir(dir)?;
    }
    files::replace(file, &serde_json::to_vec(&memory)?)
}

#[cfg(test)]
mod tests {
    use tempfile::tempdir;

    use super::*;

    #[test]
    fn tells_once_when_protection_has_stopped_for_a_while() {
        let dir = tempdir().unwrap();
        has_notified(dir.path());
        let start = Instant::now();
        let mut stopped = Stopped::new(dir.path());
        assert!(!stopped.is_news(false, false, start), "it was never on");
        assert!(!stopped.is_news(true, false, start));
        assert!(!stopped.is_news(false, false, start));
        assert!(!stopped.is_news(true, false, start + PATIENCE / 2));
        assert!(!stopped.is_news(false, false, start + PATIENCE));
        assert!(stopped.is_news(false, false, start + PATIENCE * 2));
        assert!(!stopped.is_news(false, false, start + PATIENCE * 4));
    }

    #[test]
    fn remembers_while_the_app_is_closed() {
        let dir = tempdir().unwrap();
        has_notified(dir.path());
        let start = Instant::now();
        Stopped::new(dir.path()).is_news(true, false, start);
        let mut later = Stopped::new(dir.path());
        assert!(!later.is_news(false, false, start));
        assert!(later.is_news(false, false, start + PATIENCE));
        assert!(!Stopped::new(dir.path()).is_news(false, false, start));
    }

    #[test]
    fn is_quiet_when_the_user_did_it_or_macos_would_ask() {
        let dir = tempdir().unwrap();
        let start = Instant::now();
        let mut stopped = Stopped::new(dir.path());
        stopped.is_news(true, false, start);
        assert!(!stopped.is_news(false, false, start));
        assert!(!stopped.is_news(false, false, start + PATIENCE));
        has_notified(dir.path());
        stopped.is_news(true, false, start);
        assert!(!stopped.is_news(false, true, start));
        assert!(!stopped.is_news(false, false, start + PATIENCE));
    }
}
