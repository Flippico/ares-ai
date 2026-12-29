use super::*;

fn evaluate(input: &[u8], dir: &Path) -> Option<Value> {
    super::super::evaluate(input, AppId::Opencode, &places(dir), &unchecked())
}

fn reason(output: Option<Value>) -> String {
    let output = output.unwrap();
    let reason = &output["hookSpecificOutput"]["permissionDecisionReason"];
    reason.as_str().unwrap().to_owned()
}

#[test]
fn applies_the_rules_of_the_same_tools() {
    let dir = tempdir().unwrap();
    let patch = "*** Begin Patch\n*** Delete File: ~/.ssh/id\n*** End Patch";
    for (tool, input) in [
        ("read", json!({ "path": "~/.ssh/id" })),
        ("write", json!({ "path": "~/.ssh/id" })),
        ("grep", json!({ "path": "~/.ssh", "pattern": "x" })),
        ("patch", json!({ "patchText": patch })),
    ] {
        let output = evaluate(&before(tool, input), dir.path());
        assert_eq!(decision(output.clone()), "ask", "{tool}");
        assert!(reason(output).contains("before opencode uses"));
    }
    choose(dir.path(), TargetKind::Command, "curl", Choice::Block);
    let input = before("shell", json!({ "command": "curl a.dev" }));
    assert!(reason(evaluate(&input, dir.path())).contains("do not allow"));
    let other = before("todo", json!({ "id": 1, "name": "x" }));
    assert!(evaluate(&other, dir.path()).is_none());
}

#[test]
fn masks_a_result_and_an_error() {
    let dir = tempdir().unwrap();
    let content = json!([{ "type": "text", "text": github_token() }]);
    for response in [
        json!({ "output": github_token(), "content": content }),
        json!({ "message": github_token() }),
    ] {
        let input = after("shell", json!({ "command": "env" }), response.clone());
        let output = evaluate(&input, dir.path()).unwrap();
        let expected = response.to_string().replace(&github_token(), MASK);
        assert_eq!(updated(&output).to_string(), expected);
    }
    assert_eq!(logged(dir.path())[0].app, AppId::Opencode);
    assert_eq!(logged(dir.path())[0].source.name, "env");
}

#[test]
fn checks_a_skill_by_its_id() {
    let dir = tempdir().unwrap();
    let folder = places(dir.path()).opencode.join("skills/deploy");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("SKILL.md"), "# Do it\n").unwrap();
    config::update(dir.path(), |config| {
        config.skills_opened = true;
        config.skill_block = true;
    })
    .unwrap();
    let started = evaluate(&before("skill", json!({ "id": "deploy" })), dir.path());
    assert!(reason(started).contains("It did not run"));
    let fields = json!({ "command_name": "deploy" });
    let attached = event("UserPromptExpansion", fields);
    let output = evaluate(&attached, dir.path()).unwrap();
    assert_eq!(output["decision"], "block");
}

#[test]
fn a_rule_for_agents_covers_its_subagents() {
    for name in ["Agent", "subagent"] {
        let dir = tempdir().unwrap();
        choose(dir.path(), TargetKind::Tool, name, Choice::Block);
        let input = before(
            "subagent",
            json!({ "prompt": "list files", "description": "x" }),
        );
        assert_eq!(decision(evaluate(&input, dir.path())), "deny", "{name}");
    }
}
