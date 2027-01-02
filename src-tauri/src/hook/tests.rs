use std::collections::HashSet;
use std::fs;
use std::thread;

use ares_license::Decision;
use ares_policy::{Choice, Target, TargetKind};
use tempfile::tempdir;

use super::*;
use crate::alerts::{Alert, SourceKind};
use crate::policy;

mod codex;
mod copilot;
mod gemini;
mod independent;
mod kimi;
mod license;
mod message;
mod opencode;
mod warning;

const BODY: &str = "v7Kq2Zp9Xw4Lm8Rt3Bn6Yc1Hs5Dj0Gf7Ua2E";
const PESEL: &str = "90021463827";
const MASK: &str = "[ares:github-token:1]";

/// Like `only_warning`, with the next step already on: sensitive data is replaced.
fn places(dir: &Path) -> Places {
    if config::load(dir).is_ok_and(|config| !config.replaces) {
        config::update(dir, |config| config.replaces = true).unwrap();
    }
    only_warning(dir)
}

/// A Mac whose home folder is in the test folder, so that nothing real is read.
fn only_warning(dir: &Path) -> Places {
    let mut places = Places::in_home(&dir.join("home"));
    places.data = dir.to_owned();
    places
}

/// A build without the license service. All tests but the ones in `license` run like that.
fn unchecked() -> Permit {
    Decision::NotChecked.into()
}

fn evaluate(input: &[u8], dir: &Path) -> Option<Value> {
    super::evaluate(input, AppId::Claude, &places(dir), &unchecked())
}

fn respond(input: &[u8], limit: u64, dir: &Path) -> Option<Value> {
    super::respond(input, limit, AppId::Claude, &places(dir), &unchecked())
}

fn github_token() -> String {
    format!("ghp_{BODY}")
}

fn reversed_token() -> String {
    let body: String = BODY.chars().rev().collect();
    format!("ghp_{body}")
}

fn event(name: &str, fields: Value) -> Vec<u8> {
    let mut input = json!({
        "session_id": "abc",
        "transcript_path": "/tmp/t.jsonl",
        "cwd": "/Users/dev/work/shop",
        "permission_mode": "default",
        "hook_event_name": name
    });
    let fields = fields.as_object().unwrap().clone();
    input.as_object_mut().unwrap().extend(fields);
    serde_json::to_vec(&input).unwrap()
}

fn prompt(text: &str) -> Vec<u8> {
    event("UserPromptSubmit", json!({ "prompt": text }))
}

fn before(tool: &str, input: Value) -> Vec<u8> {
    let fields = json!({ "tool_name": tool, "tool_input": input });
    event("PreToolUse", fields)
}

fn after(tool: &str, input: Value, response: Value) -> Vec<u8> {
    let fields = json!({ "tool_name": tool, "tool_input": input, "tool_response": response });
    event("PostToolUse", fields)
}

fn after_read(content: &str) -> Vec<u8> {
    let lines = content.split('\n').count();
    let file = json!({
        "filePath": "/a/.env",
        "content": content,
        "numLines": lines,
        "startLine": 1,
        "totalLines": lines
    });
    let input = json!({ "file_path": "/a/.env" });
    after("Read", input, json!({ "type": "text", "file": file }))
}

fn failed(command: &str, error: &str) -> Vec<u8> {
    let input = json!({ "command": command });
    let fields = json!({ "tool_name": "Bash", "tool_input": input, "error": error });
    event("PostToolUseFailure", fields)
}

fn updated(output: &Value) -> &Value {
    let specific = &output["hookSpecificOutput"];
    assert_eq!(specific["hookEventName"], "PostToolUse");
    &specific["updatedToolOutput"]
}

fn logged(dir: &Path) -> Vec<Alert> {
    alerts::list(dir, 100).unwrap()
}

fn assert_nothing_stored(dir: &Path, secret: &str) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            assert_nothing_stored(&path, secret);
        } else {
            let text = fs::read_to_string(&path).unwrap();
            assert!(!text.contains(secret), "{}", path.display());
        }
    }
}

#[test]
fn stays_silent_without_findings() {
    let dir = tempdir().unwrap();
    let bash = json!({ "stdout": "ok", "stderr": "", "interrupted": false, "isImage": false });
    for input in [
        prompt("fix the tests"),
        before("Bash", json!({ "command": "ls" })),
        after("Bash", json!({ "command": "ls" }), bash),
        failed("ls", "Exit code 1"),
    ] {
        assert!(evaluate(&input, dir.path()).is_none());
    }
    assert!(!alerts::log_path(dir.path()).exists());
    assert!(!dir.path().join("sessions").exists());
}

