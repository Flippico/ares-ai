use std::collections::HashMap;

use super::connections::Connection;
use crate::apps::AppId;
use crate::ps;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Program {
    Tool(AppId),
    /// VS Code, in which Copilot runs.
    Editor,
    Other,
}

const NAMES: [(&str, AppId); 6] = [
    ("claude", AppId::Claude),
    ("codex", AppId::Codex),
    ("kimi", AppId::Kimi),
    ("gemini", AppId::Gemini),
    ("opencode", AppId::Opencode),
    ("copilot", AppId::Copilot),
];
/// Parts of the command of a tool that runs in Node.js or has the name of its version.
const PLACES: [(&str, AppId); 6] = [
    ("/claude/versions/", AppId::Claude),
    ("@anthropic-ai/claude-code", AppId::Claude),
    ("@openai/codex", AppId::Codex),
    ("@google/gemini-cli", AppId::Gemini),
    ("/bin/gemini", AppId::Gemini),
    ("@github/copilot", AppId::Copilot),
];

/// Which program each number stands for. A number can be used again, but then the name differs.
#[derive(Default)]
pub struct Programs(HashMap<u32, (String, Program)>);

impl Programs {
    pub fn get(&self, id: u32) -> Option<Program> {
        self.0.get(&id).map(|(_, program)| *program)
    }

    pub fn learn(&mut self, connections: &[Connection]) {
        let mut old = std::mem::take(&mut self.0);
        let mut unknown = Vec::new();
        for Connection {
            program,
            program_name,
            ..
        } in connections
        {
            if self.0.contains_key(program) {
                continue;
            }
            let known = old.remove(program).filter(|(name, _)| name == program_name);
            let known = known.unwrap_or_else(|| {
                let found = by_name(program_name);
                if found.is_none() {
                    unknown.push(*program);
                }
                (program_name.clone(), found.unwrap_or(Program::Other))
            });
            self.0.insert(*program, known);
        }
        for (id, command) in commands(&unknown) {
            if let Some((_, program)) = self.0.get_mut(&id) {
                *program = by_command(&command);
            }
        }
    }
}

/// `None` when only the command can tell.
pub fn by_name(name: &str) -> Option<Program> {
    if let Some((_, app)) = NAMES.iter().find(|(own, _)| *own == name) {
        return Some(Program::Tool(*app));
    }
    if name.starts_with("Code Helper") || name.starts_with("Code - Insiders") {
        return Some(Program::Editor);
    }
    let is_version = name.starts_with(|c: char| c.is_ascii_digit());
    let is_unclear = is_version || matches!(name, "node" | "bun" | "MainThread");
    (!is_unclear).then_some(Program::Other)
}

pub fn by_command(command: &str) -> Program {
    let found = PLACES.iter().find(|(place, _)| command.contains(place));
    found.map_or(Program::Other, |(_, app)| Program::Tool(*app))
}

fn commands(ids: &[u32]) -> Vec<(u32, String)> {
    let output = ps::about(&["-ww", "-o", "pid=,args="], ids);
    let lines = output.lines().filter_map(|line| {
        let (id, args) = line.trim().split_once(' ')?;
        // The program and its script. What follows can be a prompt that names another tool.
        let start: Vec<&str> = args.split_whitespace().take(3).collect();
        Some((id.parse().ok()?, start.join(" ")))
    });
    lines.collect()
}
