use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::log_name;
use super::reading::{Content, Reading, SentKind, is_tagged, owned, time};
use crate::files::entries;

pub fn files(gemini: &Path) -> impl Iterator<Item = (String, PathBuf)> {
    let projects = entries(&gemini.join("tmp"));
    let files = projects.flat_map(|project| entries(&project.join("chats")));
    files.filter_map(|path| Some((log_name(&path)?.to_owned(), path)))
}

/// The folder of a project is in a file next to its conversations.
pub fn complete(path: &Path, reading: &mut Reading) {
    let project = path.parent().and_then(Path::parent);
    let root = project.and_then(|project| fs::read_to_string(project.join(".project_root")).ok());
    let root = root.map(|root| root.trim().to_owned());
    reading.folder = root.filter(|root| !root.is_empty());
}

pub fn read(entry: &Value, reading: &mut Reading) {
    let changes = &entry["$set"];
    if changes.is_object() {
        reading.title = owned(&changes["summary"]).or(reading.title.take());
        for message in changes["messages"].as_array().into_iter().flatten() {
            read(message, reading);
        }
        return;
    }
    reading.session = owned(&entry["sessionId"]).or(reading.session.take());
    let at = time(&entry["timestamp"]);
    let id = entry["id"].as_str().unwrap_or_default();
    match entry["type"].as_str().unwrap_or_default() {
        "user" => {
            let content = Content::of(&entry["content"]);
            // The results of calls are there too, but without a text.
            let kind = match is_tagged(&content.text) {
                true => SentKind::Added,
                false => SentKind::Prompt,
            };
            reading.text(id.to_owned(), at, kind, "", content);
        }
        "gemini" => {
            reading.model = owned(&entry["model"]).or(reading.model.take());
            reading.tokens = entry["tokens"]["input"].as_u64().or(reading.tokens);
            for call in entry["toolCalls"].as_array().into_iter().flatten() {
                let text = |field: &str| call[field].as_str().unwrap_or_default();
                let result = call["result"].as_array().into_iter().flatten();
                let answers = result.map(|part| &part["functionResponse"]["response"]);
                let mut content = Content::default();
                for answer in answers {
                    let answer = answer.get("output").or(answer.get("error"));
                    let part = Content::of(answer.unwrap_or(&Value::Null));
                    content.text.push_str(&part.text);
                    content.images += part.images;
                }
                let answered = Some(time(&call["timestamp"])).filter(|at| *at > 0);
                reading.call(text("id"), text("name"), &call["args"]);
                let id = format!("{id}.{}", text("id"));
                reading.result(id, answered.unwrap_or(at), text("id"), content);
            }
        }
        _ => {}
    }
}