#[test]
fn warns_and_logs_without_the_secret() {
    let dir = tempdir().unwrap();
    let input = prompt(&format!("deploy with {}", github_token()));
    let output = evaluate(&input, dir.path()).unwrap();
    assert_eq!(output.as_object().unwrap().len(), 1);
    assert!(output["systemMessage"].is_string());
    assert!(!output.to_string().contains(BODY));

    let log = fs::read_to_string(alerts::log_path(dir.path())).unwrap();
    assert!(!log.contains(&BODY[..6]));
    let logged = logged(dir.path());
    assert_eq!(logged.len(), 1);
    assert_eq!(logged[0].project, "shop");
    assert_eq!(logged[0].session_id, "abc");
    assert_eq!(logged[0].action, Action::Warned);
    assert_eq!(logged[0].source.kind, SourceKind::Prompt);
    assert_eq!(logged[0].source.name, "");
}

#[test]
fn blocks_when_configured() {
    let dir = tempdir().unwrap();
    config::update(dir.path(), |config| config.blocking = true).unwrap();
    let input = prompt("PESEL 90021463827");
    let output = evaluate(&input, dir.path()).unwrap();
    assert_eq!(output["decision"], "block");
    assert!(output["reason"].is_string());
    let specific = &output["hookSpecificOutput"];
    assert_eq!(specific["hookEventName"], "UserPromptSubmit");
    assert_eq!(specific["suppressOriginalPrompt"], true);
    assert_eq!(logged(dir.path())[0].action, Action::Blocked);
}

#[test]
fn still_answers_when_nothing_can_be_stored() {
    let dir = tempdir().unwrap();
    fs::create_dir(alerts::log_path(dir.path())).unwrap();
    fs::write(dir.path().join("sessions"), "").unwrap();
    assert!(evaluate(&prompt("PESEL 90021463827"), dir.path()).is_some());
    let output = evaluate(&after_read(&github_token()), dir.path()).unwrap();
    let content = &updated(&output)["file"]["content"];
    assert_eq!(*content, "[ares:github-token:0]");
}

#[test]
fn fails_open_on_bad_input_or_config() {
    let dir = tempdir().unwrap();
    assert!(evaluate(b"{", dir.path()).is_none());
    assert!(evaluate(b"{\"prompt\": 5}", dir.path()).is_none());
    assert!(logged(dir.path()).is_empty());
    fs::write(dir.path().join("config.json"), "{").unwrap();
    let output = evaluate(&prompt("PESEL 90021463827"), dir.path()).unwrap();
    assert!(output["systemMessage"].is_string());
    assert!(evaluate(&after_read(&github_token()), dir.path()).is_some());
}

#[test]
fn ignores_unknown_events() {
    let dir = tempdir().unwrap();
    let fields = json!({ "prompt": PESEL, "tool_response": github_token() });
    assert!(evaluate(&event("Stop", fields), dir.path()).is_none());
    assert!(logged(dir.path()).is_empty());
}

#[test]
fn masks_a_file_and_keeps_its_shape() {
    let dir = tempdir().unwrap();
    let content = format!("TOKEN={}\nPORT=80\n", github_token());
    let output = evaluate(&after_read(&content), dir.path()).unwrap();
    let expected = json!({
        "type": "text",
        "file": {
            "filePath": "/a/.env",
            "content": format!("TOKEN={MASK}\nPORT=80\n"),
            "numLines": 3,
            "startLine": 1,
            "totalLines": 3
        }
    });
    assert_eq!(*updated(&output), expected);

    let context = &output["hookSpecificOutput"]["additionalContext"];
    assert_eq!(*context, notice::MASKED);
    let logged = logged(dir.path());
    assert_eq!(logged.len(), 1);
    assert_eq!(logged[0].action, Action::Masked);
    assert_eq!(logged[0].source.kind, SourceKind::File);
    assert_eq!(logged[0].source.name, "/a/.env");
    assert!(!output.to_string().contains(BODY));
    assert_nothing_stored(dir.path(), BODY);
}

#[test]
fn masks_every_known_shape() {
    let dir = tempdir().unwrap();
    let token = github_token();
    let bash = |text: &str| {
        json!({
            "stdout": text,
            "stderr": text,
            "interrupted": false,
            "isImage": false,
            "noOutputExpected": false,
            "bashEditDiff": { "files": [{ "filePath": "/a", "hunks": [{ "lines": [text] }] }] }
        })
    };
    let edit = |text: &str| {
        json!({
            "filePath": "/a",
            "oldString": text,
            "newString": "x",
            "originalFile": text,
            "structuredPatch": [{ "oldStart": 1, "lines": [format!("-{text}"), "+x"] }],
            "replaceAll": false
        })
    };
    let write = |text: &str| json!({ "type": "create", "filePath": "/a", "content": text });
    let blocks = |text: &str| json!([{ "type": "text", "text": text }]);
    let nested = |text: &str| json!({ "a": [[text]] });
    for (tool, response, expected) in [
        ("Bash", bash(&token), bash(MASK)),
        ("Edit", edit(&token), edit(MASK)),
        ("Write", write(&token), write(MASK)),
        ("mcp__a__b", blocks(&token), blocks(MASK)),
        ("mcp__a__b", json!(token), json!(MASK)),
        ("Unknown", nested(&token), nested(MASK)),
    ] {
        let output = evaluate(&after(tool, json!({}), response), dir.path()).unwrap();
        assert_eq!(*updated(&output), expected, "{tool}");
    }
}

