mod abilities;
mod codex;
mod command;
mod copilot;
mod edit;
mod kimi;
mod opencode;
mod settings;
mod version;

use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::policy::Places;
use crate::{events, usage};
use abilities::Abilities;
use edit::Installed;
pub use settings::{read, update};
use version::Version;

const TIMEOUT_SECONDS: i64 = 10;
const VS_CODE: [&str; 2] = [
    "Visual Studio Code.app",
    "Visual Studio Code - Insiders.app",
];

/// A coding tool that Ares AI protects. In the interface it is an app, because a tool is what
/// the AI calls.
#[derive(
    Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum AppId {
    /// Everything that was saved when Ares AI only supported Claude Code belongs to it.
    #[default]
    Claude,
    Codex,
    Kimi,
    Gemini,
    Opencode,
    Copilot,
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
    #[error(
        "Claude Code's settings.json has comments, which Ares AI could not keep, so it left the \
         file unchanged. Remove the comments, then try again."
    )]
    Comments,
    #[error("Claude Code {version} in {place} is too old for Ares AI. Update it to {oldest}.")]
    TooOld {
        version: Version,
        place: String,
        oldest: Version,
    },
    #[error(
        "Claude Code's settings.json names a setting twice, so Ares AI left it unchanged. \
         Remove one of the two, then try again."
    )]
    DuplicateKeys,
    #[error("Claude Code's settings.json is read-only, so Ares AI left it unchanged.")]
    ReadOnly,
    #[error("Claude Code's settings.json changed at the same moment. Try again.")]
    Changed,
    #[error("Ares AI could not access Claude Code's settings.json: {0}")]
    Io(#[from] io::Error),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ErrorKind {
    /// The settings can't be read. Ares AI has not changed them.
    Damaged,
    Comments,
    TooOld,
    Other,
}

impl Error {
    fn kind(&self) -> ErrorKind {
        match self {
            Self::Invalid | Self::Shape | Self::DuplicateKeys => ErrorKind::Damaged,
            Self::Comments => ErrorKind::Comments,
            Self::TooOld { .. } => ErrorKind::TooOld,
            _ => ErrorKind::Other,
        }
    }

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
    /// Turned on, but Ares AI does not support this version of the app.
    TooOld,
}

/// What an app on this Mac means for protection as a whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    Off,
    /// The company of the user does not allow it, so the user can't change that.
    NotAllowed,
    Working,
    NeedsApproval,
    HooksOff,
    Repair,
    TooOld,
    Damaged,
    Unreadable,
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
    /// The company of the user allows no other hooks, so only it can change that.
    hooks_managed: bool,
    /// The products on this Mac that read the same settings, where there are several.
    products: Vec<&'static str>,
    error: Option<String>,
    error_kind: Option<ErrorKind>,
    can: Abilities,
    limits: &'static [&'static str],
    /// The user has to approve the hooks in the app.
    approval: bool,
    settings_file: String,
    last_used: Option<u64>,
    /// Unknown when the program was not found, or did not say it.
    version: Option<String>,
    oldest_version: Option<String>,
}

impl App {
    fn new(id: AppId, places: &Places, exe: &Path) -> Self {
        let state = inspect(id, places, exe);
        let program = version::installed(id, &places.programs);
        let settings_file = id.settings_path(places);
        let (protection, hooks_disabled) = match &state {
            Ok(state) => (state.protection, state.hooks_disabled),
            Err(_) => (Protection::Broken, false),
        };
        let mut app = Self {
            id,
            name: id.name(),
            found: id.folder(places).is_dir(),
            protection,
            hooks_disabled,
            hooks_managed: id == AppId::Copilot && copilot::is_managed(&places.managed_copilot),
            products: id.products(places, program.is_some()),
            error: None,
            error_kind: None,
            can: id.abilities(),
            limits: id.limits(),
            approval: id == AppId::Codex,
            settings_file: places.shorten(&settings_file.to_string_lossy()),
            last_used: usage::last_used(&places.data, id),
            version: program.map(|program| program.version.to_string()),
            oldest_version: version::oldest(id).map(|version| version.to_string()),
        };
        if let Err(error) = state {
            app.set_error(&error);
        }
        app
    }

