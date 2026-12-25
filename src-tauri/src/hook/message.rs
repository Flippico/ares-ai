use std::path::Path;

use ares_detect::Finding;
use ares_license::{Feature, Permit};
use ares_skills::{Rule, Severity, claims_approval, frame, scan_message};
use serde_json::{Value, json};

use super::call::{Call, without_secrets};
use super::report::Reporter;
use crate::alerts::{Action, Message, PERSONAL_DATA, SECRET, Step, UNREADABLE};
use crate::apps::AppId;
use crate::{config, events, notice};

/// Claude Code runs this call without a question, whatever a hook says about asking.
const REPORT: &str = "SubagentHandback";
/// Codex returns the answers of its agents here.
const WAIT: &str = "wait_agent";
/// How opencode starts the task of a subagent.
const OPENCODE_START: &str = "You are a subagent spawned by another session.";
/// Copilot returns the answer of an agent in the background here.
const READ: &str = "read_agent";
const MAX_NAME_LEN: usize = 64;
/// Codex says nowhere what an encrypted message looks like. No text of this length has no gap.
const MIN_ENCRYPTED_LEN: usize = 100;
/// They count as letters, but nobody can see them.
const EMPTY_LETTERS: [char; 4] = ['\u{115F}', '\u{1160}', '\u{3164}', '\u{FFA0}'];
/// Parts of a result that are no words of the agent.
const NOT_WORDS: [&str; 6] = [
    "type",
    "prompt",
    "description",
    "image_url",
    "audio_url",
    "path",
];

/// A tool that carries words from one agent to another.
pub struct Carrier {
    tool: &'static str,
    texts: &'static [&'static str],
    to: &'static [&'static str],
    /// The result holds what the other agent answered.
    answers: bool,
}

const fn carrier(
    tool: &'static str,
    texts: &'static [&'static str],
    to: &'static [&'static str],
    answers: bool,
) -> Carrier {
    Carrier {
        tool,
        texts,
        to,
        answers,
    }
}

const CLAUDE: &[Carrier] = &[
    carrier(
        "Agent",
        &["prompt", "description"],
        &["name", "subagent_type"],
        true,
    ),
    carrier(
        "Task",
        &["prompt", "description"],
        &["name", "subagent_type"],
        true,
    ),
    carrier("SendMessage", &["message", "summary"], &["to"], false),
    carrier(REPORT, &["message"], &[], false),
];
/// Codex puts the name of a group in front of these, without a sign between them.
const CODEX: &[Carrier] = &[
    carrier(
        "spawn_agent",
        &["message", "items"],
        &["task_name", "agent_type"],
        false,
    ),
    carrier("send_input", &["message", "items"], &["target"], false),
    carrier("send_message", &["message"], &["target"], false),
    carrier("followup_task", &["message"], &["target"], false),
];
const KIMI: &[Carrier] = &[
    carrier(
        "Agent",
        &["prompt", "description"],
        &["resume", "subagent_type"],
        true,
    ),
    carrier(
        "AgentSwarm",
        &[
            "prompt_template",
            "items",
            "resume_agent_ids",
            "description",
        ],
        &["subagent_type"],
        true,
    ),
];
const GEMINI: &[Carrier] = &[carrier("invoke_agent", &["prompt"], &["agent_name"], true)];
const OPENCODE: &[Carrier] = &[carrier(
    "subagent",
    &["prompt", "description"],
    &["agent"],
    true,
)];
const COPILOT: &[Carrier] = &[
    carrier(
        "Agent",
        &["prompt", "description"],
        &["name", "agent_type"],
        true,
    ),
    carrier("write_agent", &["message"], &["agent_id"], false),
];

/// The tool of a call that carries a message, if it does.
pub fn of(call: &Call) -> Option<&'static Carrier> {
    let tool = call.tool();
    if tool.starts_with("mcp__") {
        return None;
    }
    let carriers = match call.app {
        AppId::Claude => CLAUDE,
        AppId::Codex => CODEX,
        AppId::Kimi => KIMI,
        AppId::Gemini => GEMINI,
        AppId::Opencode => OPENCODE,
        AppId::Copilot => COPILOT,
    };
    carriers.iter().find(|carrier| match call.app {
        AppId::Codex => tool.ends_with(carrier.tool),
        _ => tool == carrier.tool,
    })
}

pub fn is_on(dir: &Path, permit: &Permit) -> bool {
    permit.allows(Feature::PromptCheck) && config::load(dir).unwrap_or_default().messages
}

/// True for a call that returns the answer of an agent.
pub fn is_answer(call: &Call) -> bool {
    let is_wait = match call.app {
        AppId::Codex => call.tool().ends_with(WAIT),
        AppId::Copilot => call.tool() == READ,
        _ => false,
    };
    is_wait || of(call).is_some_and(|carrier| carrier.answers)
}

#[derive(Default)]
struct Found {
    secrets: Vec<Finding>,
    personal: Vec<Finding>,
    /// The most serious first.
    rules: Vec<Rule>,
    quotes_command: bool,
}