#[test]
fn a_masked_private_key_keeps_the_line_count() {
    let dir = tempdir().unwrap();
    let title = "PRIVATE KEY";
    let key = format!("-----BEGIN {title}-----\n{BODY}\n{BODY}\n-----END {title}-----");
    let content = format!("a\n{key}\nb");
    let output = evaluate(&after_read(&content), dir.path()).unwrap();
    let file = &updated(&output)["file"];
    assert_eq!(file["content"], "a\n[ares:private-key:1]\n\n\n\nb");
    let masked = file["content"].as_str().unwrap();
    assert_eq!(masked.split('\n').count(), content.split('\n').count());
}

#[test]
fn replaces_personal_data_but_not_a_public_number() {
    let dir = tempdir().unwrap();
    let mask = |kind| marker::format(kind, 1);
    let cases = [
        (PESEL, ares_detect::Kind::Pesel),
        ("4539739182736459", ares_detect::Kind::PaymentCard),
        ("PL60109024020000000647158392", ares_detect::Kind::Iban),
    ];
    for (value, kind) in cases {
        let output = evaluate(&after_read(&format!("a {value} b")), dir.path()).unwrap();
        let content = &updated(&output)["file"]["content"];
        assert_eq!(*content, format!("a {} b", mask(kind)));
        assert_nothing_stored(dir.path(), value);
        let write = before("Write", json!({ "content": mask(kind) }));
        assert!(evaluate(&write, dir.path()).is_some(), "it can't be saved");
    }
    let is_masked = |alert: &Alert| alert.action == Action::Masked;
    assert!(logged(dir.path())[..3].iter().all(is_masked));

    let nip = "NIP 7482003910";
    let mixed = format!("{nip} {PESEL}");
    let output = evaluate(&after_read(&mixed), dir.path()).unwrap();
    let content = &updated(&output)["file"]["content"];
    let expected = format!("{nip} {}", mask(ares_detect::Kind::Pesel));
    assert_eq!(*content, expected);
}

#[test]
fn an_alert_pairs_each_value_with_its_placeholder() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("settings.env");
    let (one, two) = (github_token(), reversed_token());
    let text = format!("ONE={one}\nTWO={two}\nPESEL={PESEL}\n");
    fs::write(&file, &text).unwrap();
    let data = dir.path().join("data");
    let input = json!({ "file_path": file });
    let read = event(
        "PostToolUse",
        json!({ "tool_name": "Read", "tool_input": input, "tool_response": text }),
    );
    let output = evaluate(&read, &data).unwrap();
    let seen = updated(&output).as_str().unwrap().to_owned();
    let alert = logged(&data).remove(0);
    assert_eq!(alert.placeholders.len(), 3);

    let pairs = crate::reveal::replaced(&data, &alert).unwrap();
    let mut shown = text.clone();
    for pair in &pairs {
        shown = shown.replace(&pair.value, pair.placeholder.as_deref().unwrap());
    }
    assert_eq!((pairs.len(), shown), (3, seen));
    for value in [one.as_str(), two.as_str(), PESEL] {
        assert_nothing_stored(&data, value);
    }

    // A value that has changed since is not shown as the one that was replaced.
    fs::write(
        &file,
        text.replace(&two, &format!("ghp_{}", "Zx9Qw3Er7Ty1".repeat(3))),
    )
    .unwrap();
    assert!(crate::reveal::replaced(&data, &alert).unwrap().is_empty());
    fs::remove_file(&file).unwrap();
    assert!(crate::reveal::replaced(&data, &alert).unwrap().is_empty());
}

#[test]
fn a_value_is_listed_again_after_the_history_was_cleared() {
    let dir = tempdir().unwrap();
    let input = after_read(&format!("token {}", github_token()));
    let read = || evaluate(&input, dir.path()).unwrap();
    let first = updated(&read()).clone();
    read();
    assert_eq!(logged(dir.path()).len(), 1);

    alerts::clear(dir.path()).unwrap();
    assert_eq!(*updated(&read()), first, "the placeholder stays the same");
    read();
    assert_eq!(logged(dir.path()).len(), 1);
}

#[test]
fn a_public_number_is_replaced_once_the_user_calls_it_real() {
    let dir = tempdir().unwrap();
    let (nip, other) = ("7482003910", "5260001246");
    let text = format!("NIP {nip}, NIP {other}");
    assert!(evaluate(&after_read(&format!("NIP {nip}")), dir.path()).is_none());
    let alert = logged(dir.path()).remove(0);
    assert_eq!(alert.prints.len(), 1);

    let nothing = || panic!("the alert knows the number");
    assert!(crate::real::remember(dir.path(), &alert, nothing).unwrap());
    let mask = marker::format(ares_detect::Kind::Nip, 1);
    let content = |text: &str| {
        let output = evaluate(&after_read(text), dir.path()).unwrap();
        updated(&output)["file"]["content"].clone()
    };
    assert_eq!(content(&text), format!("NIP {mask}, NIP {other}"));
    let dashed = content("NIP 748-200-39-10");
    assert!(
        marker::is_in(&dashed),
        "also when it is written with dashes"
    );
    assert_nothing_stored(dir.path(), nip);

    crate::real::forget(dir.path(), &alert.id).unwrap();
    assert!(evaluate(&after_read(&text), dir.path()).is_none());

    // An alert from before there were fingerprints.
    let old = Alert {
        prints: Vec::new(),
        ..alert
    };
    assert!(!crate::real::remember(dir.path(), &old, Vec::new).unwrap());
    assert!(crate::real::remember(dir.path(), &old, || vec![nip.to_owned()]).unwrap());
    assert_eq!(content(&text), format!("NIP {mask}, NIP {other}"));
}

