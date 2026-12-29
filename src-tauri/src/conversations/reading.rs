use std::collections::HashMap;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::Path;

use serde::Serialize;
use serde_json::{Value, json};

use crate::alerts::SourceKind;
use crate::apps::AppId;
use crate::events;
use crate::hook::Call;
use crate::json::millis;

const MAX_FIRST_LINE: u64 = 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SentKind {
    Prompt,
    File,
    Command,
    Tool,
    Skill,
    /// Added by the tool itself, such as its instructions.
    Added,
}

/// Has no `Debug`, because the text can hold anything.
pub struct Sent {
    pub id: String,
    pub at: u64,
    pub kind: SentKind,
    pub name: String,
    pub tool: String,
    pub helper: bool,
    pub text: String,
    pub images: usize,
}

/// What brought a text into the conversation.
#[derive(Clone)]
struct Origin {
    kind: SentKind,
    name: String,
    tool: String,
}

/// What a conversation says, line by line.
pub struct Reading {
    app: AppId,
    pub sent: Vec<Sent>,
    pub session: Option<String>,
    pub title: Option<String>,
    pub folder: Option<String>,
    pub provider: Option<String>,
    pub model: Option<String>,
    pub tokens: Option<u64>,
    /// An earlier part of the conversation was not read.
    pub is_part: bool,
    calls: HashMap<String, Origin>,
}

impl Reading {
    pub fn new(app: AppId) -> Self {
        Self {
            app,
            sent: Vec::new(),
            session: None,
            title: None,
            folder: None,
            provider: None,
            model: None,
            tokens: None,
            is_part: false,
            calls: HashMap::new(),
        }
    }

    /// Remembers what the AI calls, because the result says only which call it belongs to.
    pub fn call(&mut self, id: &str, tool: &str, input: &Value) {
        let call = json!({
            "hook_event_name": events::BEFORE_TOOL,
            "tool_name": tool,
            "tool_input": input,
        });
        let call = Call::read(call.to_string().as_bytes(), self.app);
        let known = call.map_or_else(
            |_| Origin {
                kind: SentKind::Tool,
                name: tool.to_owned(),
                tool: tool.to_owned(),
            },
            |call| {
                let source = call.source();
                let kind = match source.kind {
                    SourceKind::File => SentKind::File,
                    SourceKind::Command => SentKind::Command,
                    SourceKind::Skill => SentKind::Skill,
                    _ => SentKind::Tool,
                };
                Origin {
                    kind,
                    name: source.name,
                    tool: call.tool().to_owned(),
                }
            },
        );
        self.calls.insert(id.to_owned(), known);
    }

    pub fn result(&mut self, id: String, at: u64, call: &str, content: Content) {
        let known = self.calls.get(call).cloned();
        // The call can be in the part that wasn't read.
        let origin = known.unwrap_or_else(|| Origin {
            kind: SentKind::Tool,
            name: String::new(),
            tool: String::new(),
        });
        self.add(id, at, origin, content);
    }

    pub fn text(&mut self, id: String, at: u64, kind: SentKind, name: &str, content: Content) {
        let origin = Origin {
            kind,
            name: name.to_owned(),
            tool: String::new(),
        };
        self.add(id, at, origin, content);
    }

    fn add(&mut self, id: String, at: u64, origin: Origin, content: Content) {
        let Content { text, images } = content;
        // Some tools store an entry again when it changes.
        self.sent.retain(|sent| sent.id != id);
        if !text.is_empty() || images > 0 {
            let Origin { kind, name, tool } = origin;
            self.sent.push(Sent {
                id,
                at,
                kind,
                name,
                tool,
                helper: false,
                text,
                images,
            });
        }
    }
}

#[derive(Default)]
pub struct Content {
    pub text: String,
    pub images: usize,
}

impl Content {
    /// A text, or a list of texts and images.
    pub fn of(value: &Value) -> Self {
        let mut content = Self::default();
        content.collect(value);
        content
    }

    fn collect(&mut self, value: &Value) {
        match value {
            Value::String(text) => self.push(text),
            Value::Array(values) => values.iter().for_each(|value| self.collect(value)),
            Value::Object(values) => {
                let kind = values.get("type").and_then(Value::as_str);
                let is_image = kind.is_some_and(|kind| kind.contains("image"));
                if is_image || values.contains_key("inlineData") {
                    self.images += 1;
                } else if let Some(text) = values.get("text").or(values.get("content")) {
                    self.collect(text);
                }
            }
            _ => {}
        }
    }

    fn push(&mut self, text: &str) {
        if !self.text.is_empty() && !text.is_empty() {
            self.text.push('\n');
        }
        self.text.push_str(text);
    }
}

/// Texts in tags, such as `<environment_context>`, come from the tool and not from the user.
pub fn is_tagged(text: &str) -> bool {
    let name = text.trim_start().strip_prefix('<');
    let name = name.and_then(|rest| rest.split(['>', ' ', '\n']).next());
    let is_name = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_');
    name.is_some_and(|name| name.contains(['-', '_']) && name.chars().all(is_name))
        && !text.trim_start().starts_with("<pasted_content")
}

pub fn time(value: &Value) -> u64 {
    millis(value)
        .and_then(|at| u64::try_from(at).ok())
        .unwrap_or(0)
}

pub fn owned(value: &Value) -> Option<String> {
    let text = value.as_str().filter(|text| !text.is_empty());
    text.map(str::to_owned)
}

/// The first line of a file, and the complete ones at its end.
pub struct Lines {
    first: Vec<u8>,
    end: Vec<u8>,
    pub is_part: bool,
}

impl Lines {
    pub fn open(path: &Path, most: u64) -> io::Result<Self> {
        let mut file = File::open(path)?;
        let start = file.metadata()?.len().saturating_sub(most);
        let mut first = Vec::new();
        let mut end = Vec::new();
        if start > 0 {
            BufReader::new((&file).take(MAX_FIRST_LINE)).read_until(b'\n', &mut first)?;
            // From one byte earlier, so that a line that starts exactly here stays whole.
            file.seek(SeekFrom::Start(start - 1))?;
        }
        file.take(most + 1).read_to_end(&mut end)?;
        if start > 0 {
            let line = end.iter().position(|byte| *byte == b'\n');
            end.drain(..line.map_or(end.len(), |line| line + 1));
        }
        Ok(Self {
            first,
            end,
            is_part: start > 0,
        })
    }

    pub fn iter(&self) -> impl Iterator<Item = &[u8]> {
        let lines = self.end.split(|byte| *byte == b'\n');
        let lines = std::iter::once(self.first.as_slice()).chain(lines);
        lines.filter(|line| !line.is_empty())
    }
}
