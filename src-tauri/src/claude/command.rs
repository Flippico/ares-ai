use std::path::Path;

const EXE_NAME: &str = "ares-ai";
const GUARD: &str = "test ! -x ";
const OR: &str = " || ";
const HOOK_ARG: &str = " hook";

/// Does nothing when the app is gone, so a deleted app never disturbs Claude Code.
pub fn build(exe: &str) -> String {
    let exe = quote(exe);
    format!("{GUARD}{exe}{OR}{exe}{HOOK_ARG}")
}

/// Returns the executable of a command written by [`build`], and `None` for any other command.
pub fn executable(command: &str) -> Option<String> {
    let rest = command.strip_prefix(GUARD)?.strip_suffix(HOOK_ARG)?;
    let quoted = rest.get(..rest.len().checked_sub(OR.len())? / 2)?;
    let inner = quoted.strip_prefix('\'')?.strip_suffix('\'')?;
    let exe = inner.replace(r"'\''", "'");
    let is_ours = Path::new(&exe).file_name()? == EXE_NAME;
    (is_ours && build(&exe) == command).then_some(exe)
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
        assert_eq!(build(exe), expected);
    }

    #[test]
    fn recognises_its_own_commands() {
        for exe in [
            "/Applications/Ares AI.app/Contents/MacOS/ares-ai",
            "/Users/o'neil/a || b/$(x)/ares-ai",
        ] {
            assert_eq!(executable(&build(exe)).as_deref(), Some(exe));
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
            assert_eq!(executable(command), None, "{command}");
        }
    }
}