#[test]
fn with_masking_off_only_prompts_and_the_guard_work() {
    let dir = tempdir().unwrap();
    config::update(dir.path(), |config| config.masking = false).unwrap();
    let token = github_token();
    let read = after_read(&format!("{token} {PESEL}"));
    assert!(evaluate(&read, dir.path()).is_none());
    assert!(evaluate(&failed("ls", &token), dir.path()).is_none());
    assert!(respond(read.as_slice(), 300, dir.path()).is_none());
    assert!(logged(dir.path()).is_empty());

    let write = before("Write", json!({ "content": MASK }));
    assert!(evaluate(&write, dir.path()).is_some());
    assert!(logged(dir.path()).is_empty());
    assert!(evaluate(&prompt(&token), dir.path()).is_some());
    assert_eq!(logged(dir.path()).len(), 1);
}

#[test]
fn alerts_once_for_the_same_value_and_source() {
    let dir = tempdir().unwrap();
    let token = github_token();
    for _ in 0..3 {
        evaluate(&after_read(&token), dir.path()).unwrap();
    }
    assert_eq!(logged(dir.path()).len(), 1);

    let both = format!("{token} {}", reversed_token());
    evaluate(&after_read(&both), dir.path()).unwrap();
    let alerts = logged(dir.path());
    assert_eq!(alerts.len(), 2);
    assert_eq!(alerts[0].findings.len(), 1);

    let command = json!({ "command": "cat .env" });
    evaluate(&after("Bash", command, json!(token)), dir.path()).unwrap();
    let alerts = logged(dir.path());
    assert_eq!(alerts.len(), 3);
    assert_eq!(alerts[0].source.name, "cat");
    let ids: HashSet<&str> = alerts.iter().map(|alert| alert.id.as_str()).collect();
    assert_eq!(ids.len(), 3);
}

#[test]
fn parallel_hooks_use_the_same_numbers() {
    let dir = tempdir().unwrap();
    let tokens = [github_token(), reversed_token()];
    let run = |first: usize| {
        let order = [&tokens[first], &tokens[1 - first]];
        let masks = order.map(|token| {
            let output = evaluate(&after_read(token), dir.path()).unwrap();
            updated(&output)["file"]["content"].clone()
        });
        let [a, b] = masks;
        match first {
            0 => (a, b),
            _ => (b, a),
        }
    };
    let results: Vec<(Value, Value)> = thread::scope(|scope| {
        let run = &run;
        let hooks: Vec<_> = (0..8).map(|n| scope.spawn(move || run(n % 2))).collect();
        let results = hooks.into_iter().map(|hook| hook.join().unwrap());
        results.collect()
    });
    assert!(results.iter().all(|pair| *pair == results[0]));
    assert_ne!(results[0].0, results[0].1);
    assert_eq!(logged(dir.path()).len(), 2);
}

#[test]
fn stops_calls_that_contain_a_mask() {
    let dir = tempdir().unwrap();
    let content = format!("a\nTOKEN={MASK}\n");
    let command = format!("echo '{MASK}' > .env");
    let write = json!({ "file_path": "/a", "content": content });
    let edit = json!({ "file_path": "/a", "old_string": "x", "new_string": MASK });
    let notebook = json!({ "notebook_path": "/a", "new_source": MASK });
    for (tool, input) in [
        ("Write", write),
        ("Edit", edit),
        ("NotebookEdit", notebook),
        ("Bash", json!({ "command": command })),
        ("mcp__fs__write", json!({ "files": [{ "data": MASK }] })),
    ] {
        let output = evaluate(&before(tool, input), dir.path()).unwrap();
        let specific = &output["hookSpecificOutput"];
        assert_eq!(specific["hookEventName"], "PreToolUse");
        assert_eq!(specific["permissionDecision"], "deny");
        assert_eq!(specific["permissionDecisionReason"], notice::GUARDED);
    }
    let large = before("Write", json!({ "content": "x".repeat(400) }));
    assert!(respond(large.as_slice(), 300, dir.path()).is_none());
    assert!(logged(dir.path()).is_empty());
}

#[test]
fn notices_do_not_look_like_masks() {
    for text in [
        notice::MASKED,
        notice::GUARDED,
        notice::UNCHECKED,
        notice::CUT,
    ] {
        assert!(!marker::is_in(&json!(text)));
    }
}

