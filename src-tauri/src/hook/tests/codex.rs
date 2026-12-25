use super::*;

fn evaluate(input: &[u8], dir: &Path) -> Option<Value> {
    super::super::evaluate(input, AppId::Codex, &places(dir), &unchecked())
}

fn answer(input: &[u8], dir: &Path) -> Value {
    evaluate(input, dir).unwrap()
}

fn patch(path: &str) -> Vec<u8> {
    let patch = format!("*** Begin Patch\n*** Update File: {path}\n@@\n-a\n+b\n*** End Patch");
    before("apply_patch", json!({ "command": patch }))
}

#[test]
fn an_answer_has_only_fields_that_codex_knows() {
    let dir = tempdir().unwrap();
    let input = prompt(&github_token());
    let warning = answer(&input, dir.path());
    assert_eq!(warning.as_object().unwrap().len(), 1);
    assert!(warning["systemMessage"].is_string());

    config::update(dir.path(), |config| config.blocking = true).unwrap();
    let blocked = answer(&input, dir.path());
    assert_eq!(blocked.as_object().unwrap().len(), 2);
    assert_eq!(blocked["decision"], "block");
    assert!(blocked["reason"].is_string());
    for alert in logged(dir.path()) {
        assert_eq!(alert.app, AppId::Codex);
    }
}

#[test]
fn replaces_the_output_of_a_command() {
    let dir = tempdir().unwrap();
    let input = json!({ "command": "cat .env" });
    let output = json!(format!("TOKEN={}\n", github_token()));
    let output = answer(&after("Bash", input, output), dir.path());
    assert_eq!(output["decision"], "block");
    assert_eq!(output["reason"], format!("TOKEN={MASK}\n"));
    let specific = output["hookSpecificOutput"].as_object().unwrap();
    assert_eq!(specific.len(), 2);
    assert_eq!(specific["hookEventName"], "PostToolUse");
    assert!(specific["additionalContext"].is_string());
    let alerts = logged(dir.path());
    assert_eq!(alerts[0].action, Action::Masked);
    assert_eq!(alerts[0].app, AppId::Codex);
    assert_nothing_stored(dir.path(), BODY);
}

#[test]
fn replaces_the_result_of_a_service() {
    let dir = tempdir().unwrap();
    let result = json!({ "content": [{ "type": "text", "text": github_token() }] });
    let output = answer(&after("mcp__db__query", json!({}), result), dir.path());
    let expected = json!({ "content": [{ "type": "text", "text": MASK }] });
    assert_eq!(output["reason"], expected.to_string());
}

#[test]
fn blocks_instead_of_asking() {
    let dir = tempdir().unwrap();
    choose(dir.path(), TargetKind::Command, "curl", Choice::Ask);
    for input in [
        run("curl a.dev"),
        query("PreToolUse", "a new service"),
        patch("~/.ssh/config"),
    ] {
        let output = answer(&input, dir.path());
        let specific = &output["hookSpecificOutput"];
        assert_eq!(specific["permissionDecision"], "deny");
        let reason = specific["permissionDecisionReason"].as_str().unwrap();
        assert!(reason.contains("Codex can't ask"));
        assert!(reason.contains("in Ares AI"));
    }
    assert_eq!(logged(dir.path())[0].action, Action::Denied);
    choose(dir.path(), TargetKind::Command, "curl", Choice::Allow);
    assert!(evaluate(&run("curl a.dev"), dir.path()).is_none());
}

#[test]
fn a_rule_for_edit_covers_a_patch() {
    let dir = tempdir().unwrap();
    choose(dir.path(), TargetKind::Tool, "Edit", Choice::Block);
    let output = answer(&patch("src/main.rs"), dir.path());
    let specific = &output["hookSpecificOutput"];
    assert_eq!(specific["permissionDecision"], "deny");
}

#[test]
fn stops_a_patch_with_a_placeholder() {
    let dir = tempdir().unwrap();
    let output = answer(&patch(MASK), dir.path());
    let specific = &output["hookSpecificOutput"];
    assert_eq!(specific["permissionDecision"], "deny");
    assert_eq!(specific["permissionDecisionReason"], notice::GUARDED);
    assert!(evaluate(&patch("src/main.rs"), dir.path()).is_none());
}
