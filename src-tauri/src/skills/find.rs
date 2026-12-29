use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs;
use std::io::Read;
use std::mem;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::slice;

use ares_skills::Hash;
use serde::Serialize;
use serde_json::Value;

use crate::apps::AppId;
use crate::files;
use crate::policy::Places;

const MAIN_FILE: &str = "SKILL.md";
/// Several apps read this folder, in the home folder and in projects.
const SHARED_SKILLS: &str = ".agents/skills";
const SYNCED: &str = "synced";
const ACCOUNT_PREFIX: &str = "anthropic-skills";
const HEAD_LEN: u64 = 16 * 1024;
const MAX_DEPTH: usize = 5;
const ID_LEN: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SourceKind {
    Personal,
    Project,
    Plugin,
    Synced,
    Command,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Source {
    pub kind: SourceKind,
    pub label: String,
    /// The apps that load it from there.
    pub apps: Vec<AppId>,
}

impl Source {
    fn claude(kind: SourceKind, label: String) -> Self {
        Self {
            kind,
            label,
            apps: vec![AppId::Claude],
        }
    }
}

/// A skill on this Mac.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// Stands for the place, so the same skill somewhere else is another one.
    pub id: String,
    pub name: String,
    /// Every name that starts it.
    pub names: Vec<String>,
    pub source: Source,
    /// The folder, or the file of a command.
    pub place: PathBuf,
    pub is_command: bool,
    pub is_managed: bool,
}

impl Found {
    pub fn main_file(&self) -> PathBuf {
        match self.is_command {
            true => self.place.clone(),
            false => self.place.join(MAIN_FILE),
        }
    }

    fn new(place: PathBuf, source: &Source, names: Vec<String>) -> Self {
        let mut id = String::from(Hash::of(place.as_os_str().as_bytes()));
        id.truncate(ID_LEN);
        Self {
            id,
            name: names.first().cloned().unwrap_or_default(),
            names,
            source: source.clone(),
            place,
            is_command: false,
            is_managed: false,
        }
    }
}

/// Every skill that an app can load on this Mac, each place once.
pub fn all(places: &Places) -> Vec<Found> {
    let mut found = managed(places);
    found.extend(personal(places));
    found.extend(commands(places, &[]));
    let mut folders = BTreeSet::new();
    for project in projects(places) {
        folders.extend(project_folders(places, &project));
    }
    for folder in &folders {
        found.extend(in_project(folder));
        found.extend(project_commands(folder));
    }
    for plugin in plugins(places) {
        found.extend(plugin.skills());
    }
    found.extend(synced(places));
    let mut seen = HashSet::new();
    found.retain(|skill| seen.insert(skill.id.clone()));
    add_others(&mut found, of_other_apps(places, &folders));
    found
}

/// A skill that several apps share, often through a link, is listed once.
fn add_others(found: &mut Vec<Found>, others: Vec<Found>) {
    let real = |skill: &Found| fs::canonicalize(&skill.place).ok();
    let mut known: HashMap<PathBuf, usize> = HashMap::new();
    for (index, skill) in found.iter().enumerate() {
        if let Some(place) = real(skill) {
            known.entry(place).or_insert(index);
        }
    }
    for skill in others {
        let place = real(&skill);
        let index = place.as_ref().and_then(|place| known.get(place));
        if let Some(index) = index {
            let apps = &mut found[*index].source.apps;
            apps.extend(skill.source.apps);
            apps.sort_unstable();
            apps.dedup();
            continue;
        }
        if let Some(place) = place {
            known.insert(place, found.len());
        }
        found.push(skill);
    }
}

fn of_other_apps(places: &Places, projects: &BTreeSet<PathBuf>) -> Vec<Found> {
    let mut apps = AppId::ALL.to_vec();
    apps.retain(|app| *app != AppId::Claude && app.folder(places).is_dir());
    if apps.is_empty() {
        return Vec::new();
    }
    let mut found = of_user(&apps, places);
    for project in projects {
        found.extend(of_project(&apps, project));
    }
    found
}

/// The personal skills of apps other than Claude Code.
pub fn of_user(apps: &[AppId], places: &Places) -> Vec<Found> {
    let mut folders = vec![(places.home.join(SHARED_SKILLS), apps.to_vec())];
    for app in apps {
        let own = app.personal_skills(places).into_iter();
        folders.extend(own.map(|folder| (folder, vec![*app])));
    }
    in_folders(folders, SourceKind::Personal, "")
}

