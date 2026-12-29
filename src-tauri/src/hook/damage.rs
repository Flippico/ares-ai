use std::path::Path;

use ares_license::{Permit, connect_warning};
use serde_json::{Value, json};

use super::call::Call;
use crate::sessions::Session;
use crate::{config, events, notice, policy, skills};

/// Tells the user, once per session, that their settings or rules could not be read, and once a
/// day that Ares AI needs to connect.
pub fn add_notice(
    call: &Call,
    dir: &Path,
    permit: &Permit,
    output: Option<Value>,
) -> Option<Value> {
    if !is_shown(call) {
        return output;
    }
    let messages = damage(dir).into_iter().map(str::to_owned).collect();
    let mut messages = new_in_session(call, dir, messages);
    messages.extend(connect_warning(dir, permit));
    add_messages(output, messages)
}

/// The only thing that happens when the license does not let Ares AI run.
pub fn say_off(call: &Call, dir: &Path, permit: &Permit) -> Option<Value> {
    if !is_shown(call) {
        return None;
    }
    let message = notice::off(permit.decision);
    add_messages(None, new_in_session(call, dir, vec![message]))
}

fn is_shown(call: &Call) -> bool {
    let event = call.hook_event_name.as_str();
    events::ALL.contains(&event) && call.app.shows_messages(event)
}

fn new_in_session(call: &Call, dir: &Path, mut messages: Vec<String>) -> Vec<String> {
    if messages.is_empty() {
        return messages;
    }
    let id = call.session_id.as_deref().unwrap_or_default();
    match Session::open(dir, id) {
        Ok(mut session) => {
            messages.retain(|message| session.is_first_message(message));
            let _ = session.save();
        }
        // Without a session file, once per prompt is better than on every call.
        Err(_) if call.hook_event_name != events::PROMPT => messages.clear(),
        Err(_) => {}
    }
    messages
}

fn add_messages(output: Option<Value>, messages: Vec<String>) -> Option<Value> {
    if messages.is_empty() {
        return output;
    }
    let mut output = output.unwrap_or_else(|| json!({}));
    let first = output["systemMessage"].as_str().map(str::to_owned);
    let all: Vec<String> = first.into_iter().chain(messages).collect();
    output["systemMessage"] = Value::from(all.join("\n"));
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
