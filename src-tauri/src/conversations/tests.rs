use std::collections::HashMap;
use std::fs;
use std::time::{Duration, UNIX_EPOCH};

use serde_json::{Value, json};
use tempfile::{TempDir, tempdir};

use super::hidden::{MAX_SHOWN, shown};
use super::process::Processes;
use super::reading::{self, SentKind};
use super::sent::{Item, items, text};
use super::sessions::{Cache, RECENT_MS, Session, State, list, list_with};
use crate::apps::AppId;
use crate::hook;
use crate::policy::Places;

// 2026-12-28T10:00:00Z
const NOW: u64 = 1_798_452_000_000;
const TIME: &str = "2026-12-28T09:59:00Z";
const PESEL: &str = "90021463827";
const CODEX_ID: &str = "0199aaaa-bbbb-7ccc-8ddd-eeeeffff0000";

struct Mac {
    dir: TempDir,
    places: Places,
}

impl Mac {
    fn new() -> Self {
        let dir = tempdir().unwrap();
        let places = Places::in_home(dir.path());
        Self { dir, places }
    }

    /// Writes one JSON value per line, and says when the file changed.
    fn write(&self, path: &str, lines: &[Value], changed: u64) {
        let path = self.dir.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let lines: String = lines.iter().map(|line| format!("{line}\n")).collect();
        fs::write(&path, lines).unwrap();
        let file = fs::File::options().write(true).open(path).unwrap();
        file.set_modified(UNIX_EPOCH + Duration::from_millis(changed))
            .unwrap();
    }

    fn list(&self, running: &[u32]) -> Vec<Session> {
        let running = running.iter().map(|id| (*id, NOW - 9_000_000));
        let running: HashMap<u32, u64> = running.collect();
        let processes = |_: &[u32]| Processes(running.clone());
        list_with(&self.places, &Cache::default(), &processes, NOW).sessions
    }

    fn sent(&self, app: AppId, id: &str) -> Vec<Item> {
        let mut items = items(&self.places, app, id).unwrap().unwrap().items;
        items.reverse();
        items
    }

    fn text(&self, app: AppId, id: &str, item: &str) -> String {
        let text = text(&self.places, app, id, item).unwrap().unwrap();
        text.pieces.into_iter().map(|piece| piece.text).collect()
    }
}

fn short(items: &[Item]) -> Vec<(SentKind, &str, usize)> {
    let items = items.iter();
    items
        .map(|item| (item.kind, item.name.as_str(), item.bytes))
        .collect()
}

fn mask() -> String {
    hook::format_mask(ares_detect::Kind::GithubToken, 1)
}

fn claude_lines() -> Vec<Value> {
    let user = |id: &str, content: Value| {
        json!({ "type": "user", "uuid": id, "timestamp": TIME, "cwd": "/Users/x/shop",
            "message": { "role": "user", "content": content } })
    };
    vec![
        json!({ "type": "api-request-route", "provider": "anthropic" }),
        user("a", json!("fix the test")),
        user("b", json!("<task-notification>done</task-notification>")),
        json!({ "type": "assistant", "message": { "model": "claude-x", "usage": {
            "input_tokens": 2, "cache_creation_input_tokens": 30, "cache_read_input_tokens": 400 },
            "content": [
                { "type": "tool_use", "id": "t1", "name": "Read",
                    "input": { "file_path": "/Users/x/shop/a.env" } },
                { "type": "tool_use", "id": "t2", "name": "Bash",
                    "input": { "command": "cd /x && cargo test" } },
                { "type": "text", "text": "the AI wrote this" }
            ] } }),
        user(
            "c",
            json!([
                { "type": "tool_result", "tool_use_id": "t1", "content": format!("pesel {PESEL}") },
                { "type": "tool_result", "tool_use_id": "t2", "content": [
                    { "type": "text", "text": mask() },
                    { "type": "image", "source": { "data": "AAAA" } }
                ] }
            ]),
        ),
        json!({ "type": "attachment", "uuid": "d", "timestamp": TIME,
            "attachment": { "type": "hook_success", "stdout": "not sent" } }),
        json!({ "type": "attachment", "uuid": "e", "timestamp": TIME,
            "attachment": { "type": "instructions" }, "rendered": [{ "content": "be nice" }] }),
        json!({ "type": "api-request-blob", "uuid": "f", "message": { "content": "again" } }),
        json!({ "type": "ai-title", "aiTitle": "Fix it" }),
    ]
}

