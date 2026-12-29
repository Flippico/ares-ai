use serde_json::{Map, Value, json};

use crate::apps::AppId;
use crate::{events, notice};

/// Turns an answer in the format of Claude Code into the one of another app. Returns nothing
/// when the other app has no use for it.
pub fn for_app(app: AppId, event: &str, answer: Value) -> Option<Value> {
    match app {
        // The plugin for opencode is ours, and reads the same format.
        AppId::Claude | AppId::Opencode => Some(answer),
        AppId::Codex => Some(for_codex(answer)),
        AppId::Kimi => for_kimi(event, &answer),
        AppId::Gemini => Some(for_gemini(answer)),
        AppId::Copilot => for_copilot(event, answer),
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
    } else if let Some(context) = specific.get("additionalContext") {
        let specific = json!({
            "hookEventName": specific["hookEventName"],
            "additionalContext": context
        });
        fields.insert("hookSpecificOutput".to_owned(), specific);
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

/// Gemini CLI has one way to block for every event. After a call, the reason replaces the output.
fn for_gemini(mut answer: Value) -> Value {
    let specific = answer["hookSpecificOutput"].take();
    let reason = match specific.get("updatedToolOutput") {
        Some(output) => {
            let context = specific["additionalContext"].as_str().unwrap_or_default();
            let output = text(output.clone());
            Some(format!("{output}\n\n{context} {}", notice::HAS_RUN))
        }
        None => block_reason(&answer, &specific).map(str::to_owned),
    };
    let mut fields = Map::new();
    if let Some(message) = answer.get("systemMessage") {
        fields.insert("systemMessage".to_owned(), message.clone());
    }
    if let Some(reason) = reason {
        fields.insert("decision".to_owned(), Value::from("deny"));
        fields.insert("reason".to_owned(), Value::from(reason));
    } else if let Some(context) = specific.get("additionalContext") {
        let specific = json!({ "additionalContext": context });
        fields.insert("hookSpecificOutput".to_owned(), specific);
    }
    Value::Object(fields)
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
    if let Some(reason) = block_reason(answer, specific) {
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

/// Copilot shows no messages. The older harness in VS Code runs the same hooks, and reads a
/// decision only in the format of Claude Code, so that one is there twice.
fn for_copilot(event: &str, mut answer: Value) -> Option<Value> {
    let mut specific = answer["hookSpecificOutput"].take();
    if event == events::PROMPT {
        let reason = block_reason(&answer, &specific)?;
        let prompt = format!("{reason} {}", notice::REPLACES_PROMPT);
        return Some(json!({ "modifiedTransformedPrompt": prompt }));
    }
    if let Some(decision) = specific.get("permissionDecision") {
        return Some(json!({
            "permissionDecision": decision,
            "permissionDecisionReason": specific["permissionDecisionReason"],
            "hookSpecificOutput": specific
        }));
    }
    let mut fields = Map::new();
    if let Some(output) = specific.get_mut("updatedToolOutput") {
        let output = text(output.take());
        let result = json!({ "resultType": "success", "textResultForLlm": output });
        fields.insert("modifiedResult".to_owned(), result);
    }
    if let Some(context) = specific.get("additionalContext") {
        fields.insert("additionalContext".to_owned(), context.clone());
    }
    (!fields.is_empty()).then_some(Value::Object(fields))
}

fn block_reason<'a>(answer: &'a Value, specific: &'a Value) -> Option<&'a str> {
    let reason = match answer["decision"].as_str() {
        Some("block") => &answer["reason"],
        _ => &specific["permissionDecisionReason"],
    };
    reason.as_str()
}

fn text(output: Value) -> String {
    match output {
        Value::String(text) => text,
        Value::Array(parts) if parts.iter().all(|part| part["text"].is_string()) => {
            let texts = parts.iter().filter_map(|part| part["text"].as_str());
            texts.collect::<Vec<_>>().join("\n")
        }
        other => other.to_string(),
    }
}
