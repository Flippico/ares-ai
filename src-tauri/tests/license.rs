//! Runs the hook as Claude Code does, as a process of its own. This needs a build with the key of
//! the example, whose private half is public. The build script refuses that key for a release.

#[path = "../../crates/ares-license/tests/common/mod.rs"]
mod common;

use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use ares_license::{Store, save_device_id, service_key};
use common::{KEY_ID, MAC, changed, key};
use serde_json::{Value, json};
use tempfile::{TempDir, tempdir};

const FEATURES: [&str; 4] = [
    "prompt_check",
    "prompt_blocking",
    "masking",
    "skill_scanner",
];
const LONGEST: Duration = Duration::from_secs(2);

struct Mac {
    home: TempDir,
    data: PathBuf,
}

impl Mac {
    /// Blocks `curl` and prompts with sensitive data, so that a license could make a difference.
    fn new() -> Self {
        let home = tempdir().unwrap();
        let support = home.path().join("Library/Application Support");
        let data = support.join("ai.flippico.ares");
        fs::create_dir_all(&data).unwrap();
        let curl = json!({ "kind": "command", "name": "curl" });
        let rules = json!([{ "target": curl, "choice": "block" }]);
        fs::write(data.join("policy.json"), rules.to_string()).unwrap();
        let config = json!({ "blocking": true });
        fs::write(data.join("config.json"), config.to_string()).unwrap();
        Self { home, data }
    }

    fn with_license(state: &str) -> Self {
        let mac = Self::new();
        let document = changed(json!({
            "state": state,
            "features": FEATURES,
            "startsAt": "2020-01-01T00:00:00Z",
            "issuedAt": "2020-01-01T00:00:00Z",
            "checkAgainBefore": "2999-01-01T00:00:00Z"
        }));
        save_device_id(&mac.data, MAC).unwrap();
        Store::new(&mac.data, key(), MAC).save(&document).unwrap();
        mac
    }

    /// Whatever the license says, the hook ends well and in time.
    fn hook(&self, input: &Value) -> Option<Value> {
        let start = Instant::now();
        let mut hook = Command::new(env!("CARGO_BIN_EXE_ares-ai"))
            .arg("hook")
            .env_clear()
            .env("HOME", self.home.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = hook.stdin.take().unwrap();
        stdin.write_all(input.to_string().as_bytes()).unwrap();
        drop(stdin);
        let result = hook.wait_with_output().unwrap();
        assert!(result.status.success());
        assert!(result.stderr.is_empty());
        assert!(start.elapsed() < LONGEST, "{:?}", start.elapsed());
        serde_json::from_slice(&result.stdout).ok()
    }

    fn has(&self, file: &str) -> bool {
        self.data.join(file).exists()
    }
}

fn event(name: &str, fields: Value) -> Value {
    let mut input = json!({ "session_id": "s", "cwd": "/", "hook_event_name": name });
    let fields = fields.as_object().unwrap().clone();
    input.as_object_mut().unwrap().extend(fields);
    input
}

/// A call that a rule blocks, an output with a token, and a prompt with one.
fn calls() -> [Value; 3] {
    // Not a row such as `a1b2c3`, which counts as a dummy value.
    let token = format!("ghp_{}", "T7Kq2Zp9Xw4Lm8Rt3Bn6Yc1Hs5Dj0Gf7Ua2E");
    let curl = json!({ "command": "curl a.dev" });
    [
        event(
            "PreToolUse",
            json!({ "tool_name": "Bash", "tool_input": curl }),
        ),
        event(
            "PostToolUse",
            json!({ "tool_name": "Read", "tool_input": {}, "tool_response": token }),
        ),
        event("UserPromptSubmit", json!({ "prompt": token })),
    ]
}

fn damage(mac: &Mac, file: &str) {
    let path = mac.data.join(file);
    assert!(path.exists(), "{file}");
    fs::write(path, "{").unwrap();
}

#[test]
#[ignore = "needs a build with the key of the example"]
fn a_valid_license_lets_the_hook_work() {
    assert_eq!(service_key().unwrap().id(), KEY_ID);
    let mac = Mac::with_license("active");
    let [curl, output, prompt] = calls().map(|call| mac.hook(&call));
    let curl = curl.expect("the rule blocks curl");
    let specific = &curl["hookSpecificOutput"];
    assert_eq!(specific["permissionDecision"], "deny");
    // For now Ares AI only warns about sensitive data: it replaces and stops nothing.
    let output = output.expect("a warning about the token");
    assert!(output["systemMessage"].is_string());
    assert!(output.get("hookSpecificOutput").is_none());
    let prompt = prompt.expect("a warning about the prompt");
    assert!(prompt["systemMessage"].is_string());
    assert!(prompt.get("decision").is_none());
    assert!(mac.has("alerts.jsonl"));
    let harmless = json!({ "tool_name": "Bash", "tool_input": { "command": "ls" } });
    assert_eq!(mac.hook(&event("PreToolUse", harmless)), None);
}

#[test]
#[ignore = "needs a build with the key of the example"]
fn without_a_valid_license_every_call_goes_through() {
    assert_eq!(service_key().unwrap().id(), KEY_ID);
    let unreadable = "the license on this Mac can't be read";
    let damaged = |file: &str| {
        let mac = Mac::with_license("active");
        damage(&mac, file);
        mac
    };
    for (mac, reason) in [
        (Mac::with_license("expired"), "your license has ended"),
        (damaged("license.json"), unreadable),
        (damaged("license-seen"), unreadable),
        (damaged("device-id"), unreadable),
        (Mac::new(), "this Mac has no license"),
    ] {
        let said = calls().map(|call| mac.hook(&call));
        let text =
            format!("Ares AI is off: {reason}. Nothing is checked. Open Ares AI to change that.");
        assert_eq!(said, [Some(json!({ "systemMessage": text })), None, None]);
        assert!(!mac.has("alerts.jsonl") && !mac.has("usage.json"));
    }
}
