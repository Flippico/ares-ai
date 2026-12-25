use std::fs;
use std::path::Path;

use super::{Error, Protection, is_executable, settings};
use crate::files;

/// opencode has no hooks in its settings, so a plugin runs the hook.
const PLUGIN: &str = include_str!("plugin.js");
const PROGRAM: &str = "\"ARES_AI_PROGRAM\"";
const START: &str = "// Ares AI wrote this file.";
const CONFIGS: [&str; 2] = ["opencode.json", "opencode.jsonc"];
/// What turns this plugin off, alone or with all others.
const REMOVALS: [&str; 2] = ["\"-ares-ai\"", "\"-*\""];

pub fn protection(path: &Path, exe: &Path) -> Result<Protection, Error> {
    let content = files::read_if_exists(path)?;
    let Some(content) = content.filter(|content| is_own(content)) else {
        return Ok(Protection::Off);
    };
    let is_current = exe.to_str().is_some_and(|exe| content == render(exe));
    Ok(match is_current && is_executable(exe) {
        true => Protection::On,
        false => Protection::Broken,
    })
}

pub fn install(path: &Path, exe: &str) -> Result<(), Error> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    settings::change(path, false, |original| {
        if original.is_some_and(|content| !is_own(content)) {
            return Err(Error::Shape);
        }
        let content = render(exe);
        Ok((original != Some(content.as_slice())).then_some(content))
    })
}

pub fn uninstall(path: &Path) -> Result<(), Error> {
    let content = files::read_if_exists(path)?;
    if content.is_some_and(|content| is_own(&content)) {
        fs::remove_file(path)?;
    }
    Ok(())
}

pub fn is_disabled(folder: &Path) -> bool {
    CONFIGS.iter().any(|file| {
        let content = files::read_if_exists(&folder.join(file)).ok().flatten();
        let content = String::from_utf8(content.unwrap_or_default()).unwrap_or_default();
        REMOVALS.iter().any(|removal| content.contains(removal))
    })
}

fn is_own(content: &[u8]) -> bool {
    content.starts_with(START.as_bytes())
}

fn render(exe: &str) -> Vec<u8> {
    let exe = serde_json::Value::from(exe).to_string();
    PLUGIN.replacen(PROGRAM, &exe, 1).into_bytes()
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use tempfile::tempdir;

    use super::*;

    #[test]
    fn writes_and_removes_only_its_own_plugin() {
        let dir = tempdir().unwrap();
        let exe = dir.path().join("ares \"ai\"");
        fs::write(&exe, "").unwrap();
        fs::set_permissions(&exe, fs::Permissions::from_mode(0o755)).unwrap();
        let path = dir.path().join("plugins/ares-ai.js");
        let state = |exe: &Path| protection(&path, exe).unwrap();
        assert_eq!(state(&exe), Protection::Off);
        install(&path, exe.to_str().unwrap()).unwrap();
        assert_eq!(state(&exe), Protection::On);
        assert_eq!(state(Path::new("/other")), Protection::Broken);
        let content = fs::read_to_string(&path).unwrap();
        assert!(content.contains("ares \\\"ai\\\"\"\n"));
        assert!(!content.contains("ARES_AI_PROGRAM"));

        fs::write(&path, content.replace("PreToolUse", "x")).unwrap();
        assert_eq!(state(&exe), Protection::Broken);
        install(&path, exe.to_str().unwrap()).unwrap();
        assert_eq!(state(&exe), Protection::On);
        uninstall(&path).unwrap();
        assert!(!path.exists());

        fs::write(&path, "// mine").unwrap();
        assert!(install(&path, exe.to_str().unwrap()).is_err());
        uninstall(&path).unwrap();
        assert_eq!(state(&exe), Protection::Off);
        assert_eq!(fs::read_to_string(&path).unwrap(), "// mine");
    }

    #[test]
    fn sees_when_plugins_are_turned_off() {
        let dir = tempdir().unwrap();
        let file = dir.path().join("opencode.jsonc");
        assert!(!is_disabled(dir.path()));
        for (content, expected) in [
            ("{ \"plugins\": [\"-other\"] }", false),
            ("{ \"plugins\": [\"-ares-ai\"] } // off", true),
            ("{ \"plugins\": [\"-*\"] }", true),
        ] {
            fs::write(&file, content).unwrap();
            assert_eq!(is_disabled(dir.path()), expected);
        }
    }
}
