use super::*;

fn evaluate(input: &[u8], dir: &Path) -> Option<Value> {
    super::super::evaluate(input, AppId::Kimi, &places(dir), &unchecked())
}

fn answer(input: &[u8], dir: &Path) -> Value {
    evaluate(input, dir).unwrap()
}

fn prompt_in_parts(text: &str) -> Vec<u8> {
    let image = json!({ "type": "image_url", "imageUrl": { "url": "data:x" } });
    let parts = json!([{ "type": "text", "text": text }, image]);
    let fields = json!({ "prompt": parts, "is_steer": false });
    event("UserPromptSubmit", fields)
}

fn after_command(output: &str) -> Vec<u8> {
    let input = json!({ "command": "cat .env" });
    let fields = json!({
        "agent_id": "main",
        "tool_name": "Bash",
        "tool_input": input,
        "tool_output": output
    });
    event("PostToolUse", fields)
}

fn denial(output: &Value) -> &str {
    let specific = &output["hookSpecificOutput"];
    assert_eq!(specific["permissionDecision"], "deny");
    specific["permissionDecisionReason"].as_str().unwrap()
}

fn new_output(output: &Value) -> &str {
    let output = &output["hookSpecificOutput"]["updatedToolOutput"];
    output.as_str().unwrap()
}

#[test]
fn checks_a_prompt_in_parts() {
    let dir = tempdir().unwrap();
    let input = prompt_in_parts(&github_token());
    let warning = answer(&input, dir.path());
    assert_eq!(warning.as_object().unwrap().len(), 1);
    let message = warning["message"].as_str().unwrap();
    assert!(message.contains("GitHub token") && !message.contains(BODY));

    config::update(dir.path(), |config| config.blocking = true).unwrap();
    let blocked = answer(&input, dir.path());
    assert!(denial(&blocked).contains("stopped this prompt"));
    assert_eq!(logged(dir.path())[0].app, AppId::Kimi);
    assert!(evaluate(&prompt_in_parts("hello"), dir.path()).is_none());
}

#[test]
fn replaces_an_output() {
    let dir = tempdir().unwrap();
    let input = after_command(&format!("TOKEN={}\n", github_token()));
    let output = answer(&input, dir.path());
    let output = new_output(&output);
    assert!(output.starts_with(&format!("TOKEN={MASK}\n")));
    assert!(output.ends_with(notice::MASKED));
    assert_nothing_stored(dir.path(), BODY);
    assert_eq!(logged(dir.path())[0].action, Action::Masked);
}

#[test]
fn does_not_claim_to_hide_anything_in_an_old_version() {
    let dir = tempdir().unwrap();
    let input = json!({ "command": "env" });
    let output = github_token();
    let fields = json!({ "tool_name": "Bash", "tool_input": input, "tool_output": output });
    let _ = evaluate(&event("PostToolUse", fields), dir.path());
    let alerts = logged(dir.path());
    assert_eq!(alerts.len(), 1);
    assert_eq!(alerts[0].action, Action::Exposed);
}

#[test]
fn an_output_that_was_cut_loses_its_last_word() {
    let dir = tempdir().unwrap();
    let start = format!("TOKEN={}\n", github_token());
    let half = &reversed_token()[..20];
    let filler = "x ".repeat(2000);
    let filler = &filler[..2000 - start.len() - half.len()];
    let input = after_command(&format!("{start}{filler}{half}"));
    let output = answer(&input, dir.path());
    let output = new_output(&output);
    assert!(output.contains(MASK) && output.ends_with(notice::CUT));
    assert!(!output.contains("ghp_"));
}

#[test]
fn reports_a_failed_command() {
    let dir = tempdir().unwrap();
    let error = json!({ "code": "internal", "message": github_token(), "retryable": false });
    let input = json!({ "command": "deploy" });
    let fields = json!({ "tool_name": "Bash", "tool_input": input, "error": error });
    let input = event("PostToolUseFailure", fields);
    assert!(evaluate(&input, dir.path()).is_none());
    let alerts = logged(dir.path());
    assert_eq!(alerts[0].action, Action::Exposed);
    assert_eq!(alerts[0].source.name, "deploy");
}

#[test]
fn blocks_instead_of_asking() {
    let dir = tempdir().unwrap();
    for (tool, path) in [("Read", "~/.ssh/id"), ("Write", "~/.aws/config")] {
        let output = answer(&before(tool, json!({ "path": path })), dir.path());
        assert!(denial(&output).contains("Kimi Code can't ask"));
    }
    assert!(evaluate(&before("Read", json!({ "path": "a" })), dir.path()).is_none());
}

#[test]
fn blocks_a_new_skill() {
    let dir = tempdir().unwrap();
    let folder = places(dir.path()).kimi.join("skills/deploy");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("SKILL.md"), "# Do it\n").unwrap();
    config::update(dir.path(), |config| config.skills_opened = true).unwrap();
    let output = answer(&before("Skill", json!({ "skill": "deploy" })), dir.path());
    assert!(denial(&output).contains("It did not run"));
    assert_eq!(logged(dir.path())[0].action, Action::SkillBlocked);
}

#[test]
fn shows_damaged_settings_with_the_prompt() {
    let dir = tempdir().unwrap();
    fs::write(dir.path().join("config.json"), "{").unwrap();
    assert!(evaluate(&run("ls"), dir.path()).is_none());
    let output = answer(&prompt_in_parts("hello"), dir.path());
    assert_eq!(output, json!({ "message": notice::DAMAGED_CONFIG }));
}
