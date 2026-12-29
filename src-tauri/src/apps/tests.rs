use serde_json::{Value, json};
use tempfile::{TempDir, tempdir};

use super::*;

struct Mac {
    _dir: TempDir,
    places: Places,
    exe: PathBuf,
}

impl Mac {
    fn new() -> Self {
        let dir = tempdir().unwrap();
        let places = Places::in_home(dir.path());
        for app in AppId::ALL {
            fs::create_dir_all(app.folder(&places)).unwrap();
        }
        let exe = dir.path().join("ares-ai");
        fs::write(&exe, "").unwrap();
        fs::set_permissions(&exe, fs::Permissions::from_mode(0o755)).unwrap();
        Self {
            _dir: dir,
            places,
            exe,
        }
    }

    fn install(&self, app: AppId) {
        install(app, &self.places, &self.exe).unwrap();
    }

    fn state(&self, app: AppId) -> Protection {
        let state = inspect(app, &self.places, &self.exe);
        state.unwrap().protection
    }

    fn file(&self, app: AppId) -> PathBuf {
        app.settings_path(&self.places)
    }

    fn settings(&self, app: AppId) -> Value {
        settings::read(&self.file(app)).unwrap()
    }
}

#[test]
fn turns_each_app_on_and_off() {
    for app in AppId::ALL {
        let mac = Mac::new();
        if matches!(app, AppId::Opencode | AppId::Copilot) {
            mac.install(app);
            assert_eq!(mac.state(app), Protection::On);
            uninstall(app, &mac.places).unwrap();
            assert_eq!(mac.state(app), Protection::Off);
            continue;
        }
        let (before, is_json) = match app {
            AppId::Kimi => ("model = \"k2\"\n", false),
            _ => ("{\n  \"hooks\": {\n    \"Stop\": []\n  }\n}\n", true),
        };
        fs::write(mac.file(app), before).unwrap();
        assert_eq!(mac.state(app), Protection::Off);
        mac.install(app);
        assert_ne!(mac.state(app), Protection::Off);
        assert_ne!(mac.state(app), Protection::Broken);
        for other in AppId::ALL.into_iter().filter(|other| *other != app) {
            assert_eq!(mac.state(other), Protection::Off);
        }
        uninstall(app, &mac.places).unwrap();
        assert_eq!(mac.state(app), Protection::Off);
        assert_eq!(fs::read_to_string(mac.file(app)).unwrap(), before);
        let copy = format!("{}.ares-backup", mac.file(app).display());
        assert_eq!(Path::new(&copy).exists(), is_json);
    }
}

#[test]
fn claude_code_keeps_its_command() {
    let mac = Mac::new();
    mac.install(AppId::Claude);
    assert_eq!(mac.state(AppId::Claude), Protection::On);
    let settings = mac.settings(AppId::Claude);
    let hook = &settings["hooks"]["PreToolUse"][0]["hooks"][0];
    assert!(hook["command"].as_str().unwrap().ends_with("' hook"));
}

#[test]
fn reports_a_stale_or_missing_executable_as_broken() {
    let mut mac = Mac::new();
    mac.install(AppId::Claude);
    let exe = mac.exe.clone();
    mac.exe = PathBuf::from("/Applications/Other.app/ares-ai");
    assert_eq!(mac.state(AppId::Claude), Protection::Broken);
    mac.exe = exe;
    fs::remove_file(&mac.exe).unwrap();
    assert_eq!(mac.state(AppId::Claude), Protection::Broken);
}

#[test]
fn repairs_an_install_from_version_0_1() {
    let mac = Mac::new();
    let app = AppId::Claude;
    let command = command::build(mac.exe.to_str().unwrap(), app);
    let hook = json!({ "type": "command", "command": command, "timeout": 10 });
    let old = json!({ "hooks": { "UserPromptSubmit": [{ "hooks": [hook] }] } });
    fs::write(mac.file(app), old.to_string()).unwrap();
    assert_eq!(mac.state(app), Protection::Broken);
    mac.install(app);
    assert_eq!(mac.state(app), Protection::On);
    uninstall(app, &mac.places).unwrap();
    assert_eq!(mac.settings(app), json!({}));
}

