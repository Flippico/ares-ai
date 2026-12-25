pub mod codex;
mod command;
mod edit;
mod kimi;
mod opencode;
mod settings;

use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::events;
use crate::policy::Places;
use edit::Installed;
pub use settings::{read, update};

const TIMEOUT_SECONDS: i64 = 10;

/// A coding tool that Ares AI protects. In the interface it is an app, because a tool is what
/// the AI calls.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AppId {
    /// Everything that was saved before the other apps belongs to Claude Code.
    #[default]
    Claude,
    Codex,
    Kimi,
    Gemini,
    Opencode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Ability {
    Yes,
    Partly,
    No,
}

/// What the hooks of an app allow.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Abilities {
    pub ask: Ability,
    pub hide_output: Ability,
    pub hide_failed_output: Ability,
    pub subagents: Ability,
    pub check_skills: Ability,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Claude Code was not found on this Mac. Run it once, then try again.")]
    NotFound,
    #[error("Move Ares AI to the Applications folder first.")]
    Location,
    #[error("Claude Code's settings.json is not valid JSON, so Ares AI left it unchanged.")]
    Invalid,
    #[error("Claude Code's settings.json has an unexpected format, so Ares AI left it unchanged.")]
    Shape,
    #[error("Claude Code's settings.json is read-only, so Ares AI left it unchanged.")]
    ReadOnly,
    #[error("Claude Code's settings.json changed at the same moment. Try again.")]
    Changed,
    #[error("Ares AI could not access Claude Code's settings.json: {0}")]
    Io(#[from] io::Error),
}

impl Error {
    /// The same message about the settings of another app.
    pub fn about(&self, app: AppId) -> String {
        let text = self.to_string().replace("Claude Code", app.name());
        let text = text.replace("settings.json", app.settings_file());
        match app {
            AppId::Kimi => text.replace("valid JSON", "valid TOML"),
            _ => text,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Protection {
    On,
    Off,
    Broken,
    /// Installed, but the user still has to approve it in the app.
    NeedsApproval,
}

pub struct State {
    pub protection: Protection,
    pub hooks_disabled: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct App {
    id: AppId,
    name: &'static str,
    found: bool,
    protection: Protection,
    hooks_disabled: bool,
    error: Option<String>,
    can: Abilities,
}

impl AppId {
    pub const ALL: [Self; 5] = [
        Self::Claude,
        Self::Codex,
        Self::Kimi,
        Self::Gemini,
        Self::Opencode,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Codex => "codex",
            Self::Kimi => "kimi",
            Self::Gemini => "gemini",
            Self::Opencode => "opencode",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|app| app.id() == id)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Claude => "Claude Code",
            Self::Codex => "Codex",
            Self::Kimi => "Kimi Code",
            Self::Gemini => "Gemini CLI",
            Self::Opencode => "opencode",
        }
    }

    /// Who receives the data, in messages for the user.
    pub fn model(self) -> &'static str {
        match self {
            Self::Claude => "Claude",
            Self::Codex => "Codex",
            Self::Kimi => "Kimi",
            Self::Gemini => "Gemini",
            Self::Opencode => "opencode",
        }
    }

    pub fn abilities(self) -> Abilities {
        match self {
            Self::Claude => Abilities {
                ask: Ability::Yes,
                hide_output: Ability::Yes,
                hide_failed_output: Ability::No,
                subagents: Ability::Yes,
                check_skills: Ability::Yes,
            },
            Self::Codex => Abilities {
                ask: Ability::No,
                hide_output: Ability::Yes,
                // Only for commands. Other failed calls do not reach the hook.
                hide_failed_output: Ability::Partly,
                subagents: Ability::Yes,
                check_skills: Ability::No,
            },
            Self::Kimi => Abilities {
                ask: Ability::No,
                // Only the start of a long output reaches the hook. See `output_limit`.
                hide_output: Ability::Partly,
                hide_failed_output: Ability::No,
                subagents: Ability::Yes,
                // Only when the AI starts them, not when the user types their name.
                check_skills: Ability::Partly,
            },
            Self::Gemini => Abilities {
                // Newer versions can, but the documentation does not say so. An older one would
                // run the call without a question.
                ask: Ability::No,
                hide_output: Ability::Yes,
                // A tool that stops with an exception does not reach the hook.
                hide_failed_output: Ability::Partly,
                subagents: Ability::Yes,
                check_skills: Ability::Partly,
            },
            Self::Opencode => Abilities {
                ask: Ability::Yes,
                hide_output: Ability::Yes,
                hide_failed_output: Ability::Yes,
                subagents: Ability::Yes,
                check_skills: Ability::Partly,
            },
        }
    }

    pub fn can_ask(self) -> bool {
        self.abilities().ask == Ability::Yes
    }

    /// How much of an output reaches the hook, in UTF-16 units.
    pub fn output_limit(self) -> Option<usize> {
        match self {
            Self::Kimi => Some(2000),
            _ => None,
        }
    }

    /// Whether the user sees the message of a hook for this event.
    pub fn shows_messages(self, event: &str) -> bool {
        match self {
            Self::Claude | Self::Codex | Self::Gemini => true,
            Self::Kimi => event == events::PROMPT,
            Self::Opencode => false,
        }
    }

    /// Where a project keeps the skills for this app.
    pub fn project_skills(self) -> &'static [&'static str] {
        match self {
            Self::Claude => &[".claude/skills"],
            Self::Codex => &[".codex/skills"],
            Self::Kimi => &[".kimi-code/skills"],
            Self::Gemini => &[".gemini/skills"],
            Self::Opencode => &[".opencode/skills", ".opencode/skill", ".claude/skills"],
        }
    }

