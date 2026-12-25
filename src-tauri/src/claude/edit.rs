use serde_json::{Value, json};

use super::{Error, command};

const EVENT: &str = "UserPromptSubmit";
const TIMEOUT_SECONDS: u64 = 10;

pub fn own_executables(settings: &Value) -> Result<Vec<String>, Error> {
    let groups = groups(settings)?.iter();
    let hooks = groups.filter_map(|group| group["hooks"].as_array());
    Ok(hooks.flatten().filter_map(own_executable).collect())
}

pub fn install(settings: &mut Value, command: &str) -> Result<(), Error> {
    groups(settings)?;
    let mut found = false;
    retain_own(settings, |hook| {
        hook["command"] = Value::from(command);
        !std::mem::replace(&mut found, true)
    });
    if found {
        return Ok(());
    }
    let root = settings.as_object_mut().ok_or(Error::Shape)?;
    let hooks = root.entry("hooks").or_insert_with(|| json!({}));
    let hooks = hooks.as_object_mut().ok_or(Error::Shape)?;
    let groups = hooks.entry(EVENT).or_insert_with(|| json!([]));
    let hook = json!({ "type": "command", "command": command, "timeout": TIMEOUT_SECONDS });
    let group = json!({ "hooks": [hook] });
    groups.as_array_mut().ok_or(Error::Shape)?.push(group);
    Ok(())
}

pub fn uninstall(settings: &mut Value) -> Result<(), Error> {
    groups(settings)?;
    let mut removed = false;
    retain_own(settings, |_| {
        removed = true;
        false
    });
    if removed {
        remove_empty_containers(settings);
    }
    Ok(())
}

fn groups(settings: &Value) -> Result<&[Value], Error> {
    let root = settings.as_object().ok_or(Error::Shape)?;
    let Some(hooks) = root.get("hooks") else {
        return Ok(&[]);
    };
    let hooks = hooks.as_object().ok_or(Error::Shape)?;
    let Some(groups) = hooks.get(EVENT) else {
        return Ok(&[]);
    };
    let groups = groups.as_array().ok_or(Error::Shape)?;
    if groups.iter().all(|group| group["hooks"].is_array()) {
        Ok(groups)
    } else {
        Err(Error::Shape)
    }
}

fn own_executable(hook: &Value) -> Option<String> {
    if hook["type"] != "command" {
        return None;
    }
    command::executable(hook["command"].as_str()?)
}

/// Drops our hooks that `keep` rejects, and the groups that this leaves empty.
fn retain_own(settings: &mut Value, mut keep: impl FnMut(&mut Value) -> bool) {
    let groups = settings
        .get_mut("hooks")
        .and_then(|hooks| hooks.get_mut(EVENT))
        .and_then(Value::as_array_mut);
    let Some(groups) = groups else {
        return;
    };
    groups.retain_mut(|group| {
        let Some(hooks) = group.get_mut("hooks").and_then(Value::as_array_mut) else {
            return true;
        };
        let before = hooks.len();
        hooks.retain_mut(|hook| own_executable(hook).is_none() || keep(hook));
        hooks.len() == before || !hooks.is_empty()
    });
}

fn remove_empty_containers(settings: &mut Value) {
    let Some(root) = settings.as_object_mut() else {
        return;
    };
    let Some(hooks) = root.get_mut("hooks").and_then(Value::as_object_mut) else {
        return;
    };
    let groups = hooks.get(EVENT).and_then(Value::as_array);
    if groups.is_some_and(Vec::is_empty) {
        hooks.shift_remove(EVENT);
    }
    if hooks.is_empty() {
        root.shift_remove("hooks");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OLD: &str = "/Users/dev/Downloads/Ares AI.app/Contents/MacOS/ares-ai";
    const NEW: &str = "/Applications/Ares AI.app/Contents/MacOS/ares-ai";

    fn own(exe: &str) -> Value {
        json!({ "type": "command", "command": command::build(exe), "timeout": 10 })
    }

    fn other() -> Value {
        json!({ "type": "command", "command": "~/bin/ares-ai hook" })
    }

    fn with_groups(groups: Value) -> Value {
        json!({ "model": "opus", "hooks": { "Stop": [], EVENT: groups }, "env": {} })
    }

    fn installed(mut settings: Value) -> Value {
        install(&mut settings, &command::build(NEW)).unwrap();
        settings
    }

    fn uninstalled(mut settings: Value) -> Value {
        uninstall(&mut settings).unwrap();
        settings
    }

    fn keys(value: &Value) -> Vec<&str> {
        let object = value.as_object().unwrap();
        object.keys().map(String::as_str).collect()
    }

    #[test]
    fn installs_into_empty_settings() {
        let expected = json!({ "hooks": { EVENT: [{ "hooks": [own(NEW)] }] } });
        assert_eq!(installed(json!({})), expected);
        assert_eq!(uninstalled(expected), json!({}));
    }

    #[test]
    fn keeps_other_hooks_and_key_order() {
        let before = with_groups(json!([{ "hooks": [other()] }]));
        let after = installed(before.clone());
        let expected = json!([{ "hooks": [other()] }, { "hooks": [own(NEW)] }]);
        assert_eq!(after["hooks"][EVENT], expected);
        assert_eq!(keys(&after), ["model", "hooks", "env"]);
        let restored = uninstalled(after);
        assert_eq!(restored, before);
        assert_eq!(keys(&restored), ["model", "hooks", "env"]);
    }

    #[test]
    fn installing_twice_changes_nothing() {
        let once = installed(json!({}));
        assert_eq!(installed(once.clone()), once);
    }

    #[test]
    fn replaces_a_stale_path_in_place() {
        let shared = json!([{ "hooks": [own(OLD), other()] }, { "hooks": [own(OLD)] }]);
        let after = installed(with_groups(shared));
        let expected = json!([{ "hooks": [own(NEW), other()] }]);
        assert_eq!(after["hooks"][EVENT], expected);
    }

    #[test]
    fn uninstall_keeps_what_was_already_empty() {
        let before = with_groups(json!([{ "hooks": [] }]));
        assert_eq!(uninstalled(before.clone()), before);
        let shared = with_groups(json!([{ "hooks": [] }, { "hooks": [own(OLD)] }]));
        assert_eq!(uninstalled(shared), before);
    }

    #[test]
    fn finds_only_our_executables() {
        let settings = with_groups(json!([{ "hooks": [other(), own(OLD)] }]));
        assert_eq!(own_executables(&settings).unwrap(), [OLD]);
        assert!(own_executables(&json!({})).unwrap().is_empty());
    }

    #[test]
    fn refuses_unexpected_shapes() {
        for settings in [
            json!([]),
            json!(null),
            json!({ "hooks": [] }),
            json!({ "hooks": { EVENT: {} } }),
            json!({ "hooks": { EVENT: ["x"] } }),
            json!({ "hooks": { EVENT: [{ "hooks": {} }] } }),
        ] {
            let mut edited = settings.clone();
            assert!(install(&mut edited, "x").is_err());
            assert!(uninstall(&mut edited).is_err());
            assert_eq!(edited, settings);
        }
    }
}
