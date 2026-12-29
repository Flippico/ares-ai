use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::changed_ms;
use super::reading::{Content, Reading, SentKind, owned, time};
use super::sessions::{Live, Opened};
use crate::files::entries;

const LOG: &str = "events.jsonl";

fn folders(copilot: &Path) -> impl Iterator<Item = (String, PathBuf)> {
    let folders = entries(&copilot.join("session-state"));
    folders.filter_map(|folder| {
        let id = folder.file_name()?.to_str()?.to_owned();
        Some((id, folder))
    })
}

pub fn files(copilot: &Path) -> impl Iterator<Item = (String, PathBuf)> {
    folders(copilot).map(|(id, folder)| (id, folder.join(LOG)))
}

/// A lock names the program that has a session open. It can stay behind when that ends.
pub fn open(copilot: &Path) -> impl Iterator<Item = Opened> {
    folders(copilot).flat_map(|(id, folder)| {
        entries(&folder).filter_map(move |path| {
            let name = path.file_name()?.to_str()?;
            let program = name.strip_prefix("inuse.")?.strip_suffix(".lock")?;
            let live = Live {
                state: None,
                title: None,
                folder: None,
                since: changed_ms(&fs::metadata(&path).ok()?)?,
            };
            Some(Opened {
                program: program.parse().ok()?,
                id: id.clone(),
                live,
            })
        })
    })
}

/// The name of a session is in a file of its own.
pub fn complete(path: &Path, reading: &mut Reading) {
    let about = fs::read_to_string(path.with_file_name("workspace.yaml")).unwrap_or_default();
    let field = |name: &str| {
        let mut lines = about.lines();
        let value = lines.find_map(|line| line.strip_prefix(name)?.strip_prefix(": "))?;
        let value = value.trim().trim_matches(['"', '\'']);
        // The other values are written in a way that needs a real parser.
        (!value.is_empty() && !value.starts_with(['|', '>'])).then(|| value.to_owned())
    };
    reading.title = field("name").or(reading.title.take());
    reading.folder = reading.folder.take().or_else(|| field("cwd"));
}

pub fn read(entry: &Value, reading: &mut Reading) {
    let data = &entry["data"];
    let at = time(&entry["timestamp"]);
    let id = || entry["id"].as_str().unwrap_or_default().to_owned();
    let text = |field: &str| data[field].as_str().unwrap_or_default();
    match entry["type"].as_str().unwrap_or_default() {
        "session.start" => {
            reading.model = owned(&data["selectedModel"]);
            reading.folder = owned(&data["context"]["cwd"]);
        }
        "session.usage_record" => {
            let usage = &data["usage"];
            reading.model = owned(&usage["model"]).or(reading.model.take());
            reading.tokens = usage["inputTokens"].as_u64().or(reading.tokens);
        }
        "user.message" => {
            let sent = owned(&data["transformedContent"]);
            let content = Content {
                text: sent.unwrap_or_else(|| text("content").to_owned()),
                images: 0,
            };
            reading.text(id(), at, SentKind::Prompt, "", content);
        }
        "system.message" | "instruction.update" => {
            let content = Content::of(&data["content"]);
            reading.text(id(), at, SentKind::Added, "instructions", content);
        }
        "tool.execution_start" => {
            reading.call(text("toolCallId"), text("toolName"), &data["arguments"]);
        }
        "tool.execution_complete" => {
            let content = Content::of(&data["result"]["content"]);
            reading.result(id(), at, text("toolCallId"), content);
        }
        _ => {}
    }
}
