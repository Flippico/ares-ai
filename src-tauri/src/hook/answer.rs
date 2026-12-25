use serde_json::{Map, Value, json};

use crate::apps::AppId;
use crate::{events, notice};

/// Turns an answer in the format of Claude Code into the one of another app.
pub fn for_app(app: AppId, answer: Value) -> Value {
    match app {
        AppId::Claude => answer,
        AppId::Codex => for_codex(answer),
    }
}

/// Codex ignores an answer with a field that it does not know, and has no field for a new output.
/// The reason of a block replaces the output instead.
fn for_codex(mut answer: Value) -> Value {
    let Some(fields) = answer.as_object_mut() else {
        return answer;
    };
    let specific = fields.remove("hookSpecificOutput");
    let Some(Value::Object(mut specific)) = specific else {
        return answer;
    };
    if let Some(output) = specific.remove("updatedToolOutput") {
        replace_output(fields, output);
    } else if specific.contains_key("permissionDecision") {
        fields.insert("hookSpecificOutput".to_owned(), Value::Object(specific));
    }
    answer
}

fn replace_output(fields: &mut Map<String, Value>, output: Value) {
    let text = match output {
        Value::String(text) => text,
        other => other.to_string(),
    };
    let context = format!("{} {}", notice::MASKED, notice::HAS_RUN);
    let specific = json!({
        "hookEventName": events::AFTER_TOOL,
        "additionalContext": context
    });
    fields.insert("decision".to_owned(), Value::from("block"));
    fields.insert("reason".to_owned(), Value::from(text));
    fields.insert("hookSpecificOutput".to_owned(), specific);
}
