use crate::path::folded;
use serde::{Deserialize, Serialize};

const MAX_NAME_LEN: usize = 200;
const MAX_PATH_LEN: usize = 1024;
const MAX_COMMAND_WORDS: usize = 3;

/// From the least to the most strict.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Choice {
    Allow,
    Ask,
    Block,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TargetKind {
    Skill,
    Command,
    Path,
    Tool,
    Server,
    NewServer,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Target {
    pub kind: TargetKind,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rule {
    pub target: Target,
    pub choice: Choice,
    pub built_in: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum InvalidName {
    #[error("Enter a name.")]
    Empty,
    #[error("This name is too long.")]
    TooLong,
    #[error("This name has characters that are not allowed.")]
    Characters,
    #[error("Enter a program without its folder or options, such as curl or git push.")]
    Command,
    #[error("Enter a full path that starts with / or ~/ and has no .. in it.")]
    Path,
    #[error("The choice for new services has no name.")]
    NotEmpty,
}

impl Target {
    pub fn new(kind: TargetKind, name: impl Into<String>) -> Self {
        let name = name.into();
        Self { kind, name }
    }

    /// Letter case and Unicode form never tell two targets apart, as in the file system of a Mac.
    pub fn is_same(&self, other: &Self) -> bool {
        self.kind == other.kind && folded(&self.name) == folded(&other.name)
    }

    pub fn check(&self) -> Result<(), InvalidName> {
        let name = self.name.as_str();
        let max_len = match self.kind {
            TargetKind::NewServer if name.is_empty() => return Ok(()),
            TargetKind::NewServer => return Err(InvalidName::NotEmpty),
            TargetKind::Path => MAX_PATH_LEN,
            _ => MAX_NAME_LEN,
        };
        if name.trim().is_empty() {
            return Err(InvalidName::Empty);
        }
        if name.len() > max_len {
            return Err(InvalidName::TooLong);
        }
        if name.contains(char::is_control) || name.trim() != name {
            return Err(InvalidName::Characters);
        }
        match self.kind {
            TargetKind::Command if !is_command(name) => Err(InvalidName::Command),
            TargetKind::Path if !is_full_path(name) => Err(InvalidName::Path),
            TargetKind::Tool | TargetKind::Skill if name.contains([' ', '*']) => {
                Err(InvalidName::Characters)
            }
            _ => Ok(()),
        }
    }
}

fn is_command(name: &str) -> bool {
    let words: Vec<&str> = name.split(' ').collect();
    let starts_well = name.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_');
    words.len() <= MAX_COMMAND_WORDS && starts_well && words.iter().all(|w| is_command_word(w))
}

fn is_command_word(word: &str) -> bool {
    let is_valid = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '+' | ':');
    !word.is_empty() && !word.starts_with('-') && word.chars().all(is_valid)
}

fn is_full_path(name: &str) -> bool {
    let is_full = name.starts_with('/') || name == "~" || name.starts_with("~/");
    is_full && !name.split('/').any(|part| part == "..")
}
