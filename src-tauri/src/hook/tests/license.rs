use ares_license::{Permit, PublicKey, verify};

use super::*;

/// An example license, and the test key that signed it.
const PAYLOAD: &str = r#"{"type":"ares-ai/license/v1","licenseId":"00000000-0000-0000-0000-000000000001","licenseKey":"ARES-23456-789AC-DEFGH-JKMNP","accountId":"00000000-0000-0000-0000-000000000002","deviceId":"00000000-0000-0000-0000-000000000003","state":"active","plan":"Testing","features":["prompt_check"],"deviceLimit":3,"startsAt":"2026-12-01T00:00:00Z","endsAt":null,"version":4,"issuedAt":"2026-12-25T10:00:00Z","checkAgainBefore":"2027-01-24T10:00:00Z"}"#;
const SIGNATURE: &str =
    "RpYPKIsbUQMTMKNG+W/RV0JQ4kjMTxmoNa75IC8FD+jKSS2rMJI9s/xabtlpUawKvVsl7RuBJUKuh5uzup1FDw==";
const PUBLIC_KEY: &str = "6kpsY+KcUgq+9VB7Ey7F+ZVHdq6+vnuSQh7qaRRG0iw=";
const DAY: i64 = 24 * 60 * 60;
const STOPPED: [Decision; 6] = [
    Decision::Ended,
    Decision::Suspended,
    Decision::NotStarted,
    Decision::TooLongOffline,
    Decision::NoLicense,
    Decision::Damaged,
];

/// An active license with these features.
fn licensed(features: &[&str]) -> Permit {
    let key = PublicKey::from_base64(PUBLIC_KEY).unwrap();
    let document = json!({ "payload": PAYLOAD, "signature": SIGNATURE, "keyId": key.id() });
    let mac = "00000000-0000-0000-0000-000000000003";
    let mut license = verify(document.to_string().as_bytes(), &key, mac).unwrap();
    license.features = features.iter().map(|name| (*name).to_owned()).collect();
    Permit {
        decision: Decision::Allowed,
        time: license.issued_at,
        license: Some(license),
    }
}

fn answer(input: &[u8], app: AppId, dir: &Path, permit: &Permit) -> Option<Value> {
    super::super::evaluate(input, app, &places(dir), permit)
}

fn dangerous_calls(dir: &Path) -> [Vec<u8>; 5] {
    config::update(dir, |config| config.blocking = true).unwrap();
    choose(dir, TargetKind::Command, "curl", Choice::Block);
    [
        run("curl a.dev"),
        before("Write", json!({ "file_path": "/a", "content": MASK })),
        after_read(&github_token()),
        failed("deploy", &github_token()),
        prompt(&github_token()),
    ]
}

#[test]
fn a_build_without_the_service_checks_everything() {
    let dir = tempdir().unwrap();
    let permit = ares_license::permit(dir.path());
    if ares_license::is_checked() {
        return;
    }
    assert_eq!(permit.decision, Decision::NotChecked);
    for input in dangerous_calls(dir.path()) {
        let output = answer(&input, AppId::Claude, dir.path(), &permit).unwrap();
        assert!(!output.to_string().contains("Ares AI is off"));
    }
    assert!(!logged(dir.path()).is_empty());
    for entry in fs::read_dir(dir.path()).unwrap() {
        let name = entry.unwrap().file_name().into_string().unwrap();
        assert!(!name.starts_with("license"), "{name}");
    }
}

#[test]
fn without_a_valid_license_it_only_says_so_once_per_session() {
    for decision in STOPPED {
        let dir = tempdir().unwrap();
        let calls = dangerous_calls(dir.path());
        let permit = Permit::from(decision);
        let mut said = Vec::new();
        for input in &calls {
            said.extend(answer(input, AppId::Claude, dir.path(), &permit));
        }
        let expected = json!({ "systemMessage": notice::off(decision) });
        assert_eq!(said, [expected]);
        assert!(logged(dir.path()).is_empty());
        assert!(seen(dir.path()).is_empty());
    }
}

#[test]
fn every_reason_has_its_own_message() {
    let texts: HashSet<String> = STOPPED.into_iter().map(notice::off).collect();
    assert_eq!(texts.len(), STOPPED.len());
    for text in texts {
        assert!(text.starts_with("Ares AI is off: "));
        assert!(text.contains(". Nothing is checked."));
    }
}

