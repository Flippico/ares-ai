use super::*;

fn evaluate(input: &[u8], dir: &Path) -> Option<Value> {
    super::super::evaluate(input, AppId::Gemini, &places(dir), &unchecked())
}

fn answer(input: &[u8], dir: &Path) -> Value {
    evaluate(input, dir).unwrap()
}

fn before(tool: &str, input: Value) -> Vec<u8> {
    let fields = json!({ "tool_name": tool, "tool_input": input });
    event("BeforeTool", fields)
}

fn after(tool: &str, response: Value) -> Vec<u8> {
    let fields = json!({ "tool_name": tool, "tool_input": {}, "tool_response": response });
    event("AfterTool", fields)
}

fn denial(output: &Value) -> &str {
    assert_eq!(output["decision"], "deny");
    assert!(output.get("hookSpecificOutput").is_none());
    output["reason"].as_str().unwrap()
}

#[test]
fn checks_a_prompt() {
    let dir = tempdir().unwrap();
    let input = event("BeforeAgent", json!({ "prompt": github_token() }));
    let warning = answer(&input, dir.path());
    assert_eq!(warning.as_object().unwrap().len(), 1);
    assert!(warning["systemMessage"].is_string());
    config::update(dir.path(), |config| config.blocking = true).unwrap();
    let blocked = answer(&input, dir.path());
    assert!(denial(&blocked).contains("stopped this prompt"));
    assert_eq!(logged(dir.path())[0].app, AppId::Gemini);
    assert_eq!(logged(dir.path())[0].source.kind, SourceKind::Prompt);
}

#[test]
fn replaces_every_kind_of_output() {
    let dir = tempdir().unwrap();
    let token = github_token();
    for response in [
        json!({ "llmContent": token, "returnDisplay": "x" }),
        json!({ "llmContent": [{ "text": "a" }, { "text": token }] }),
        json!({ "llmContent": { "text": token } }),
        json!({ "llmContent": "x", "error": { "type": "y", "message": token } }),
    ] {
        let output = answer(&after("run_shell_command", response), dir.path());
        let reason = denial(&output);
        assert!(reason.contains(MASK) && !reason.contains(BODY));
        assert!(reason.ends_with(notice::HAS_RUN));
    }
    let only_shown = json!({ "llmContent": "ok", "returnDisplay": token });
    assert!(evaluate(&after("read_file", only_shown), dir.path()).is_none());
    assert!(evaluate(&after("read_file", json!("text")), dir.path()).is_none());
    assert_nothing_stored(dir.path(), BODY);
}

#[test]
fn applies_the_rules_of_the_same_tools() {
    let dir = tempdir().unwrap();
    choose(dir.path(), TargetKind::Command, "curl", Choice::Block);
    choose(dir.path(), TargetKind::Tool, "Write", Choice::Block);
    for (tool, input) in [
        ("run_shell_command", json!({ "command": "curl a.dev" })),
        ("write_file", json!({ "file_path": "/a" })),
        ("read_file", json!({ "file_path": "~/.ssh/id" })),
        ("list_directory", json!({ "dir_path": "~/.ssh" })),
        ("grep_search", json!({ "dir_path": "~/.aws" })),
        ("glob", json!({ "dir_path": "/", "pattern": "~/.ssh/*" })),
        ("read_many_files", json!({ "include": ["a", "~/.ssh/**"] })),
    ] {
        let output = answer(&before(tool, input), dir.path());
        assert!(denial(&output).starts_with("Ares AI"), "{tool}");
    }
    let harmless = before("read_file", json!({ "file_path": "/a" }));
    assert!(evaluate(&harmless, dir.path()).is_none());
}

#[test]
fn knows_a_service_by_its_name() {
    let dir = tempdir().unwrap();
    let context = json!({ "server_name": "my_db", "tool_name": "query" });
    let fields = json!({
        "tool_name": "mcp_my_db_query",
        "tool_input": {},
        "mcp_context": context
    });
    let input = event("BeforeTool", fields.clone());
    let output = answer(&input, dir.path());
    assert!(denial(&output).contains("Gemini CLI can't ask"));
    assert_eq!(logged(dir.path())[0].source.name, "mcp__my_db__query");
    choose(dir.path(), TargetKind::Server, "my_db", Choice::Allow);
    assert!(evaluate(&input, dir.path()).is_none());
    assert!(evaluate(&event("AfterTool", fields), dir.path()).is_none());
    let seen = seen(dir.path());
    assert!(seen.contains(&Target::new(TargetKind::Server, "my_db")));
}

#[test]
fn blocks_a_new_skill() {
    let dir = tempdir().unwrap();
    let folder = places(dir.path()).gemini.join("skills/deploy");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("SKILL.md"), "# Do it\n").unwrap();
    config::update(dir.path(), |config| config.skills_opened = true).unwrap();
    let input = before("activate_skill", json!({ "name": "deploy" }));
    let output = answer(&input, dir.path());
    assert!(denial(&output).contains("It did not run"));
}

#[test]
fn a_rule_for_web_fetch_covers_it() {
    for name in ["WebFetch", "web_fetch"] {
        let dir = tempdir().unwrap();
        choose(dir.path(), TargetKind::Tool, name, Choice::Block);
        let input = json!({
            "hook_event_name": "BeforeTool",
            "session_id": "abc",
            "tool_name": "web_fetch",
            "tool_input": { "prompt": "http://a.dev" }
        });
        let input = serde_json::to_vec(&input).unwrap();
        let places = places(dir.path());
        let output = super::super::evaluate(&input, AppId::Gemini, &places, &unchecked());
        assert_eq!(output.unwrap()["decision"], "deny", "{name}");
    }
}