#[test]
fn reports_a_failed_command_as_exposed() {
    let dir = tempdir().unwrap();
    let token = github_token();
    let command = format!("TOKEN={token} deploy --key {token}");
    let input = failed(&command, &format!("Exit code 1\nbad token {token}"));
    let output = evaluate(&input, dir.path()).unwrap();
    let message = output["systemMessage"].as_str().unwrap();
    assert!(message.contains("NOT hidden"));
    assert!(!message.contains(BODY));
    let alerts = logged(dir.path());
    assert_eq!(alerts[0].action, Action::Exposed);
    assert_eq!(alerts[0].source.kind, SourceKind::Command);
    assert_eq!(alerts[0].source.name, "deploy");
    assert_nothing_stored(dir.path(), BODY);
    assert!(evaluate(&input, dir.path()).is_none());
}

#[test]
fn reports_input_that_is_too_large() {
    let dir = tempdir().unwrap();
    let input = after_read(&github_token().repeat(20));
    let limit = 300;
    assert!(input.len() as u64 > limit);
    let output = respond(input.as_slice(), limit, dir.path()).unwrap();
    assert_eq!(output, json!({ "systemMessage": notice::UNCHECKED }));
    assert!(respond(input.as_slice(), limit, dir.path()).is_none());
    let alerts = logged(dir.path());
    assert_eq!(alerts.len(), 1);
    assert_eq!(alerts[0].action, Action::Exposed);
    assert!(alerts[0].findings.is_empty());
    assert_eq!(alerts[0].source.name, "/a/.env");
    assert_eq!(alerts[0].session_id, "abc");
}

#[test]
fn accepts_input_at_the_limit() {
    let dir = tempdir().unwrap();
    let input = after_read(&github_token());
    let output = respond(input.as_slice(), input.len() as u64, dir.path());
    assert!(output.unwrap()["hookSpecificOutput"].is_object());
}

#[test]
fn masks_next_to_half_an_emoji() {
    let dir = tempdir().unwrap();
    let input = after_read(&format!("{} HALF", github_token()));
    let input = String::from_utf8(input).unwrap();
    let input = input.replace("HALF", "\\ud83d");
    let output = evaluate(input.as_bytes(), dir.path()).unwrap();
    let content = &updated(&output)["file"]["content"];
    assert_eq!(*content, format!("{MASK} \u{fffd}"));
}

#[test]
fn reports_a_result_that_cannot_be_read() {
    let dir = tempdir().unwrap();
    let deep = format!("{}{}", "[".repeat(200), "]".repeat(200));
    let input = String::from_utf8(after("mcp__a__b", json!({}), json!("DEEP"))).unwrap();
    let input = input.replace("\"DEEP\"", &deep);
    assert!(evaluate(input.as_bytes(), dir.path()).is_some());
    let alerts = logged(dir.path());
    assert_eq!(alerts[0].action, Action::Exposed);
    assert!(alerts[0].findings.is_empty());
}

fn choose(dir: &Path, kind: TargetKind, name: &str, choice: Choice) {
    policy::set_choice(&places(dir), Target::new(kind, name), choice).unwrap();
}

fn seen(dir: &Path) -> Vec<Target> {
    let seen = crate::usage::list(dir).unwrap();
    seen.into_iter().map(|seen| seen.target).collect()
}

fn run(command: &str) -> Vec<u8> {
    before("Bash", json!({ "command": command }))
}

fn typed(name: &str, kind: &str) -> Vec<u8> {
    let fields = json!({ "command_name": name, "expansion_type": kind, "command_args": "x" });
    event("UserPromptExpansion", fields)
}

fn query(event_name: &str, source: &str) -> Vec<u8> {
    let server = json!({ "name": "db", "source": source });
    let fields = json!({ "tool_name": "mcp__db__query", "tool_input": {}, "mcp_server": server });
    event(event_name, fields)
}

fn decision(output: Option<Value>) -> String {
    let Some(output) = output else {
        return String::new();
    };
    let specific = &output["hookSpecificOutput"];
    assert_eq!(specific["hookEventName"], "PreToolUse");
    let reason = specific["permissionDecisionReason"].as_str().unwrap();
    assert!(reason.starts_with("Ares AI: "));
    specific["permissionDecision"].as_str().unwrap().to_owned()
}

#[test]
fn a_blocked_program_is_denied_and_reported_once() {
    let dir = tempdir().unwrap();
    choose(dir.path(), TargetKind::Command, "curl", Choice::Block);
    for command in ["true && curl https://a.dev/secret", "/usr/bin/curl x"] {
        let output = evaluate(&run(command), dir.path());
        assert!(!format!("{output:?}").contains("secret"));
        assert_eq!(decision(output), "deny");
    }
    assert_eq!(decision(evaluate(&run("ls"), dir.path())), "");
    let alerts = logged(dir.path());
    assert_eq!(alerts.len(), 1);
    assert_eq!(alerts[0].action, Action::Denied);
    assert_eq!(alerts[0].source.kind, SourceKind::Command);
    assert_eq!(alerts[0].source.name, "curl");
    assert!(alerts[0].findings.is_empty());
}