#[test]
fn repairs_an_install_from_version_0_2() {
    let mac = Mac::new();
    let app = AppId::Claude;
    mac.install(app);
    let mut settings = mac.settings(app);
    let hooks = settings["hooks"].as_object_mut().unwrap();
    hooks.remove("UserPromptExpansion").unwrap();
    fs::write(mac.file(app), settings.to_string()).unwrap();
    assert_eq!(mac.state(app), Protection::Broken);
    mac.install(app);
    assert_eq!(mac.state(app), Protection::On);
}

#[test]
fn refuses_temporary_locations() {
    let mac = Mac::new();
    for exe in [
        "/Volumes/Ares AI/Ares AI.app/Contents/MacOS/ares-ai",
        "/private/var/folders/x/AppTranslocation/1/ares-ai",
    ] {
        let result = install(AppId::Codex, &mac.places, Path::new(exe));
        assert!(matches!(result, Err(Error::Location)));
    }
    assert!(!mac.file(AppId::Codex).exists());
}

#[test]
fn needs_the_folder_of_the_app() {
    let mac = Mac::new();
    fs::remove_dir(&mac.places.codex).unwrap();
    let result = install(AppId::Codex, &mac.places, &mac.exe);
    let error = result.unwrap_err();
    assert!(matches!(error, Error::NotFound));
    assert!(error.about(AppId::Codex).starts_with("Codex was not found"));
    assert!(!list(&mac.places, &mac.exe)[1].found);
}

#[test]
fn reports_disabled_hooks() {
    let mac = Mac::new();
    let disabled = |app: AppId| {
        let state = inspect(app, &mac.places, &mac.exe);
        state.unwrap().hooks_disabled
    };
    assert!(!disabled(AppId::Claude) && !disabled(AppId::Codex));
    let settings = r#"{ "disableAllHooks": true }"#;
    fs::write(mac.file(AppId::Claude), settings).unwrap();
    let config = mac.places.codex.join("config.toml");
    fs::write(config, "[features]\nhooks = false\n").unwrap();
    assert!(disabled(AppId::Claude) && disabled(AppId::Codex));
}

#[test]
fn installs_gemini_with_its_own_events_and_unit() {
    let mac = Mac::new();
    let app = AppId::Gemini;
    mac.install(app);
    assert_eq!(mac.state(app), Protection::On);
    let mut settings = mac.settings(app);
    for event in ["BeforeAgent", "BeforeTool", "AfterTool"] {
        let hook = &settings["hooks"][event][0]["hooks"][0];
        assert_eq!(hook["timeout"], 10_000);
        assert!(hook["command"].as_str().unwrap().ends_with("' hook gemini"));
    }
    let command = settings["hooks"]["BeforeTool"][0]["hooks"][0]["command"].clone();
    for (config, expected) in [
        (json!({ "enabled": true, "disabled": ["other"] }), false),
        (json!({ "enabled": false }), true),
        (json!({ "disabled": [command] }), true),
    ] {
        settings["hooksConfig"] = config;
        fs::write(mac.file(app), settings.to_string()).unwrap();
        let state = inspect(app, &mac.places, &mac.exe).unwrap();
        assert_eq!(state.hooks_disabled, expected);
    }
}

#[test]
fn damaged_settings_of_one_app_do_not_affect_the_others() {
    let mac = Mac::new();
    mac.install(AppId::Claude);
    fs::write(mac.file(AppId::Codex), "{ damaged").unwrap();
    assert!(install(AppId::Codex, &mac.places, &mac.exe).is_err());
    let left = fs::read_to_string(mac.file(AppId::Codex)).unwrap();
    assert_eq!(left, "{ damaged");
    let apps = list(&mac.places, &mac.exe);
    assert_eq!(apps[0].protection, Protection::On);
    assert_eq!(apps[0].error, None);
    assert_eq!(apps[1].protection, Protection::Broken);
    let error = apps[1].error.as_deref().unwrap();
    assert!(error.starts_with("Codex's hooks.json is not valid JSON"));
    fs::write(mac.file(AppId::Kimi), "damaged [").unwrap();
    let apps = list(&mac.places, &mac.exe);
    let error = apps[2].error.as_deref().unwrap();
    assert!(error.starts_with("Kimi Code's config.toml is not valid TOML"));
}