impl Found {
    fn read(texts: &[&str]) -> Self {
        let mut found = Self::read_data(texts);
        for text in texts {
            let reading = scan_message(text);
            found.rules.extend(reading.rules);
            found.quotes_command |= reading.quotes_command;
        }
        found.rules.sort_by_key(|rule| rule.severity());
        found.rules.reverse();
        found
    }

    fn read_data(texts: &[&str]) -> Self {
        let mut found = Self::default();
        for text in texts {
            let findings = ares_detect::scan(text).into_iter();
            let (secrets, personal): (Vec<Finding>, Vec<Finding>) =
                findings.partition(|finding| finding.kind.is_credential());
            found.secrets.extend(secrets);
            found.personal.extend(personal);
        }
        found
    }

    fn is_critical(&self) -> bool {
        let first = self.rules.first();
        first.is_some_and(|rule| rule.severity() == Severity::Critical)
    }

    /// The one that matters most.
    fn reason(&self) -> Option<&'static str> {
        if !self.secrets.is_empty() {
            return Some(SECRET);
        }
        let rule = self.rules.first().map(|rule| rule.slug());
        rule.or((!self.personal.is_empty()).then_some(PERSONAL_DATA))
    }

    fn data(&self) -> Vec<Finding> {
        [self.secrets.as_slice(), &self.personal].concat()
    }
}

/// Checks what an agent is about to send. It never approves a message and never changes one.
pub fn check_sent(call: &Call, input: &Value, dir: &Path, permit: &Permit) -> Option<Value> {
    let carrier = of(call)?;
    if !is_on(dir, permit) {
        return None;
    }
    let mut texts = Vec::new();
    for field in carrier.texts {
        collect(&input[*field], &[], &mut texts);
    }
    if is_new_codex(call, input) {
        let count = texts.len();
        texts.retain(|text| !is_encrypted(text));
        if texts.len() < count {
            report_unreadable(call, carrier, input, dir);
        }
    }
    let found = Found::read(&texts);
    let reason = found.reason()?;
    let can_ask = call.app.can_ask() && carrier.tool != REPORT;
    let choice = if !found.secrets.is_empty() || found.is_critical() {
        Some("deny")
    } else if !found.rules.is_empty() {
        Some(if can_ask { "ask" } else { "deny" })
    } else {
        None
    };
    let action = match choice {
        Some("deny") => Action::Blocked,
        _ => Action::Warned,
    };
    let message = Message {
        step: Step::Sent,
        from: call.agent().and_then(name),
        to: receiver(carrier, input),
        reason: reason.to_owned(),
    };
    report(call, dir, action, message, &found, &texts);
    let data = found.data();
    let text = match choice? {
        "ask" => notice::message_question(reason, call.app),
        _ => notice::message_denied(reason, &data),
    };
    Some(json!({
        "hookSpecificOutput": {
            "hookEventName": events::BEFORE_TOOL,
            "permissionDecision": choice,
            "permissionDecisionReason": text
        }
    }))
}

/// Checks what an agent answered. The caller gets it anyway, so the answer is a note for it.
pub fn check_answer(call: &Call, input: &Value, response: &Value, dir: &Path) -> Option<String> {
    // The agent works in the background and has not answered yet.
    if response["status"] == "async_launched" {
        return None;
    }
    let mut texts = Vec::new();
    collect(response, &NOT_WORDS, &mut texts);
    let mut found = Found::read(&texts);
    // Masking and its alerts deal with these.
    found.secrets.clear();
    found.personal.clear();
    if call.app == AppId::Opencode {
        // It puts a frame of its own around an answer.
        found.rules.retain(|rule| *rule != Rule::FakedOrigin);
    }
    if let Some(reason) = found.reason() {
        let message = Message {
            step: Step::Answered,
            from: of(call).and_then(|carrier| receiver(carrier, input)),
            to: call.agent().and_then(name),
            reason: reason.to_owned(),
        };
        report(call, dir, Action::Warned, message, &found, &texts);
    }
    note(&found, &texts)
}

/// Says who sent a prompt that did not come from the user: the name, if it is known. This is a
/// hint, because the user can paste such a text too.
pub fn arrival(call: &Call, prompt: &str) -> Option<Option<String>> {
    if let Some(frame) = frame(prompt) {
        return Some(frame.from.as_deref().and_then(name));
    }
    let is_task = match call.app {
        AppId::Codex | AppId::Copilot => call.agent().is_some(),
        AppId::Opencode => call.from_agent || prompt.starts_with(OPENCODE_START),
        _ => false,
    };
    is_task.then_some(None)
}

