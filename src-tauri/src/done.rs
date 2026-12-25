use std::collections::BTreeSet;
use std::io;
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use crate::files;

const FILE: &str = "alerts-done.json";

static CHANGING: Mutex<()> = Mutex::new(());

/// The IDs of alerts that the user has dealt with. Only the app writes them, so the hook never
/// waits for this file.
pub type Done = BTreeSet<String>;

/// A missing or damaged file means that nothing is done.
pub fn load(dir: &Path) -> Done {
    files::read_json(&dir.join(FILE)).unwrap_or_default()
}

pub fn update(dir: &Path, change: impl FnOnce(&mut Done) -> io::Result<()>) -> io::Result<()> {
    let _guard = CHANGING.lock().unwrap_or_else(PoisonError::into_inner);
    let before = load(dir);
    let mut done = before.clone();
    change(&mut done)?;
    if done == before {
        return Ok(());
    }
    files::replace(&dir.join(FILE), &serde_json::to_vec(&done)?)
}
