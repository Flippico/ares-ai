use std::fs;
use std::path::{Path, PathBuf};

use ares_skills::Hash;
use serde_json::{Value, json};
use toml_edit::{DocumentMut, TableLike};

use super::{AppId, command};
use crate::events;
use crate::files;

const FILE: &str = "config.toml";

/// The settings of Codex. Ares AI only reads them, and only to see whether hooks are on and
/// whether the user has approved its own.
///
/// Codex stores an approval as a hash of the hook, under the place where it is defined.
#[derive(Default)]
pub struct Config(DocumentMut);

impl Config {
    /// Unreadable settings approve nothing.
    pub fn load(folder: &Path) -> Self {
        let bytes = files::read_if_exists(&folder.join(FILE)).ok().flatten();
        let text = bytes.and_then(|bytes| String::from_utf8(bytes).ok());
        let document = text.and_then(|text| text.parse().ok());
        Self(document.unwrap_or_default())
    }

    pub fn disables_hooks(&self) -> bool {
        let features = self.0.get("features").and_then(|item| item.as_table_like());
        features.is_some_and(|features| {
            let mut names = ["hooks", "codex_hooks"].into_iter();
            names.any(|name| features.get(name).and_then(|on| on.as_bool()) == Some(false))
        })
    }

    /// True when every hook of ours is approved in its current form.
    pub fn approves(&self, settings: &Value, exe: &Path, file: &Path) -> bool {
        let hooks = self.0.get("hooks").and_then(|item| item.as_table_like());
        let state = hooks.and_then(|hooks| hooks.get("state")?.as_table_like());
        let Some(state) = state else {
            return false;
        };
        let command = command::build(&exe.to_string_lossy(), AppId::Codex);
        let files = spellings(file);
        let mut events = AppId::Codex.events().iter();
        events.all(|event| is_approved(state, settings, event, &command, &files))
    }
}

/// Codex can name the file as it is written, or where the links lead. A file of a project has
/// another path, so its approvals never count for this one.
fn spellings(file: &Path) -> Vec<PathBuf> {
    let mut files = vec![file.to_owned()];
    if let (Some(folder), Some(name)) = (file.parent(), file.file_name()) {
        files.extend(fs::canonicalize(folder).map(|folder| folder.join(name)));
    }
    files.extend(fs::canonicalize(file));
    files
}

fn is_approved(
    state: &dyn TableLike,
    settings: &Value,
    event: &str,
    command: &str,
    files: &[PathBuf],
) -> bool {
    let groups = settings["hooks"][event].as_array().into_iter().flatten();
    let mut places = groups.enumerate().flat_map(|(group, value)| {
        let hooks = value["hooks"].as_array().into_iter().flatten();
        let hooks = hooks.enumerate();
        hooks.map(move |(index, hook)| (group, index, hook))
    });
    let place = places.find(|(_, _, hook)| hook["command"] == command);
    let Some((group, index, hook)) = place else {
        return false;
    };
    let label = label(event);
    let key = |file: &PathBuf| format!("{}:{label}:{group}:{index}", file.display());
    let keys: Vec<String> = files.iter().map(key).collect();
    let hash = hook_hash(label, hook);
    let mut entries = keys.iter().filter_map(|key| state.get(key));
    entries.any(|entry| {
        let value = |name: &str| entry.as_table_like()?.get(name);
        let approved = value("trusted_hash").and_then(|hash| hash.as_str());
        let is_enabled = value("enabled").and_then(|on| on.as_bool()) != Some(false);
        is_enabled && approved == Some(hash.as_str())
    })
}

fn label(event: &str) -> &'static str {
    match event {
        events::PROMPT => "user_prompt_submit",
        events::BEFORE_TOOL => "pre_tool_use",
        _ => "post_tool_use",
    }
}

/// The hash from Codex's own source code: SHA-256 of the hook as JSON with sorted keys.
fn hook_hash(label: &str, hook: &Value) -> String {
    let hook = json!({
        "async": false,
        "command": hook["command"],
        "timeout": hook["timeout"],
        "type": "command"
    });
    let identity = json!({ "event_name": label, "hooks": [hook] });
    let hash = String::from(Hash::of(identity.to_string().as_bytes()));
    format!("sha256:{hash}")
}

#[cfg(test)]
pub fn approval(event: &str, folder: &Path, hook: &Value) -> String {
    let label = label(event);
    let file = folder.join(AppId::Codex.settings_file());
    let hash = hook_hash(label, hook);
    let key = format!("{}:{label}:0:0", file.display());
    format!("[hooks.state.\"{key}\"]\ntrusted_hash = \"{hash}\"\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_a_hook_like_codex() {
        let hook = json!({ "type": "command", "command": "a 'b'", "timeout": 10 });
        let text = r#"{"event_name":"pre_tool_use","hooks":[{"async":false,"command":"a 'b'","timeout":10,"type":"command"}]}"#;
        let expected = format!("sha256:{}", String::from(Hash::of(text.as_bytes())));
        assert_eq!(hook_hash("pre_tool_use", &hook), expected);
    }
}
