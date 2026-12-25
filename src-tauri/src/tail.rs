use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::os::unix::fs::MetadataExt;
use std::path::PathBuf;

use crate::alerts::{self, Alert};
use crate::files;

/// Follows the alert log and returns each complete line once.
pub struct Tail {
    dir: PathBuf,
    inode: u64,
    offset: u64,
    lines: usize,
}

impl Tail {
    pub fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            inode: 0,
            offset: 0,
            lines: 0,
        }
    }

    pub fn lines(&self) -> usize {
        self.lines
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
        bytes.truncate(complete.map_or(0, |last| last + 1));
        self.offset += bytes.len() as u64;
        self.lines += count_lines(&bytes);
        Ok(alerts::parse(&bytes))
    }

    /// Keeps the newest lines and returns the alerts that arrived since the last poll.
    pub fn trim(&mut self, keep: usize) -> io::Result<Vec<Alert>> {
        let _lock = alerts::lock_exclusive(&self.dir)?;
        let fresh = self.poll()?;
        if self.lines > keep {
            let path = alerts::log_path(&self.dir);
            let bytes = files::read_if_exists(&path)?.unwrap_or_default();
            files::replace(&path, newest_lines(&bytes, keep))?;
            self.poll()?;
        }
        Ok(fresh)
    }

    fn restart(&mut self, inode: u64) {
        self.inode = inode;
        self.offset = 0;
        self.lines = 0;
    }
}

fn count_lines(bytes: &[u8]) -> usize {
    bytes.iter().filter(|b| **b == b'\n').count()
}

fn newest_lines(bytes: &[u8], keep: usize) -> &[u8] {
    let excess = count_lines(bytes).saturating_sub(keep);
    let mut rest = bytes;
    for _ in 0..excess {
        match rest.iter().position(|b| *b == b'\n') {
            Some(end) => rest = &rest[end + 1..],
            None => break,
        }
    }
    rest
}

#[cfg(test)]
mod tests {
    use std::fs::{self, OpenOptions};
    use std::io::Write;

    use tempfile::{TempDir, tempdir};

    use super::*;
    use crate::alerts::{append, clear, list, sample};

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
    fn trims_to_the_newest_without_losing_or_repeating() {
        let (dir, mut tail) = started();
        for id in ["a", "b", "c"] {
            append(dir.path(), &sample(id)).unwrap();
        }
        assert_eq!(tail.trim(2).unwrap().len(), 3);
        assert_eq!(tail.lines(), 2);
        assert!(poll_ids(&mut tail).is_empty());
        let kept = list(dir.path(), 10).unwrap();
        assert_eq!(kept.len(), 2);
        assert_eq!(kept[0].id, "c");
        append(dir.path(), &sample("d")).unwrap();
        assert_eq!(poll_ids(&mut tail), ["d"]);
    }
}
