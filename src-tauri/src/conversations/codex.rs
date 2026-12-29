use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::log_name;
use super::reading::{Content, Reading, SentKind, is_tagged, owned, time};
use crate::files::entries;

const ID_LEN: usize = "00000000-0000-0000-0000-000000000000".len();

/// In a folder for each year, month and day.
pub fn files(codex: &Path) -> impl Iterator<Item = (String, PathBuf)> {
    let days = entries(&codex.join("sessions"))
        .flat_map(|year| entries(&year))
        .flat_map(|month| entries(&month));
    let files = days.flat_map(|day| entries(&day));
    files.filter_map(|path| {
        let name = log_name(&path)?;
        let id = name.get(name.len().checked_sub(ID_LEN)?..)?.to_owned();
        Some((id, path))
    })
}

pub fn read(entry: &Value, reading: &mut Reading) {
    let payload = &entry["payload"];
    let at = time(&entry["timestamp"]);
    let text = |field: &str| payload[field].as_str().unwrap_or_default();
    match (entry["type"].as_str().unwrap_or_default(), text("type")) {
        ("session_meta", _) => {
            reading.provider = owned(&payload["model_provider"]);
            reading.folder = owned(&payload["cwd"]);
            let content = Content::of(&payload["base_instructions"]);
            let id = "instructions".to_owned();
            reading.text(id, at, SentKind::Added, "instructions", content);
        }
        ("turn_context", _) => {
            reading.model = owned(&payload["model"]).or(reading.model.take());
            reading.folder = owned(&payload["cwd"]).or(reading.folder.take());
        }
        ("event_msg", "token_count") => {
            let sent = &payload["info"]["last_token_usage"]["input_tokens"];
            reading.tokens = sent.as_u64().or(reading.tokens);
        }
        ("response_item", "message") if text("role") != "assistant" => {
            for (index, part) in payload["content"]
                .as_array()
                .into_iter()
                .flatten()
                .enumerate()
            {
                let content = Content::of(part);
                let is_own = text("role") == "user" && !is_tagged(&content.text);
                let kind = match is_own && !content.text.starts_with("# AGENTS.md") {
                    true => SentKind::Prompt,
                    false => SentKind::Added,
                };
                let id = format!("{}.{at}.{index}", text("id"));
                reading.text(id, at, kind, "", content);
            }
        }
        ("response_item", "function_call" | "custom_tool_call" | "local_shell_call") => {
            let (tool, input) = call(text("name"), payload);
            reading.call(text("call_id"), &tool, &input);
        }
        ("response_item", "function_call_output" | "custom_tool_call_output") => {
            let call = text("call_id");
            // One call can answer more than once.
            let id = format!("{call}.{at}");
            reading.result(id, at, call, Content::of(&payload["output"]));
        }
        _ => {}
    }
}

/// With the names that Codex has for its hooks.
fn call(name: &str, payload: &Value) -> (String, Value) {
    let input = payload["arguments"].as_str().or(payload["input"].as_str());
    let input = input.unwrap_or_default();
    let fields = serde_json::from_str::<Value>(input).unwrap_or_default();
    match name {
        "exec" | "exec_command" | "shell" | "shell_command" | "" => {
            let command = fields.get("cmd").or(fields.get("command"));
            let command = command.unwrap_or(&payload["action"]["command"]);
            let command = match command {
                // Such as `["bash", "-lc", "ls"]`.
                Value::Array(parts) => parts.last().unwrap_or(&Value::Null),
                command => command,
            };
            ("Bash".to_owned(), json!({ "command": command }))
        }
        "apply_patch" => (name.to_owned(), json!({ "command": input })),
        _ => (name.to_owned(), fields),
    }
}