#[test]
fn shows_what_claude_code_has_sent() {
    let mac = Mac::new();
    mac.write(".claude/projects/-shop/s-1.jsonl", &claude_lines(), NOW);
    let helper = json!({ "type": "user", "uuid": "h", "timestamp": "2026-12-28T09:59:30Z",
        "message": { "content": "look for it" } });
    let path = ".claude/projects/-shop/s-1/subagents/agent-a.jsonl";
    mac.write(path, &[helper], NOW);

    let items = mac.sent(AppId::Claude, "s-1");
    let expected = [
        (SentKind::Prompt, "", 12),
        (SentKind::Added, "", 43),
        (SentKind::File, "/Users/x/shop/a.env", 17),
        (SentKind::Command, "cargo", mask().len()),
        (SentKind::Added, "instructions", 7),
        (SentKind::Prompt, "", 11),
    ];
    assert_eq!(short(&items), expected);
    assert_eq!(items[2].found, ["PESEL number"]);
    assert_eq!((items[3].hidden, items[3].images), (1, 1));
    assert!(items[5].helper && !items[0].helper);

    let shown = mac.text(AppId::Claude, "s-1", &items[2].id);
    assert!(
        shown.starts_with("pesel ") && !shown.contains(PESEL),
        "{shown}"
    );
    let text = |id, item| text(&mac.places, AppId::Claude, id, item).unwrap();
    assert!(text("s-1", "x").is_none());
    assert!(text("../s-1", &items[2].id).is_none());

    let session = &mac.list(&[])[0];
    assert_eq!(session.title.as_deref(), Some("Fix it"));
    assert_eq!(session.folder.as_deref(), Some("/Users/x/shop"));
    assert_eq!(session.model.as_deref(), Some("claude-x"));
    assert_eq!(session.provider, "Anthropic");
    assert_eq!(session.tokens, Some(432));
}

#[test]
fn says_which_sessions_are_open() {
    let mac = Mac::new();
    for (pid, id, status) in [
        (1, "busy", "busy"),
        (2, "waits", "waiting"),
        (3, "idle", "idle"),
        (4, "crashed", "busy"),
        (5, "empty", "idle"),
    ] {
        let open = json!({ "pid": pid, "sessionId": id, "startedAt": NOW - 8_000_000,
            "cwd": "/Users/x/shop", "name": "Shop", "status": status });
        mac.write(&format!(".claude/sessions/{pid}.json"), &[open], NOW);
    }
    for id in ["busy", "waits", "idle", "crashed", "old"] {
        let path = format!(".claude/projects/-shop/{id}.jsonl");
        mac.write(&path, &claude_lines(), NOW - 2 * RECENT_MS);
    }
    let path = ".claude/projects/-shop/today.jsonl";
    mac.write(path, &claude_lines(), NOW - RECENT_MS / 2);
    let sessions = mac.list(&[1, 2, 3, 5]);
    let states: Vec<_> = sessions.iter().map(|s| (s.id.as_str(), s.state)).collect();
    let expected = [
        ("busy", State::Working),
        ("waits", State::Waiting),
        ("empty", State::Open),
        ("idle", State::Open),
        ("today", State::Recent),
    ];
    assert_eq!(states, expected);
    let empty = items(&mac.places, AppId::Claude, "empty").unwrap();
    assert!(empty.is_none());
}

#[test]
fn shows_what_codex_has_sent() {
    let mac = Mac::new();
    let line =
        |kind: &str, payload: Value| json!({ "type": kind, "timestamp": TIME, "payload": payload });
    let message = |role: &str, text: &str| {
        let content = json!([{ "type": "input_text", "text": text }]);
        let message = json!({ "type": "message", "role": role, "content": content, "id": text });
        line("response_item", message)
    };
    let lines = [
        line(
            "session_meta",
            json!({ "model_provider": "openai", "cwd": "/x/shop",
                "base_instructions": { "text": "be good" } }),
        ),
        message("developer", "rules"),
        message("user", "<environment_context>mac</environment_context>"),
        message("user", "hello"),
        message("assistant", "not sent"),
        line("turn_context", json!({ "model": "gpt-x" })),
        line(
            "response_item",
            json!({ "type": "function_call", "name": "exec_command", "call_id": "c1",
                "arguments": "{\"cmd\":\"rg key\"}" }),
        ),
        line(
            "response_item",
            json!({ "type": "function_call_output", "call_id": "c1", "output": "found" }),
        ),
        line(
            "event_msg",
            json!({ "type": "token_count", "info": { "last_token_usage": { "input_tokens": 77 } } }),
        ),
    ];
    let path = format!(".codex/sessions/2026/12/28/rollout-2026-12-28T09-00-00-{CODEX_ID}.jsonl");
    mac.write(&path, &lines, NOW - 90_000);
    let items = mac.sent(AppId::Codex, CODEX_ID);
    let expected = [
        (SentKind::Added, "instructions", 7),
        (SentKind::Added, "", 5),
        (SentKind::Added, "", 46),
        (SentKind::Prompt, "", 5),
        (SentKind::Command, "rg", 5),
    ];
    assert_eq!(short(&items), expected);
    let session = &mac.list(&[])[0];
    assert_eq!(session.state, State::Recent);
    assert_eq!(session.provider, "OpenAI");
    assert_eq!(session.folder.as_deref(), Some("/x/shop"));
    assert_eq!(session.tokens, Some(77));
}

