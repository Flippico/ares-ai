use std::path::Path;

use serde_json::{Value, json};

use super::call::Call;
use crate::sessions::Session;
use crate::{config, events, notice, policy};

/// Tells the user, once per session, that their settings or rules could not be read.
pub fn add_notice(call: &Call, dir: &Path, output: Option<Value>) -> Option<Value> {
    let event = call.hook_event_name.as_str();
    let mut messages = damage(dir);
    if messages.is_empty() || !events::ALL.contains(&event) {
        return output;
    }

    let id = call.session_id.as_deref().unwrap_or_default();
    match Session::open(dir, id) {
        Ok(mut session) => {
            messages.retain(|message| session.is_first_message(message));
            let _ = session.save();
        }
        // Without a session file, once per prompt is better than on every call.
        Err(_) if event != events::PROMPT => messages.clear(),
        Err(_) => {}
    }
    if messages.is_empty() {
        return output;
    }

    let mut output = output.unwrap_or_else(|| json!({}));
    let first = output["systemMessage"].as_str();
    let all: Vec<&str> = first.into_iter().chain(messages).collect();
    let all = all.join("\n");
    output["systemMessage"] = Value::from(all);
    Some(output)
}

fn damage(dir: &Path) -> Vec<&'static str> {
    let mut messages = Vec::new();
    let config = config::load(dir);
    if config.is_err() {
        messages.push(notice::DAMAGED_CONFIG);
    }
    if config.unwrap_or_default().policy && !policy::is_readable(dir) {
        messages.push(notice::DAMAGED_RULES);
    }
    messages
}
