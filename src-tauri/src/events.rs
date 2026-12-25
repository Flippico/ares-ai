//! The hook events that Ares AI handles, by their names in Claude Code.

pub const PROMPT: &str = "UserPromptSubmit";
pub const TYPED_SKILL: &str = "UserPromptExpansion";
pub const BEFORE_TOOL: &str = "PreToolUse";
pub const AFTER_TOOL: &str = "PostToolUse";
pub const AFTER_FAILURE: &str = "PostToolUseFailure";

pub const ALL: [&str; 5] = [PROMPT, TYPED_SKILL, BEFORE_TOOL, AFTER_TOOL, AFTER_FAILURE];

const IN_GEMINI: [(&str, &str); 3] = [
    ("BeforeAgent", PROMPT),
    ("BeforeTool", BEFORE_TOOL),
    ("AfterTool", AFTER_TOOL),
];

/// The names that Gemini CLI uses.
pub const GEMINI: [&str; 3] = [IN_GEMINI[0].0, IN_GEMINI[1].0, IN_GEMINI[2].0];

pub fn from_gemini(name: &str) -> Option<&'static str> {
    let mut events = IN_GEMINI.into_iter();
    events.find_map(|(gemini, event)| (gemini == name).then_some(event))
}