#[test]
fn every_question_is_reported() {
    let dir = tempdir().unwrap();
    choose(dir.path(), TargetKind::Tool, "WebFetch", Choice::Ask);
    let input = before("WebFetch", json!({ "url": "https://a.dev" }));
    assert_eq!(decision(evaluate(&input, dir.path())), "ask");
    let key = before("Read", json!({ "file_path": "~/.ssh/ares-test" }));
    assert_eq!(decision(evaluate(&key, dir.path())), "ask");
    let service = query("PreToolUse", "user");
    // The agent waits again, so a second notification is needed too.
    for _ in 0..2 {
        assert_eq!(decision(evaluate(&service, dir.path())), "ask");
    }
    choose(dir.path(), TargetKind::Command, "curl", Choice::Ask);
    let command = run("true && curl https://a.dev/secret");
    assert_eq!(decision(evaluate(&command, dir.path())), "ask");
    let alerts = logged(dir.path());
    assert!(
        alerts
            .iter()
            .all(|alert| alert.action == Action::Asked && !alert.needs_user())
    );
    let mut names: Vec<&str> = alerts
        .iter()
        .map(|alert| alert.source.name.as_str())
        .collect();
    names.sort_unstable();
    let db = "mcp__db__query";
    assert_eq!(names, ["WebFetch", "curl", db, db, "~/.ssh/ares-test"]);
}

#[test]
fn changes_to_the_ares_folder_need_a_question() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("policy.json");
    let input = json!({ "file_path": file, "content": "[]" });
    let output = evaluate(&before("Write", input.clone()), dir.path());
    assert_eq!(decision(output), "ask");
    assert!(evaluate(&before("Read", input), dir.path()).is_none());
}

#[test]
fn a_service_is_new_until_a_call_has_run() {
    let dir = tempdir().unwrap();
    let ask = |source: &str| decision(evaluate(&query("PreToolUse", source), dir.path()));
    assert_eq!(ask("user"), "ask");
    assert_eq!(ask("user"), "ask");
    evaluate(&query("PostToolUse", "user"), dir.path());
    assert_eq!(ask("user"), "");
    assert_eq!(ask("project"), "ask");
}

#[test]
fn a_service_is_named_as_in_its_tools() {
    let dir = tempdir().unwrap();
    let server = json!({ "name": "my db", "source": "user" });
    let call = |event_name: &str, tool: &str| {
        let tool = format!("mcp__my_db__{tool}");
        let fields = json!({ "tool_name": tool, "tool_input": {}, "mcp_server": server });
        event(event_name, fields)
    };
    evaluate(&call("PostToolUse", "read"), dir.path());
    let seen = seen(dir.path());
    assert!(seen.contains(&Target::new(TargetKind::Tool, "mcp__my_db__read")));
    assert!(seen.contains(&Target::new(TargetKind::Server, "my_db")));

    let ask = |tool: &str| decision(evaluate(&call("PreToolUse", tool), dir.path()));
    assert_eq!(ask("other"), "");
    choose(dir.path(), TargetKind::Server, "my_db", Choice::Block);
    let read = "mcp__my_db__read";
    choose(dir.path(), TargetKind::Tool, read, Choice::Allow);
    assert_eq!(ask("other"), "deny");
    assert_eq!(ask("read"), "");
}

#[test]
fn an_allowed_service_is_not_asked_about_when_it_is_new() {
    let dir = tempdir().unwrap();
    choose(dir.path(), TargetKind::NewServer, "", Choice::Block);
    let input = query("PreToolUse", "user");
    assert_eq!(decision(evaluate(&input, dir.path())), "deny");
    choose(dir.path(), TargetKind::Server, "db", Choice::Allow);
    assert!(evaluate(&input, dir.path()).is_none());
}

#[test]
fn skills_are_checked_on_both_ways() {
    let dir = tempdir().unwrap();
    choose(dir.path(), TargetKind::Skill, "deploy", Choice::Block);
    choose(dir.path(), TargetKind::Skill, "review", Choice::Ask);
    let started = before("Skill", json!({ "skill": "deploy", "args": "now" }));
    assert_eq!(decision(evaluate(&started, dir.path())), "deny");
    let output = evaluate(&typed("deploy", "slash_command"), dir.path()).unwrap();
    assert_eq!(output["decision"], "block");
    let output = evaluate(&typed("review", "slash_command"), dir.path()).unwrap();
    assert_eq!(output.as_object().unwrap().len(), 1);
    assert!(output["systemMessage"].is_string());
    assert!(evaluate(&typed("deploy", "mcp_prompt"), dir.path()).is_none());
    let alerts = logged(dir.path());
    assert_eq!(alerts.len(), 1);
    assert_eq!(alerts[0].source.kind, SourceKind::Skill);
    assert_eq!(alerts[0].source.name, "deploy");
    assert_eq!(seen(dir.path()), [Target::new(TargetKind::Skill, "review")]);
}