/// The skills in a project for apps other than Claude Code.
pub fn of_project(apps: &[AppId], project: &Path) -> Vec<Found> {
    let mut folders = vec![(project.join(SHARED_SKILLS), apps.to_vec())];
    for app in apps {
        let own = app.project_skills().iter();
        folders.extend(own.map(|folder| (project.join(folder), vec![*app])));
    }
    in_folders(folders, SourceKind::Project, &name_of(project))
}

fn in_folders(folders: Vec<(PathBuf, Vec<AppId>)>, kind: SourceKind, label: &str) -> Vec<Found> {
    let mut found = Vec::new();
    for (folder, apps) in folders {
        let mut source = Source {
            kind,
            label: label.to_owned(),
            apps,
        };
        found.extend(in_tree(&folder, &source));
        source.apps.retain(|app| app.has_single_files());
        if !source.apps.is_empty() {
            found.extend(single_files(&folder, &source));
        }
    }
    found
}

/// The other apps also look in the folders inside, but not inside a skill.
fn in_tree(folder: &Path, source: &Source) -> Vec<Found> {
    let mut found = Vec::new();
    let mut folders = vec![(folder.to_owned(), 0)];
    while let Some((folder, depth)) = folders.pop() {
        for name in names_in(&folder) {
            let place = folder.join(&name);
            let is_skipped = name.starts_with('.') || name == "node_modules";
            if place.join(MAIN_FILE).is_file() {
                let names = names_of(&place, &name);
                found.push(Found::new(place, source, names));
            } else if depth < MAX_DEPTH && !is_skipped && is_real_folder(&place) {
                folders.push((place, depth + 1));
            }
        }
    }
    found
}

/// In some apps, a Markdown file with a header is a skill too.
fn single_files(folder: &Path, source: &Source) -> Vec<Found> {
    let mut found = Vec::new();
    for name in names_in(folder) {
        let place = folder.join(&name);
        let stem = name.strip_suffix(".md").filter(|_| name != MAIN_FILE);
        let Some(stem) = stem.filter(|_| head(&place).starts_with("---")) else {
            continue;
        };
        if !folder.join(stem).join(MAIN_FILE).is_file() {
            let names = names_from(&place, stem);
            let mut skill = Found::new(place, source, names);
            skill.is_command = true;
            found.push(skill);
        }
    }
    found
}

pub fn managed(places: &Places) -> Vec<Found> {
    let source = Source::claude(SourceKind::Personal, "Your organization".to_owned());
    let mut found = in_folder(&places.managed.join(".claude/skills"), &source);
    for skill in &mut found {
        skill.is_managed = true;
    }
    found
}

pub fn personal(places: &Places) -> Vec<Found> {
    let source = Source::claude(SourceKind::Personal, String::new());
    in_folder(&places.claude.join("skills"), &source)
}

pub fn in_project(folder: &Path) -> Vec<Found> {
    let source = Source::claude(SourceKind::Project, name_of(folder));
    in_folder(&folder.join(".claude/skills"), &source)
}

/// The command files of the user and of the given folders.
pub fn commands(places: &Places, folders: &[PathBuf]) -> Vec<Found> {
    let mut found = commands_in(&places.claude.join("commands"), String::new());
    for folder in folders {
        found.extend(project_commands(folder));
    }
    found
}

fn project_commands(folder: &Path) -> Vec<Found> {
    commands_in(&folder.join(".claude/commands"), name_of(folder))
}

fn name_of(folder: &Path) -> String {
    let name = folder.file_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}

/// The folders whose skills load in a session that starts in `start`, the closest first.
pub fn project_folders(places: &Places, start: &Path) -> Vec<PathBuf> {
    let mut folders = Vec::new();
    for folder in start.ancestors() {
        if folder == places.home || folder.parent().is_none() {
            break;
        }
        folders.push(folder.to_owned());
        if folder.join(".git").exists() {
            if !folder.join(".claude/skills").is_dir() {
                folders.extend(main_checkout(folder));
            }
            break;
        }
    }
    folders
}

/// For a linked worktree of Git, returns the folder of the repository.
fn main_checkout(folder: &Path) -> Option<PathBuf> {
    let link = fs::read_to_string(folder.join(".git")).ok()?;
    let place = link.trim().strip_prefix("gitdir: ")?;
    let (repository, _) = place.split_once("/.git/worktrees/")?;
    Some(PathBuf::from(repository))
}

fn projects(places: &Places) -> Vec<PathBuf> {
    let state = match places.claude == places.home.join(".claude") {
        true => places.home.join(".claude.json"),
        false => places.claude.join(".claude.json"),
    };
    let state = json(&state);
    let projects = state["projects"].as_object();
    let paths = projects.into_iter().flat_map(|projects| projects.keys());
    paths.map(PathBuf::from).filter(|p| p.is_dir()).collect()
}

