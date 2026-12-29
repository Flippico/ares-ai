use std::fs;
use std::path::Path;

use serde_json::{Map, Value, json};

use super::{AppId, Error, Protection, command, is_executable, settings};
use crate::files;

const VERSION: u8 = 1;
pub const MANAGED_FILE: &str = "managed-settings.json";

pub fn protection(path: &Path, exe: &Path) -> Result<Protection, Error> {
    let content = files::read_if_exists(path)?;
    if content.is_none() || !is_own(&settings::read(path)?) {
        return Ok(Protection::Off);
    }
    let current = exe.to_str().map(|exe| command::build(exe, AppId::Copilot));
    let current = current.map(|command| render(&command));
    Ok(match content == current && is_executable(exe) {
        true => Protection::On,
        false => Protection::Broken,
    })
}

pub fn install(path: &Path, command: &str) -> Result<(), Error> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    settings::change(path, false, |original| {
        if let Some(original) = original {
            let file = serde_json::from_slice(original).map_err(|_| Error::Invalid)?;
            if !is_own(&file) {
                return Err(Error::Shape);
            }
        }
        let content = render(command);
        Ok((original != Some(content.as_slice())).then_some(content))
    })
}

pub fn uninstall(path: &Path) -> Result<(), Error> {
    if files::read_if_exists(path)?.is_some() && is_own(&settings::read(path)?) {
        fs::remove_file(path)?;
    }
    Ok(())
}

pub fn is_disabled(folder: &Path) -> bool {
    let settings = settings::read(&folder.join("settings.json"));
    settings.is_ok_and(|settings| settings["disableAllHooks"] == true)
}

/// True when an administrator allows no hooks of the user. Rules that do not come from this file
/// can't be seen.
pub fn is_managed(folder: &Path) -> bool {
    let Ok(settings) = settings::read(&folder.join(MANAGED_FILE)) else {
        return false;
    };
    let only_plugins = &settings["strictPluginOnlyCustomization"];
    let mut kinds = only_plugins.as_array().into_iter().flatten();
    settings["allowManagedHooksOnly"] == true
        || *only_plugins == true
        || kinds.any(|kind| kind == "hooks")
}

/// The whole file is ours, so a hook of someone else in it means that it is not.
fn is_own(file: &Value) -> bool {
    let events = file["hooks"].as_object().into_iter().flatten();
    let mut hooks = events.flat_map(|(_, hooks)| hooks.as_array().into_iter().flatten());
    let is_own = |hook: &Value| {
        let command = hook["bash"].as_str();
        command.is_some_and(|command| command::executable(command, AppId::Copilot).is_some())
    };
    hooks.next().is_some_and(is_own) && hooks.all(is_own)
}

