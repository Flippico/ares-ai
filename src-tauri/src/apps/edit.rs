use std::mem;

use serde_json::{Value, json};

use super::{AppId, Error, TIMEOUT_SECONDS, command};

pub struct Installed {
    pub executables: Vec<String>,
    /// Every event has a hook of ours that runs on every call.
    pub complete: bool,
}

pub fn installed(settings: &Value, app: AppId) -> Result<Installed, Error> {
    let mut executables = Vec::new();
    let mut complete = true;
    for event in app.events() {
        let mut covered = false;
        for group in groups(settings, event)? {
            for hook in group["hooks"].as_array().into_iter().flatten() {
                if let Some(executable) = own_executable(hook, app) {
                    covered |= runs_always(group) && runs_always(hook);
                    executables.push(executable);
                }
            }
        }
        complete &= covered;
    }
    Ok(Installed {
        executables,
        complete,
    })
}

pub fn install(settings: &mut Value, app: AppId, command: &str) -> Result<(), Error> {
    check(settings, app)?;
    for event in app.events() {
        install_event(settings, app, event, command)?;
    }
    Ok(())
}

pub fn uninstall(settings: &mut Value, app: AppId) -> Result<(), Error> {
    check(settings, app)?;
    for event in app.events() {
        let mut removed = false;
        retain_own(settings, app, event, |_, _| {
            removed = true;
            false
        });
        if removed {
            remove_empty_containers(settings, event);
        }
    }
    Ok(())
}

fn install_event(
    settings: &mut Value,
    app: AppId,
    event: &str,
    command: &str,
) -> Result<(), Error> {
    let mut found = false;
    retain_own(settings, app, event, |hook, runs_always| {
        hook["command"] = Value::from(command);
        runs_always && !mem::replace(&mut found, true)
    });
    if found {
        return Ok(());
    }
    let root = settings.as_object_mut().ok_or(Error::Shape)?;
    let hooks = root.entry("hooks").or_insert_with(|| json!({}));
    let hooks = hooks.as_object_mut().ok_or(Error::Shape)?;
    let groups = hooks.entry(event).or_insert_with(|| json!([]));
    let hook = json!({ "type": "command", "command": command, "timeout": TIMEOUT_SECONDS });
    let group = json!({ "hooks": [hook] });
    groups.as_array_mut().ok_or(Error::Shape)?.push(group);
    Ok(())
}

/// Looks at every event first, so that an unexpected shape is refused before any change.
fn check(settings: &Value, app: AppId) -> Result<(), Error> {
    for event in app.events() {
        groups(settings, event)?;
    }
    Ok(())
}

fn groups<'s>(settings: &'s Value, event: &str) -> Result<&'s [Value], Error> {
    let root = settings.as_object().ok_or(Error::Shape)?;
    let Some(hooks) = root.get("hooks") else {
        return Ok(&[]);
    };
    let hooks = hooks.as_object().ok_or(Error::Shape)?;
    let Some(groups) = hooks.get(event) else {
        return Ok(&[]);
    };
    let groups = groups.as_array().ok_or(Error::Shape)?;
    if groups.iter().all(|group| group["hooks"].is_array()) {
        Ok(groups)
    } else {
        Err(Error::Shape)
    }
}

fn own_executable(hook: &Value, app: AppId) -> Option<String> {
    if hook["type"] != "command" {
        return None;
    }
    command::executable(hook["command"].as_str()?, app)
}

/// False when a group or a hook is limited to some calls, or cannot change their result.
fn runs_always(entry: &Value) -> bool {
    let matcher = entry["matcher"].as_str().unwrap_or_default();
    let is_async = entry["async"].as_bool().unwrap_or_default();
    matches!(matcher, "" | "*") && entry["if"].is_null() && !is_async
}

/// Drops our hooks that `keep` rejects, and the groups that this leaves empty. `keep` also
/// learns whether the hook runs on every call.
fn retain_own(
    settings: &mut Value,
    app: AppId,
    event: &str,
    mut keep: impl FnMut(&mut Value, bool) -> bool,
) {
    let groups = settings
        .get_mut("hooks")
        .and_then(|hooks| hooks.get_mut(event))
        .and_then(Value::as_array_mut);
    let Some(groups) = groups else {
        return;
    };
    groups.retain_mut(|group| {
        let group_runs = runs_always(group);
        let Some(hooks) = group.get_mut("hooks").and_then(Value::as_array_mut) else {
            return true;
        };
        let before = hooks.len();
        hooks.retain_mut(|hook| {
            let runs = group_runs && runs_always(hook);
            own_executable(hook, app).is_none() || keep(hook, runs)
        });
        hooks.len() == before || !hooks.is_empty()
    });
}