pub fn synced(places: &Places) -> Vec<Found> {
    let source = Source::claude(SourceKind::Synced, String::new());
    let mut found = Vec::new();
    let mut folders = vec![(places.claude.join("skills").join(SYNCED), 0)];
    while let Some((folder, depth)) = folders.pop() {
        for name in names_in(&folder) {
            let place = folder.join(&name);
            if place.join(MAIN_FILE).is_file() {
                let mut names = names_of(&place, &name);
                let full = names.iter().map(|name| format!("{ACCOUNT_PREFIX}:{name}"));
                let full: Vec<String> = full.collect();
                names.extend(full);
                found.push(Found::new(place, &source, names));
            } else if depth < MAX_DEPTH && !name.starts_with('.') && is_real_folder(&place) {
                folders.push((place, depth + 1));
            }
        }
    }
    found
}

/// An installed plugin.
pub struct Plugin {
    /// Such as `name@marketplace`.
    pub key: String,
    /// What can stand before the colon in the name of a skill.
    pub prefixes: Vec<String>,
    /// Set when the plugin is installed for one project only.
    pub project: Option<PathBuf>,
    root: PathBuf,
    manifest: Value,
}

pub fn plugins(places: &Places) -> Vec<Plugin> {
    let folder = places.claude.join("plugins");
    let installed = json(&folder.join("installed_plugins.json"));
    let mut plugins = Vec::new();
    for (key, installs) in installed["plugins"].as_object().into_iter().flatten() {
        for install in installs.as_array().into_iter().flatten() {
            if let Some(root) = install["installPath"].as_str() {
                let mut plugin = Plugin::at(PathBuf::from(root), key.clone());
                plugin.project = install["projectPath"].as_str().map(PathBuf::from);
                plugins.push(plugin);
            }
        }
    }
    let synced = folder.join(SYNCED);
    for account in names_in(&synced) {
        let account = synced.join(account);
        for name in names_in(&account) {
            let root = account.join(&name);
            if !name.starts_with('.') && root.is_dir() {
                plugins.push(Plugin::at(root, format!("{name}@{SYNCED}")));
            }
        }
    }
    plugins
}

impl Plugin {
    fn at(root: PathBuf, key: String) -> Self {
        let manifest = json(&root.join(".claude-plugin/plugin.json"));
        let name = key.rsplit_once('@').map_or(key.as_str(), |(name, _)| name);
        let own_name = manifest["name"].as_str().filter(|own| *own != name);
        let prefixes = [Some(name), own_name].into_iter().flatten();
        let prefixes = prefixes.map(str::to_owned).collect();
        Self {
            key,
            prefixes,
            project: None,
            root,
            manifest,
        }
    }

    pub fn skills(&self) -> Vec<Found> {
        let label = self.prefixes.first().cloned().unwrap_or_default();
        let source = Source::claude(SourceKind::Plugin, label);
        let listed = self.paths("skills");
        let folder = self.root.join("skills");
        let mut skills = in_folder(&folder, &source);
        for path in &listed {
            match path.join(MAIN_FILE).is_file() {
                true => skills.push(self.skill_at(path, &source)),
                false => skills.extend(in_folder(path, &source)),
            }
        }
        let has_main = self.root.join(MAIN_FILE).is_file();
        if has_main && listed.is_empty() && !folder.is_dir() {
            skills.push(self.skill_at(&self.root, &source));
        }
        let mut commands = self.paths("commands");
        if commands.is_empty() {
            commands.push(self.root.join("commands"));
        }
        let commands = commands.iter().flat_map(|path| command_files(path));
        skills.extend(commands.map(|(place, name)| {
            let mut skill = Found::new(place, &source, vec![name]);
            skill.is_command = true;
            skill
        }));
        for skill in &mut skills {
            self.add_prefixes(skill);
        }
        skills
    }

    fn skill_at(&self, place: &Path, source: &Source) -> Found {
        Found::new(place.to_owned(), source, names_of(place, &name_of(place)))
    }

    fn paths(&self, field: &str) -> Vec<PathBuf> {
        let paths = match &self.manifest[field] {
            Value::Array(paths) => paths.as_slice(),
            path => slice::from_ref(path),
        };
        let paths = paths.iter().filter_map(Value::as_str);
        let paths = paths.map(|path| path.trim_start_matches("./"));
        paths.map(|path| self.root.join(path)).collect()
    }

