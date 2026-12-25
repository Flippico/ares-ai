mod command;
mod edit;
mod overrides;
mod settings;

use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use serde::Serialize;
use serde_json::Value;

use edit::Installed;
pub use overrides::Overrides;

const SETTINGS_FILE: &str = "settings.json";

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Protection {
    On,
    Off,
    Broken,
}

pub struct State {
    pub protection: Protection,
    pub hooks_disabled: bool,
}

pub fn inspect(dir: &Path, exe: &Path) -> Result<State, Error> {
    let settings = settings::read(&dir.join(SETTINGS_FILE))?;
    let disabled = settings.get("disableAllHooks");
    Ok(State {
        protection: protection(&edit::installed(&settings)?, exe),
        hooks_disabled: disabled.and_then(Value::as_bool) == Some(true),
    })
}

pub fn install(dir: &Path, exe: &Path) -> Result<(), Error> {
    if !dir.is_dir() {
        return Err(Error::NotFound);
    }
    let exe = exe.to_str().ok_or(Error::Location)?;
    if exe.starts_with("/Volumes/") || exe.contains("/AppTranslocation/") {
        return Err(Error::Location);
    }
    let command = command::build(exe);
    let path = dir.join(SETTINGS_FILE);
    settings::update(&path, |settings| edit::install(settings, &command))
}

pub fn uninstall(dir: &Path) -> Result<(), Error> {
    settings::update(&dir.join(SETTINGS_FILE), edit::uninstall)
}

/// The choices of the user about which skills Claude Code shows.
pub fn overrides(dir: &Path) -> Result<Option<Overrides>, Error> {
    overrides::read(&settings::read(&dir.join(SETTINGS_FILE))?)
}

/// Sets or removes choices. An empty list is removed too, unless `keeps_list` is set.
pub fn set_overrides(
    dir: &Path,
    changes: &[(String, Option<Value>)],
    keeps_list: bool,
) -> Result<(), Error> {
    settings::update(&dir.join(SETTINGS_FILE), |settings| {
        overrides::change(settings, changes, keeps_list)
    })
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
mod tests {
    use std::path::PathBuf;

    use serde_json::json;
    use tempfile::{TempDir, tempdir};

    use super::*;

    fn setup() -> (TempDir, PathBuf) {
        let dir = tempdir().unwrap();
        let exe = dir.path().join("ares-ai");
        fs::write(&exe, "").unwrap();
        fs::set_permissions(&exe, fs::Permissions::from_mode(0o755)).unwrap();
        (dir, exe)
    }

    fn state(dir: &Path, exe: &Path) -> Protection {
        inspect(dir, exe).unwrap().protection
    }

    #[test]
    fn turns_on_and_off() {
        let (dir, exe) = setup();
        let dir = dir.path();
        assert_eq!(state(dir, &exe), Protection::Off);
        install(dir, &exe).unwrap();
        assert_eq!(state(dir, &exe), Protection::On);
        uninstall(dir).unwrap();
        assert_eq!(state(dir, &exe), Protection::Off);
    }

    #[test]
    fn reports_a_stale_or_missing_executable_as_broken() {
        let (dir, exe) = setup();
        let dir = dir.path();
        install(dir, &exe).unwrap();
        let moved = Path::new("/Applications/Other.app/ares-ai");
        assert_eq!(state(dir, moved), Protection::Broken);
        fs::remove_file(&exe).unwrap();
        assert_eq!(state(dir, &exe), Protection::Broken);
    }

    #[test]
    fn repairs_an_install_from_version_0_1() {
        let (dir, exe) = setup();
        let dir = dir.path();
        let path = dir.join(SETTINGS_FILE);
        let command = command::build(exe.to_str().unwrap());
        let hook = json!({ "type": "command", "command": command, "timeout": 10 });
        let old = json!({ "hooks": { "UserPromptSubmit": [{ "hooks": [hook] }] } });
        fs::write(&path, old.to_string()).unwrap();
        assert_eq!(state(dir, &exe), Protection::Broken);
        install(dir, &exe).unwrap();
        assert_eq!(state(dir, &exe), Protection::On);
        uninstall(dir).unwrap();
        assert_eq!(settings::read(&path).unwrap(), json!({}));
    }

    #[test]
    fn repairs_an_install_from_version_0_2() {
        let (dir, exe) = setup();
        let dir = dir.path();
        let path = dir.join(SETTINGS_FILE);
        install(dir, &exe).unwrap();
        settings::update(&path, |settings| {
            let hooks = settings["hooks"].as_object_mut().unwrap();
            hooks.remove("UserPromptExpansion").unwrap();
            Ok(())
        })
        .unwrap();
        assert_eq!(state(dir, &exe), Protection::Broken);
        install(dir, &exe).unwrap();
        assert_eq!(state(dir, &exe), Protection::On);
    }

    #[test]
    fn refuses_temporary_locations() {
        let (dir, _) = setup();
        for exe in [
            "/Volumes/Ares AI/Ares AI.app/Contents/MacOS/ares-ai",
            "/private/var/folders/x/AppTranslocation/1/ares-ai",
        ] {
            let result = install(dir.path(), Path::new(exe));
            assert!(matches!(result, Err(Error::Location)));
        }
        assert!(!dir.path().join(SETTINGS_FILE).exists());
    }

    #[test]
    fn needs_the_claude_directory() {
        let (dir, exe) = setup();
        let result = install(&dir.path().join("missing"), &exe);
        assert!(matches!(result, Err(Error::NotFound)));
    }

    #[test]
    fn reports_disabled_hooks() {
        let (dir, exe) = setup();
        let path = dir.path().join(SETTINGS_FILE);
        fs::write(path, r#"{"disableAllHooks": true}"#).unwrap();
        assert!(inspect(dir.path(), &exe).unwrap().hooks_disabled);
    }
}
