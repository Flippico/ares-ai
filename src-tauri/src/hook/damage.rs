use std::path::Path;

use serde_json::{Value, json};

use super::call::Call;
use crate::sessions::Session;
use crate::{config, events, notice, policy, skills};

/// Tells the user, once per session, that their settings or rules could not be read.
pub fn add_notice(call: &Call, dir: &Path, output: Option<Value>) -> Option<Value> {
    let event = call.hook_event_name.as_str();
    let mut messages = damage(dir);
    let is_shown = events::ALL.contains(&event) && call.app.shows_messages(event);
    if messages.is_empty() || !is_shown {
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
    let config = config.unwrap_or_default();
    if config.policy && !policy::is_readable(dir) {
        messages.push(notice::DAMAGED_RULES);
    }
    if config.skill_checks && skills::load_approvals(dir).is_err() {
        messages.push(notice::DAMAGED_APPROVALS);
    }
    messages
}
