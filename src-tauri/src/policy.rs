use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use ares_policy::{Active, Choice, InvalidName, Rule, Rules, Target, TargetKind};
use serde::{Deserialize, Serialize};

use crate::usage::{self, Seen};
use crate::{config, files, paths};

const FILE: &str = "policy.json";
const MAX_RULES: usize = 500;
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
    pub data: PathBuf,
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
        Some(Self {
            home: std::env::home_dir()?,
            claude: paths::claude_dir()?,
            data: data.to_owned(),
        })
    }

    pub fn expand(&self, name: &str) -> PathBuf {
        PathBuf::from(ares_policy::expand(name, &self.home.to_string_lossy()))
    }

    fn shorten(&self, path: &str) -> String {
        ares_policy::shorten(path, &self.home.to_string_lossy())
    }
}

pub fn read(places: &Places) -> Result<Policy, Error> {
    let config = config::load_or_reset(&places.data)?;
    let rules = rules(places, &load(&places.data)?);
    Ok(Policy {
        enabled: config.policy,
        rules: rules.into_iter().map(|(rule, _)| rule).collect(),
        seen: usage::list(&places.data)?,
    })
}

/// An unreadable file leaves the starting rules in place.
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
    let mut saved = load(&places.data)?;
    saved.retain(|rule| !rule.target.is_same(&target));
    if saved.len() >= MAX_RULES {
        return Err(Error::TooMany);
    }
    saved.push(Saved { target, choice });
    files::ensure_private_dir(&places.data)?;
    let bytes = serde_json::to_vec(&saved).map_err(io::Error::from)?;
    files::replace(&places.data.join(FILE), &bytes)?;
    Ok(())
}

/// Damaged content counts as no choices, and the next choice replaces it.
fn load(data: &Path) -> io::Result<Vec<Saved>> {
    let bytes = files::read_if_exists(&data.join(FILE))?.unwrap_or_default();
    Ok(serde_json::from_slice(&bytes).unwrap_or_default())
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
    let settings = places.claude.join("settings.json");
    let settings = places.shorten(&settings.to_string_lossy());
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
    rules.push(path(settings, true));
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
        let places = Places {
            claude: home.join(".claude"),
            data: home.join("Library/ares"),
            home,
        };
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
    fn a_damaged_file_leaves_the_starting_rules() {
        let (_dir, places) = setup();
        fs::create_dir_all(&places.data).unwrap();
        fs::write(places.data.join(FILE), "{").unwrap();
        assert_eq!(touches(&places, "~/.ssh/id", false), Some(Choice::Ask));
        set_choice(&places, command("curl"), Choice::Block).unwrap();
        assert_eq!(read(&places).unwrap().rules.len(), 10);
    }
}
