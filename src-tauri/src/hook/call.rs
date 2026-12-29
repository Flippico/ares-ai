use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

use ares_detect::Finding;
use serde::de::{IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};
use serde_json::{Value, json};

use super::lenient;
use crate::alerts::{Action, Alert, Source, SourceKind};
use crate::apps::AppId;
use crate::events;

/// The lines of a patch that name a file.
const PATCH_LINES: [&str; 4] = [
    "*** Add File: ",
    "*** Update File: ",
    "*** Delete File: ",
    "*** Move to: ",
];
/// The tools of other apps that do the same as one of Claude Code. With one name for all, a rule
/// covers all.
const GEMINI_TOOLS: [(&str, &str); 10] = [
    ("run_shell_command", "Bash"),
    ("read_file", "Read"),
    ("write_file", "Write"),
    ("replace", "Edit"),
    ("grep_search", "Grep"),
    ("search_file_content", "Grep"),
    ("glob", "Glob"),
    ("list_directory", "LS"),
    ("activate_skill", "Skill"),
    ("web_fetch", "WebFetch"),
];
const OPENCODE_TOOLS: [(&str, &str); 9] = [
    ("shell", "Bash"),
    ("read", "Read"),
    ("write", "Write"),
    ("edit", "Edit"),
    ("patch", "apply_patch"),
    ("grep", "Grep"),
    ("glob", "Glob"),
    ("skill", "Skill"),
    ("subagent", "Agent"),
];
/// Copilot already uses some names of Claude Code itself.
const COPILOT_TOOLS: [(&str, &str); 13] = [
    ("bash", "Bash"),
    ("write_bash", "Bash"),
    ("view", "Read"),
    ("create", "Write"),
    ("edit", "Edit"),
    ("str_replace_editor", "Edit"),
    ("grep", "Grep"),
    ("rg", "Grep"),
    ("glob", "Glob"),
    ("web_fetch", "WebFetch"),
    ("web_search", "WebSearch"),
    ("skill", "Skill"),
    ("task", "Agent"),
];
/// What an alert calls the text that is typed into a running terminal.
const TYPED: &str = "Terminal input";
const HIDDEN: &str = "••••";
const MAX_PROGRAM_LEN: usize = 64;

/// What a hook input is about, without the data that the AI receives.
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Call {
    #[serde(skip)]
    pub app: AppId,
    #[serde(deserialize_with = "read_event")]
    pub hook_event_name: String,
    #[serde(deserialize_with = "lenient::text")]
    pub session_id: Option<String>,
    #[serde(deserialize_with = "lenient::text")]
    agent_id: Option<String>,
    #[serde(deserialize_with = "lenient::text")]
    agent_type: Option<String>,
    /// Set by our plugin for opencode.
    #[serde(deserialize_with = "lenient::flag")]
    pub from_agent: bool,
    #[serde(deserialize_with = "lenient::text")]
    cwd: Option<String>,
    timestamp: Option<IgnoredAny>,
    transcript_path: Option<IgnoredAny>,
    #[serde(deserialize_with = "lenient::text")]
    tool_name: Option<String>,
    #[serde(deserialize_with = "read_input")]
    tool_input: Option<Input>,
    #[serde(deserialize_with = "lenient::value")]
    mcp_server: Option<Value>,
    #[serde(deserialize_with = "lenient::value")]
    mcp_context: Option<Value>,
    #[serde(deserialize_with = "lenient::text")]
    expansion_type: Option<String>,
    #[serde(deserialize_with = "lenient::text")]
    command_name: Option<String>,
    #[serde(deserialize_with = "lenient::text")]
    command_source: Option<String>,
    /// For a prompt, Copilot has its own names and does not say which event it is.
    #[serde(rename = "sessionId", deserialize_with = "lenient::text")]
    copilot_session: Option<String>,
    #[serde(rename = "agentId", deserialize_with = "lenient::text")]
    copilot_agent: Option<String>,
    #[serde(rename = "transformedPrompt")]
    copilot_prompt: Option<IgnoredAny>,
    /// The command is text that is typed into a running terminal. It can be a password, so only
    /// the rules look at it, and nothing of it is kept.
    #[serde(skip)]
    pub is_typed_input: bool,
}