fn render(command: &str) -> Vec<u8> {
    let app = AppId::Copilot;
    let hook = json!([{ "type": "command", "bash": command, "timeoutSec": app.timeout() }]);
    let events = app.events().iter();
    let hooks: Map<String, Value> = events
        .map(|event| ((*event).to_owned(), hook.clone()))
        .collect();
    let file = json!({ "version": VERSION, "hooks": hooks });
    format!("{file:#}\n").into_bytes()
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;
    use std::process::{Command, Output, Stdio};

    use tempfile::{TempDir, tempdir};

    use super::*;

    fn program(content: &str) -> (TempDir, PathBuf) {
        let dir = tempdir().unwrap();
        let exe = dir.path().join("ares-ai");
        fs::write(&exe, content).unwrap();
        fs::set_permissions(&exe, fs::Permissions::from_mode(0o755)).unwrap();
        (dir, exe)
    }

    fn build(exe: &Path) -> String {
        command::build(exe.to_str().unwrap(), AppId::Copilot)
    }

    fn run(shell: &str, command: &str) -> Output {
        let mut shell = Command::new(shell);
        shell.args(["-c", command]).stdin(Stdio::piped());
        shell.stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut child = shell.spawn().unwrap();
        // A program that is gone reads nothing.
        let _ = child.stdin.take().unwrap().write_all(b"{}");
        child.wait_with_output().unwrap()
    }

    /// Copilot denies a call when the command of a hook fails.
    #[test]
    fn a_missing_or_failing_program_never_fails_the_command() {
        for shell in ["/bin/bash", "/bin/sh"] {
            for content in [
                "#!/bin/sh\nexit 1\n",
                "#!/bin/sh\nexit 2\n",
                "#!/bin/sh\necho broken >&2\nexit 101\n",
                "#!/bin/sh\nkill -9 $$\n",
                "#!/missing/interpreter\n",
                "\u{1}not a program",
            ] {
                let (_dir, exe) = program(content);
                let output = run(shell, &build(&exe));
                assert!(output.status.success(), "{shell}: {content}");
                assert!(output.stdout.is_empty(), "{shell}: {content}");
            }
            let (dir, exe) = program("");
            let command = build(&exe);
            fs::set_permissions(&exe, fs::Permissions::from_mode(0o644)).unwrap();
            let blocked = run(shell, &command);
            fs::remove_file(&exe).unwrap();
            let deleted = run(shell, &command);
            drop(dir);
            for output in [blocked, deleted, run(shell, &command)] {
                assert!(output.status.success());
                assert!(output.stdout.is_empty() && output.stderr.is_empty());
            }
        }
    }

    #[test]
    fn a_working_program_gets_the_input_and_gives_the_answer() {
        let (_dir, exe) = program("#!/bin/sh\necho \"$1 $2 $(cat)\"\n");
        let output = run("/bin/bash", &build(&exe));
        assert!(output.status.success());
        assert_eq!(output.stdout, b"hook copilot {}\n");
    }

    #[test]
    fn writes_and_removes_only_its_own_file() {
        let (dir, exe) = program("");
        let folder = dir.path().join("hooks");
        let path = folder.join("ares-ai.json");
        let state = |exe: &Path| protection(&path, exe).unwrap();
        assert_eq!(state(&exe), Protection::Off);
        uninstall(&path).unwrap();
        install(&path, &build(&exe)).unwrap();
        assert_eq!(state(&exe), Protection::On);
        assert_eq!(state(Path::new("/other/ares-ai")), Protection::Broken);

        let file = settings::read(&path).unwrap();
        assert_eq!(file["version"], 1);
        let expected = json!([{
            "type": "command",
            "bash": build(&exe),
            "timeoutSec": 10
        }]);
        let hooks = file["hooks"].as_object().unwrap();
        let events: Vec<&String> = hooks.keys().collect();
        let names = [
            "PreToolUse",
            "PostToolUse",
            "PostToolUseFailure",
            "userPromptTransformed",
        ];
        assert_eq!(events, names);
        assert!(hooks.values().all(|hook| *hook == expected));

        let other = folder.join("other.json");
        fs::write(&other, "{}").unwrap();
        let mut old = file.clone();
        old["hooks"].as_object_mut().unwrap().remove("PreToolUse");
        fs::write(&path, old.to_string()).unwrap();
        assert_eq!(state(&exe), Protection::Broken);
        install(&path, &build(&exe)).unwrap();
        assert_eq!(state(&exe), Protection::On);
        uninstall(&path).unwrap();
        assert!(!path.exists());
        assert_eq!(fs::read_to_string(&other).unwrap(), "{}");
    }

    #[test]
    fn leaves_a_file_of_someone_else_alone() {
        let (dir, exe) = program("");
        let path = dir.path().join("ares-ai.json");
        let own = json!({ "bash": build(&exe) });
        let mixed = json!({ "hooks": { "Stop": [own, { "bash": "mine" }] } });
        for content in ["{}", &mixed.to_string()] {
            fs::write(&path, content).unwrap();
            assert_eq!(protection(&path, &exe).unwrap(), Protection::Off);
            let result = install(&path, &build(&exe));
            assert!(matches!(result, Err(Error::Shape)));
            uninstall(&path).unwrap();
            assert_eq!(fs::read_to_string(&path).unwrap(), content);
        }
        fs::write(&path, "{ damaged").unwrap();
        assert!(matches!(protection(&path, &exe), Err(Error::Invalid)));
        assert!(matches!(uninstall(&path), Err(Error::Invalid)));
        let result = install(&path, &build(&exe));
        assert!(matches!(result, Err(Error::Invalid)));
        assert_eq!(fs::read_to_string(&path).unwrap(), "{ damaged");
    }

    #[test]
    fn sees_when_hooks_are_turned_off() {
        let dir = tempdir().unwrap();
        let file = dir.path().join("settings.json");
        assert!(!is_disabled(dir.path()));
        for (content, expected) in [
            ("{ \"disableAllHooks\": false }", false),
            ("{ // now\n \"disableAllHooks\": true }", true),
            ("{ // \"disableAllHooks\": true\n }", false),
            ("{ damaged", false),
        ] {
            fs::write(&file, content).unwrap();
            assert_eq!(is_disabled(dir.path()), expected, "{content}");
        }
    }

    #[test]
    fn sees_when_a_company_allows_only_its_own_hooks() {
        let dir = tempdir().unwrap();
        assert!(!is_managed(dir.path()));
        for (content, expected) in [
            (json!({ "model": "auto" }), false),
            (json!({ "allowManagedHooksOnly": true }), true),
            (json!({ "strictPluginOnlyCustomization": true }), true),
            (json!({ "strictPluginOnlyCustomization": ["hooks"] }), true),
            (json!({ "strictPluginOnlyCustomization": ["mcp"] }), false),
        ] {
            fs::write(dir.path().join(MANAGED_FILE), content.to_string()).unwrap();
            assert_eq!(is_managed(dir.path()), expected, "{content}");
        }
    }
}
