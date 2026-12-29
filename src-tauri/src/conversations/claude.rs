use std::borrow::Cow;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::Value;

use super::log_name;
use super::reading::{Content, Reading, SentKind, is_tagged, owned, time};
use super::sessions::{Live, Opened, State};
use crate::claude::store;
use crate::files::entries;

const FILES: [&str; 3] = ["file", "edited_text_file", "compact_file_reference"];

#[derive(Deserialize)]
struct Kind<'l> {
    #[serde(borrow, rename = "type")]
    kind: Option<Cow<'l, str>>,
}

/// Claude Code also stores its requests, in which every message is there once more.
pub fn is_needed(line: &[u8]) -> bool {
    let kind = serde_json::from_slice::<Kind<'_>>(line);
    let kind = kind.ok().and_then(|kind| kind.kind);
    matches!(
        kind.as_deref(),
        Some("user" | "assistant" | "attachment" | "ai-title" | "api-request-route")
    )
}

pub fn files(claude: &Path) -> impl Iterator<Item = (String, PathBuf)> {
    let files = store::project_folders(claude).flat_map(|project| entries(&project));
    files.filter_map(|path| Some((log_name(&path)?.to_owned(), path)))
}

/// The newest agents that helped in a session.
pub fn helpers(path: &Path, most: usize) -> Vec<PathBuf> {
    let folder = store::helper_folder(&path.with_extension(""));
    let files = entries(&folder).filter(|path| log_name(path).is_some());
    let changed = |path: &PathBuf| fs::metadata(path).and_then(|file| file.modified()).ok();
    let mut files: Vec<_> = files.map(|path| (changed(&path), path)).collect();
    files.sort();
    let newest = files.into_iter().rev().take(most);
    newest.map(|(_, path)| path).collect()
}

/// What Claude Code says about the sessions that are open.
pub fn open(claude: &Path) -> impl Iterator<Item = Opened> {
    store::session_files(claude).filter_map(|path| {
        let session = store::read_session(&path)?;
        let program = u32::try_from(session["pid"].as_u64()?).ok()?;
        let state = match session["status"].as_str() {
            Some("busy") => Some(State::Working),
            Some("waiting") => Some(State::Waiting),
            Some(_) => Some(State::Open),
            None => None,
        };
        let live = Live {
            state,
            title: owned(&session["name"]),
            folder: owned(&session["cwd"]),
            since: session["startedAt"].as_u64()?,
        };
        Some(Opened {
            program,
            id: owned(&session["sessionId"])?,
            live,
        })
    })
}

pub fn read(entry: &Value, reading: &mut Reading) {
    let folder = owned(&entry["cwd"]);
    reading.folder = folder.or(reading.folder.take());
    let at = time(&entry["timestamp"]);
    let id = entry["uuid"].as_str().unwrap_or_default();
    let message = &entry["message"];
    match entry["type"].as_str().unwrap_or_default() {
        "ai-title" => reading.title = owned(&entry["aiTitle"]),
        "api-request-route" => reading.provider = owned(&entry["provider"]),
        "assistant" => read_answer(message, reading),
        "attachment" => read_attachment(id, at, entry, reading),
        "user" => {
            let is_added = entry["isMeta"] == true || entry["isCompactSummary"] == true;
            let parts = match &message["content"] {
                Value::Array(parts) => parts.as_slice(),
                text => std::slice::from_ref(text),
            };
            for (index, part) in parts.iter().enumerate() {
                let id = format!("{id}.{index}");
                if part["type"] == "tool_result" {
                    let call = part["tool_use_id"].as_str().unwrap_or_default();
                    reading.result(id, at, call, Content::of(&part["content"]));
                    continue;
                }
                let content = Content::of(part);
                let kind = match is_added || is_tagged(&content.text) {
                    true => SentKind::Added,
                    false => SentKind::Prompt,
                };
                reading.text(id, at, kind, "", content);
            }
        }
        _ => {}
    }
}

fn read_answer(message: &Value, reading: &mut Reading) {
    let model = owned(&message["model"]).filter(|model| !model.starts_with('<'));
    if let Some(model) = model {
        reading.model = Some(model);
        let usage = &message["usage"];
        let sent = [
            "input_tokens",
            "cache_creation_input_tokens",
            "cache_read_input_tokens",
        ];
        let sent = sent.iter().filter_map(|part| usage[part].as_u64()).sum();
        reading.tokens = Some(sent).filter(|sent| *sent > 0).or(reading.tokens);
    }
    for part in message["content"].as_array().into_iter().flatten() {
        if part["type"] == "tool_use" {
            let text = |field: &str| part[field].as_str().unwrap_or_default();
            reading.call(text("id"), text("name"), &part["input"]);
        }
    }
}

/// Only what Claude Code has written out for the model was sent.
fn read_attachment(id: &str, at: u64, entry: &Value, reading: &mut Reading) {
    let attachment = &entry["attachment"];
    let name = attachment["type"].as_str().unwrap_or_default();
    let file = attachment["filename"].as_str();
    let (kind, name) = match file.filter(|_| FILES.contains(&name)) {
        Some(file) => (SentKind::File, file),
        None => (SentKind::Added, name),
    };
    let content = Content::of(&entry["rendered"]);
    reading.text(id.to_owned(), at, kind, name, content);
}
