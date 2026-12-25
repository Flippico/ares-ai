//! The Claude Code hook events that Ares AI handles.

pub const PROMPT: &str = "UserPromptSubmit";
pub const TYPED_SKILL: &str = "UserPromptExpansion";
pub const BEFORE_TOOL: &str = "PreToolUse";
pub const AFTER_TOOL: &str = "PostToolUse";
pub const AFTER_FAILURE: &str = "PostToolUseFailure";

pub const ALL: [&str; 5] = [PROMPT, TYPED_SKILL, BEFORE_TOOL, AFTER_TOOL, AFTER_FAILURE];