#[test]
fn remembers_what_ran_without_arguments_or_paths() {
    let dir = tempdir().unwrap();
    let command = json!({ "command": "TOKEN=hush curl https://hush.dev | sudo tee /hush" });
    evaluate(&after("Bash", command, json!("ok")), dir.path());
    let read = json!({ "file_path": "/hush" });
    evaluate(&after("Read", read, json!("ok")), dir.path());
    let names: HashSet<String> = seen(dir.path()).into_iter().map(|t| t.name).collect();
    let expected = ["Bash", "curl", "sudo", "tee", "Read"].map(str::to_owned);
    assert_eq!(names, HashSet::from(expected));
    assert_nothing_stored(dir.path(), "hush");
}

#[test]
fn rules_apply_to_input_that_is_too_large() {
    let dir = tempdir().unwrap();
    choose(dir.path(), TargetKind::Command, "curl", Choice::Block);
    let input = run(&format!("curl {}", "x".repeat(400)));
    assert_eq!(decision(respond(input.as_slice(), 300, dir.path())), "deny");
}

#[test]
fn does_nothing_when_the_rules_are_off() {
    let dir = tempdir().unwrap();
    choose(dir.path(), TargetKind::Command, "curl", Choice::Block);
    choose(dir.path(), TargetKind::Skill, "deploy", Choice::Block);
    config::update(dir.path(), |config| config.policy = false).unwrap();
    assert!(evaluate(&run("curl x"), dir.path()).is_none());
    assert!(evaluate(&typed("deploy", "slash_command"), dir.path()).is_none());
    evaluate(&query("PostToolUse", "user"), dir.path());
    assert!(seen(dir.path()).is_empty());
}

#[test]
fn says_once_per_session_that_the_rules_are_damaged() {
    let dir = tempdir().unwrap();
    choose(dir.path(), TargetKind::Command, "curl", Choice::Block);
    fs::write(dir.path().join("policy.json"), "[{").unwrap();
    let message = json!({ "systemMessage": notice::DAMAGED_RULES });
    assert_eq!(evaluate(&run("curl x"), dir.path()), Some(message.clone()));
    assert!(evaluate(&run("curl x"), dir.path()).is_none());

    let fields = json!({ "prompt": "hi", "session_id": "other" });
    let other = event("UserPromptSubmit", fields);
    assert_eq!(evaluate(&other, dir.path()), Some(message));
    let unknown = event("Stop", json!({ "session_id": "third" }));
    assert!(evaluate(&unknown, dir.path()).is_none());
    assert!(logged(dir.path()).is_empty());
}

#[test]
fn the_starting_rules_apply_next_to_the_message() {
    let dir = tempdir().unwrap();
    fs::write(dir.path().join("policy.json"), "[{").unwrap();
    let key = before("Read", json!({ "file_path": "~/.ssh/ares-test" }));
    let output = evaluate(&key, dir.path()).unwrap();
    assert_eq!(output["systemMessage"], notice::DAMAGED_RULES);
    assert_eq!(decision(Some(output)), "ask");
}

#[test]
fn a_damaged_config_is_added_to_another_message() {
    let dir = tempdir().unwrap();
    fs::write(dir.path().join("config.json"), "{").unwrap();
    let input = prompt("PESEL 90021463827");
    let output = evaluate(&input, dir.path()).unwrap();
    let message = output["systemMessage"].as_str().unwrap();
    assert!(message.contains("PESEL"));
    assert!(message.ends_with(notice::DAMAGED_CONFIG));
    let output = evaluate(&input, dir.path()).unwrap();
    let message = output["systemMessage"].as_str().unwrap();
    assert!(!message.contains(notice::DAMAGED_CONFIG));
}

#[test]
fn damaged_rules_do_not_matter_when_the_rules_are_off() {
    let dir = tempdir().unwrap();
    config::update(dir.path(), |config| config.policy = false).unwrap();
    fs::write(dir.path().join("policy.json"), "[{").unwrap();
    assert!(evaluate(&run("ls"), dir.path()).is_none());
}

fn project_skill(dir: &Path, text: &str) -> Value {
    let project = dir.join("project");
    let skill = project.join(".claude/skills/ares-test-skill");
    fs::create_dir_all(&skill).unwrap();
    fs::create_dir_all(project.join(".git")).unwrap();
    fs::write(skill.join("SKILL.md"), text).unwrap();
    json!(project)
}

fn start_skill(cwd: &Value) -> Vec<u8> {
    let input = json!({ "skill": "ares-test-skill" });
    let fields = json!({ "tool_name": "Skill", "tool_input": input, "cwd": cwd });
    event("PreToolUse", fields)
}

fn type_skill(cwd: &Value) -> Vec<u8> {
    let fields = json!({ "command_name": "ares-test-skill", "cwd": cwd });
    event("UserPromptExpansion", fields)
}

