use std::io::{self, Read, Write};
use std::panic;
use std::path::Path;
use std::process;
use std::time::{SystemTime, UNIX_EPOCH};

use ares_detect::Finding;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::alerts::{self, Action, Alert};
use crate::{config, notice, paths};

const MAX_INPUT: u64 = 16 * 1024 * 1024;

#[derive(Deserialize)]
struct Input {
    prompt: String,
    session_id: Option<String>,
    cwd: Option<String>,
}

/// Fails open: whatever goes wrong, the process exits 0 and the prompt is sent.
pub fn run() {
    panic::set_hook(Box::new(|_| {}));
    let _ = panic::catch_unwind(|| {
        if let Some(output) = respond() {
            let _ = writeln!(io::stdout(), "{output}");
        }
    });
}

fn respond() -> Option<Value> {
    let mut input = Vec::new();
    let mut stdin = io::stdin().lock().take(MAX_INPUT + 1);
    stdin.read_to_end(&mut input).ok()?;
    if input.len() as u64 > MAX_INPUT {
        return None;
    }
    evaluate(&input, &paths::data_dir()?)
}

fn evaluate(input: &[u8], dir: &Path) -> Option<Value> {
    let input: Input = serde_json::from_slice(input).ok()?;
    let blocking = config::load(dir).unwrap_or_default().blocking;
    let findings = ares_detect::scan(&input.prompt);
    if findings.is_empty() {
        return None;
    }
    let output = output(&findings, blocking);
    let _ = alerts::append(dir, &alert(input, findings, blocking));
    Some(output)
}

fn output(findings: &[Finding], blocking: bool) -> Value {
    if !blocking {
        return json!({ "systemMessage": notice::warning(findings) });
    }
    json!({
        "decision": "block",
        "reason": notice::refusal(findings),
        "hookSpecificOutput": {
            "hookEventName": "UserPromptSubmit",
            "suppressOriginalPrompt": true
        }
    })
}

fn alert(input: Input, findings: Vec<Finding>, blocking: bool) -> Alert {
    let since_epoch = SystemTime::now().duration_since(UNIX_EPOCH);
    let at = since_epoch.map_or(0, |elapsed| elapsed.as_millis() as u64);
    Alert {
        id: format!("{at}-{}", process::id()),
        at,
        project: project_name(input.cwd.as_deref().unwrap_or_default()),
        session_id: input.session_id.unwrap_or_default(),
        action: if blocking {
            Action::Blocked
        } else {
            Action::Warned
        },
        findings,
    }
}

fn project_name(cwd: &str) -> String {
    let name = Path::new(cwd).file_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::tempdir;

    use super::*;
    use crate::config::Config;

    const BODY: &str = "a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6q7R8";

    fn input(prompt: &str) -> Vec<u8> {
        let input = json!({
            "session_id": "abc",
            "transcript_path": "/tmp/t.jsonl",
            "cwd": "/Users/dev/work/shop",
            "permission_mode": "default",
            "hook_event_name": "UserPromptSubmit",
            "prompt": prompt
        });
        serde_json::to_vec(&input).unwrap()
    }

    #[test]
    fn stays_silent_without_findings() {
        let dir = tempdir().unwrap();
        assert!(evaluate(&input("fix the tests"), dir.path()).is_none());
        assert!(!alerts::log_path(dir.path()).exists());
    }

    #[test]
    fn warns_and_logs_without_the_secret() {
        let dir = tempdir().unwrap();
        let prompt = format!("deploy with ghp_{BODY}");
        let output = evaluate(&input(&prompt), dir.path()).unwrap();
        assert_eq!(output.as_object().unwrap().len(), 1);
        assert!(output["systemMessage"].is_string());
        assert!(!output.to_string().contains(BODY));

        let log = fs::read_to_string(alerts::log_path(dir.path())).unwrap();
        assert!(!log.contains(&BODY[..6]));
        let logged = alerts::list(dir.path(), 10).unwrap();
        assert_eq!(logged.len(), 1);
        assert_eq!(logged[0].project, "shop");
        assert_eq!(logged[0].session_id, "abc");
        assert_eq!(logged[0].action, Action::Warned);
    }

    #[test]
    fn blocks_when_configured() {
        let dir = tempdir().unwrap();
        config::save(dir.path(), Config { blocking: true }).unwrap();
        let output = evaluate(&input("PESEL 44051401359"), dir.path()).unwrap();
        assert_eq!(output["decision"], "block");
        assert!(output["reason"].is_string());
        let specific = &output["hookSpecificOutput"];
        assert_eq!(specific["hookEventName"], "UserPromptSubmit");
        assert_eq!(specific["suppressOriginalPrompt"], true);
        let logged = alerts::list(dir.path(), 10).unwrap();
        assert_eq!(logged[0].action, Action::Blocked);
    }

    #[test]
    fn still_warns_when_logging_fails() {
        let dir = tempdir().unwrap();
        fs::create_dir(alerts::log_path(dir.path())).unwrap();
        assert!(evaluate(&input("PESEL 44051401359"), dir.path()).is_some());
    }

    #[test]
    fn fails_open_on_bad_input_or_config() {
        let dir = tempdir().unwrap();
        assert!(evaluate(b"{", dir.path()).is_none());
        assert!(evaluate(b"{\"prompt\": 5}", dir.path()).is_none());
        fs::write(dir.path().join("config.json"), "{").unwrap();
        let output = evaluate(&input("PESEL 44051401359"), dir.path()).unwrap();
        assert!(output["systemMessage"].is_string());
    }

    #[test]
    fn project_is_the_last_component() {
        assert_eq!(project_name("/Users/dev/shop/"), "shop");
        assert_eq!(project_name("/"), "");
        assert_eq!(project_name(""), "");
    }
}
