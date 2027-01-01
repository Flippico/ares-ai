//! Public numbers, such as a NIP, that the user has called real. Ares AI replaces only these. It
//! keeps a fingerprint with its own random key for each, never the number.

use std::collections::BTreeMap;
use std::io;
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use crate::alerts::Alert;
use crate::files;
use crate::sessions::{digest, random_key};

const FILE: &str = "real-values.json";
/// A long list of companies is no reason for a long alert.
pub const MAX_PRINTS: usize = 50;

static CHANGING: Mutex<()> = Mutex::new(());

/// The fingerprints of each alert that the user has answered. Only the app writes them.
#[derive(Default)]
pub struct Real(BTreeMap<String, Vec<String>>);

impl Real {
    /// A missing or damaged file means that nothing was called real.
    pub fn load(dir: &Path) -> Self {
        Self(files::read_json(&dir.join(FILE)).unwrap_or_default())
    }

    pub fn has(&self, value: &str) -> bool {
        let value = plain(value);
        self.0.values().flatten().any(|known| {
            let key = known.split(':').next().unwrap_or_default();
            *known == with_key(key, &value)
        })
    }

    pub fn len(&self) -> usize {
        self.0.values().map(Vec::len).sum()
    }
}

pub fn print(value: &str) -> io::Result<String> {
    Ok(with_key(&random_key()?, &plain(value)))
}

/// The same number can be written with or without dashes.
fn plain(value: &str) -> String {
    value.chars().filter(char::is_ascii_digit).collect()
}

fn with_key(key: &str, value: &str) -> String {
    format!("{key}:{}", digest(key.as_bytes(), &["real", value]))
}

/// Returns false when not every public number of the alert is known, so some will not be replaced.
/// `find` looks for the numbers when the alert has no fingerprints, as before version 0.9.
pub fn remember(dir: &Path, alert: &Alert, find: impl FnOnce() -> Vec<String>) -> io::Result<bool> {
    let public = alert.findings.iter().filter(|f| f.kind.is_public()).count();
    if public == 0 {
        return Ok(true);
    }
    let mut prints = alert.prints.clone();
    if prints.is_empty() {
        let values = find().into_iter().take(MAX_PRINTS);
        prints = values
            .map(|value| print(&value))
            .collect::<io::Result<_>>()?;
    }
    let has_all = prints.len() >= public;
    if !prints.is_empty() {
        update(dir, |real| {
            real.insert(alert.id.clone(), prints);
        })?;
    }
    Ok(has_all)
}

pub fn forget(dir: &Path, id: &str) -> io::Result<()> {
    update(dir, |real| {
        real.remove(id);
    })
}

pub fn forget_all(dir: &Path) -> io::Result<()> {
    update(dir, BTreeMap::clear)
}

fn update(dir: &Path, change: impl FnOnce(&mut BTreeMap<String, Vec<String>>)) -> io::Result<()> {
    let _guard = CHANGING.lock().unwrap_or_else(PoisonError::into_inner);
    files::ensure_private_dir(dir)?;
    let mut real = Real::load(dir).0;
    change(&mut real);
    files::replace(&dir.join(FILE), &serde_json::to_vec(&real)?)
}