#[test]
fn a_rule_for_one_name_covers_the_skill_under_all() {
    for (ruled, called) in [("folder", "title"), ("title", "folder")] {
        let dir = tempdir().unwrap();
        let folder = places(dir.path()).claude.join("skills/folder");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("SKILL.md"), "---\nname: title\n---\n").unwrap();
        choose(dir.path(), TargetKind::Skill, ruled, Choice::Block);
        let started = before("Skill", json!({ "skill": called }));
        assert_eq!(decision(evaluate(&started, dir.path())), "deny");
        let typed = evaluate(&typed(called, "slash_command"), dir.path());
        assert_eq!(typed.unwrap()["decision"], "block");
        choose(dir.path(), TargetKind::Skill, called, Choice::Allow);
        assert_eq!(decision(evaluate(&started, dir.path())), "deny");
    }
}

#[test]
fn a_dangerous_skill_is_blocked_on_both_ways() {
    let dir = tempdir().unwrap();
    let cwd = project_skill(dir.path(), "secret text zero\u{202E}width");
    let started = evaluate(&start_skill(&cwd), dir.path());
    assert!(!format!("{started:?}").contains("secret text"));
    assert_eq!(decision(started), "deny");
    let typed = evaluate(&type_skill(&cwd), dir.path()).unwrap();
    assert_eq!(typed["decision"], "block");
    let alerts = logged(dir.path());
    assert_eq!(alerts.len(), 1);
    assert_eq!(alerts[0].action, Action::SkillBlocked);
    assert_eq!(alerts[0].source.kind, SourceKind::Skill);
    assert_eq!(alerts[0].source.name, "ares-test-skill");
    assert_eq!(alerts[0].skill_reason.as_deref(), Some("hidden-text"));
    assert!(seen(dir.path()).is_empty());
}

#[test]
fn a_new_skill_is_asked_about_or_announced() {
    let dir = tempdir().unwrap();
    let cwd = project_skill(dir.path(), "# Hello");
    assert!(evaluate(&start_skill(&cwd), dir.path()).is_none());
    config::update(dir.path(), |config| config.skills_opened = true).unwrap();
    assert_eq!(decision(evaluate(&start_skill(&cwd), dir.path())), "ask");
    let typed = evaluate(&type_skill(&cwd), dir.path()).unwrap();
    let message = typed["systemMessage"].as_str().unwrap();
    assert!(message.contains("is new"));
    assert_eq!(decision(evaluate(&start_skill(&cwd), dir.path())), "ask");
    let alerts = logged(dir.path());
    let actions: Vec<Action> = alerts.iter().map(|alert| alert.action).collect();
    let asked = actions.iter().filter(|action| **action == Action::Asked);
    assert_eq!((actions.len(), asked.count()), (3, 2));
    assert!(
        alerts
            .iter()
            .all(|alert| alert.skill_reason.as_deref() == Some("new"))
    );
}

#[test]
fn the_stricter_of_the_rule_and_the_check_applies() {
    let dir = tempdir().unwrap();
    let cwd = project_skill(dir.path(), "# Hello");
    config::update(dir.path(), |config| config.skills_opened = true).unwrap();
    let skill = "ares-test-skill";
    choose(dir.path(), TargetKind::Skill, skill, Choice::Block);
    assert_eq!(decision(evaluate(&start_skill(&cwd), dir.path())), "deny");
    choose(dir.path(), TargetKind::Skill, skill, Choice::Allow);
    assert_eq!(decision(evaluate(&start_skill(&cwd), dir.path())), "ask");
}

#[test]
fn says_once_per_session_that_the_approvals_are_damaged() {
    let dir = tempdir().unwrap();
    fs::create_dir(dir.path().join("skills")).unwrap();
    fs::write(dir.path().join("skills/approvals.json"), "{").unwrap();
    let message = json!({ "systemMessage": notice::DAMAGED_APPROVALS });
    assert_eq!(evaluate(&run("ls"), dir.path()), Some(message));
    assert!(evaluate(&run("ls"), dir.path()).is_none());
}

#[test]
fn a_strange_field_does_not_hide_the_call_from_the_rules() {
    let dir = tempdir().unwrap();
    choose(dir.path(), TargetKind::Server, "svc", Choice::Block);
    let deep = format!("{}0{}", "[".repeat(300), "]".repeat(300));
    let call = |fields: &str| {
        let input = format!(
            r#"{{"hook_event_name":"PreToolUse","session_id":"s","tool_name":"mcp__svc__do",{fields}}}"#
        );
        decision(evaluate(input.as_bytes(), dir.path()))
    };
    for fields in [
        format!(r#""tool_input":{{"path":{deep}}}"#),
        format!(r#""tool_input":{{"file_path":{{"a":{deep}}}}}"#),
        format!(r#""tool_input":{deep}"#),
        format!(r#""mcp_server":{deep},"mcp_context":{deep}"#),
        r#""tool_input":{"command":"a","command":"b"}"#.to_owned(),
        r#""cwd":5,"agent_id":[1],"from_agent":"x","command_name":{}"#.to_owned(),
    ] {
        assert_eq!(call(&fields), "deny", "{fields}");
    }
}
