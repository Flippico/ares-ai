use std::path::{Path, PathBuf};
use std::{fs, mem};

use super::check::Start;
use super::find::{self, Found, Plugin};
use crate::apps::AppId;
use crate::policy::Places;

/// Skills that come with Claude Code. They have no folder on disk.
const BUILT_IN: [&str; 34] = [
    "batch",
    "checkup",
    "claude-api",
    "claude-in-chrome",
    "code-review",
    "commit",
    "commit-push-pr",
    "compact",
    "debug",
    "design-sync",
    "doctor",
    "fewer-permission-prompts",
    "init",
    "insights",
    "keybindings-help",
    "loop",
    "pr-comments",
    "review",
    "run",
    "run-skill-generator",
    "schedule",
    "security-review",
    "ship",
    "ship-local",
    "simplify",
    "statusline",
    "steward",
    "stuck",
    "team-onboarding",
    "ultrareview",
    "update-config",
    "verify",
    "workflow-authoring",
    "workflows",
];

#[derive(Debug, PartialEq, Eq)]
pub enum Resolved {
    One(Box<Found>),
    /// Two different skills have this name, and it is not clear which one runs.
    Several,
    BuiltIn,
    /// A skill of a connected service, for example, or one in an added folder.
    Unknown,
}

/// The skills that come with Kimi Code.
const BUILT_IN_KIMI: [&str; 8] = [
    "check-kimi-code-docs",
    "create-kimi-plugin",
    "custom-theme",
    "import-from-cc-codex",
    "mcp-config",
    "sub-skill",
    "update-config",
    "write-goal",
];

const BUILT_IN_OPENCODE: [&str; 2] = ["opencode", "report"];
const BUILT_IN_COPILOT: [&str; 2] = ["customize-cloud-agent", "discover-resources"];
const BUILT_IN_GEMINI: [&str; 2] = ["antigravity-support", "skill-creator"];

pub fn resolve(places: &Places, start: &Start) -> Resolved {
    match start.app {
        AppId::Claude => for_claude(places, start.cwd, start.name),
        _ => for_other(places, start),
    }
}

/// Every name of every skill that this name can mean, so that a rule for one of them covers the
/// skill under all its names.
pub fn names(places: &Places, start: &Start) -> Vec<String> {
    let (cwd, name) = (start.cwd, start.name);
    let mut skills = match start.app {
        AppId::Claude => {
            let mut skills = find::managed(places);
            skills.extend(find::personal(places));
            skills.extend(in_projects(places, cwd, name));
            skills.extend(find::commands(places, &find::project_folders(places, cwd)));
            skills.extend(shared(places, cwd, name));
            skills
        }
        _ => levels(places, start).concat(),
    };
    skills.retain(|skill| match start.app {
        AppId::Claude => skill.names.iter().any(|own| own == name),
        _ => has_name(skill, name),
    });
    let mut names = vec![name.to_owned()];
    names.extend(skills.into_iter().flat_map(|skill| skill.names));
    names.sort();
    names.dedup();
    names
}

/// The skills of a project, then the personal ones.
fn levels(places: &Places, start: &Start) -> [Vec<Found>; 2] {
    let app = [start.app];
    let folders = find::project_folders(places, start.cwd);
    let personal = find::of_user(&app, places);
    if start.app == AppId::Opencode {
        // It reads every folder up to the project, and which skill wins depends on its settings.
        let folders = folders.iter();
        let all = folders.flat_map(|folder| find::of_project(&app, folder));
        return [all.chain(personal).collect(), Vec::new()];
    }
    if start.app == AppId::Copilot {
        // It also reads the folders above, up to the repository.
        let folders = folders.iter();
        let all = folders.flat_map(|folder| find::of_project(&app, folder));
        return [all.collect(), personal];
    }
    let mut folders = folders.iter().map(PathBuf::as_path);
    let repository = folders.find(|folder| folder.join(".git").exists());
    let project = match start.app {
        AppId::Gemini => start.cwd,
        _ => repository.unwrap_or(start.cwd),
    };
    [find::of_project(&app, project), personal]
}

/// Upper and lower case are the same, and Gemini CLI replaces some characters in a name.
fn has_name(skill: &Found, name: &str) -> bool {
    skill.names.iter().any(|own| {
        let clean = own.replace([':', '\\', '/', '<', '>', '*', '?', '"', '|'], "-");
        own.eq_ignore_ascii_case(name) || clean.eq_ignore_ascii_case(name)
    })
}