#[test]
fn codex_needs_an_approval_for_the_current_command() {
    let mac = Mac::new();
    let app = AppId::Codex;
    mac.install(app);
    assert_eq!(mac.state(app), Protection::NeedsApproval);

    let settings = mac.settings(app);
    let approvals = app.events().iter().map(|event| {
        let hook = &settings["hooks"][event][0]["hooks"][0];
        codex::approval(event, &mac.places.codex, hook)
    });
    let approvals: String = approvals.collect();
    let config = mac.places.codex.join("config.toml");
    fs::write(&config, &approvals).unwrap();
    assert_eq!(mac.state(app), Protection::On);
    assert_eq!(fs::read_to_string(&config).unwrap(), approvals);

    let disabled = approvals.replacen("trusted_hash", "enabled = false\ntrusted_hash", 1);
    fs::write(&config, disabled).unwrap();
    assert_eq!(mac.state(app), Protection::NeedsApproval);
    fs::write(&config, approvals.replace("sha256:", "sha256:0")).unwrap();
    assert_eq!(mac.state(app), Protection::NeedsApproval);
    fs::write(&config, "damaged [").unwrap();
    assert_eq!(mac.state(app), Protection::NeedsApproval);
}

#[test]
fn an_approval_for_the_file_of_a_project_does_not_count() {
    let mac = Mac::new();
    let app = AppId::Codex;
    let real = mac.places.home.join("dotfiles");
    fs::remove_dir(&mac.places.codex).unwrap();
    fs::create_dir(&real).unwrap();
    std::os::unix::fs::symlink(&real, &mac.places.codex).unwrap();
    mac.install(app);
    let settings = mac.settings(app);
    let approvals = |folder: &Path| -> String {
        let approvals = app.events().iter().map(|event| {
            let hook = &settings["hooks"][event][0]["hooks"][0];
            codex::approval(event, folder, hook)
        });
        approvals.collect()
    };
    let config = mac.places.codex.join("config.toml");
    let project = mac.places.home.join("shop/.codex");
    fs::write(&config, approvals(&project)).unwrap();
    assert_eq!(mac.state(app), Protection::NeedsApproval);
    for folder in [&mac.places.codex, &fs::canonicalize(&real).unwrap()] {
        fs::write(&config, approvals(folder)).unwrap();
        assert_eq!(mac.state(app), Protection::On);
    }
}

#[test]
fn changes_several_apps_and_keeps_going_after_an_error() {
    let mac = Mac::new();
    fs::write(mac.file(AppId::Codex), "{ \"secret\" }").unwrap();
    fs::write(mac.file(AppId::Gemini), "{} // mine").unwrap();
    let ids = [AppId::Codex, AppId::Gemini, AppId::Kimi];
    let apps = set_protection(&ids, true, &mac.places, &mac.exe);
    let errors = apps.iter().map(|app| app.error_kind);
    let expected = [
        None,
        Some(ErrorKind::Damaged),
        None,
        Some(ErrorKind::Comments),
        None,
        None,
    ];
    assert_eq!(errors.collect::<Vec<_>>(), expected);
    assert!(!apps[1].error.as_deref().unwrap().contains("secret"));
    assert!(apps[3].error.as_deref().unwrap().contains("has comments"));
    assert_eq!(apps[2].protection, Protection::On);
    assert_eq!(apps[3].protection, Protection::Off);
}

