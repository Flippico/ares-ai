use std::fs;
use std::path::{Path, PathBuf};

use super::find::{self, Found, Plugin};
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

/// Finds the skill that a name starts in a session that runs in `cwd`. The order is the one of
/// Claude Code: company, personal, project, command files, then plugins and account. A name only
/// counts as built in when it leads to no folder.
pub fn resolve(places: &Places, cwd: &Path, name: &str) -> Resolved {
    let folders = find::project_folders(places, cwd);
    let in_projects = || -> Vec<Found> {
        let projects = folders.iter();
        let skills = projects.flat_map(|folder| find::in_project(folder));
        skills.chain(nested(places, cwd, name)).collect()
    };
    let own: [&dyn Fn() -> Vec<Found>; 4] = [
        &|| find::managed(places),
        &|| find::personal(places),
        &in_projects,
        &|| find::commands(places, &folders),
    ];
    for level in own {
        if let Some(resolved) = choose(level(), name) {
            return resolved;
        }
    }
    let mut others = find::synced(places);
    let plugins = enabled_plugins(places, cwd).into_iter();
    let plugins = plugins.filter(|plugin| has_prefix(plugin, name));
    others.extend(plugins.flat_map(|plugin| plugin.skills()));
    match choose(others, name) {
        Some(resolved) => resolved,
        None if BUILT_IN.contains(&name) => Resolved::BuiltIn,
        None => Resolved::Unknown,
    }
}

fn choose(skills: Vec<Found>, name: &str) -> Option<Resolved> {
    let named = skills.into_iter();
    let mut named = named.filter(|skill| skill.names.iter().any(|n| n == name));
    let first = named.next()?;
    let place = real_place(&first);
    if named.all(|other| real_place(&other) == place) {
        Some(Resolved::One(Box::new(first)))
    } else {
        Some(Resolved::Several)
    }
}

/// Claude Code loads a skill once, even if several links lead to it.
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