fn for_other(places: &Places, start: &Start) -> Resolved {
    let mut levels = levels(places, start);
    if let Some(path) = start.path {
        let real = fs::canonicalize(path).ok();
        let mut all = levels.concat();
        all.retain(|skill| real.is_some() && fs::canonicalize(skill.main_file()).ok() == real);
        return only(all).unwrap_or(Resolved::Unknown);
    }
    for level in &mut levels {
        level.retain(|skill| has_name(skill, start.name));
        if let Some(resolved) = only(mem::take(level)) {
            return resolved;
        }
    }
    let built_in = start.name.split('.').next().unwrap_or_default();
    let all_built_in: &[&str] = match start.app {
        AppId::Gemini => &BUILT_IN_GEMINI,
        AppId::Opencode => &BUILT_IN_OPENCODE,
        AppId::Copilot => &BUILT_IN_COPILOT,
        _ => &BUILT_IN_KIMI,
    };
    match all_built_in.contains(&built_in) {
        true => Resolved::BuiltIn,
        false => Resolved::Unknown,
    }
}

/// Finds the skill that a name starts in a session that runs in `cwd`. The order is the one of
/// Claude Code: company, personal, project, command files, then plugins and account. A name only
/// counts as built in when it leads to no folder.
fn for_claude(places: &Places, cwd: &Path, name: &str) -> Resolved {
    let folders = find::project_folders(places, cwd);
    let own: [&dyn Fn() -> Vec<Found>; 4] = [
        &|| find::managed(places),
        &|| find::personal(places),
        &|| in_projects(places, cwd, name),
        &|| find::commands(places, &folders),
    ];
    for level in own {
        if let Some(resolved) = choose(level(), name) {
            return resolved;
        }
    }
    match choose(shared(places, cwd, name), name) {
        Some(resolved) => resolved,
        None if BUILT_IN.contains(&name) => Resolved::BuiltIn,
        None => Resolved::Unknown,
    }
}

fn in_projects(places: &Places, cwd: &Path, name: &str) -> Vec<Found> {
    let folders = find::project_folders(places, cwd);
    let skills = folders.iter().flat_map(|folder| find::in_project(folder));
    skills.chain(nested(places, cwd, name)).collect()
}

/// The skills of the account and of plugins.
fn shared(places: &Places, cwd: &Path, name: &str) -> Vec<Found> {
    let mut skills = find::synced(places);
    let plugins = enabled_plugins(places, cwd).into_iter();
    let plugins = plugins.filter(|plugin| has_prefix(plugin, name));
    skills.extend(plugins.flat_map(|plugin| plugin.skills()));
    skills
}

fn choose(mut skills: Vec<Found>, name: &str) -> Option<Resolved> {
    skills.retain(|skill| skill.names.iter().any(|n| n == name));
    only(skills)
}

fn only(skills: Vec<Found>) -> Option<Resolved> {
    let mut skills = skills.into_iter();
    let first = skills.next()?;
    let place = real_place(&first);
    if skills.all(|other| real_place(&other) == place) {
        Some(Resolved::One(Box::new(first)))
    } else {
        Some(Resolved::Several)
    }
}

/// A skill is loaded once, even if several links lead to it.
fn real_place(skill: &Found) -> PathBuf {
    fs::canonicalize(&skill.place).unwrap_or_else(|_| skill.place.clone())
}

/// `apps/web:deploy` is the skill `deploy` in the folder `apps/web`.
fn nested(places: &Places, cwd: &Path, name: &str) -> Vec<Found> {
    let Some((folder, skill)) = name.rsplit_once(':') else {
        return Vec::new();
    };
    let is_inside = !folder.starts_with('/') && !folder.split('/').any(|part| part == "..");
    if !is_inside {
        return Vec::new();
    }
    let mut found = Vec::new();
    for start in find::project_folders(places, cwd) {
        let mut skills = find::in_project(&start.join(folder));
        skills.retain(|found| found.names.iter().any(|n| n == skill));
        for skill in &mut skills {
            skill.names.push(name.to_owned());
        }
        found.extend(skills);
    }
    found
}

fn enabled_plugins(places: &Places, cwd: &Path) -> Vec<Plugin> {
    let settings = find::json(&places.claude.join("settings.json"));
    let mut plugins = find::plugins(places);
    plugins.retain(|plugin| {
        let is_here = |project: &PathBuf| cwd.starts_with(project);
        let is_off = settings["enabledPlugins"][&plugin.key] == false;
        !is_off && plugin.project.as_ref().is_none_or(is_here)
    });
    plugins
}

fn has_prefix(plugin: &Plugin, name: &str) -> bool {
    match name.split_once(':') {
        Some((prefix, _)) => plugin.prefixes.iter().any(|own| own == prefix),
        None => true,
    }
}
