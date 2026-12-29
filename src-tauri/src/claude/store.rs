//! Where Claude Code keeps its conversations and the sessions that are open.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::files::entries;

/// The folder, next to a conversation, for the agents that helped in it.
pub const HELPERS: &str = "subagents";
const SESSIONS: &str = "sessions";

pub fn project_folders(claude: &Path) -> impl Iterator<Item = PathBuf> + use<> {
    entries(&claude.join("projects"))
}

/// `session` is the path of its conversation without `.jsonl`.
pub fn helper_folder(session: &Path) -> PathBuf {
    session.join(HELPERS)
}

/// Claude Code has a small file for every session that is open.
pub fn session_files(claude: &Path) -> impl Iterator<Item = PathBuf> + use<> {
    let files = entries(&claude.join(SESSIONS));
    files.filter(|path| path.extension().is_some_and(|kind| kind == "json"))
}

/// The file of the session that this program has open.
pub fn session_file(claude: &Path, program: u32) -> PathBuf {
    claude.join(SESSIONS).join(format!("{program}.json"))
}

pub fn read_session(path: &Path) -> Option<Value> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}
