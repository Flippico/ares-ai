mod answer;
mod call;
mod control;
mod damage;
mod lenient;
mod marker;
mod masking;
mod message;
mod repair;
mod report;

use std::io::{self, Read, Write};
use std::panic;
use std::path::Path;

use ares_detect::Finding;
use ares_license::{Feature, Permit};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::alerts::{self, Action};
use crate::apps::AppId;
use crate::policy::Places;
use crate::real::Real;
use crate::{config, counter, events, notice, paths};
pub use call::Call;
pub use marker::count as count_masks;
pub use marker::format as format_mask;
use masking::Secret;
use report::Reporter;

const MAX_INPUT: u64 = 16 * 1024 * 1024;

#[derive(Deserialize)]
struct Prompt {
    prompt: Text,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Text {
    Plain(String),
    /// Kimi Code sends a prompt in parts. An image has no text.
    Parts(Vec<Part>),
}

#[derive(Deserialize)]
struct Part {
    #[serde(default)]
    text: String,
}

#[derive(Deserialize)]
struct Request {
    #[serde(default)]
    tool_input: Value,
}

#[derive(Deserialize)]
struct Response {
    #[serde(default)]
    tool_input: Value,
    #[serde(default, alias = "tool_output")]
    tool_response: Value,
    /// The name that Copilot uses.
    #[serde(default)]
    tool_result: Value,
}

#[derive(Deserialize)]
struct Failure {
    #[serde(default)]
    error: Value,
}

impl Text {
    fn join(self) -> String {
        match self {
            Self::Plain(text) => text,
            Self::Parts(parts) => {
                let texts: Vec<String> = parts.into_iter().map(|part| part.text).collect();
                texts.join("\n")
            }
        }
    }
}

/// Fails open: whatever goes wrong, the process exits 0 and the app continues.
pub fn run(app: AppId) {
    panic::set_hook(Box::new(|_| {}));
    let _ = panic::catch_unwind(|| {
        let places = paths::data_dir().and_then(|dir| Places::current(&dir));
        let output = places.and_then(|places| {
            let permit = ares_license::permit(&places.data);
            respond(io::stdin().lock(), MAX_INPUT, app, &places, &permit)
        });
        if let Some(output) = output {
            let _ = io::stdout().write_all(format!("{output}\n").as_bytes());
        }
    });
}

fn respond(
    mut input: impl Read,
    limit: u64,
    app: AppId,
    places: &Places,
    permit: &Permit,
) -> Option<Value> {
    let mut start = Vec::new();
    let mut limited = input.by_ref().take(limit + 1);
    limited.read_to_end(&mut start).ok()?;
    if start.len() as u64 <= limit {
        return evaluate(&start, app, places, permit);
    }
    let call = serde_json::from_reader(start.as_slice().chain(input));
    let call: Call = call.unwrap_or_default();
    check_without_body(&call.for_app(app), places, permit)
}

fn evaluate(input: &[u8], app: AppId, places: &Places, permit: &Permit) -> Option<Value> {
    let output = check(input, app, places, permit).or_else(|_| {
        let repaired = repair::replace_lone_surrogates(input);
        check(&repaired, app, places, permit)
    });
    output.unwrap_or_else(|_| {
        let call = Call::read(input, app).ok()?;
        if !events::ALL.contains(&call.hook_event_name.as_str()) {
            return None;
        }
        check_without_body(&call, places, permit)
    })
}

/// The rules still apply to input that is too large or not readable in full.
fn check_without_body(call: &Call, places: &Places, permit: &Permit) -> Option<Value> {
    let dir = places.data.as_path();
    if call.app == AppId::Claude && call.is_from_copilot() {
        return None;
    }
    if !permit.decision.is_allowed() {
        return say_off(call, dir, permit);
    }
    let output = match call.hook_event_name.as_str() {
        events::BEFORE_TOOL => control::check(call, places, permit),
        events::TYPED_SKILL => control::check_typed_skill(call, places, permit),
        events::AFTER_TOOL | events::AFTER_FAILURE => {
            control::record(call, dir);
            report_unchecked(call, dir, permit)
        }
        _ => report_unchecked(call, dir, permit),
    };
    let output = damage::add_notice(call, dir, permit, output)?;
    answer::for_app(call.app, &call.hook_event_name, output)
}

/// Returns an error only before it has recorded anything.
fn check(
    input: &[u8],
    app: AppId,
    places: &Places,
    permit: &Permit,
) -> serde_json::Result<Option<Value>> {
    let call = Call::read(input, app)?;
    let dir = places.data.as_path();
    if app == AppId::Claude && call.is_from_copilot() {
        return Ok(None);
    }
    if !permit.decision.is_allowed() {
        return Ok(say_off(&call, dir, permit));
    }
    let output = match call.hook_event_name.as_str() {
        events::PROMPT if permit.allows(Feature::PromptCheck) => {
            let body: Prompt = serde_json::from_slice(input)?;
            check_prompt(&call, &body.prompt.join(), dir, permit)
        }
        events::TYPED_SKILL => control::check_typed_skill(&call, places, permit),
        events::BEFORE_TOOL => {
            let body: Request = serde_json::from_slice(input)?;
            check_call(&call, &body.tool_input, places, permit)
        }
        events::AFTER_TOOL => {
            let is_masking = is_masking(dir, permit);
            let is_answer = message::is_answer(&call) && message::is_on(dir, permit);
            let body: Option<Response> = match is_masking || is_answer {
                true => serde_json::from_slice(input)?,
                false => None,
            };
            control::record(&call, dir);
            body.and_then(|body| {
                let response = match app {
                    AppId::Copilot => copilot_text(body.tool_result),
                    _ => seen_by_model(app, body.tool_response),
                };
                let note = match is_answer {
                    true => message::check_answer(&call, &body.tool_input, &response, dir),
                    false => None,
                };
                let output = match is_masking {
                    true => mask(&call, response, dir),
                    false => None,
                };
                message::add_note(output, events::AFTER_TOOL, note)
            })
        }
        events::AFTER_FAILURE => {
            let body = body_to_mask::<Failure>(input, dir, permit)?;
            control::record(&call, dir);
            body.and_then(|body| report_failure(&call, body.error, dir))
        }
        _ => None,
    };
    let Some(output) = damage::add_notice(&call, dir, permit, output) else {
        return Ok(None);
    };
    Ok(answer::for_app(app, &call.hook_event_name, output))
}

/// A message can carry a placeholder: it can't replace anything, and the real value stays hidden.
fn check_call(call: &Call, input: &Value, places: &Places, permit: &Permit) -> Option<Value> {
    let rules = || control::check(call, places, permit);
    if message::of(call).is_none() {
        return guard(input).or_else(rules);
    }
    let found = message::check_sent(call, input, &places.data, permit);
    if found.as_ref().is_some_and(is_denied) {
        return found;
    }
    let rules = rules();
    match (found, rules) {
        (found, Some(rules)) if is_denied(&rules) => Some(with_warning(rules, found.as_ref())),
        // A warning alone must not take the place of a question.
        (Some(found), Some(rules)) if found["hookSpecificOutput"].is_null() => {
            Some(with_warning(rules, Some(&found)))
        }
        (found, rules) => found.or(rules),
    }
}

fn with_warning(mut output: Value, warning: Option<&Value>) -> Value {
    let message = warning.map(|warning| &warning["systemMessage"]);
    if let Some(message) = message.filter(|message| message.is_string())
        && output["systemMessage"].is_null()
    {
        output["systemMessage"] = message.clone();
    }
    output
}

fn is_denied(output: &Value) -> bool {
    output["hookSpecificOutput"]["permissionDecision"] == "deny"
}

/// Never blocks anything because of a license.
fn say_off(call: &Call, dir: &Path, permit: &Permit) -> Option<Value> {
    let output = damage::say_off(call, dir, permit)?;
    answer::for_app(call.app, &call.hook_event_name, output)
}

fn body_to_mask<T: DeserializeOwned>(
    input: &[u8],
    dir: &Path,
    permit: &Permit,
) -> serde_json::Result<Option<T>> {
    match is_masking(dir, permit) {
        true => serde_json::from_slice(input).map(Some),
        false => Ok(None),
    }
}

fn is_masking(dir: &Path, permit: &Permit) -> bool {
    permit.allows(Feature::Masking) && config::load(dir).unwrap_or_default().masking
}

/// Whether prompts with sensitive data are stopped.
fn is_blocking(dir: &Path, permit: &Permit) -> bool {
    let config = config::load(dir).unwrap_or_default();
    config.replaces && config.blocking && permit.allows(Feature::PromptBlocking)
}

/// Otherwise Ares AI only warns about sensitive data.
fn is_replacing(dir: &Path) -> bool {
    config::load(dir).unwrap_or_default().replaces
}

fn check_prompt(call: &Call, prompt: &str, dir: &Path, permit: &Permit) -> Option<Value> {
    if let Some(from) = message::arrival(call, prompt) {
        return message::check_arrived(call, from, prompt, dir, permit);
    }
    let findings = ares_detect::scan(prompt);
    if findings.is_empty() {
        return None;
    }
    let blocking = is_blocking(dir, permit);
    let output = prompt_output(&findings, blocking);
    let action = if blocking {
        Action::Blocked
    } else {
        Action::Warned
    };
    let is_quiet = !blocking && alerts::is_quiet(&findings);
    let _ = alerts::append(dir, &call.alert(call.source(), action, findings));
    (!is_quiet).then_some(output)
}

fn prompt_output(findings: &[Finding], blocking: bool) -> Value {
    if !blocking {
        return json!({ "systemMessage": notice::warning(findings) });
    }
    refuse_prompt(notice::refusal(findings))
}

fn refuse_prompt(reason: String) -> Value {
    json!({
        "decision": "block",
        "reason": reason,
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
    if !is_replacing(dir) {
        return warn(call, &found.secrets, dir);
    }
    let real = Real::load(dir);
    let secrets = found.secrets.iter();
    let (hidden, shown): (Vec<&Secret>, Vec<&Secret>) =
        secrets.partition(|secret| !secret.finding.kind.is_public() || real.has(&secret.value));

    let mut reporter = Reporter::new(dir, call);
    let masks: masking::Masks<'_> = hidden
        .iter()
        .map(|secret| (secret.value.as_str(), reporter.mask(secret)))
        .collect();
    let action = match call.can_replace_output() {
        true => Action::Masked,
        false => Action::Exposed,
    };
    // Before the alert, because the counter starts with the alerts that are there.
    if action == Action::Masked && !masks.is_empty() {
        let _ = counter::add(dir, masks.len());
    }
    reporter.report(action, &hidden);
    reporter.report(Action::Exposed, &shown);
    reporter.finish();
    if masks.is_empty() {
        return None;
    }

    let is_cut = is_cut(call.app, &response);
    masking::hide(&mut response, &found, &masks);
    let mut context = notice::MASKED.to_owned();
    if is_cut {
        response = without_last_word(response);
        context.push(' ');
        context.push_str(notice::CUT);
    }
    Some(json!({
        "hookSpecificOutput": {
            "hookEventName": events::AFTER_TOOL,
            "updatedToolOutput": response,
            "additionalContext": context
        }
    }))
}

/// Changes nothing, and says once per session and place what the AI provider gets.
fn warn(call: &Call, secrets: &[Secret], dir: &Path) -> Option<Value> {
    let secrets: Vec<&Secret> = secrets.iter().collect();
    let mut reporter = Reporter::new(dir, call);
    let fresh = reporter.report(Action::Exposed, &secrets);
    reporter.finish();
    let is_told = !fresh.is_empty() && !alerts::is_quiet(&fresh);
    is_told.then(|| json!({ "systemMessage": notice::sent(&fresh, call.app) }))
}

/// Gemini CLI also sends what the user sees. After an error, its model gets only the message.
fn seen_by_model(app: AppId, mut response: Value) -> Value {
    if app != AppId::Gemini {
        return response;
    }
    let has = |place: &&str| {
        let value = response.pointer(place);
        value.is_some_and(|value| !value.is_null())
    };
    let place = ["/error/message", "/llmContent"].into_iter().find(has);
    let seen = place.and_then(|place| response.pointer_mut(place));
    seen.map(Value::take).unwrap_or_default()
}

/// The older harness in VS Code sends another field, and can't replace an output.
fn copilot_text(mut result: Value) -> Value {
    let text = result.pointer_mut("/text_result_for_llm");
    text.map(Value::take).unwrap_or_default()
}

/// True when only the start of an output has reached the hook.
fn is_cut(app: AppId, response: &Value) -> bool {
    let text = response.as_str().unwrap_or_default();
    let limit = app.output_limit();
    limit.is_some_and(|limit| text.encode_utf16().count() >= limit)
}

/// The cut can go through a secret, and no rule finds the first half of one.
fn without_last_word(response: Value) -> Value {
    let Value::String(text) = response else {
        return response;
    };
    let end = text.rfind(char::is_whitespace).unwrap_or_default();
    Value::from(&text[..end])
}

/// No app with this event lets a hook replace the output of a failed call.
fn report_failure(call: &Call, mut error: Value, dir: &Path) -> Option<Value> {
    let found = masking::find(&mut error);
    if found.secrets.is_empty() {
        return None;
    }
    if !is_replacing(dir) {
        return warn(call, &found.secrets, dir);
    }
    let secrets: Vec<&Secret> = found.secrets.iter().collect();
    let mut reporter = Reporter::new(dir, call);
    let fresh = reporter.report(Action::Exposed, &secrets);
    reporter.finish();
    let has_credential = fresh.iter().any(|finding| finding.kind.is_credential());
    has_credential.then(|| json!({ "systemMessage": notice::exposure(&fresh, call.app) }))
}

/// With masking off, only prompts create this alert.
fn report_unchecked(call: &Call, dir: &Path, permit: &Permit) -> Option<Value> {
    let is_reported = match call.hook_event_name.as_str() {
        events::PROMPT => permit.allows(Feature::PromptCheck),
        _ => is_masking(dir, permit),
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
