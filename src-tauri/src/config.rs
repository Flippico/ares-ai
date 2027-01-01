use std::io;
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};

use crate::files;

const FILE: &str = "config.json";

/// Only one change at a time, so that none undoes another.
static CHANGING: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Whether an AI gets placeholders instead of sensitive data. Without it, Ares AI only warns,
    /// and `blocking` has no effect.
    pub replaces: bool,
    pub blocking: bool,
    /// Whether files and output are checked.
    pub masking: bool,
    /// Whether the rules for tools and skills apply.
    pub policy: bool,
    /// Whether skills are checked when they start.
    pub skill_checks: bool,
    /// Whether messages between agents are checked.
    pub messages: bool,
    /// Whether skills that are not approved are blocked. Otherwise they only cause a warning.
    pub skill_block: bool,
    /// The list of skills was shown once. Until then, only critical findings matter.
    pub skills_opened: bool,
    /// Whether the service may count the skills that the user approves. Off until the user agrees.
    pub share_approvals: bool,
    /// The user has answered whether Ares AI may start at login.
    pub startup_asked: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            replaces: false,
            blocking: false,
            masking: true,
            policy: true,
            skill_checks: true,
            messages: true,
            skill_block: false,
            skills_opened: false,
            share_approvals: false,
            startup_asked: false,
        }
    }
}

/// On an error, the hook continues with the defaults and says so.
pub fn load(dir: &Path) -> io::Result<Config> {
    files::read_json(&dir.join(FILE))
}

pub fn update(dir: &Path, change: impl FnOnce(&mut Config)) -> io::Result<()> {
    let _guard = CHANGING.lock().unwrap_or_else(PoisonError::into_inner);
    // Damage hides what the user chose, so the stricter choice applies.
    let after_damage = Config {
        blocking: true,
        skills_opened: true,
        ..Config::default()
    };
    let mut config = files::read_json_to_change(&dir.join(FILE), after_damage)?;
    change(&mut config);
    save(dir, config)
}

/// Turning it on also turns on the check that finds the values. Prompts can't be changed, only
/// stopped, and the user decides about that separately.
pub fn set_replaces(dir: &Path, on: bool) -> io::Result<()> {
    update(dir, |config| {
        if on && !config.replaces {
            config.masking = true;
            config.blocking = false;
        }
        config.replaces = on;
    })
}

/// Keeps a copy of a damaged file, and leaves any other file as it is.
pub fn reset_damaged(dir: &Path) -> io::Result<()> {
    match load(dir) {
        Err(error) if files::is_damaged(&error) => update(dir, |_| {}),
        _ => Ok(()),
    }
}

pub fn save(dir: &Path, config: Config) -> io::Result<()> {
    files::ensure_private_dir(dir)?;
    files::replace(&dir.join(FILE), &serde_json::to_vec(&config)?)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    use tempfile::tempdir;

    use super::*;

    #[test]
    fn missing_file_means_defaults() {
        let dir = tempdir().unwrap();
        let config = load(dir.path()).unwrap();
        assert!(!config.replaces);
        assert!(!config.blocking);
        assert!(config.masking);
    }

    #[test]
    fn new_settings_are_on_after_an_upgrade() {
        let dir = tempdir().unwrap();
        fs::write(dir.path().join(FILE), r#"{"blocking":true}"#).unwrap();
        let config = load(dir.path()).unwrap();
        assert!(config.blocking);
        assert!(config.masking);
        assert!(config.policy);
        assert!(config.messages);
    }

    #[test]
    fn updates_one_setting_at_a_time() {
        let dir = tempdir().unwrap();
        update(dir.path(), |config| config.blocking = true).unwrap();
        update(dir.path(), |config| config.masking = false).unwrap();
        let expected = Config {
            blocking: true,
            masking: false,
            ..Config::default()
        };
        assert_eq!(load(dir.path()).unwrap(), expected);
    }

    #[test]
    fn replacing_needs_the_check_and_stops_no_prompt_by_itself() {
        let dir = tempdir().unwrap();
        update(dir.path(), |config| {
            config.masking = false;
            config.blocking = true;
        })
        .unwrap();
        set_replaces(dir.path(), true).unwrap();
        let config = load(dir.path()).unwrap();
        assert!(config.replaces && config.masking && !config.blocking);
        update(dir.path(), |config| config.blocking = true).unwrap();
        set_replaces(dir.path(), true).unwrap();
        assert!(load(dir.path()).unwrap().blocking, "a later choice stays");
        set_replaces(dir.path(), false).unwrap();
        assert!(!load(dir.path()).unwrap().replaces);
    }

    #[test]
    fn saves_privately_and_loads_back() {
        let root = tempdir().unwrap();
        let dir = root.path().join("ares");
        update(&dir, |config| config.blocking = true).unwrap();
        assert!(load(&dir).unwrap().blocking);
        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&dir), 0o700);
        assert_eq!(mode(&dir.join(FILE)), 0o600);
    }

    #[test]
    fn a_change_keeps_a_copy_of_a_damaged_file() {
        let dir = tempdir().unwrap();
        fs::write(dir.path().join(FILE), "{oops").unwrap();
        let error = load(dir.path()).unwrap_err().to_string();
        assert!(error.contains("config.json is damaged"));
        assert!(!error.contains("oops"));
        update(dir.path(), |config| config.masking = false).unwrap();
        let config = load(dir.path()).unwrap();
        assert!(config.blocking);
        assert!(!config.masking);
        let copy = fs::read_to_string(dir.path().join("config.json.damaged"));
        assert_eq!(copy.unwrap(), "{oops");
    }

    #[test]
    fn a_reset_takes_the_strict_settings() {
        let dir = tempdir().unwrap();
        fs::write(dir.path().join(FILE), "").unwrap();
        reset_damaged(dir.path()).unwrap();
        let expected = Config {
            blocking: true,
            skills_opened: true,
            ..Config::default()
        };
        assert_eq!(load(dir.path()).unwrap(), expected);
        assert!(expected.masking && expected.policy && expected.skill_checks);
        assert!(dir.path().join("config.json.damaged").exists());
    }

    #[test]
    fn a_reset_leaves_other_files_alone() {
        let dir = tempdir().unwrap();
        reset_damaged(dir.path()).unwrap();
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
        let healthy = r#"{ "blocking": false }"#;
        fs::write(dir.path().join(FILE), healthy).unwrap();
        reset_damaged(dir.path()).unwrap();
        let after = fs::read_to_string(dir.path().join(FILE)).unwrap();
        assert_eq!(after, healthy);
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn changes_at_the_same_time_are_all_kept() {
        let changes: [fn(&mut Config); 4] = [
            |config| config.blocking = true,
            |config| config.skill_block = true,
            |config| config.skills_opened = true,
            |config| config.startup_asked = true,
        ];
        for _ in 0..25 {
            let dir = tempdir().unwrap();
            std::thread::scope(|scope| {
                for change in changes {
                    let dir = dir.path();
                    scope.spawn(move || update(dir, change).unwrap());
                }
            });
            let config = load(dir.path()).unwrap();
            assert!(config.blocking && config.skill_block);
            assert!(config.skills_opened && config.startup_asked);
        }
    }
}
