use std::collections::HashMap;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use serde_json::Value;

use super::AppId;

const PACKAGES: [&str; 6] = [
    "@github/copilot",
    "@openai/codex",
    "@moonshot-ai/kimi-code",
    "@google/gemini-cli",
    "@opencode/cli",
    "opencode-ai",
];
const MAX_WAIT: Duration = Duration::from_secs(5);
const PAUSE: Duration = Duration::from_millis(20);
/// Another company has a program with the same name, which does not say this.
const COPILOT: &str = "GitHub Copilot";

type Known = HashMap<(PathBuf, Option<SystemTime>), Option<Version>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version([u32; 3]);

#[derive(Debug)]
pub struct Program {
    pub version: Version,
    pub place: PathBuf,
}

impl Version {
    /// Finds the first version in a text such as `codex-cli 0.177.3`.
    fn parse(text: &str) -> Option<Self> {
        let is_other = |c: char| !c.is_ascii_digit() && c != '.';
        text.split(is_other).find_map(|word| {
            let word = word.trim_matches('.');
            let mut numbers = word.split('.').map(|number| number.parse().ok());
            let version = [numbers.next()??, numbers.next()??, numbers.next()??];
            numbers.next().is_none().then_some(Self(version))
        })
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [major, minor, patch] = self.0;
        write!(f, "{major}.{minor}.{patch}")
    }
}

/// The oldest version that Ares AI supports: the source code of an older one was not checked, and
/// it could refuse its own settings because of our hooks. Kimi Code says with every call which
/// agent it is from since 2.11.0. That shows that it can replace an output. Copilot CLI 1.0.78 is
/// the first one that is known to let a hook change a prompt.
pub fn oldest(app: AppId) -> Option<Version> {
    match app {
        AppId::Claude => None,
        AppId::Codex => Some(Version([0, 177, 3])),
        AppId::Kimi => Some(Version([2, 11, 0])),
        AppId::Gemini => Some(Version([0, 70, 0])),
        AppId::Opencode => Some(Version([2, 2, 7])),
        AppId::Copilot => Some(Version([1, 0, 78])),
    }
}

/// The oldest installation, because any of them can be the one that the user starts.
pub fn installed(app: AppId, folders: &[PathBuf]) -> Option<Program> {
    oldest(app)?;
    let places = folders.iter().map(|folder| folder.join(app.id()));
    let programs = places.filter(|place| place.is_file()).filter_map(|place| {
        let version = version_of(app, &place)?;
        Some(Program { version, place })
    });
    programs.min_by_key(|program| program.version)
}

fn version_of(app: AppId, place: &Path) -> Option<Version> {
    let real = fs::canonicalize(place).ok()?;
    if app == AppId::Copilot {
        // It can update itself without a change to its package, so only the program knows.
        let package = from_package(&real).filter(|version| Some(*version) >= oldest(app));
        return package.or_else(|| ask(&real, COPILOT));
    }
    from_package(&real)
        .or_else(|| from_homebrew(&real))
        .or_else(|| ask(&real, ""))
}

fn from_package(program: &Path) -> Option<Version> {
    program.ancestors().skip(1).take(4).find_map(|folder| {
        let package = fs::read(folder.join("package.json")).ok()?;
        let package: Value = serde_json::from_slice(&package).ok()?;
        let is_known = PACKAGES.contains(&package["name"].as_str()?);
        let version = package["version"].as_str().filter(|_| is_known)?;
        Version::parse(version)
    })
}

/// Homebrew has the version in the path, as in `Cellar/codex/0.177.3/bin/codex`.
fn from_homebrew(program: &Path) -> Option<Version> {
    let mut parts = program.iter().filter_map(|part| part.to_str());
    parts.find(|part| matches!(*part, "Cellar" | "Caskroom"))?;
    Version::parse(parts.nth(1)?)
}

/// Asks the program itself, once for each file. Its answer has to contain `name`.
fn ask(program: &Path, name: &str) -> Option<Version> {
    static KNOWN: Mutex<Option<Known>> = Mutex::new(None);
    let changed = fs::metadata(program).and_then(|metadata| metadata.modified());
    let key = (program.to_owned(), changed.ok());
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    let known = known.get_or_insert_default();
    *known.entry(key).or_insert_with(|| run(program, name))
}

