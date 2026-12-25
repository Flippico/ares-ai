use serde::Serialize;

use super::AppId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Ability {
    Yes,
    Partly,
    No,
}

/// What works in an app. Where a gap is known, the answer is never `Yes`.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Abilities {
    pub check_prompts: Ability,
    pub follow_rules: Ability,
    pub ask: Ability,
    pub hide_output: Ability,
    pub hide_failed_output: Ability,
    pub subagents: Ability,
    pub check_skills: Ability,
    pub check_messages: Ability,
}

const EVERYTHING: Abilities = Abilities {
    check_prompts: Ability::Yes,
    follow_rules: Ability::Yes,
    ask: Ability::Yes,
    hide_output: Ability::Yes,
    hide_failed_output: Ability::Yes,
    subagents: Ability::Yes,
    check_skills: Ability::Yes,
    check_messages: Ability::Yes,
};

impl AppId {
    pub fn abilities(self) -> Abilities {
        match self {
            Self::Claude => Abilities {
                hide_failed_output: Ability::No,
                // Not every message is known to pass a hook when it arrives.
                check_messages: Ability::Partly,
                ..EVERYTHING
            },
            Self::Codex => Abilities {
                // It reads files with commands, and a hosted web search passes no hook.
                follow_rules: Ability::Partly,
                ask: Ability::No,
                // Not for a web search, or while a command is still running.
                hide_output: Ability::Partly,
                // Only for commands. Other failed calls do not reach the hook.
                hide_failed_output: Ability::Partly,
                check_skills: Ability::No,
                // Most of its models encrypt what their agents write to each other. What can be
                // read is checked all the same.
                check_messages: Ability::No,
                ..EVERYTHING
            },
            Self::Kimi => Abilities {
                ask: Ability::No,
                // Only the start of a long output reaches the hook. See `output_limit`.
                hide_output: Ability::Partly,
                hide_failed_output: Ability::No,
                // Only when the AI starts them, not when the user types their name.
                check_skills: Ability::Partly,
                // Only the start of a long answer, and no report from the background.
                check_messages: Ability::Partly,
                ..EVERYTHING
            },
            Self::Gemini => Abilities {
                // Newer versions can, but the documentation does not say so. An older one would
                // run the call without a question.
                ask: Ability::No,
                // A tool that stops with an exception does not reach the hook.
                hide_failed_output: Ability::Partly,
                check_skills: Ability::Partly,
                ..EVERYTHING
            },
            Self::Opencode => Abilities {
                // A prompt is replaced, not stopped, and a warning is not shown there.
                check_prompts: Ability::Partly,
                // Not for commands in the background.
                hide_output: Ability::Partly,
                check_skills: Ability::Partly,
                // Not for a report from the background.
                check_messages: Ability::Partly,
                ..EVERYTHING
            },
            Self::Copilot => Abilities {
                // A prompt is replaced, not stopped, and a warning is not shown there.
                check_prompts: Ability::Partly,
                // The name of a tool does not say where the name of its service ends.
                follow_rules: Ability::Partly,
                // Without someone to answer, Copilot blocks the call.
                ask: Ability::Partly,
                // Not for a call that ran out of time, and only text.
                hide_output: Ability::Partly,
                hide_failed_output: Ability::No,
                check_skills: Ability::Partly,
                // Not for a report from the background.
                check_messages: Ability::Partly,
                ..EVERYTHING
            },
        }
    }

    pub fn can_ask(self) -> bool {
        self.abilities().ask != Ability::No
    }

    /// Short codes for limits that the interface shows next to "on".
    pub fn limits(self) -> &'static [&'static str] {
        match self {
            Self::Claude => &[],
            Self::Codex => &["no-web-search", "agent-messages-unreadable"],
            Self::Kimi => &["first-2000-characters"],
            Self::Gemini => &["trusted-folders-only"],
            Self::Opencode => &[
                "warnings-only-in-ares",
                "no-background-output",
                "stops-silently-without-license",
            ],
            Self::Copilot => &[
                "warnings-only-in-ares",
                "stops-silently-without-license",
                "questions-blocked-in-autopilot",
                "service-names-unclear",
                "not-in-local-harness",
                "not-in-cloud-agent",
                "not-in-sandbox",
            ],
        }
    }
}