    pub fn id(&self) -> AppId {
        self.id
    }

    pub fn name(&self) -> &'static str {
        self.name
    }

    pub fn has_error(&self) -> bool {
        self.error.is_some()
    }

    /// `None` for an app that is not on this Mac. The window decides in the same order.
    pub fn standing(&self) -> Option<Standing> {
        self.found.then_some(match self.protection {
            _ if self.hooks_managed => Standing::NotAllowed,
            Protection::Off => Standing::Off,
            Protection::Broken => match self.error_kind {
                None => Standing::Repair,
                Some(ErrorKind::Damaged) => Standing::Damaged,
                Some(_) => Standing::Unreadable,
            },
            Protection::TooOld => Standing::TooOld,
            _ if self.hooks_disabled => Standing::HooksOff,
            Protection::NeedsApproval => Standing::NeedsApproval,
            Protection::On => Standing::Working,
        })
    }

    fn set_error(&mut self, error: &Error) {
        self.error = Some(error.about(self.id));
        self.error_kind = Some(error.kind());
    }
}

impl AppId {
    pub const ALL: [Self; 6] = [
        Self::Claude,
        Self::Codex,
        Self::Kimi,
        Self::Gemini,
        Self::Opencode,
        Self::Copilot,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Codex => "codex",
            Self::Kimi => "kimi",
            Self::Gemini => "gemini",
            Self::Opencode => "opencode",
            Self::Copilot => "copilot",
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
            Self::Copilot => "GitHub Copilot",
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
            Self::Copilot => "Copilot",
        }
    }

    /// The company that gets the data, when the app always uses the same one.
    pub fn provider(self) -> Option<&'static str> {
        match self {
            Self::Claude => Some("Anthropic"),
            Self::Codex => Some("OpenAI"),
            Self::Gemini => Some("Google"),
            Self::Copilot => Some("GitHub"),
            Self::Kimi | Self::Opencode => None,
        }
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
            Self::Opencode | Self::Copilot => false,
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
            Self::Copilot => &[".github/skills", ".claude/skills"],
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
            Self::Copilot => &events::COPILOT,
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
            Self::Copilot => &places.copilot,
        }
    }

    fn settings_file(self) -> &'static str {
        match self {
            Self::Claude | Self::Gemini => "settings.json",
            Self::Codex => "hooks.json",
            Self::Kimi => "config.toml",
            Self::Opencode => "plugins/ares-ai.js",
            Self::Copilot => "hooks/ares-ai.json",
        }
    }

    /// The files that could turn protection off, inside the folder of the app.
    pub fn protected_files(self) -> &'static [&'static str] {
        match self {
            Self::Claude | Self::Gemini => &["settings.json"],
            Self::Codex => &["hooks.json", "config.toml"],
            Self::Kimi => &["config.toml"],
            Self::Opencode => &["plugins/ares-ai.js", "opencode.json", "opencode.jsonc"],
            Self::Copilot => &["hooks/ares-ai.json", "settings.json"],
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
            Self::Copilot => &[
                "**/.github/copilot/settings.json",
                "**/.github/copilot/settings.local.json",
            ],
        }
    }

    /// VS Code has Copilot built in. That it is on this Mac does not say that someone uses it.
    fn products(self, places: &Places, has_program: bool) -> Vec<&'static str> {
        if self != Self::Copilot {
            return Vec::new();
        }
        let mut folders = places.applications.iter();
        let has_window = folders.any(|folder| VS_CODE.iter().any(|app| folder.join(app).is_dir()));
        let products = [("cli", has_program), ("vscode", has_window)].into_iter();
        let products = products.filter(|(_, is_here)| *is_here);
        products.map(|(product, _)| product).collect()
    }

    fn settings_path(self, places: &Places) -> PathBuf {
        self.folder(places).join(self.settings_file())
    }
}

