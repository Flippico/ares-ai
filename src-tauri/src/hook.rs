mod call;
mod marker;
mod masking;
mod repair;
mod report;

use std::io::{self, Read, Write};
use std::panic;
use std::path::Path;

use ares_detect::Finding;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::alerts::{self, Action};
use crate::{config, events, notice, paths};
use call::Call;
use masking::Secret;
use report::Reporter;

const MAX_INPUT: u64 = 16 * 1024 * 1024;

#[derive(Deserialize)]
struct Prompt {
    prompt: String,
}

#[derive(Deserialize)]
struct Request {
    #[serde(default)]
    tool_input: Value,
}

#[derive(Deserialize)]
struct Response {
    #[serde(default)]
    tool_response: Value,
}

#[derive(Deserialize)]
struct Failure {
    #[serde(default)]
    error: String,
}

/// Fails open: whatever goes wrong, the process exits 0 and Claude Code continues.
pub fn run() {
    panic::set_hook(Box::new(|_| {}));
    let _ = panic::catch_unwind(|| {
        let dir = paths::data_dir();
        let output = dir.and_then(|dir| respond(io::stdin().lock(), MAX_INPUT, &dir));
        if let Some(output) = output {
            let _ = io::stdout().write_all(format!("{output}\n").as_bytes());
        }
    });
}

fn respond(mut input: impl Read, limit: u64, dir: &Path) -> Option<Value> {
    let mut start = Vec::new();
    let mut limited = input.by_ref().take(limit + 1);
    limited.read_to_end(&mut start).ok()?;
    if start.len() as u64 <= limit {
        return evaluate(&start, dir);
    }
    let call = serde_json::from_reader(start.as_slice().chain(input));
    report_unchecked(&call.unwrap_or_default(), dir)
}

fn evaluate(input: &[u8], dir: &Path) -> Option<Value> {
    let output = check(input, dir).or_else(|_| {
        let repaired = repair::replace_lone_surrogates(input);
        check(&repaired, dir)
    });
    output.unwrap_or_else(|_| {
        let call: Call = serde_json::from_slice(input).ok()?;
        let is_handled = events::ALL.contains(&call.hook_event_name.as_str());
        is_handled.then(|| report_unchecked(&call, dir)).flatten()
    })
}

/// Returns an error only before it has recorded anything.
fn check(input: &[u8], dir: &Path) -> serde_json::Result<Option<Value>> {
    let call: Call = serde_json::from_slice(input)?;
    let output = match call.hook_event_name.as_str() {
        events::PROMPT => {
            let body: Prompt = serde_json::from_slice(input)?;
            check_prompt(&call, &body.prompt, dir)
        }
        events::BEFORE_TOOL => {
            let body: Request = serde_json::from_slice(input)?;
            guard(&body.tool_input)
        }
        events::AFTER_TOOL if is_masking(dir) => {
            let body: Response = serde_json::from_slice(input)?;
            mask(&call, body.tool_response, dir)
        }
        events::AFTER_FAILURE if is_masking(dir) => {
            let body: Failure = serde_json::from_slice(input)?;
            report_failure(&call, body.error, dir)
        }
        _ => None,
    };
    Ok(output)
}

fn is_masking(dir: &Path) -> bool {
    config::load(dir).unwrap_or_default().masking
}

fn check_prompt(call: &Call, prompt: &str, dir: &Path) -> Option<Value> {
    let findings = ares_detect::scan(prompt);
    if findings.is_empty() {
        return None;
    }
    let blocking = config::load(dir).unwrap_or_default().blocking;
    let output = prompt_output(&findings, blocking);
    let action = if blocking {
        Action::Blocked
    } else {
        Action::Warned
    };
    let _ = alerts::append(dir, &call.alert(call.source(), action, findings));
    Some(output)
}

fn prompt_output(findings: &[Finding], blocking: bool) -> Value {
    if !blocking {
        return json!({ "systemMessage": notice::warning(findings) });
    }
    json!({
        "decision": "block",
        "reason": notice::refusal(findings),
        "hookSpecificOutput": {
            "hookEventName": events::PROMPT,
            "suppressOriginalPrompt": true
        }
    })
}

fn guard(input: &Value) -> Option<Value> {
    marker::is_in(input).then(|| {
        json!({
            "hookSpecificOutput": {
                "hookEventName": events::BEFORE_TOOL,
                "permissionDecision": "deny",
                "permissionDecisionReason": notice::GUARDED
            }
        })
    })
}

fn mask(call: &Call, mut response: Value, dir: &Path) -> Option<Value> {
    let found = masking::find(&mut response);
    if found.secrets.is_empty() {
        return None;
    }
    let secrets = found.secrets.iter();
    let (hidden, shown): (Vec<&Secret>, Vec<&Secret>) =
        secrets.partition(|secret| secret.finding.kind.is_credential());

    let mut reporter = Reporter::new(dir, call);
    let masks: masking::Masks<'_> = hidden
        .iter()
        .map(|secret| (secret.value.as_str(), reporter.mask(secret)))
        .collect();
    reporter.report(Action::Masked, &hidden);
    reporter.report(Action::Exposed, &shown);
    reporter.finish();
    if masks.is_empty() {
        return None;
    }

    masking::hide(&mut response, &found, &masks);
    Some(json!({
        "hookSpecificOutput": {
            "hookEventName": events::AFTER_TOOL,
            "updatedToolOutput": response,
            "additionalContext": notice::MASKED
        }
    }))
}

/// Claude Code does not let a hook replace the output of a failed call.
fn report_failure(call: &Call, error: String, dir: &Path) -> Option<Value> {
    let found = masking::find(&mut Value::String(error));
    if found.secrets.is_empty() {
        return None;
    }
    let secrets: Vec<&Secret> = found.secrets.iter().collect();
    let mut reporter = Reporter::new(dir, call);
    let fresh = reporter.report(Action::Exposed, &secrets);
    reporter.finish();
    let has_credential = fresh.iter().any(|finding| finding.kind.is_credential());
    has_credential.then(|| json!({ "systemMessage": notice::exposure(&fresh) }))
}

/// The write guard never creates an alert, and with masking off only prompts do.
fn report_unchecked(call: &Call, dir: &Path) -> Option<Value> {
    let is_reported = match call.hook_event_name.as_str() {
        events::PROMPT => true,
        events::BEFORE_TOOL => false,
        _ => is_masking(dir),
    };
    if !is_reported {
        return None;
    }
    let mut reporter = Reporter::new(dir, call);
    let is_new = reporter.report_unchecked();
    reporter.finish();
    is_new.then(|| json!({ "systemMessage": notice::UNCHECKED }))
}

#[cfg(test)]
mod tests;
