use std::path::Path;

use super::AppId;

const EXE_NAME: &str = "ares-ai";
const GUARD: &str = "test ! -x ";
const OR: &str = " || ";
const HOOK_ARG: &str = " hook";
/// For an app that takes a failed command as a no.
const NEVER_FAILS: &str = " 2>/dev/null || true";

/// Does nothing when the app is gone, so a deleted Ares AI never disturbs the other app.
/// Codex ties an approval to this text, so it must stay the same.
pub fn build(exe: &str, app: AppId) -> String {
    let exe = quote(exe);
    format!("{GUARD}{exe}{OR}{exe}{}", argument(app))
}

/// Settings from when Ares AI only supported Claude Code have no name in the command.
fn argument(app: AppId) -> String {
    match app {
        AppId::Claude => HOOK_ARG.to_owned(),
        AppId::Copilot => format!("{HOOK_ARG} {}{NEVER_FAILS}", app.id()),
        _ => format!("{HOOK_ARG} {}", app.id()),
    }
}

/// Returns the executable of a command written by [`build`], and `None` for any other command.
pub fn executable(command: &str, app: AppId) -> Option<String> {
    let argument = argument(app);
    let rest = command.strip_prefix(GUARD)?.strip_suffix(&argument)?;
    let quoted = rest.get(..rest.len().checked_sub(OR.len())? / 2)?;
    let inner = quoted.strip_prefix('\'')?.strip_suffix('\'')?;
    let exe = inner.replace(r"'\''", "'");
    let is_ours = Path::new(&exe).file_name()? == EXE_NAME;
    (is_ours && build(&exe, app) == command).then_some(exe)
}

fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_a_guarded_command() {
        let expected = "test ! -x '/Applications/Ares AI.app/Contents/MacOS/ares-ai' \
                        || '/Applications/Ares AI.app/Contents/MacOS/ares-ai' hook";
        let exe = "/Applications/Ares AI.app/Contents/MacOS/ares-ai";
        assert_eq!(build(exe, AppId::Claude), expected);
        assert_eq!(build(exe, AppId::Codex), format!("{expected} codex"));
        let copilot = format!("{expected} copilot 2>/dev/null || true");
        assert_eq!(build(exe, AppId::Copilot), copilot);
    }

    #[test]
    fn recognises_its_own_commands() {
        for exe in [
            "/Applications/Ares AI.app/Contents/MacOS/ares-ai",
            "/Users/o'neil/a || b/$(x)/ares-ai",
        ] {
            for app in AppId::ALL {
                let command = build(exe, app);
                assert_eq!(executable(&command, app).as_deref(), Some(exe));
                let others = AppId::ALL.into_iter().filter(|other| *other != app);
                for other in others {
                    assert_eq!(executable(&command, other), None);
                }
            }
        }
    }

    #[test]
    fn ignores_other_commands() {
        for command in [
            "",
            "ares-ai hook",
            "test ! -x  hook",
            "test ! -x '/usr/bin/other' || '/usr/bin/other' hook",
            "test ! -x '/a/ares-ai' || '/b/ares-ai' hook",
            "test ! -x '/a/ares-ai' || '/a/ares-ai' hook --verbose",
        ] {
            assert_eq!(executable(command, AppId::Claude), None, "{command}");
        }
    }
}