    /// The name in the settings of a skill also starts it without the prefix.
    fn add_prefixes(&self, skill: &mut Found) {
        let bare = mem::take(&mut skill.names);
        for prefix in &self.prefixes {
            for name in &bare {
                let start = format!("{prefix}:");
                let name = name.strip_prefix(&start).unwrap_or(name);
                skill.names.push(format!("{start}{name}"));
            }
        }
        skill.name = skill.names.first().cloned().unwrap_or_default();
        if bare.len() > 1 {
            skill.names.extend(bare.into_iter().take(1));
        }
    }
}

fn in_folder(folder: &Path, source: &Source) -> Vec<Found> {
    let mut found = Vec::new();
    for name in names_in(folder) {
        let place = folder.join(&name);
        let is_broken = fs::metadata(&place).is_err();
        let is_reserved = source.kind != SourceKind::Plugin && is_reserved(&name);
        if !is_reserved && (is_broken || place.join(MAIN_FILE).is_file()) {
            let names = names_of(&place, &name);
            found.push(Found::new(place, source, names));
        }
    }
    found
}

fn is_reserved(name: &str) -> bool {
    name.eq_ignore_ascii_case(SYNCED) || name.split(':').next() == Some(ACCOUNT_PREFIX)
}

fn commands_in(folder: &Path, label: String) -> Vec<Found> {
    let source = Source::claude(SourceKind::Command, label);
    let commands = command_files(folder).into_iter().map(|(place, name)| {
        let mut command = Found::new(place, &source, vec![name]);
        command.is_command = true;
        command
    });
    commands.collect()
}

/// Lists Markdown files with their command names. A folder becomes a part of the name.
fn command_files(path: &Path) -> Vec<(PathBuf, String)> {
    let stem = |name: &str| name.strip_suffix(".md").map(str::to_owned);
    if path.is_file() {
        let name = path.file_name().and_then(|name| stem(name.to_str()?));
        let command = name.map(|name| (path.to_owned(), name));
        return command.into_iter().collect();
    }
    let mut found = Vec::new();
    let mut folders = vec![(path.to_owned(), String::new(), 0)];
    while let Some((folder, prefix, depth)) = folders.pop() {
        for name in names_in(&folder) {
            let place = folder.join(&name);
            if let Some(stem) = stem(&name).filter(|_| place.is_file()) {
                found.push((place, format!("{prefix}{stem}")));
            } else if depth < MAX_DEPTH && is_real_folder(&place) {
                folders.push((place, format!("{prefix}{name}:"), depth + 1));
            }
        }
    }
    found
}

/// The name in the settings of the skill comes first, then the one of the folder.
fn names_of(place: &Path, folder: &str) -> Vec<String> {
    names_from(&place.join(MAIN_FILE), folder)
}

fn names_from(file: &Path, folder: &str) -> Vec<String> {
    let mut names = Vec::from_iter(ares_skills::skill_name(&head(file)));
    if names.first().is_none_or(|name| name != folder) {
        names.push(folder.to_owned());
    }
    names
}

fn head(file: &Path) -> String {
    let mut head = Vec::new();
    // Opening a pipe would wait forever.
    if file.is_file()
        && let Ok(file) = fs::File::open(file)
    {
        let _ = file.take(HEAD_LEN).read_to_end(&mut head);
    }
    String::from_utf8_lossy(&head).into_owned()
}

fn names_in(folder: &Path) -> Vec<String> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    let names = entries.filter_map(|entry| entry.file_name().into_string().ok());
    let mut names: Vec<String> = names.collect();
    names.sort();
    names
}

fn is_real_folder(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_dir())
}

pub fn json(path: &Path) -> Value {
    let bytes = files::read_if_exists(path).ok().flatten();
    let value = bytes.and_then(|bytes| serde_json::from_slice(&bytes).ok());
    value.unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use std::process::Command;
    use std::sync::mpsc;
    use std::thread;
    use std::time::Duration;

    use super::*;

    /// A project can hold a link to a pipe, and reading that would never end.
    #[test]
    fn does_not_wait_for_a_pipe() {
        let dir = tempfile::tempdir().unwrap();
        let pipe = dir.path().join("pipe.md");
        let made = Command::new("/usr/bin/mkfifo").arg(&pipe).status().unwrap();
        assert!(made.success());
        let (answer, answered) = mpsc::channel();
        thread::spawn(move || answer.send(head(&pipe)));
        let head = answered.recv_timeout(Duration::from_secs(10));
        assert_eq!(head.as_deref(), Ok(""));
    }
}