#[derive(Default)]
struct Input {
    file_path: Option<Value>,
    notebook_path: Option<Value>,
    command: Option<Value>,
    path: Option<Value>,
    pattern: Option<Value>,
    skill: Option<Value>,
    /// This and the next two are names of Gemini CLI, the two after them of opencode.
    dir_path: Option<Value>,
    include: Option<Value>,
    name: Option<Value>,
    patch: Option<Value>,
    id: Option<Value>,
    /// The last three are names of Copilot.
    paths: Option<Value>,
    input: Option<Value>,
    copilot_patch: Option<Value>,
}

impl From<BTreeMap<String, Value>> for Input {
    fn from(mut fields: BTreeMap<String, Value>) -> Self {
        let mut field = |name: &str| fields.remove(name).filter(|value| !value.is_null());
        Self {
            file_path: field("file_path"),
            notebook_path: field("notebook_path"),
            command: field("command"),
            path: field("path"),
            pattern: field("pattern"),
            skill: field("skill"),
            dir_path: field("dir_path"),
            include: field("include"),
            name: field("name"),
            patch: field("patchText"),
            id: field("id"),
            paths: field("paths"),
            input: field("input"),
            copilot_patch: field("patch"),
        }
    }
}

fn read_event<'de, D: Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
    Ok(lenient::text(deserializer)?.unwrap_or_default())
}

/// Copilot sends a patch as a plain text.
fn read_input<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<Input>, D::Error> {
    struct Reader;

    impl<'de> Visitor<'de> for Reader {
        type Value = Option<Input>;

        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("anything")
        }

        fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
            Ok(Some(Input::from(lenient::fields(map)?)))
        }

        fn visit_str<E>(self, text: &str) -> Result<Self::Value, E> {
            Ok(Some(Input {
                patch: Some(Value::from(text)),
                ..Input::default()
            }))
        }

        fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
            while seq.next_element::<IgnoredAny>()?.is_some() {}
            Ok(None)
        }

        fn visit_bool<E>(self, _: bool) -> Result<Self::Value, E> {
            Ok(None)
        }

        fn visit_i64<E>(self, _: i64) -> Result<Self::Value, E> {
            Ok(None)
        }

        fn visit_u64<E>(self, _: u64) -> Result<Self::Value, E> {
            Ok(None)
        }

        fn visit_f64<E>(self, _: f64) -> Result<Self::Value, E> {
            Ok(None)
        }

        fn visit_unit<E>(self) -> Result<Self::Value, E> {
            Ok(None)
        }
    }

    deserializer.deserialize_any(Reader)
}