/// Checks a message that arrives as a prompt. For secrets, the choice for prompts applies, and
/// they are looked for like in any prompt when the check of messages is off.
pub fn check_arrived(
    call: &Call,
    from: Option<String>,
    prompt: &str,
    dir: &Path,
    permit: &Permit,
) -> Option<Value> {
    let texts = [prompt];
    let is_on = is_on(dir, permit);
    let mut found = match is_on {
        true => Found::read(&texts),
        false => Found::read_data(&texts),
    };
    // The frame of the message itself is real, and so are the ones of others that come with it.
    found.rules.retain(|rule| *rule != Rule::FakedOrigin);
    let data = found.data();
    let is_strict = config::load(dir).unwrap_or_default().blocking;
    let is_strict = is_strict && permit.allows(Feature::PromptBlocking);
    let is_blocked = found.is_critical() || (is_strict && !data.is_empty());
    let reason = found.reason();
    if let Some(reason) = reason {
        let action = match is_blocked {
            true => Action::Blocked,
            false => Action::Warned,
        };
        let message = Message {
            step: Step::Arrived,
            from,
            to: call.agent().and_then(name),
            reason: reason.to_owned(),
        };
        report(call, dir, action, message, &found, &texts);
    }
    if is_blocked {
        let reason = notice::message_refused(reason.unwrap_or_default(), &data);
        return Some(super::refuse_prompt(reason));
    }
    let warning = (!data.is_empty()).then(|| notice::message_warning(&data));
    let output = warning.map(|warning| json!({ "systemMessage": warning }));
    let note = match is_on {
        true => note(&found, &texts),
        false => None,
    };
    add_note(output, events::PROMPT, note)
}

/// Adds words for the AI to an answer.
pub fn add_note(output: Option<Value>, event: &str, note: Option<String>) -> Option<Value> {
    let Some(note) = note else {
        return output;
    };
    let mut output = output.unwrap_or_else(|| json!({}));
    let specific = &mut output["hookSpecificOutput"];
    let before = specific["additionalContext"].as_str();
    let all = before.map_or(note.clone(), |before| format!("{before} {note}"));
    specific["hookEventName"] = Value::from(event);
    specific["additionalContext"] = Value::from(all);
    Some(output)
}

fn note(found: &Found, texts: &[&str]) -> Option<String> {
    let mut notes = Vec::new();
    if let Some(rule) = found.rules.first() {
        notes.push(notice::message_risk(rule.slug()));
    }
    if found.quotes_command {
        notes.push(notice::QUOTED_COMMAND.to_owned());
    }
    if texts.iter().any(|text| claims_approval(text)) {
        notes.push(notice::CLAIMED_APPROVAL.to_owned());
    }
    (!notes.is_empty()).then(|| notes.join(" "))
}

fn report(
    call: &Call,
    dir: &Path,
    action: Action,
    message: Message,
    found: &Found,
    texts: &[&str],
) {
    let mut reporter = Reporter::new(dir, call);
    reporter.report_message(action, message, found.data(), &texts.join("\n"));
    reporter.finish();
}

/// The newer agents of Codex, whose messages can be encrypted.
fn is_new_codex(call: &Call, input: &Value) -> bool {
    let is_new = ["send_message", "followup_task"].iter();
    let is_new = is_new.copied().any(|tool| call.tool().ends_with(tool));
    call.app == AppId::Codex && (is_new || input["task_name"].is_string())
}

fn is_encrypted(text: &str) -> bool {
    text.len() >= MIN_ENCRYPTED_LEN && !text.contains(char::is_whitespace)
}

/// Says once per session that messages could not be read.
fn report_unreadable(call: &Call, carrier: &Carrier, input: &Value, dir: &Path) {
    let message = Message {
        step: Step::Sent,
        from: call.agent().and_then(name),
        to: receiver(carrier, input),
        reason: UNREADABLE.to_owned(),
    };
    let mut reporter = Reporter::new(dir, call);
    reporter.report_unreadable(message);
    reporter.finish();
}

fn receiver(carrier: &Carrier, input: &Value) -> Option<String> {
    let mut names = carrier.to.iter().filter_map(|field| input[*field].as_str());
    names.find_map(name)
}

/// Keeps only what looks like a name, because an agent could write anything there.
fn name(text: &str) -> Option<String> {
    let name = text.split(" [").next()?;
    let is_plain = |c: char| {
        let is_letter = c.is_alphanumeric() && !EMPTY_LETTERS.contains(&c);
        is_letter || "_-./:@".contains(c)
    };
    let is_name = !name.is_empty() && name.len() <= MAX_NAME_LEN && name.chars().all(is_plain);
    (is_name && without_secrets(name) == name).then(|| name.to_owned())
}

fn collect<'v>(value: &'v Value, skipped: &[&str], texts: &mut Vec<&'v str>) {
    match value {
        Value::String(text) => texts.push(text),
        Value::Array(items) => {
            for item in items {
                collect(item, skipped, texts);
            }
        }
        Value::Object(fields) => {
            for (key, item) in fields {
                if !skipped.contains(&key.as_str()) {
                    collect(item, skipped, texts);
                }
            }
        }
        _ => {}
    }
}