/// One app with damaged settings does not affect the others.
pub fn list(places: &Places, exe: &Path) -> Vec<App> {
    let apps = AppId::ALL.into_iter();
    apps.map(|app| App::new(app, places, exe)).collect()
}

/// Changes every app that it can, and says for the others what went wrong.
pub fn set_protection(ids: &[AppId], on: bool, places: &Places, exe: &Path) -> Vec<App> {
    let results = ids.iter().map(|app| match on {
        true => (*app, install(*app, places, exe)),
        false => (*app, uninstall(*app, places)),
    });
    let results: Vec<(AppId, Result<(), Error>)> = results.collect();
    let mut apps = list(places, exe);
    for (id, result) in results {
        let app = apps.iter_mut().find(|app| app.id == id);
        if let (Some(app), Err(error)) = (app, result) {
            app.set_error(&error);
        }
    }
    apps
}

/// Shows the settings in Finder, or their folder when there are none yet. Where a company allows
/// no hooks, its file is the one that matters.
pub fn show_settings(app: AppId, places: &Places) -> io::Result<()> {
    let managed = &places.managed_copilot;
    let file = match app == AppId::Copilot && copilot::is_managed(managed) {
        true => managed.join(copilot::MANAGED_FILE),
        false => app.settings_path(places),
    };
    let mut command = Command::new("/usr/bin/open");
    match file.exists() {
        true => command.arg("-R").arg(file),
        false => command.arg(app.folder(places)),
    };
    match command.status()?.success() {
        true => Ok(()),
        false => Err(io::Error::other("Finder could not show it")),
    }
}

pub fn inspect(app: AppId, places: &Places, exe: &Path) -> Result<State, Error> {
    let mut state = inspect_settings(app, places, exe)?;
    // An app that nobody turned on does not need the user.
    if state.protection != Protection::Off && check_version(app, places).is_err() {
        state.protection = Protection::TooOld;
    }
    Ok(state)
}

fn check_version(app: AppId, places: &Places) -> Result<(), Error> {
    let program = version::installed(app, &places.programs);
    match (program, version::oldest(app)) {
        (Some(program), Some(oldest)) if program.version < oldest => Err(Error::TooOld {
            version: program.version,
            place: places.shorten(&program.place.to_string_lossy()),
            oldest,
        }),
        _ => Ok(()),
    }
}

fn inspect_settings(app: AppId, places: &Places, exe: &Path) -> Result<State, Error> {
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
    if app == AppId::Copilot {
        let is_managed = copilot::is_managed(&places.managed_copilot);
        return Ok(State {
            protection: copilot::protection(&path, exe)?,
            hooks_disabled: is_managed || copilot::is_disabled(&places.copilot),
        });
    }
    let settings = settings::read(&path)?;
    let protection = protection(&edit::installed(&settings, app)?, exe);
    Ok(match app {
        AppId::Codex => {
            let config = codex::Config::load(&places.codex);
            let is_approved = config.approves(&settings, exe, &path);
            let is_waiting = protection == Protection::On && !is_approved;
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
    check_version(app, places)?;
    let command = command::build(exe, app);
    let path = app.settings_path(places);
    match app {
        AppId::Kimi => kimi::install(&path, &command),
        AppId::Opencode => opencode::install(&path, exe),
        AppId::Copilot => copilot::install(&path, &command),
        _ => settings::update(&path, |settings| edit::install(settings, app, &command)),
    }
}

pub fn uninstall(app: AppId, places: &Places) -> Result<(), Error> {
    let path = app.settings_path(places);
    match app {
        AppId::Kimi => kimi::uninstall(&path),
        AppId::Opencode => opencode::uninstall(&path),
        AppId::Copilot => copilot::uninstall(&path),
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