/// What a tool call uses.
pub enum Subject<'c> {
    Skill(&'c str),
    Shell(&'c str),
    Reads(Vec<PathBuf>),
    Writes(Vec<PathBuf>),
    /// A tool of a connected service. The name is the part of the tool name that stands for the
    /// service, and the origin says where the service was set up.
    Service(&'c str, &'c str),
    Other,
}

impl Call {
    pub fn read(input: &[u8], app: AppId) -> serde_json::Result<Self> {
        let call = serde_json::from_slice::<Self>(input)?;
        Ok(call.for_app(app))
    }

    /// Replaces the names of the app by the ones of Claude Code.
    pub fn for_app(mut self, app: AppId) -> Self {
        self.app = app;
        let tools: &[(&str, &str)] = match app {
            AppId::Gemini => &GEMINI_TOOLS,
            AppId::Opencode => &OPENCODE_TOOLS,
            AppId::Copilot => {
                self.translate_copilot();
                return self;
            }
            _ => return self,
        };
        if let Some(event) = events::from_gemini(&self.hook_event_name) {
            self.hook_event_name = event.to_owned();
        }
        if let Some(context) = &self.mcp_context {
            let name = |field: &str| context[field].as_str().unwrap_or_default();
            let server = name("server_name");
            let tool = plain(name("tool_name"));
            self.tool_name = Some(format!("mcp__{}__{tool}", plain(server)));
            self.mcp_server = Some(json!({ "name": server }));
        } else if let Some(rest) = self.gemini_service() {
            self.tool_name = Some(format!("mcp__{}", rest.replacen('_', "__", 1)));
        } else {
            let tool = tools.iter().find(|(name, _)| *name == self.tool());
            if let Some((_, tool)) = tool {
                self.tool_name = Some((*tool).to_owned());
            }
        }
        self
    }

    fn translate_copilot(&mut self) {
        if self.copilot_prompt.is_some() {
            self.hook_event_name = events::PROMPT.to_owned();
            self.session_id = self.copilot_session.take();
            self.agent_id = self.copilot_agent.take();
            return;
        }
        let tool = self.tool_name.take().unwrap_or_default();
        if let Some((server, name)) = copilot_service(&tool) {
            self.tool_name = Some(format!("mcp__{server}__{name}"));
            self.mcp_server = Some(json!({ "name": server }));
            return;
        }
        if let Some(input) = self.tool_input.as_mut().filter(|_| tool == "write_bash") {
            input.command = input.input.take();
            self.is_typed_input = true;
        }
        let known = COPILOT_TOOLS.iter().find(|(name, _)| *name == tool);
        self.tool_name = Some(known.map_or(tool, |(_, name)| (*name).to_owned()));
        // It also says Edit for a patch.
        if self.tool() == "Edit" && self.path().is_none() && self.patched().next().is_some() {
            self.tool_name = Some("apply_patch".to_owned());
        }
    }

    /// Copilot also runs the hooks for Claude Code that it finds in a project. Its input has a
    /// time, but not the transcript that Claude Code names with every event.
    pub fn is_from_copilot(&self) -> bool {
        self.timestamp.is_some() && self.transcript_path.is_none()
    }

    /// False for a version of Kimi Code that may ignore a new output. See `version::oldest`.
    pub fn can_replace_output(&self) -> bool {
        self.app != AppId::Kimi || self.agent_id.is_some()
    }

    /// Only for a service that Gemini CLI does not describe.
    fn gemini_service(&self) -> Option<&str> {
        let is_gemini = self.app == AppId::Gemini;
        self.tool().strip_prefix("mcp_").filter(|_| is_gemini)
    }

    pub fn alert(&self, source: Source, action: Action, findings: Vec<Finding>) -> Alert {
        let mut alert = Alert::new(source, action, findings);
        alert.app = self.app;
        alert.project = project_name(self.cwd.as_deref().unwrap_or_default());
        alert.session_id = self.session_id.clone().unwrap_or_default();
        alert
    }

    pub fn source(&self) -> Source {
        if self.hook_event_name == events::PROMPT {
            return Source::default();
        }
        if let Some(name) = self.skill() {
            return Source {
                kind: SourceKind::Skill,
                name: without_secrets(name),
            };
        }
        let tool = self.tool();
        if self.is_typed_input {
            return Source {
                kind: SourceKind::Command,
                name: TYPED.to_owned(),
            };
        }
        let (kind, name) = match tool {
            "Bash" | "PowerShell" | "Monitor" => (SourceKind::Command, self.program()),
            "Read" | "ReadMediaFile" | "Edit" | "MultiEdit" | "Write" | "NotebookEdit" => {
                (SourceKind::File, self.path())
            }
            "apply_patch" => (SourceKind::File, self.patched().next()),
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

    pub fn tool(&self) -> &str {
        self.tool_name.as_deref().unwrap_or_default()
    }

    /// The agent that makes the call. Nothing for the main one.
    pub fn agent(&self) -> Option<&str> {
        self.agent_type.as_deref().or(self.agent_id.as_deref())
    }

    /// A skill or command that the user typed. The prompts of a service do not count.
    pub fn typed_skill(&self) -> Option<&str> {
        let is_typed = self.hook_event_name == events::TYPED_SKILL
            && self.expansion_type.as_deref() != Some("mcp_prompt");
        let name = self.command_name.as_deref().filter(|_| is_typed)?;
        Some(name.trim_start_matches('/'))
    }

    /// True when Claude Code says that a typed command is one of its own.
    pub fn is_built_in(&self) -> bool {
        matches!(self.command_source.as_deref(), Some("builtin" | "bundled"))
    }

    pub fn cwd(&self) -> &Path {
        Path::new(self.cwd.as_deref().unwrap_or("/"))
    }

    pub fn subject(&self) -> Subject<'_> {
        if let Some(name) = self.skill() {
            return Subject::Skill(name);
        }
        let input = |field: fn(&Input) -> &Option<Value>| {
            let value = self.tool_input.as_ref().map(field)?;
            value.as_ref()?.as_str()
        };
        let folder = || {
            let folder = input(|input| &input.path);
            folder.or(input(|input| &input.dir_path)).unwrap_or(".")
        };
        let (paths, writes): (Vec<&str>, bool) = match self.tool() {
            "Bash" | "PowerShell" | "Monitor" => {
                let command = input(|input| &input.command);
                return command.map_or(Subject::Other, Subject::Shell);
            }
            "Read" | "ReadMediaFile" => (self.path().into_iter().collect(), false),
            "Edit" | "MultiEdit" | "Write" | "NotebookEdit" => {
                (self.path().into_iter().collect(), true)
            }
            "apply_patch" => {
                let paths = self.patched();
                let paths = paths.flat_map(|path| from_folder(self.cwd(), &[path]));
                return Subject::Writes(paths.collect());
            }
            "Grep" | "Glob" if self.searched().next().is_some() => {
                let pattern = match self.tool() {
                    "Glob" => input(|input| &input.pattern).unwrap_or_default(),
                    _ => "",
                };
                let pattern = without_pattern(pattern);
                let paths = self.searched();
                let paths = paths.flat_map(|path| from_folder(self.cwd(), &[path, pattern]));
                return Subject::Reads(paths.collect());
            }
            "Grep" | "LS" => (vec![folder()], false),
            "Glob" => {
                let pattern = input(|input| &input.pattern).unwrap_or_default();
                (vec![folder(), without_pattern(pattern)], false)
            }
            "read_many_files" => {
                let input = self.tool_input.as_ref();
                let patterns = input.and_then(|input| input.include.as_ref()?.as_array());
                let patterns = patterns.into_iter().flatten().filter_map(Value::as_str);
                let paths = patterns.map(without_pattern);
                let paths = paths.flat_map(|path| from_folder(self.cwd(), &[path]));
                return Subject::Reads(paths.collect());
            }
            tool => return self.service(tool).unwrap_or(Subject::Other),
        };
        let paths = from_folder(self.cwd(), &paths);
        match writes {
            true => Subject::Writes(paths),
            false => Subject::Reads(paths),
        }
    }

    fn service<'c>(&'c self, tool: &'c str) -> Option<Subject<'c>> {
        let field = |name: &str| self.mcp_server.as_ref()?.get(name)?.as_str();
        let server = server_in(tool, field("name").unwrap_or_default())?;
        let origin = field("source").unwrap_or_default();
        Some(Subject::Service(server, origin))
    }

    fn skill(&self) -> Option<&str> {
        if self.tool() != "Skill" {
            return self.typed_skill();
        }
        let input = self.tool_input.as_ref()?;
        let name = input.skill.as_ref().or(input.name.as_ref());
        let name = name.or(input.id.as_ref())?.as_str()?;
        Some(name.trim_start_matches('/'))
    }

    /// Chooses one of several skills with the same name.
    pub fn skill_path(&self) -> Option<&Path> {
        let input = self.tool_input.as_ref()?;
        let path = input.path.as_ref().filter(|_| self.tool() == "Skill");
        Some(Path::new(path?.as_str()?))
    }

    fn path(&self) -> Option<&str> {
        let input = self.tool_input.as_ref()?;
        let path = input.file_path.as_ref().or(input.notebook_path.as_ref());
        path.or(input.path.as_ref())?.as_str()
    }

    fn program(&self) -> Option<&str> {
        program(self.command()?)
    }

    fn command(&self) -> Option<&str> {
        self.tool_input.as_ref()?.command.as_ref()?.as_str()
    }

    /// The folders that Copilot searches: one, or a list.
    fn searched(&self) -> impl Iterator<Item = &str> {
        let paths = self.tool_input.as_ref();
        let paths = paths.and_then(|input| input.paths.as_ref());
        let list = paths.and_then(Value::as_array).into_iter().flatten();
        let one = paths.filter(|paths| paths.is_string());
        list.chain(one).filter_map(Value::as_str)
    }

    /// The files that a patch of Codex changes.
    fn patched(&self) -> impl Iterator<Item = &str> {
        let input = self.tool_input.as_ref();
        let patch = input.and_then(|input| {
            let patch = input.patch.as_ref().or(input.copilot_patch.as_ref());
            patch.or(input.input.as_ref())?.as_str()
        });
        let lines = patch.or(self.command()).unwrap_or_default().lines();
        lines.filter_map(|line| {
            let mut starts = PATCH_LINES.iter();
            let path = starts.find_map(|start| line.trim_start().strip_prefix(start))?;
            Some(path.trim_end())
        })
    }
}

/// A name can hold `__` itself, so the name from the settings shows where it ends.
fn server_in<'t>(tool: &'t str, name: &str) -> Option<&'t str> {
    let rest = tool.strip_prefix("mcp__")?;
    let plain = plain(name);
    let parts: Vec<&str> = plain.split('_').filter(|part| !part.is_empty()).collect();
    let is_server = |name: &str| {
        let tool = rest.strip_prefix(name);
        !name.is_empty() && tool.is_some_and(|tool| tool.starts_with("__"))
    };
    for name in [plain.as_str(), &parts.join("_")] {
        if is_server(name) {
            return rest.get(..name.len());
        }
    }
    let server = rest.split_once("__").map_or(rest, |(server, _)| server);
    (!server.is_empty()).then_some(server)
}

