use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};

use crate::{Decision, Invalid, License, PublicKey, decide, files, verify};

const LICENSE: &str = "license.json";
const SEEN: &str = "license-seen";
const LOCK: &str = "license.lock";
const SEEN_STEP: i64 = 60 * 60;

/// The license of this Mac in the data folder, and the latest time that Ares AI saw.
#[derive(Debug, Clone)]
pub struct Store {
    dir: PathBuf,
    key: PublicKey,
    device_id: String,
}

#[derive(Debug, thiserror::Error)]
pub enum SaveError {
    #[error(transparent)]
    Invalid(#[from] Invalid),
    #[error("the license is older than the saved one")]
    Older,
    #[error(transparent)]
    Io(#[from] io::Error),
}

enum Saved {
    Nothing,
    Damaged,
    License(License),
}

impl Store {
    pub fn new(dir: &Path, key: PublicKey, device_id: &str) -> Self {
        Self {
            dir: dir.to_owned(),
            key,
            device_id: device_id.to_owned(),
        }
    }

    /// Keeps a document exactly as the service sent it, unless the saved one is newer.
    pub fn save(&self, document: &[u8]) -> Result<License, SaveError> {
        let license = verify(document, &self.key, &self.device_id)?;
        files::ensure_private_dir(&self.dir)?;
        let lock = File::create(self.dir.join(LOCK))?;
        lock.lock()?;
        let age = |license: &License| (license.version, license.issued_at);
        let is_news = match self.saved() {
            Saved::License(saved) if age(&license) < age(&saved) => return Err(SaveError::Older),
            Saved::License(saved) => age(&license) > age(&saved),
            Saved::Nothing | Saved::Damaged => true,
        };
        if is_news || self.seen().is_none() {
            // The service knows the time, so this also ends the effect of a clock set forward.
            self.save_seen(license.issued_at, true)?;
        }
        files::replace(&self.dir.join(LICENSE), document, true)?;
        Ok(license)
    }

    /// Whether Ares AI may run at `now`, in seconds since 1970. Reads two small files, and writes
    /// one at most once an hour.
    pub fn decide(&self, now: i64) -> Decision {
        let license = match self.saved() {
            Saved::License(license) => license,
            Saved::Nothing => return Decision::NoLicense,
            Saved::Damaged => return Decision::Damaged,
        };
        let Some(seen) = self.seen() else {
            return Decision::Damaged;
        };
        if now.saturating_sub(seen) >= SEEN_STEP {
            // Without it, only a clock that is set back later stays unnoticed for longer.
            let _ = self.save_seen(now, false);
        }
        decide(&license, now.max(seen).max(license.issued_at))
    }

    fn saved(&self) -> Saved {
        match files::read_if_exists(&self.dir.join(LICENSE)) {
            Ok(None) => Saved::Nothing,
            Ok(Some(document)) => match verify(&document, &self.key, &self.device_id) {
                Ok(license) => Saved::License(license),
                Err(_) => Saved::Damaged,
            },
            Err(_) => Saved::Damaged,
        }
    }

    fn seen(&self) -> Option<i64> {
        let bytes = files::read_if_exists(&self.dir.join(SEEN)).ok()??;
        str::from_utf8(&bytes).ok()?.trim().parse().ok()
    }

    fn save_seen(&self, time: i64, must_survive: bool) -> io::Result<()> {
        let text = time.to_string();
        files::replace(&self.dir.join(SEEN), text.as_bytes(), must_survive)
    }
}
