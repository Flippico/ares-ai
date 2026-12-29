use std::collections::HashSet;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::os::unix::fs::MetadataExt;
use std::path::PathBuf;

use crate::alerts::{self, Alert};
use crate::{done, files};

/// Follows the alert log and returns each complete line once.
pub struct Tail {
    dir: PathBuf,
    inode: u64,
    offset: u64,
    lines: usize,
    /// The lines that the last trim could not remove.
    kept: usize,
    /// The IDs in the log, because a cleared or trimmed log is read again from the start.
    seen: HashSet<String>,
}

impl Tail {
    pub fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            inode: 0,
            offset: 0,
            lines: 0,
            kept: 0,
            seen: HashSet::new(),
        }
    }

    /// How many lines a trim could remove at most.
    pub fn excess(&self, keep: usize) -> usize {
        self.lines.saturating_sub(keep.max(self.kept))
    }

    pub fn poll(&mut self) -> io::Result<Vec<Alert>> {
        let mut file = match File::open(alerts::log_path(&self.dir)) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                self.restart(0);
                return Ok(Vec::new());
            }
            Err(error) => return Err(error),
        };
        let metadata = file.metadata()?;
        if metadata.ino() != self.inode || metadata.len() < self.offset {
            self.restart(metadata.ino());
        }
        if metadata.len() == self.offset {
            return Ok(Vec::new());
        }

        let mut bytes = Vec::new();
        file.seek(SeekFrom::Start(self.offset))?;
        file.read_to_end(&mut bytes)?;
        let complete = bytes.iter().rposition(|b| *b == b'\n');
        let Some(last) = complete else {
            return Ok(Vec::new());
        };
        bytes.truncate(last + 1);
        let mut alerts = alerts::parse(&bytes);
        let ids: Vec<String> = alerts.iter().map(|alert| alert.id.clone()).collect();
        alerts.retain(|alert| !self.seen.contains(&alert.id));
        if self.offset == 0 {
            self.seen.clear();
        }
        self.seen.extend(ids);
        self.offset += bytes.len() as u64;
        self.lines += count_lines(&bytes);
        Ok(alerts)
    }

    /// Keeps the newest lines and those that still need the user. Returns the alerts that
    /// arrived since the last poll.
    pub fn trim(&mut self, keep: usize) -> io::Result<Vec<Alert>> {
        let _lock = alerts::lock_exclusive(&self.dir)?;
        let mut fresh = self.poll()?;
        if self.lines > keep {
            let path = alerts::log_path(&self.dir);
            let bytes = files::read_if_exists(&path)?.unwrap_or_default();
            let kept = alerts::without_history(&bytes, keep, &done::load(&self.dir));
            files::replace(&path, &kept)?;
            fresh.extend(self.poll()?);
            self.kept = self.lines;
        }
        Ok(fresh)
    }

    fn restart(&mut self, inode: u64) {
        self.inode = inode;
        self.offset = 0;
        self.lines = 0;
        self.kept = 0;
    }
}

fn count_lines(bytes: &[u8]) -> usize {
    bytes.iter().filter(|b| **b == b'\n').count()
}

#[cfg(test)]
mod tests {
    use std::fs::{self, OpenOptions};
    use std::io::Write;

    use tempfile::{TempDir, tempdir};

    use super::*;
    use crate::alerts::{append, clear, exposed, list, mark_done, sample};

    fn started() -> (TempDir, Tail) {
        let dir = tempdir().unwrap();
        append(dir.path(), &sample("old")).unwrap();
        let mut tail = Tail::new(dir.path().to_owned());
        assert_eq!(tail.poll().unwrap().len(), 1);
        (dir, tail)
    }

    fn poll_ids(tail: &mut Tail) -> Vec<String> {
        let alerts = tail.poll().unwrap();
        alerts.into_iter().map(|alert| alert.id).collect()
    }

