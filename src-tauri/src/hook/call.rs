use std::path::Path;
use std::process;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use ares_detect::Finding;
use serde::Deserialize;
use serde_json::Value;

use crate::alerts::{Action, Alert, Source, SourceKind};
use crate::events;

const HIDDEN: &str = "••••";
const MAX_PROGRAM_LEN: usize = 64;

static SEQUENCE: AtomicU32 = AtomicU32::new(0);

/// What a hook input is about, without the data that Claude receives.
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Call {
    pub hook_event_name: String,
    pub session_id: Option<String>,
    cwd: Option<String>,
    tool_name: Option<String>,
    tool_input: Option<Target>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Target {
    file_path: Option<Value>,
    notebook_path: Option<Value>,
    command: Option<Value>,
}

impl Call {
    pub fn alert(&self, source: Source, action: Action, findings: Vec<Finding>) -> Alert {
        let since_epoch = SystemTime::now().duration_since(UNIX_EPOCH);
        let at = since_epoch.map_or(0, |elapsed| elapsed.as_millis() as u64);
        let sequence = SEQUENCE.fetch_add(1, Ordering::Relaxed);
        Alert {
            id: format!("{at}-{}-{sequence}", process::id()),
            at,
            project: project_name(self.cwd.as_deref().unwrap_or_default()),
            session_id: self.session_id.clone().unwrap_or_default(),
            action,
            source,
            findings,
        }
    }

    pub fn source(&self) -> Source {
        if self.hook_event_name == events::PROMPT {
            return Source::default();
        }
        let tool = self.tool_name.as_deref().unwrap_or_default();
        let (kind, name) = match tool {
            "Bash" | "PowerShell" | "Monitor" => (SourceKind::Command, self.program()),
            "Read" | "Edit" | "MultiEdit" | "Write" | "NotebookEdit" => {
                (SourceKind::File, self.path())
            }
            _ => (SourceKind::Tool, None),
        };
        let kind = match (kind, name) {
            (SourceKind::File, None) => SourceKind::Tool,
            _ => kind,
        };
        Source {
            kind,
            name: without_secrets(name.unwrap_or(tool)),
        }
    }

    fn path(&self) -> Option<&str> {
        let input = self.tool_input.as_ref()?;
        let path = input.file_path.as_ref().or(input.notebook_path.as_ref());
        path?.as_str()
    }

    fn program(&self) -> Option<&str> {
        program(self.tool_input.as_ref()?.command.as_ref()?.as_str()?)
    }
}

/// Finds the program name, and gives up rather than return anything that could be an argument.
fn program(command: &str) -> Option<&str> {
    let mut rest = command.trim_start_matches(is_gap);
    loop {
        if let Some(comment) = rest.strip_prefix('#') {
            let (_, next) = comment.split_once('\n')?;
            rest = next.trim_start_matches(is_gap);
            continue;
        }
        let word = &rest[..word_len(rest)];
        if !is_assignment(word) {
            let name = word.rsplit('/').next()?;
            return is_program(name).then_some(name);
        }
        rest = rest[word.len()..].trim_start_matches(is_gap);
    }
}

fn is_gap(c: char) -> bool {
    c.is_whitespace() || matches!(c, ';' | '&' | '|')
}

fn word_len(text: &str) -> usize {
    let mut quote = None;
    let mut escaped = false;
    for (at, c) in text.char_indices() {
        match quote {
            _ if escaped => escaped = false,
            Some(open) if c == open => quote = None,
            _ if c == '\\' && quote != Some('\'') => escaped = true,
            Some(_) => {}
            None if matches!(c, '"' | '\'' | '`') => quote = Some(c),
            None if is_gap(c) || matches!(c, '<' | '>' | '(' | ')') => return at,
            None => {}
        }
    }
    text.len()
}

fn is_assignment(word: &str) -> bool {
    let name = word.split_once('=').map(|(name, _)| name);
    name.is_some_and(|name| {
        let valid = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
        !name.is_empty() && name.trim_end_matches('+').bytes().all(valid)
    })
}

fn is_program(name: &str) -> bool {
    let valid = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'+');
    !name.is_empty() && name.len() <= MAX_PROGRAM_LEN && name.bytes().all(valid)
}

fn without_secrets(name: &str) -> String {
    let mut clean = name.to_owned();
    for location in ares_detect::locate(name).into_iter().rev() {
        clean.replace_range(location.span, HIDDEN);
    }
    clean
}

fn project_name(cwd: &str) -> String {
    let name = Path::new(cwd).file_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn source(tool: &str, input: Value) -> (SourceKind, String) {
        let call = json!({
            "hook_event_name": "PostToolUse",
            "tool_name": tool,
            "tool_input": input
        });
        let source = serde_json::from_value::<Call>(call).unwrap().source();
        (source.kind, source.name)
    }

    #[test]
    fn names_the_program_only() {
        for (command, expected) in [
            ("curl -H 'x: y' https://a.dev", Some("curl")),
            ("  /usr/bin/env node", Some("env")),
            ("cat<file", Some("cat")),
            ("TOKEN=abc curl x", Some("curl")),
            ("A='b c' B=\"d \\\" e\" npm test", Some("npm")),
            ("A=1; B=2 && make", Some("make")),
            ("# look around\n\nls -la", Some("ls")),
            ("TOKEN=$(cat secret file) curl x", None),
            ("TOKEN='unfinished value", None),
            ("'my program' x", None),
            ("$PROGRAM x", None),
            ("(cd x)", None),
            ("# only a comment", None),
            ("", None),
        ] {
            assert_eq!(program(command), expected, "{command}");
        }
    }

    #[test]
    fn describes_files_commands_and_tools() {
        let read = source("Read", json!({ "file_path": "/a/.env" }));
        assert_eq!(read, (SourceKind::File, "/a/.env".to_owned()));
        let notebook = source("NotebookEdit", json!({ "notebook_path": "/a.ipynb" }));
        assert_eq!(notebook, (SourceKind::File, "/a.ipynb".to_owned()));
        let bash = source("Bash", json!({ "command": "env | sort" }));
        assert_eq!(bash, (SourceKind::Command, "env".to_owned()));
        let unclear = source("Bash", json!({ "command": "$X" }));
        assert_eq!(unclear, (SourceKind::Command, "Bash".to_owned()));
        let mcp = source("mcp__db__query", json!({ "command": ["x"] }));
        assert_eq!(mcp, (SourceKind::Tool, "mcp__db__query".to_owned()));
        assert_eq!(source("Read", json!(null)).0, SourceKind::Tool);
    }

    #[test]
    fn hides_secrets_in_a_path() {
        let token = format!("ghp_{}", "a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6q7R8");
        let (_, name) = source("Read", json!({ "file_path": format!("/tmp/{token}/x") }));
        assert_eq!(name, "/tmp/••••/x");
    }

    #[test]
    fn project_is_the_last_component() {
        assert_eq!(project_name("/Users/dev/shop/"), "shop");
        assert_eq!(project_name("/"), "");
        assert_eq!(project_name(""), "");
    }
}