/// Copilot puts one hyphen between a service and its tool, and none in the names of its own tools.
/// Both parts can have hyphens too, so this is a guess. See [`shorter_services`].
fn copilot_service(tool: &str) -> Option<(&str, &str)> {
    let parts = tool.rsplit_once('-')?;
    (!parts.0.is_empty() && !parts.1.is_empty()).then_some(parts)
}

/// The other services that a tool of Copilot can belong to.
pub fn shorter_services(server: &str) -> impl Iterator<Item = &str> {
    let ends = server.match_indices('-').map(|(end, _)| end);
    ends.filter(|end| *end > 0).map(move |end| &server[..end])
}

fn plain(name: &str) -> String {
    let is_plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-');
    let plain = name.chars().map(|c| if is_plain(c) { c } else { '_' });
    plain.collect()
}

/// The part of a search pattern that stands for a folder.
fn without_pattern(pattern: &str) -> &str {
    let start = pattern.split(['*', '?', '[', '{']).next();
    start.unwrap_or_default()
}

/// Each path is relative to the one before it.
fn from_folder(cwd: &Path, paths: &[&str]) -> Vec<PathBuf> {
    let mut folder = cwd.to_owned();
    let mut found = Vec::new();
    for path in paths {
        folder = match path.starts_with('~') {
            true => PathBuf::from(path),
            false => folder.join(path),
        };
        found.push(folder.clone());
    }
    found
}

