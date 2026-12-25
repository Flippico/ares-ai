use serde_json::{Map, Value, json};

use crate::apps::AppId;
use crate::{events, notice};

/// Turns an answer in the format of Claude Code into the one of another app. Returns nothing
/// when the other app has no use for it.
pub fn for_app(app: AppId, event: &str, answer: Value) -> Option<Value> {
    match app {
        AppId::Claude => Some(answer),
        AppId::Codex => Some(for_codex(answer)),
        AppId::Kimi => for_kimi(event, &answer),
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
        replace_output(fields, output, &specific["additionalContext"]);
    } else if specific.contains_key("permissionDecision") {
        fields.insert("hookSpecificOutput".to_owned(), Value::Object(specific));
    }
    answer
}

fn replace_output(fields: &mut Map<String, Value>, output: Value, context: &Value) {
    let context = context.as_str().unwrap_or_default();
    let context = format!("{context} {}", notice::HAS_RUN);
    let specific = json!({
        "hookEventName": events::AFTER_TOOL,
        "additionalContext": context
    });
    fields.insert("decision".to_owned(), Value::from("block"));
    fields.insert("reason".to_owned(), Value::from(text(output)));
    fields.insert("hookSpecificOutput".to_owned(), specific);
}

/// Kimi Code shows a message only for a prompt, and only without a block. After a call it takes
/// nothing but the new output.
fn for_kimi(event: &str, answer: &Value) -> Option<Value> {
    let specific = &answer["hookSpecificOutput"];
    let message = answer["systemMessage"].as_str();
    if let Some(output) = specific.get("updatedToolOutput") {
        let context = specific["additionalContext"].as_str().unwrap_or_default();
        let output = format!("{}\n\n{context}", text(output.clone()));
        return Some(json!({ "hookSpecificOutput": { "updatedToolOutput": output } }));
    }
    let reason = match answer["decision"].as_str() {
        Some("block") => &answer["reason"],
        _ => &specific["permissionDecisionReason"],
    };
    if let Some(reason) = reason.as_str() {
        let reason: Vec<&str> = [reason].into_iter().chain(message).collect();
        return Some(json!({
            "hookSpecificOutput": {
                "permissionDecision": "deny",
                "permissionDecisionReason": reason.join("\n")
            }
        }));
    }
    let message = message.filter(|_| event == events::PROMPT)?;
    Some(json!({ "message": message }))
}

fn text(output: Value) -> String {
    match output {
        Value::String(text) => text,
        other => other.to_string(),
    }
}