fn run(program: &Path, name: &str) -> Option<Version> {
    let mut command = Command::new(program);
    command.arg("--version").stdin(Stdio::null());
    command.stdout(Stdio::piped()).stderr(Stdio::null());
    let mut child = command.spawn().ok()?;
    let start = Instant::now();
    while child.try_wait().ok()?.is_none() {
        if start.elapsed() > MAX_WAIT {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        thread::sleep(PAUSE);
    }
    let output = child.wait_with_output().ok()?;
    let answer = String::from_utf8_lossy(&output.stdout);
    Version::parse(&answer).filter(|_| answer.contains(name))
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::{PermissionsExt, symlink};

    use tempfile::tempdir;

    use super::*;

    fn write(place: &Path, content: &str) {
        fs::create_dir_all(place.parent().unwrap()).unwrap();
        fs::write(place, content).unwrap();
        fs::set_permissions(place, fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[test]
    fn reads_a_version() {
        for (text, expected) in [
            ("0.28.1\n", Some([0, 28, 1])),
            ("codex-cli 0.177.3", Some([0, 177, 3])),
            ("v2.11.0-beta.1", Some([2, 11, 0])),
            ("GitHub Copilot CLI 1.0.129.\nRun x", Some([1, 0, 129])),
            ("1.2", None),
            ("1.2.3.4", None),
            ("", None),
        ] {
            assert_eq!(Version::parse(text), expected.map(Version), "{text}");
        }
        assert!(Version([0, 9, 0]) < Version([0, 28, 1]));
        assert_eq!(Version([0, 28, 1]).to_string(), "0.28.1");
    }

    #[test]
    fn version_1_of_opencode_is_too_old() {
        let dir = tempdir().unwrap();
        let package = r#"{ "name": "opencode-ai", "version": "1.19.6" }"#;
        write(&dir.path().join("package.json"), package);
        write(&dir.path().join("bin/opencode"), "exit 1");
        let found = installed(AppId::Opencode, &[dir.path().join("bin")]);
        assert!(found.unwrap().version < oldest(AppId::Opencode).unwrap());
    }

    #[test]
    fn knows_the_copilot_of_github() {
        let dir = tempdir().unwrap();
        let folder = |name: &str| dir.path().join(name);
        let find = |name: &str| {
            let found = installed(AppId::Copilot, &[folder(name)]);
            found.map(|program| program.version)
        };
        let other = "#!/bin/sh\necho copilot version: v1.34.0\n";
        write(&folder("other/copilot"), other);
        assert_eq!(find("other"), None);
        let own = "#!/bin/sh\necho GitHub Copilot CLI 1.0.129.\n";
        write(&folder("own/copilot"), own);
        assert_eq!(find("own"), Some(Version([1, 0, 129])));

        for (name, version, expected) in [
            ("new", "1.0.100", [1, 0, 100]),
            ("updated", "1.0.60", [1, 0, 129]),
        ] {
            let package = format!(r#"{{ "name": "@github/copilot", "version": "{version}" }}"#);
            write(&folder(name).join("package.json"), &package);
            write(&folder(name).join("copilot"), own);
            assert_eq!(find(name), Some(Version(expected)));
        }
    }

    #[test]
    fn finds_the_oldest_installation() {
        let dir = tempdir().unwrap();
        let bin = |name: &str| dir.path().join(name);
        let folders = [bin("a"), bin("b"), bin("c"), bin("missing")];
        assert!(installed(AppId::Codex, &folders).is_none());

        let package = r#"{ "name": "@openai/codex", "version": "0.180.0" }"#;
        write(&bin("lib/codex/package.json"), package);
        write(&bin("lib/codex/bin/codex.js"), "exit 1");
        fs::create_dir(bin("a")).unwrap();
        symlink(bin("lib/codex/bin/codex.js"), bin("a/codex")).unwrap();
        let found = installed(AppId::Codex, &folders).unwrap();
        assert_eq!(found.version, Version([0, 180, 0]));

        write(&bin("Cellar/codex/0.179.0/bin/codex"), "");
        fs::create_dir(bin("b")).unwrap();
        symlink(bin("Cellar/codex/0.179.0/bin/codex"), bin("b/codex")).unwrap();
        let found = installed(AppId::Codex, &folders).unwrap();
        assert_eq!(found.version, Version([0, 179, 0]));

        write(&bin("c/codex"), "#!/bin/sh\necho codex-cli 0.100.0\n");
        let found = installed(AppId::Codex, &folders).unwrap();
        assert_eq!(found.version, Version([0, 100, 0]));
        assert_eq!(found.place, bin("c/codex"));
    }
}