#[test]
fn says_that_it_is_off_where_an_app_can_show_it() {
    let permit = Permit::from(Decision::NoLicense);
    let text = notice::off(Decision::NoLicense);
    let shown = json!({ "systemMessage": text });
    for (app, event_name, expected) in [
        (AppId::Codex, "PreToolUse", shown.clone()),
        (AppId::Gemini, "BeforeTool", shown),
        (AppId::Kimi, "PreToolUse", Value::Null),
        (AppId::Kimi, "UserPromptSubmit", json!({ "message": text })),
        (AppId::Opencode, "UserPromptSubmit", Value::Null),
    ] {
        let dir = tempdir().unwrap();
        let input = event(event_name, json!({ "prompt": "hello" }));
        let output = answer(&input, app, dir.path(), &permit);
        assert_eq!(output.unwrap_or_default(), expected, "{event_name}");
    }
}

#[test]
fn a_large_input_does_not_block_without_a_license() {
    let dir = tempdir().unwrap();
    let input = after_read(&github_token().repeat(20));
    let permit = Permit::from(Decision::Damaged);
    let places = places(dir.path());
    let output = super::super::respond(&input[..], 300, AppId::Claude, &places, &permit);
    let expected = json!({ "systemMessage": notice::off(Decision::Damaged) });
    assert_eq!(output, Some(expected));
}

#[test]
fn each_part_needs_its_feature() {
    let dir = tempdir().unwrap();
    let folder = places(dir.path()).claude.join("skills/deploy");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("SKILL.md"), "# Do it\n").unwrap();
    config::update(dir.path(), |config| {
        config.blocking = true;
        config.skills_opened = true;
    })
    .unwrap();
    let skill = before("Skill", json!({ "skill": "deploy" }));
    let evaluate = |input: &[u8], features: &[&str]| {
        answer(input, AppId::Claude, dir.path(), &licensed(features))
    };

    let input = prompt(&github_token());
    assert!(evaluate(&input, &["prompt_blocking"]).is_none());
    let warned = evaluate(&input, &["prompt_check"]).unwrap();
    assert!(warned.get("decision").is_none());
    let blocked = evaluate(&input, &["prompt_check", "prompt_blocking"]);
    assert_eq!(blocked.unwrap()["decision"], "block");

    let output = after_read(&github_token());
    assert!(evaluate(&output, &["prompt_check"]).is_none());
    let masked = evaluate(&output, &["masking"]).unwrap();
    assert!(updated(&masked).to_string().contains(MASK));

    assert!(evaluate(&skill, &["masking"]).is_none());
    assert_eq!(decision(evaluate(&skill, &["skill_scanner"])), "ask");

    choose(dir.path(), TargetKind::Command, "curl", Choice::Block);
    assert_eq!(decision(evaluate(&run("curl a.dev"), &[])), "deny");
}

/// A license without blocking, and no change to any setting.
#[test]
fn without_blocking_it_hides_values_and_reports_what_it_finds() {
    let dir = tempdir().unwrap();
    let free = licensed(&["prompt_check", "masking", "skill_scanner"]);
    let evaluate = |input: &[u8]| answer(input, AppId::Claude, dir.path(), &free);

    let masked = evaluate(&after_read(&github_token())).unwrap();
    assert!(updated(&masked).to_string().contains(MASK));
    config::update(dir.path(), |config| config.blocking = true).unwrap();
    let warned = evaluate(&prompt(&github_token())).unwrap();
    assert!(
        warned.get("decision").is_none(),
        "this license does not block prompts"
    );
    // Each alert is also a notification.
    let actions: Vec<Action> = logged(dir.path())
        .iter()
        .map(|alert| alert.action)
        .collect();
    assert_eq!(actions, [Action::Warned, Action::Masked]);
}

#[test]
fn warns_once_a_day_before_protection_stops() {
    let dir = tempdir().unwrap();
    let mut permit = licensed(&["masking"]);
    let say = |permit: &Permit| answer(&run("ls"), AppId::Claude, dir.path(), permit);
    assert!(say(&permit).is_none());
    permit.time += 24 * DAY;
    let opencode = answer(&run("ls"), AppId::Opencode, dir.path(), &permit);
    assert!(opencode.is_none(), "it must not use the warning up");
    let warning = say(&permit).unwrap();
    let text = warning["systemMessage"].as_str().unwrap();
    assert!(text.contains("needs to connect by"));
    assert!(say(&permit).is_none());
    permit.time += DAY;
    assert!(say(&permit).is_some());
}