#[test]
fn shows_what_copilot_has_sent() {
    let mac = Mac::new();
    let line = |id: &str, kind: &str, data: Value| json!({ "type": kind, "id": id, "timestamp": TIME, "data": data });
    let prompt = json!({ "content": "hi", "transformedContent": "hi there" });
    let call = json!({ "toolCallId": "c", "toolName": "bash", "arguments": { "command": "ls" } });
    let result = json!({ "toolCallId": "c", "result": { "content": "a b" } });
    let usage = json!({ "usage": { "model": "m", "inputTokens": 9 } });
    let lines = [
        line("1", "session.start", json!({ "context": { "cwd": "/x" } })),
        line("2", "user.message", prompt),
        line("3", "tool.execution_start", call),
        line("4", "tool.execution_complete", result),
        line("5", "assistant.message", json!({ "content": "not sent" })),
        line("6", "session.usage_record", usage),
    ];
    let folder = ".copilot/session-state/c-1";
    mac.write(&format!("{folder}/events.jsonl"), &lines, NOW - 90_000);
    mac.write(&format!("{folder}/inuse.7.lock"), &[], NOW);
    let about = mac.dir.path().join(folder).join("workspace.yaml");
    fs::write(about, "id: c-1\nname: My work\n").unwrap();
    let items = mac.sent(AppId::Copilot, "c-1");
    let expected = [(SentKind::Prompt, "", 8), (SentKind::Command, "ls", 3)];
    assert_eq!(short(&items), expected);
    let session = &mac.list(&[7])[0];
    assert_eq!(session.title.as_deref(), Some("My work"));
    assert_eq!((session.state, session.tokens), (State::Open, Some(9)));
    assert_eq!(mac.list(&[])[0].state, State::Recent);
}

#[test]
fn shows_what_gemini_has_sent() {
    let mac = Mac::new();
    let user =
        json!({ "type": "user", "id": "u", "timestamp": TIME, "content": [{ "text": "hi" }] });
    let answer = json!({ "type": "gemini", "id": "g", "timestamp": TIME, "content": "not sent",
        "model": "gemini-x", "tokens": { "input": 5 }, "toolCalls": [{ "id": "c",
            "name": "read_file", "args": { "file_path": "/x/a" }, "timestamp": TIME,
            "result": [{ "functionResponse": { "response": { "output": "text" } } }] }] });
    let lines = [
        json!({ "sessionId": "gem-1", "projectHash": "x" }),
        user.clone(),
        answer.clone(),
        answer,
        json!({ "$set": { "messages": [user] } }),
    ];
    mac.write(".gemini/tmp/shop/chats/session-1.jsonl", &lines, NOW);
    let root = mac.dir.path().join(".gemini/tmp/shop/.project_root");
    fs::write(root, "/x/shop\n").unwrap();
    let mut items = mac.sent(AppId::Gemini, "session-1");
    items.sort_by_key(|item| item.bytes);
    let expected = [(SentKind::Prompt, "", 2), (SentKind::File, "/x/a", 4)];
    assert_eq!(short(&items), expected);
    let session = &mac.list(&[])[0];
    assert_eq!(session.session_id, "gem-1");
    assert_eq!(session.state, State::Working);
    assert_eq!(session.folder.as_deref(), Some("/x/shop"));
}

#[test]
fn reads_only_the_end_of_a_long_conversation() {
    let mac = Mac::new();
    let lines: Vec<Value> = (0..100).map(|n| json!(n)).collect();
    mac.write("long.jsonl", &lines, NOW);
    let path = mac.dir.path().join("long.jsonl");
    let read = |most| {
        let lines = reading::Lines::open(&path, most).unwrap();
        let found = lines
            .iter()
            .map(|line| serde_json::from_slice(line).unwrap());
        (found.collect::<Vec<u32>>(), lines.is_part)
    };
    // Each line has three bytes. The first one is always there.
    assert_eq!(read(6), (vec![0, 98, 99], true));
    assert_eq!(read(8), (vec![0, 98, 99], true));
    assert_eq!(read(10_000), ((0..100).collect(), false));
}

#[test]
fn never_shows_a_part_of_a_value() {
    let before = "x".repeat(MAX_SHOWN - 5);
    let text = shown(&format!("{before} {PESEL} and more"));
    assert!(text.is_cut);
    let pieces = text.pieces.iter();
    let all: String = pieces.map(|piece| piece.text.as_str()).collect();
    assert!(!all.contains(&PESEL[..4]), "{}", &all[MAX_SHOWN - 6..]);
}

#[test]
fn never_shows_a_part_of_a_very_long_token() {
    let header = ["eyJhbGci", "OiJIUzI1NiJ9"].concat();
    let token = format!("{header}.{}.{}", "Ab3".repeat(4_000), "Cd4".repeat(10));
    let before = "x".repeat(MAX_SHOWN - 100);
    let text = shown(&format!("{before} {token} and more"));
    assert!(text.is_cut);
    let pieces = text.pieces.iter();
    let all: String = pieces.map(|piece| piece.text.as_str()).collect();
    assert!(!all.contains("Ab3Ab3"));
}

#[test]
fn names_the_apps_whose_conversations_it_cant_read() {
    let mac = Mac::new();
    let unread = || list(&mac.places, &Cache::default()).unread;
    assert!(unread().is_empty());
    fs::create_dir_all(&mac.places.kimi).unwrap();
    fs::create_dir_all(&mac.places.opencode).unwrap();
    assert_eq!(unread(), [AppId::Kimi, AppId::Opencode]);
}