    #[test]
    fn returns_each_alert_once() {
        let (dir, mut tail) = started();
        assert!(poll_ids(&mut tail).is_empty());
        append(dir.path(), &sample("a")).unwrap();
        append(dir.path(), &sample("b")).unwrap();
        assert_eq!(poll_ids(&mut tail), ["a", "b"]);
        assert!(poll_ids(&mut tail).is_empty());
    }

    #[test]
    fn waits_for_a_partial_line_to_finish() {
        let (dir, mut tail) = started();
        let line = serde_json::to_string(&sample("a")).unwrap();
        let (head, rest) = line.split_at(10);
        let path = alerts::log_path(dir.path());
        let mut log = OpenOptions::new().append(true).open(path).unwrap();
        log.write_all(head.as_bytes()).unwrap();
        assert!(poll_ids(&mut tail).is_empty());
        writeln!(log, "{rest}").unwrap();
        assert_eq!(poll_ids(&mut tail), ["a"]);
    }

    #[test]
    fn follows_the_log_after_clearing() {
        let (dir, mut tail) = started();
        clear(dir.path()).unwrap();
        append(dir.path(), &sample("a")).unwrap();
        assert_eq!(poll_ids(&mut tail), ["a"]);
    }

    #[test]
    fn follows_the_log_after_truncation_and_removal() {
        let (dir, mut tail) = started();
        let path = alerts::log_path(dir.path());
        fs::write(&path, "").unwrap();
        assert!(poll_ids(&mut tail).is_empty());
        append(dir.path(), &sample("a")).unwrap();
        assert_eq!(poll_ids(&mut tail), ["a"]);
        fs::remove_file(&path).unwrap();
        assert!(poll_ids(&mut tail).is_empty());
        append(dir.path(), &sample("b")).unwrap();
        assert_eq!(poll_ids(&mut tail), ["b"]);
    }

    #[test]
    fn does_not_repeat_what_clearing_keeps() {
        let (dir, mut tail) = started();
        append(dir.path(), &exposed("open")).unwrap();
        assert_eq!(poll_ids(&mut tail), ["open"]);
        clear(dir.path()).unwrap();
        append(dir.path(), &sample("new")).unwrap();
        assert_eq!(poll_ids(&mut tail), ["new"]);
        clear(dir.path()).unwrap();
        assert!(poll_ids(&mut tail).is_empty());
        assert_eq!(list(dir.path(), 10).unwrap().len(), 1);
    }

    #[test]
    fn trimming_keeps_what_needs_the_user() {
        let (dir, mut tail) = started();
        for alert in [exposed("open"), exposed("done"), sample("a"), sample("b")] {
            append(dir.path(), &alert).unwrap();
        }
        mark_done(dir.path(), vec!["done".to_owned()]).unwrap();
        assert_eq!(tail.trim(1).unwrap().len(), 4);
        let kept = list(dir.path(), 10).unwrap();
        assert_eq!(kept.len(), 2);
        assert_eq!((kept[0].id.as_str(), kept[1].id.as_str()), ("b", "open"));
        assert_eq!(tail.excess(1), 0);
        append(dir.path(), &sample("c")).unwrap();
        assert_eq!(poll_ids(&mut tail), ["c"]);
        assert_eq!(tail.excess(1), 1);
    }

    #[test]
    fn trims_to_the_newest_without_losing_or_repeating() {
        let (dir, mut tail) = started();
        for id in ["a", "b", "c"] {
            append(dir.path(), &sample(id)).unwrap();
        }
        assert_eq!(tail.trim(2).unwrap().len(), 3);
        assert_eq!(tail.lines, 2);
        assert!(poll_ids(&mut tail).is_empty());
        let kept = list(dir.path(), 10).unwrap();
        assert_eq!(kept.len(), 2);
        assert_eq!(kept[0].id, "c");
        append(dir.path(), &sample("d")).unwrap();
        assert_eq!(poll_ids(&mut tail), ["d"]);
    }
}
