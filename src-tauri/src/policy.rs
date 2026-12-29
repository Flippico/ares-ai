use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use ares_policy::{Active, Choice, InvalidName, Rule, Rules, Target, TargetKind};
use serde::{Deserialize, Serialize};

use crate::apps::AppId;
use crate::usage::{self, Seen};
use crate::{config, files, paths};

const FILE: &str = "policy.json";
const MAX_RULES: usize = 500;
const MANAGED_FOLDER: &str = "/Library/Application Support/ClaudeCode";
const MANAGED_COPILOT: &str = "/Library/Application Support/GitHubCopilot";
const KEY_FOLDERS: [&str; 4] = ["~/.ssh", "~/.aws", "~/.gnupg", "~/.kube"];
/// The settings of a project can turn hooks off, so they are protected in every folder.
const PROJECT_SETTINGS: &str = "**/.claude/settings.json";
const LOCAL_SETTINGS: &str = "**/.claude/settings.local.json";

static CHANGING: Mutex<()> = Mutex::new(());

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Name(#[from] InvalidName),
    #[error("There are too many rules.")]
    TooMany,
    #[error("Ares AI could not access its data folder: {0}")]
    Io(#[from] io::Error),
}

#[derive(Serialize)]
pub struct Policy {
    enabled: bool,
    rules: Vec<Rule>,
    seen: Vec<Seen>,
}

/// The folders that the starting rules protect.
pub struct Places {
    pub home: PathBuf,
    pub claude: PathBuf,
    pub codex: PathBuf,
    pub kimi: PathBuf,
    pub gemini: PathBuf,
    pub opencode: PathBuf,
    pub copilot: PathBuf,
    pub data: PathBuf,
    /// Where a company installs settings and skills.
    pub managed: PathBuf,
    pub managed_copilot: PathBuf,
    /// The folders where the programs of the apps can be.
    pub programs: Vec<PathBuf>,
    /// The folders for apps with a window.
    pub applications: Vec<PathBuf>,
}

/// A choice of the user, which can also replace the one of a starting rule.
#[derive(Serialize, Deserialize)]
struct Saved {
    target: Target,
    choice: Choice,
}

struct BuiltIn {
    target: Target,
    writes_only: bool,
}

impl Places {
    pub fn current(data: &Path) -> Option<Self> {
        let home = std::env::home_dir()?;
        Some(Self {
            applications: vec![PathBuf::from("/Applications"), home.join("Applications")],
            home,
            claude: paths::claude_dir()?,
            codex: paths::codex_dir()?,
            kimi: paths::kimi_dir()?,
            gemini: paths::gemini_dir()?,
            opencode: paths::opencode_dir()?,
            copilot: paths::copilot_dir()?,
            data: data.to_owned(),
            managed: PathBuf::from(MANAGED_FOLDER),
            managed_copilot: PathBuf::from(MANAGED_COPILOT),
            programs: paths::program_folders()?,
        })
    }

    /// For tests, which must never touch the folders of a real app.
    #[cfg(test)]
    pub fn in_home(home: &Path) -> Self {
        Self {
            home: home.to_owned(),
            claude: home.join(".claude"),
            codex: home.join(".codex"),
            kimi: home.join(".kimi-code"),
            gemini: home.join(".gemini"),
            opencode: home.join(".config/opencode"),
            copilot: home.join(".copilot"),
            data: home.join("ares"),
            managed: home.join("managed"),
            managed_copilot: home.join("managed-copilot"),
            programs: vec![home.join("bin")],
            applications: vec![home.join("Applications")],
        }
    }

    pub fn expand(&self, name: &str) -> PathBuf {
        PathBuf::from(ares_policy::expand(name, &self.home.to_string_lossy()))
    }

    pub fn shorten(&self, path: &str) -> String {
        ares_policy::shorten(path, &self.home.to_string_lossy())
    }
}

pub fn read(places: &Places) -> Result<Policy, Error> {
    let config = config::load(&places.data)?;
    let rules = rules(places, &load(&places.data)?);
    Ok(Policy {
        enabled: config.policy,
        rules: rules.into_iter().map(|(rule, _)| rule).collect(),
        seen: usage::list(&places.data)?,
    })
}

/// An unreadable file leaves the starting rules in place. See [`is_readable`].
pub fn active(places: &Places) -> Rules {
    let saved = load(&places.data).unwrap_or_default();
    let rules = rules(places, &saved).into_iter();
    let active = rules.map(|(rule, writes_only)| Active {
        folders: folders(places, &rule.target),
        rule,
        writes_only,
    });
    Rules::new(active.collect())
}

pub fn is_readable(data: &Path) -> bool {
    load(data).is_ok()
}

/// Allowing is stored too: it wins over a wider rule, such as the one for a whole service.
pub fn set_choice(places: &Places, mut target: Target, choice: Choice) -> Result<(), Error> {
    if target.kind == TargetKind::Path && !target.name.starts_with("**/") {
        target.check()?;
        target.name = places.shorten(&target.name);
    }
    let built_in = built_in(places);
    if !built_in.iter().any(|rule| rule.target.is_same(&target)) {
        target.check()?;
    }

    let _guard = CHANGING.lock().unwrap_or_else(PoisonError::into_inner);
    let file = places.data.join(FILE);
    let mut saved: Vec<Saved> = files::read_json_to_change(&file, Vec::new())?;
    saved.retain(|rule| !rule.target.is_same(&target));
    if saved.len() >= MAX_RULES {
        return Err(Error::TooMany);
    }
    saved.push(Saved { target, choice });
    files::ensure_private_dir(&places.data)?;
    let bytes = serde_json::to_vec(&saved).map_err(io::Error::from)?;
    files::replace(&file, &bytes)?;
    Ok(())
}

/// Keeps a copy of damaged rules, and starts again with the starting rules.
pub fn reset_damaged(data: &Path) -> io::Result<()> {
    let _guard = CHANGING.lock().unwrap_or_else(PoisonError::into_inner);
    match load(data) {
        Err(error) if files::is_damaged(&error) => {
            let file = data.join(FILE);
            let saved: Vec<Saved> = files::read_json_to_change(&file, Vec::new())?;
            files::replace(&file, &serde_json::to_vec(&saved)?)
        }
        _ => Ok(()),
    }
}

fn load(data: &Path) -> io::Result<Vec<Saved>> {
    files::read_json(&data.join(FILE))
}

/// Returns each rule, and whether it only covers changes.
fn rules(places: &Places, saved: &[Saved]) -> Vec<(Rule, bool)> {
    let built_in = built_in(places);
    let chosen = |target: &Target| saved.iter().find(|rule| rule.target.is_same(target));
    let is_own = |target: &Target| !built_in.iter().any(|rule| rule.target.is_same(target));
    let starting = built_in.iter().map(|rule| {
        let choice = chosen(&rule.target).map_or(Choice::Ask, |saved| saved.choice);
        let writes_only = rule.writes_only;
        let rule = Rule {
            target: rule.target.clone(),
            choice,
            built_in: true,
        };
        (rule, writes_only)
    });
    let own = saved.iter().filter(|rule| is_own(&rule.target));
    let own = own.map(|rule| {
        let rule = Rule {
            target: rule.target.clone(),
            choice: rule.choice,
            built_in: false,
        };
        (rule, false)
    });
    starting.chain(own).collect()
}

fn built_in(places: &Places) -> Vec<BuiltIn> {
    let data = places.shorten(&places.data.to_string_lossy());
    let path = |name: String, writes_only: bool| BuiltIn {
        target: Target::new(TargetKind::Path, name),
        writes_only,
    };
    let keys = KEY_FOLDERS.map(|name| path(name.to_owned(), false));
    let project = [PROJECT_SETTINGS, LOCAL_SETTINGS];
    let project = project.map(|name| path(name.to_owned(), true));
    let new_server = BuiltIn {
        target: Target::new(TargetKind::NewServer, ""),
        writes_only: false,
    };
    let mut rules = Vec::from(keys);
    for app in AppId::ALL {
        let folder = app.folder(places);
        // The rules of an app that is not on this Mac would only be in the way.
        if app != AppId::Claude && !folder.is_dir() {
            continue;
        }
        for file in app.protected_files() {
            let file = places.shorten(&folder.join(file).to_string_lossy());
            rules.push(path(file, true));
        }
        for file in app.project_settings() {
            rules.push(path((*file).to_owned(), true));
        }
    }
    rules.extend(project);
    rules.push(path(data, true));
    rules.push(new_server);
    rules
}

fn folders(places: &Places, target: &Target) -> Vec<String> {
    if target.kind != TargetKind::Path {
        return Vec::new();
    }
    if target.name.starts_with("**/") {
        return vec![target.name.clone()];
    }
    paths::spellings(&places.expand(&target.name))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::symlink;

    use serde_json::json;
    use tempfile::{TempDir, tempdir};

    use super::*;

    fn setup() -> (TempDir, Places) {
        let dir = tempdir().unwrap();
        let home = fs::canonicalize(dir.path()).unwrap();
        let mut places = Places::in_home(&home);
        places.data = home.join("Library/ares");
        (dir, places)
    }

    fn path(name: &str) -> Target {
        Target::new(TargetKind::Path, name)
    }

    fn command(name: &str) -> Target {
        Target::new(TargetKind::Command, name)
    }

    fn find(places: &Places, target: &Target) -> Option<Rule> {
        let rules = read(places).unwrap().rules;
        rules.into_iter().find(|rule| rule.target == *target)
    }

    fn touches(places: &Places, name: &str, writes: bool) -> Option<Choice> {
        let paths = paths::spellings(&places.expand(name));
        let decision = active(places).files("Read", &paths, writes);
        decision.map(|decision| decision.choice)
    }

    #[test]
    fn starts_with_a_short_list_that_asks() {
        let (_dir, places) = setup();
        let policy = serde_json::to_value(read(&places).unwrap()).unwrap();
        assert_eq!(policy["enabled"], true);
        assert_eq!(policy["seen"], json!([]));
        let rules = policy["rules"].as_array().unwrap();
        let names: Vec<&str> = rules
            .iter()
            .map(|rule| rule["target"]["name"].as_str().unwrap())
            .collect();
        let expected = [
            "~/.ssh",
            "~/.aws",
            "~/.gnupg",
            "~/.kube",
            "~/.claude/settings.json",
            "**/.claude/settings.json",
            "**/.claude/settings.local.json",
            "~/Library/ares",
            "",
        ];
        assert_eq!(names, expected);
        for rule in rules {
            assert_eq!(rule["choice"], "ask");
            assert_eq!(rule["builtIn"], true);
        }
    }

    #[test]
    fn protects_folders_through_links_and_for_changes_only() {
        let (_dir, places) = setup();
        fs::create_dir(places.home.join("dotfiles")).unwrap();
        symlink("dotfiles", places.home.join(".ssh")).unwrap();
        let ask = Some(Choice::Ask);
        assert_eq!(touches(&places, "~/.ssh/id", false), ask);
        assert_eq!(touches(&places, "~/dotfiles/new", true), ask);
        assert_eq!(touches(&places, "~/work/../.AWS/x", false), ask);
        assert_eq!(touches(&places, "~/.claude/settings.json", true), ask);
        assert_eq!(touches(&places, "~/.claude/settings.json", false), None);
        assert_eq!(touches(&places, "~/a/.claude/settings.json", true), ask);
        assert_eq!(touches(&places, "~/Library/ares/policy.json", true), ask);
        assert_eq!(touches(&places, "~/work/a", true), None);
    }

    #[test]
    fn protects_the_settings_of_other_apps_on_this_mac() {
        let (_dir, places) = setup();
        assert_eq!(touches(&places, "~/.codex/hooks.json", true), None);
        fs::create_dir(&places.codex).unwrap();
        for file in ["hooks.json", "config.toml"] {
            let file = format!("~/.codex/{file}");
            assert_eq!(touches(&places, &file, true), Some(Choice::Ask));
            assert_eq!(touches(&places, &file, false), None);
        }
        let in_project = "~/shop/.gemini/settings.json";
        assert_eq!(touches(&places, in_project, true), None);
        fs::create_dir(&places.gemini).unwrap();
        assert_eq!(touches(&places, in_project, true), Some(Choice::Ask));

        fs::create_dir(&places.copilot).unwrap();
        for file in [
            "~/.copilot/hooks/ares-ai.json",
            "~/.copilot/settings.json",
            "~/shop/.github/copilot/settings.json",
            "~/shop/.github/copilot/settings.local.json",
        ] {
            assert_eq!(touches(&places, file, true), Some(Choice::Ask), "{file}");
            assert_eq!(touches(&places, file, false), None, "{file}");
        }
    }

    #[test]
    fn changes_and_restores_a_starting_rule() {
        let (_dir, places) = setup();
        let full = places.home.join(".ssh/").to_string_lossy().into_owned();
        set_choice(&places, path(&full), Choice::Allow).unwrap();
        let rule = find(&places, &path("~/.ssh")).unwrap();
        assert_eq!(rule.choice, Choice::Allow);
        assert!(rule.built_in);
        assert_eq!(touches(&places, "~/.ssh/id", false), None);
        set_choice(&places, path("~/.ssh"), Choice::Block).unwrap();
        assert_eq!(touches(&places, "~/.ssh/id", false), Some(Choice::Block));
        let project = path("**/.claude/settings.json");
        set_choice(&places, project.clone(), Choice::Block).unwrap();
        assert_eq!(find(&places, &project).unwrap().choice, Choice::Block);
        assert_eq!(read(&places).unwrap().rules.len(), 9);
    }

    #[test]
    fn allowing_is_stored_for_a_target_of_the_user() {
        let (_dir, places) = setup();
        set_choice(&places, command("curl"), Choice::Block).unwrap();
        set_choice(&places, command("CURL"), Choice::Ask).unwrap();
        let rule = find(&places, &command("CURL")).unwrap();
        assert_eq!(rule.choice, Choice::Ask);
        assert!(!rule.built_in);
        assert_eq!(read(&places).unwrap().rules.len(), 10);
        set_choice(&places, command("curl"), Choice::Allow).unwrap();
        let rule = find(&places, &command("curl")).unwrap();
        assert_eq!(rule.choice, Choice::Allow);
        assert!(!rule.built_in);
        assert_eq!(read(&places).unwrap().rules.len(), 10);
    }

    #[test]
    fn rejects_invalid_names() {
        let (_dir, places) = setup();
        for target in [
            command("curl; ls"),
            path("ssh"),
            path("**/other"),
            path("/a/../b"),
            Target::new(TargetKind::NewServer, "x"),
        ] {
            let result = set_choice(&places, target, Choice::Block);
            assert!(matches!(result, Err(Error::Name(_))));
        }
        assert!(!places.data.join(FILE).exists());
    }

    #[test]
    fn a_reset_replaces_only_damaged_rules() {
        let (_dir, places) = setup();
        reset_damaged(&places.data).unwrap();
        assert!(!places.data.exists());
        set_choice(&places, command("curl"), Choice::Block).unwrap();
        reset_damaged(&places.data).unwrap();
        assert_eq!(read(&places).unwrap().rules.len(), 10);
        assert!(!places.data.join("policy.json.damaged").exists());

        fs::write(places.data.join(FILE), "{").unwrap();
        reset_damaged(&places.data).unwrap();
        assert_eq!(read(&places).unwrap().rules.len(), 9);
        let copy = fs::read_to_string(places.data.join("policy.json.damaged"));
        assert_eq!(copy.unwrap(), "{");
    }

    #[test]
    fn a_damaged_file_is_reported_and_copied() {
        let (_dir, places) = setup();
        fs::create_dir_all(&places.data).unwrap();
        fs::write(places.data.join(FILE), "{").unwrap();
        assert_eq!(touches(&places, "~/.ssh/id", false), Some(Choice::Ask));
        let error = read(&places).err().unwrap().to_string();
        assert!(error.contains("policy.json is damaged"));
        assert!(!is_readable(&places.data));

        set_choice(&places, command("curl"), Choice::Block).unwrap();
        assert_eq!(read(&places).unwrap().rules.len(), 10);
        let copy = fs::read_to_string(places.data.join("policy.json.damaged"));
        assert_eq!(copy.unwrap(), "{");
    }
}