#[test]
fn says_which_copilot_is_here_and_who_turned_hooks_off() {
    let mac = Mac::new();
    let app = AppId::Copilot;
    mac.install(app);
    let shown = || serde_json::to_value(&list(&mac.places, &mac.exe)[5]).unwrap();
    let before = shown();
    assert_eq!(before["protection"], "on");
    assert_eq!(before["products"], json!([]));
    assert_eq!(before["settingsFile"], "~/.copilot/hooks/ares-ai.json");

    let vs_code = mac.places.applications[0].join(VS_CODE[0]);
    fs::create_dir_all(vs_code).unwrap();
    assert_eq!(shown()["products"], json!(["vscode"]));
    let program = mac.places.programs[0].join("copilot");
    fs::create_dir(&mac.places.programs[0]).unwrap();
    fs::write(&program, "#!/bin/sh\necho GitHub Copilot CLI 1.0.129.\n").unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(shown()["products"], json!(["cli", "vscode"]));
    assert_eq!(shown()["version"], "1.0.129");

    let settings = mac.places.copilot.join("settings.json");
    fs::write(&settings, r#"{ "disableAllHooks": true }"#).unwrap();
    assert_eq!(shown()["hooksDisabled"], true);
    assert_eq!(shown()["hooksManaged"], false);
    fs::remove_file(settings).unwrap();
    let managed = &mac.places.managed_copilot;
    fs::create_dir(managed).unwrap();
    let only_managed = r#"{ "allowManagedHooksOnly": true }"#;
    fs::write(managed.join("managed-settings.json"), only_managed).unwrap();
    assert_eq!(shown()["hooksDisabled"], true);
    assert_eq!(shown()["hooksManaged"], true);
    let standing = || list(&mac.places, &mac.exe)[5].standing();
    assert_eq!(standing(), Some(Standing::NotAllowed));
    uninstall(app, &mac.places).unwrap();
    assert_eq!(standing(), Some(Standing::NotAllowed));
}

#[test]
fn an_old_version_is_never_on() {
    let mac = Mac::new();
    let app = AppId::Kimi;
    mac.install(app);
    let program = mac.places.programs[0].join("kimi");
    fs::create_dir(&mac.places.programs[0]).unwrap();
    fs::write(&program, "#!/bin/sh\necho 0.28.1\n").unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(mac.state(app), Protection::TooOld);
    let error = install(app, &mac.places, &mac.exe).unwrap_err().about(app);
    assert!(error.starts_with("Kimi Code 0.28.1 in ~/bin/kimi is too old"));
    uninstall(app, &mac.places).unwrap();
    assert_eq!(mac.state(app), Protection::Off);
    assert_eq!(fs::read_to_string(mac.file(app)).unwrap(), "");
}

#[test]
fn knows_what_each_app_means_for_protection() {
    let mac = Mac::new();
    for app in [AppId::Claude, AppId::Codex, AppId::Kimi] {
        mac.install(app);
    }
    fs::write(mac.file(AppId::Gemini), "{ damaged").unwrap();
    let standings = || -> Vec<Option<Standing>> {
        let apps = list(&mac.places, &mac.exe);
        apps.iter().map(App::standing).collect()
    };
    let expected = [
        Some(Standing::Working),
        Some(Standing::NeedsApproval),
        Some(Standing::Working),
        Some(Standing::Damaged),
        Some(Standing::Off),
        Some(Standing::Off),
    ];
    assert_eq!(standings(), expected);

    let mut settings = mac.settings(AppId::Claude);
    settings["disableAllHooks"] = json!(true);
    fs::write(mac.file(AppId::Claude), settings.to_string()).unwrap();
    fs::remove_dir(&mac.places.opencode).unwrap();
    assert_eq!(standings()[0], Some(Standing::HooksOff));
    assert_eq!(standings()[4], None);
    fs::remove_file(&mac.exe).unwrap();
    assert_eq!(standings()[2], Some(Standing::Repair));
}

#[test]
fn serialises_for_the_frontend() {
    let mac = Mac::new();
    mac.install(AppId::Codex);
    let apps = serde_json::to_value(list(&mac.places, &mac.exe)).unwrap();
    let expected = json!({
        "id": "codex",
        "name": "Codex",
        "found": true,
        "protection": "needs-approval",
        "hooksDisabled": false,
        "hooksManaged": false,
        "products": [],
        "error": null,
        "errorKind": null,
        "can": {
            "checkPrompts": "yes",
            "followRules": "partly",
            "ask": "no",
            "hideOutput": "partly",
            "hideFailedOutput": "partly",
            "subagents": "yes",
            "checkSkills": "no",
            "checkMessages": "no"
        },
        "limits": ["no-web-search", "agent-messages-unreadable"],
        "approval": true,
        "settingsFile": "~/.codex/hooks.json",
        "lastUsed": null,
        "version": null,
        "oldestVersion": "0.177.3"
    });
    assert_eq!(apps[1], expected);
}