fn remove_empty_containers(settings: &mut Value, event: &str) {
    let Some(root) = settings.as_object_mut() else {
        return;
    };
    let Some(hooks) = root.get_mut("hooks").and_then(Value::as_object_mut) else {
        return;
    };
    let groups = hooks.get(event).and_then(Value::as_array);
    if groups.is_some_and(Vec::is_empty) {
        hooks.shift_remove(event);
    }
    if hooks.is_empty() {
        root.shift_remove("hooks");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events;

    const APP: AppId = AppId::Claude;
    const EVENT: &str = events::PROMPT;
    const OLD: &str = "/Users/dev/Downloads/Ares AI.app/Contents/MacOS/ares-ai";
    const NEW: &str = "/Applications/Ares AI.app/Contents/MacOS/ares-ai";

    fn own(exe: &str) -> Value {
        json!({ "type": "command", "command": command::build(exe, APP), "timeout": 10 })
    }

    fn other() -> Value {
        json!({ "type": "command", "command": "~/bin/ares-ai hook" })
    }

    fn with_groups(groups: Value) -> Value {
        json!({ "model": "opus", "hooks": { "Stop": [], EVENT: groups }, "env": {} })
    }

    fn installed_in(mut settings: Value) -> Value {
        install(&mut settings, APP, &command::build(NEW, APP)).unwrap();
        settings
    }

    fn uninstalled(mut settings: Value) -> Value {
        uninstall(&mut settings, APP).unwrap();
        settings
    }

    fn is_complete(settings: &Value) -> bool {
        installed(settings, APP).unwrap().complete
    }

    fn keys(value: &Value) -> Vec<&str> {
        let object = value.as_object().unwrap();
        object.keys().map(String::as_str).collect()
    }

    #[test]
    fn installs_every_event_into_empty_settings() {
        let settings = installed_in(json!({}));
        assert_eq!(keys(&settings["hooks"]), events::ALL);
        for event in events::ALL {
            let expected = json!([{ "hooks": [own(NEW)] }]);
            assert_eq!(settings["hooks"][event], expected);
        }
        assert!(is_complete(&settings));
        assert_eq!(uninstalled(settings), json!({}));
    }

    #[test]
    fn keeps_other_hooks_and_key_order() {
        let before = with_groups(json!([{ "hooks": [other()] }]));
        let after = installed_in(before.clone());
        let expected = json!([{ "hooks": [other()] }, { "hooks": [own(NEW)] }]);
        assert_eq!(after["hooks"][EVENT], expected);
        assert_eq!(keys(&after), ["model", "hooks", "env"]);
        let restored = uninstalled(after);
        assert_eq!(restored, before);
        assert_eq!(keys(&restored), ["model", "hooks", "env"]);
    }

    #[test]
    fn keeps_other_hooks_of_every_event() {
        let mut before = json!({ "hooks": {} });
        for event in events::ALL {
            let group = json!({ "matcher": "Bash", "hooks": [other()] });
            before["hooks"][event] = json!([group]);
        }
        let after = installed_in(before.clone());
        assert!(is_complete(&after));
        assert_eq!(uninstalled(after), before);
    }

    #[test]
    fn installing_twice_changes_nothing() {
        let once = installed_in(json!({}));
        assert_eq!(installed_in(once.clone()), once);
    }

    #[test]
    fn adds_the_events_that_version_0_1_did_not_have() {
        let old = with_groups(json!([{ "hooks": [own(NEW)] }]));
        assert_eq!(installed(&old, APP).unwrap().executables, [NEW]);
        assert!(!is_complete(&old));
        let repaired = installed_in(old.clone());
        assert!(is_complete(&repaired));
        assert_eq!(repaired["hooks"][EVENT], old["hooks"][EVENT]);
    }

    #[test]
    fn replaces_a_stale_path_in_place() {
        let shared = json!([{ "hooks": [own(OLD), other()] }, { "hooks": [own(OLD)] }]);
        let after = installed_in(with_groups(shared));
        let expected = json!([{ "hooks": [own(NEW), other()] }]);
        assert_eq!(after["hooks"][EVENT], expected);
    }

    #[test]
    fn repairs_a_hook_that_was_limited() {
        let mut in_background = own(NEW);
        in_background["async"] = json!(true);
        let mut conditional = own(NEW);
        conditional["if"] = json!("Bash(git *)");
        for group in [
            json!({ "matcher": "Bash", "hooks": [own(NEW)] }),
            json!({ "hooks": [in_background] }),
            json!({ "hooks": [conditional] }),
        ] {
            let mut settings = installed_in(json!({}));
            settings["hooks"][events::AFTER_TOOL] = json!([group]);
            assert!(!is_complete(&settings));
            assert_eq!(installed_in(settings), installed_in(json!({})));
        }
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
        assert_eq!(installed(&settings, APP).unwrap().executables, [OLD]);
        assert!(installed(&json!({}), APP).unwrap().executables.is_empty());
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
            json!({ "hooks": { EVENT: [], "PreToolUse": {} } }),
        ] {
            let mut edited = settings.clone();
            assert!(install(&mut edited, APP, "x").is_err());
            assert!(uninstall(&mut edited, APP).is_err());
            assert_eq!(edited, settings);
        }
    }
}