/// Finds the program name after any `cd`, and gives up rather than return anything that could
/// be an argument.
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
            if let Some(next) = after_cd(name, &rest[word.len()..]) {
                rest = next;
                continue;
            }
            return is_program(name).then_some(name);
        }
        rest = rest[word.len()..].trim_start_matches(is_gap);
    }
}

/// What runs after `cd folder &&`. `None` when that isn't clear, or nothing does.
fn after_cd<'c>(name: &str, arguments: &'c str) -> Option<&'c str> {
    if name != "cd" {
        return None;
    }
    let mut rest = arguments;
    loop {
        rest = rest.trim_start_matches([' ', '\t']);
        if rest.starts_with(is_gap) {
            let next = rest.trim_start_matches(is_gap);
            return (!next.is_empty()).then_some(next);
        }
        match word_len(rest) {
            0 => return None,
            len => rest = &rest[len..],
        }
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

pub fn without_secrets(name: &str) -> String {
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
            ("cd /a && npm test", Some("npm")),
            ("cd '/a && b' && cat x", Some("cat")),
            ("cd /a\ncd b; X=1 git log", Some("git")),
            ("cd /a", Some("cd")),
            ("cd /a;", Some("cd")),
            ("cd $(pwd) && ls", Some("cd")),
            ("cd /a && $X", None),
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
    fn finds_the_service_in_a_tool_name() {
        for (tool, name, expected) in [
            ("mcp__slack__read", "slack", Some("slack")),
            ("mcp__a__b__read", "a__b", Some("a__b")),
            ("mcp__a__b__read", "", Some("a")),
            ("mcp__my_db__read", "my db", Some("my_db")),
            ("mcp__plugin_x_db__q", "plugin:x:db", Some("plugin_x_db")),
            ("mcp__c_ai_Mail__q", "c.ai (Mail)", Some("c_ai_Mail")),
            ("mcp__real__read", "other", Some("real")),
            ("mcp__alone", "", Some("alone")),
            ("mcp____read", "", None),
            ("Read", "slack", None),
        ] {
            assert_eq!(server_in(tool, name), expected, "{tool}");
        }
    }

    #[test]
    fn splits_the_name_of_a_service_in_copilot() {
        for (tool, expected) in [
            ("db-run_query", Some(("db", "run_query"))),
            ("my-server-fetch", Some(("my-server", "fetch"))),
            ("web_fetch", None),
            ("-x", None),
            ("x-", None),
        ] {
            assert_eq!(copilot_service(tool), expected, "{tool}");
        }
        let others: Vec<&str> = shorter_services("a-b-c").collect();
        assert_eq!(others, ["a", "a-b"]);
        assert_eq!(shorter_services("a").count(), 0);
    }

    #[test]
    fn finds_every_file_of_a_patch() {
        let patch = "*** Begin Patch\n*** Add File: a b.txt\n+*** Add File: text\n\
                     *** Update File: /x/old.rs\n*** Move to: new.rs\n@@\n-a\n+b\n\
                     *** Delete File: gone\n*** End Patch";
        let call = json!({
            "cwd": "/work",
            "hook_event_name": "PreToolUse",
            "tool_name": "apply_patch",
            "tool_input": { "command": patch }
        });
        let call = Call::read(call.to_string().as_bytes(), AppId::Codex).unwrap();
        let Subject::Writes(found) = call.subject() else {
            panic!("not a change");
        };
        let expected = ["/work/a b.txt", "/x/old.rs", "/work/new.rs", "/work/gone"];
        assert_eq!(found, paths(&expected));
        assert_eq!(call.source().kind, SourceKind::File);
        assert_eq!(call.source().name, "a b.txt");
    }

    fn paths(names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn finds_the_folders_of_a_search() {
        let folders = |tool: &str, input: Value| {
            let call = json!({ "cwd": "/work", "tool_name": tool, "tool_input": input });
            let call: Call = serde_json::from_value(call).unwrap();
            let Subject::Reads(paths) = call.subject() else {
                panic!("{tool}");
            };
            paths
        };
        assert_eq!(folders("Grep", json!({})), paths(&["/work/."]));
        let named = folders("Grep", json!({ "path": "a" }));
        assert_eq!(named, paths(&["/work/a"]));
        let home = folders("Glob", json!({ "pattern": "~/.ssh/*" }));
        assert_eq!(home, paths(&["/work/.", "~/.ssh/"]));
        let both = folders("Glob", json!({ "path": "/a", "pattern": "b/{c,d}" }));
        assert_eq!(both, paths(&["/a", "/a/b/"]));
    }

    #[test]
    fn hides_secrets_in_a_path() {
        let token = format!("ghp_{}", "v7Kq2Zp9Xw4Lm8Rt3Bn6Yc1Hs5Dj0Gf7Ua2E");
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