    /// Whether a single Markdown file can be a skill.
    pub fn has_single_files(self) -> bool {
        matches!(self, Self::Kimi | Self::Opencode)
    }

    /// Where the user keeps the skills for this app.
    pub fn personal_skills(self, places: &Places) -> Vec<PathBuf> {
        let folder = self.folder(places);
        match self {
            Self::Opencode => vec![
                folder.join("skills"),
                folder.join("skill"),
                places.claude.join("skills"),
            ],
            _ => vec![folder.join("skills")],
        }
    }

    /// The events that need a hook, by the names that the app uses.
    fn events(self) -> &'static [&'static str] {
        match self {
            Self::Claude => &events::ALL,
            Self::Codex => &[events::PROMPT, events::BEFORE_TOOL, events::AFTER_TOOL],
            Self::Kimi => &[
                events::PROMPT,
                events::BEFORE_TOOL,
                events::AFTER_TOOL,
                events::AFTER_FAILURE,
            ],
            Self::Gemini => &events::GEMINI,
            // Its plugin decides.
            Self::Opencode => &[],
        }
    }

    /// In the unit of the app: Gemini CLI counts in milliseconds.
    fn timeout(self) -> i64 {
        match self {
            Self::Gemini => TIMEOUT_SECONDS * 1000,
            _ => TIMEOUT_SECONDS,
        }
    }

    pub fn folder(self, places: &Places) -> &Path {
        match self {
            Self::Claude => &places.claude,
            Self::Codex => &places.codex,
            Self::Kimi => &places.kimi,
            Self::Gemini => &places.gemini,
            Self::Opencode => &places.opencode,
        }
    }

    fn settings_file(self) -> &'static str {
        match self {
            Self::Claude | Self::Gemini => "settings.json",
            Self::Codex => "hooks.json",
            Self::Kimi => "config.toml",
            Self::Opencode => "plugins/ares-ai.js",
        }
    }

    /// The files that could turn protection off, inside the folder of the app.
    pub fn protected_files(self) -> &'static [&'static str] {
        match self {
            Self::Claude | Self::Gemini => &["settings.json"],
            Self::Codex => &["hooks.json", "config.toml"],
            Self::Kimi => &["config.toml"],
            Self::Opencode => &["plugins/ares-ai.js", "opencode.json", "opencode.jsonc"],
        }
    }

    /// The files with which a project can turn hooks off. The rules always cover the ones of
    /// Claude Code.
    pub fn project_settings(self) -> &'static [&'static str] {
        match self {
            Self::Claude | Self::Kimi => &[],
            Self::Codex => &["**/.codex/config.toml"],
            Self::Gemini => &["**/.gemini/settings.json"],
            Self::Opencode => &["**/opencode.json", "**/opencode.jsonc"],
        }
    }

    fn settings_path(self, places: &Places) -> PathBuf {
        self.folder(places).join(self.settings_file())
    }
}

