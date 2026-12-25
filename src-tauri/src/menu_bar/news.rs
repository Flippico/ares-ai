use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::files;

const FILE: &str = "protection.json";
const DAY: u64 = 24 * 60 * 60;
/// At the start of the app a license can be renewed, and an update can change settings. Neither
/// is worth a notification.
const PATIENCE: Duration = Duration::from_secs(25);

static CHANGING: Mutex<()> = Mutex::new(());

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Memory {
    protected: bool,
    /// A notification has said that protection stopped.
    said_stopped: bool,
    /// When a notification last asked to connect, in seconds since 1970.
    warned_at: i64,
    /// macOS asks for permission with the first notification of an app. That must not happen
    /// because of the menu bar.
    has_notified: bool,
}

/// What is worth a notification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum News {
    Stopped,
    WorksAgain,
    MustConnect,
}

#[derive(Clone, Copy)]
pub struct Now {
    pub is_protecting: bool,
    /// The user has just changed protection.
    pub is_wanted: bool,
    pub must_connect: bool,
    pub at: Instant,
    /// In seconds since 1970.
    pub time: i64,
}

/// Notices when protection stops or works again, also while Ares AI was not open.
pub struct Newsroom {
    file: PathBuf,
    stopped_at: Option<Instant>,
}

impl Newsroom {
    pub fn new(dir: &Path) -> Self {
        Self {
            file: dir.join(FILE),
            stopped_at: None,
        }
    }

    /// Tells each change once. Says nothing while macOS would first ask whether Ares AI may send
    /// notifications.
    pub fn next(&mut self, now: Now) -> Option<News> {
        let _guard = CHANGING.lock().unwrap_or_else(PoisonError::into_inner);
        let memory = load(&self.file);
        let mut next = memory;
        let news = self.compare(&mut next, now).filter(|_| memory.has_notified);
        match news {
            Some(News::Stopped) => next.said_stopped = true,
            Some(News::MustConnect) => next.warned_at = now.time,
            Some(News::WorksAgain) | None => {}
        }
        // Better no notification than the same one every time.
        let is_saved = next == memory || save(&self.file, next).is_ok();
        news.filter(|_| is_saved)
    }

    fn compare(&mut self, memory: &mut Memory, now: Now) -> Option<News> {
        if now.is_protecting {
            self.stopped_at = None;
            memory.protected = true;
            let said_stopped = memory.said_stopped;
            memory.said_stopped = false;
            if said_stopped && !now.is_wanted {
                return Some(News::WorksAgain);
            }
            let is_due = now.time.abs_diff(memory.warned_at) >= DAY;
            return (now.must_connect && is_due).then_some(News::MustConnect);
        }
        if now.is_wanted || !memory.protected {
            self.stopped_at = None;
            memory.protected = false;
            memory.said_stopped &= !now.is_wanted;
            return None;
        }
        let since = *self.stopped_at.get_or_insert(now.at);
        if now.at.duration_since(since) < PATIENCE {
            return None;
        }
        self.stopped_at = None;
        memory.protected = false;
        Some(News::Stopped)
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
    use tempfile::{TempDir, tempdir};

    use super::*;

    const TIME: i64 = 1_800_000_000;

    fn on(at: Instant) -> Now {
        Now {
            is_protecting: true,
            is_wanted: false,
            must_connect: false,
            at,
            time: TIME,
        }
    }

    fn off(at: Instant) -> Now {
        Now {
            is_protecting: false,
            ..on(at)
        }
    }

    fn started() -> (TempDir, Newsroom, Instant) {
        let dir = tempdir().unwrap();
        has_notified(dir.path());
        let mut newsroom = Newsroom::new(dir.path());
        let start = Instant::now();
        assert_eq!(newsroom.next(off(start)), None, "it was never on");
        assert_eq!(newsroom.next(on(start)), None);
        (dir, newsroom, start)
    }

    #[test]
    fn tells_once_when_protection_stops_and_works_again() {
        let (_dir, mut newsroom, start) = started();
        assert_eq!(newsroom.next(off(start)), None);
        assert_eq!(newsroom.next(on(start + PATIENCE / 2)), None);
        assert_eq!(newsroom.next(off(start + PATIENCE)), None);
        let stopped = newsroom.next(off(start + PATIENCE * 2));
        assert_eq!(stopped, Some(News::Stopped));
        assert_eq!(newsroom.next(off(start + PATIENCE * 4)), None);
        let again = newsroom.next(on(start + PATIENCE * 5));
        assert_eq!(again, Some(News::WorksAgain));
        assert_eq!(newsroom.next(on(start + PATIENCE * 6)), None);
    }

    #[test]
    fn remembers_while_the_app_is_closed() {
        let (dir, _, start) = started();
        let mut later = Newsroom::new(dir.path());
        assert_eq!(later.next(off(start)), None);
        assert_eq!(later.next(off(start + PATIENCE)), Some(News::Stopped));
        let again = Newsroom::new(dir.path()).next(on(start));
        assert_eq!(again, Some(News::WorksAgain));
    }

    #[test]
    fn is_quiet_about_what_the_user_did() {
        let (_dir, mut newsroom, start) = started();
        let mut wanted = off(start);
        wanted.is_wanted = true;
        assert_eq!(newsroom.next(wanted), None);
        assert_eq!(newsroom.next(off(start + PATIENCE)), None);
        assert_eq!(newsroom.next(on(start)), None);

        newsroom.next(off(start));
        let stopped = newsroom.next(off(start + PATIENCE));
        assert_eq!(stopped, Some(News::Stopped));
        let mut repaired = on(start);
        repaired.is_wanted = true;
        assert_eq!(newsroom.next(repaired), None);
        assert_eq!(newsroom.next(on(start)), None);
    }

    #[test]
    fn asks_to_connect_once_a_day() {
        let (_dir, mut newsroom, start) = started();
        let mut near = on(start);
        near.must_connect = true;
        assert_eq!(newsroom.next(near), Some(News::MustConnect));
        near.time += 23 * 60 * 60;
        assert_eq!(newsroom.next(near), None);
        near.time += 60 * 60;
        assert_eq!(newsroom.next(near), Some(News::MustConnect));
    }

    #[test]
    fn never_makes_macos_ask_for_permission() {
        let dir = tempdir().unwrap();
        let start = Instant::now();
        let mut newsroom = Newsroom::new(dir.path());
        let mut near = on(start);
        near.must_connect = true;
        assert_eq!(newsroom.next(near), None);
        assert_eq!(newsroom.next(off(start)), None);
        assert_eq!(newsroom.next(off(start + PATIENCE)), None);
        assert_eq!(newsroom.next(on(start)), None);
        has_notified(dir.path());
        assert_eq!(newsroom.next(near), Some(News::MustConnect));
    }
}
