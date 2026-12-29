//! What the AI tools have sent to their providers, read from the conversations that the tools
//! themselves store on this Mac. Ares AI keeps nothing of it, and shows no sensitive value.

mod claude;
mod codex;
mod copilot;
mod gemini;
mod hidden;
mod process;
mod reading;
mod sent;
mod sessions;
#[cfg(test)]
mod tests;

use std::fs::{self, Metadata};
use std::io;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde_json::Value;

use crate::apps::AppId;
use crate::policy::Places;
use reading::Reading;

pub use hidden::Text;
pub use sent::{Items, items, text};
pub use sessions::{Cache, Sessions, list};

struct Conversation {
    app: AppId,
    id: String,
    path: PathBuf,
    changed: u64,
    len: u64,
}

impl Conversation {
    /// `None` when there is no file.
    fn at(app: AppId, id: String, path: PathBuf) -> Option<Self> {
        let metadata = fs::metadata(&path).ok()?;
        Some(Self {
            app,
            id,
            path,
            changed: changed_ms(&metadata).unwrap_or(0),
            len: metadata.len(),
        })
    }
}

fn conversations(places: &Places) -> impl Iterator<Item = Conversation> {
    let of = |app| move |(id, path)| (app, id, path);
    let claude = claude::files(&places.claude).map(of(AppId::Claude));
    let codex = codex::files(&places.codex).map(of(AppId::Codex));
    let copilot = copilot::files(&places.copilot).map(of(AppId::Copilot));
    let gemini = gemini::files(&places.gemini).map(of(AppId::Gemini));
    let files = claude.chain(codex).chain(copilot).chain(gemini);
    files.filter_map(|(app, id, path)| Conversation::at(app, id, path))
}

/// When a file was last written, in milliseconds since 1970.
fn changed_ms(metadata: &Metadata) -> Option<u64> {
    let since = metadata.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    Some(u64::try_from(since.as_millis()).unwrap_or(u64::MAX))
}

/// Reads the end of a conversation, and its first line, which often says where it runs.
fn read(app: AppId, path: &Path, most: u64) -> io::Result<Reading> {
    let lines = reading::Lines::open(path, most)?;
    let mut reading = Reading::new(app);
    reading.is_part = lines.is_part;
    let read: fn(&Value, &mut Reading) = match app {
        AppId::Codex => codex::read,
        AppId::Copilot => copilot::read,
        AppId::Gemini => gemini::read,
        _ => claude::read,
    };
    for line in lines.iter() {
        let is_needed = app != AppId::Claude || claude::is_needed(line);
        if is_needed && let Ok(entry) = serde_json::from_slice(line) {
            read(&entry, &mut reading);
        }
    }
    Ok(reading)
}

/// The name of a file without `.jsonl`.
fn log_name(path: &Path) -> Option<&str> {
    path.file_name()?.to_str()?.strip_suffix(".jsonl")
}