/// One app with damaged settings does not affect the others.
pub fn list(places: &Places, exe: &Path) -> Vec<App> {
    let apps = AppId::ALL.into_iter().map(|app| {
        let state = inspect(app, places, exe);
        let error = state.as_ref().err().map(|error| error.about(app));
        let state = state.unwrap_or(State {
            protection: Protection::Broken,
            hooks_disabled: false,
        });
        App {
            id: app,
            name: app.name(),
            found: app.folder(places).is_dir(),
            protection: state.protection,
            hooks_disabled: state.hooks_disabled,
            error,
            can: app.abilities(),
        }
    });
    apps.collect()
}

pub fn inspect(app: AppId, places: &Places, exe: &Path) -> Result<State, Error> {
    let path = app.settings_path(places);
    if app == AppId::Kimi {
        return Ok(State {
            protection: protection(&kimi::installed(&path)?, exe),
            hooks_disabled: false,
        });
    }
    if app == AppId::Opencode {
        return Ok(State {
            protection: opencode::protection(&path, exe)?,
            hooks_disabled: opencode::is_disabled(&places.opencode),
        });
    }
    let settings = settings::read(&path)?;
    let protection = protection(&edit::installed(&settings, app)?, exe);
    Ok(match app {
        AppId::Codex => {
            let config = codex::Config::load(&places.codex);
            let is_waiting = protection == Protection::On && !config.approves(&settings, exe);
            State {
                protection: match is_waiting {
                    true => Protection::NeedsApproval,
                    false => protection,
                },
                hooks_disabled: config.disables_hooks(),
            }
        }
        AppId::Gemini => State {
            protection,
            hooks_disabled: disables_gemini(&settings["hooksConfig"]),
        },
        _ => State {
            protection,
            hooks_disabled: settings["disableAllHooks"] == true,
        },
    })
}

pub fn install(app: AppId, places: &Places, exe: &Path) -> Result<(), Error> {
    if !app.folder(places).is_dir() {
        return Err(Error::NotFound);
    }
    let exe = exe.to_str().ok_or(Error::Location)?;
    if exe.starts_with("/Volumes/") || exe.contains("/AppTranslocation/") {
        return Err(Error::Location);
    }
    let command = command::build(exe, app);
    let path = app.settings_path(places);
    match app {
        AppId::Kimi => kimi::install(&path, &command),
        AppId::Opencode => opencode::install(&path, exe),
        _ => settings::update(&path, |settings| edit::install(settings, app, &command)),
    }
}

pub fn uninstall(app: AppId, places: &Places) -> Result<(), Error> {
    let path = app.settings_path(places);
    match app {
        AppId::Kimi => kimi::uninstall(&path),
        AppId::Opencode => opencode::uninstall(&path),
        _ => settings::update(&path, |settings| edit::uninstall(settings, app)),
    }
}

/// Gemini CLI can turn off all hooks, or single ones by their command.
fn disables_gemini(config: &Value) -> bool {
    let commands = config["disabled"].as_array().into_iter().flatten();
    let mut commands = commands.filter_map(Value::as_str);
    let is_own = |command| command::executable(command, AppId::Gemini).is_some();
    config["enabled"] == false || commands.any(is_own)
}

fn protection(installed: &Installed, exe: &Path) -> Protection {
    if installed.executables.is_empty() {
        return Protection::Off;
    }
    let mut executables = installed.executables.iter();
    let current = executables.all(|path| Path::new(path) == exe);
    if installed.complete && current && is_executable(exe) {
        Protection::On
    } else {
        Protection::Broken
    }
}

fn is_executable(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

#[cfg(test)]
mod tests;
