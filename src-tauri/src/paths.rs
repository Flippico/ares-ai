use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};
use std::{fs, io};

const MAX_LINKS: usize = 40;
/// In the home folder, apart from the last two.
const PROGRAM_FOLDERS: [&str; 6] = [
    ".local/bin",
    ".kimi-code/bin",
    ".opencode/bin",
    ".bun/bin",
    "/opt/homebrew/bin",
    "/usr/local/bin",
];

/// The program that the hooks of the AI tools run.
pub fn program() -> io::Result<PathBuf> {
    let exe = std::env::current_exe()?;
    Ok(match cfg!(debug_assertions) {
        true => outside_bundle(&exe)
            .filter(|bare| bare.is_file())
            .unwrap_or(exe),
        false => exe,
    })
}

/// During development, the hooks run the program that every build replaces. The app itself has to
/// run from its bundle, because macOS stops a bare program that is only in the menu bar.
fn outside_bundle(exe: &Path) -> Option<PathBuf> {
    let bundles = exe.ancestors().nth(4)?;
    let target = bundles.ancestors().nth(2)?;
    let is_build = bundles == target.join("bundle/macos");
    is_build.then_some(target.join(exe.file_name()?))
}

pub fn data_dir() -> Option<PathBuf> {
    let home = std::env::home_dir()?;
    Some(home.join("Library/Application Support/ai.flippico.ares"))
}

pub fn claude_dir() -> Option<PathBuf> {
    dir_from("CLAUDE_CONFIG_DIR", ".claude")
}

pub fn codex_dir() -> Option<PathBuf> {
    dir_from("CODEX_HOME", ".codex")
}

pub fn kimi_dir() -> Option<PathBuf> {
    dir_from("KIMI_CODE_HOME", ".kimi-code")
}

/// Unlike the other variables, this one stands for the home folder.
pub fn gemini_dir() -> Option<PathBuf> {
    Some(dir_from("GEMINI_CLI_HOME", "")?.join(".gemini"))
}

pub fn opencode_dir() -> Option<PathBuf> {
    match std::env::var_os("OPENCODE_CONFIG_DIR") {
        Some(dir) if !dir.is_empty() => Some(PathBuf::from(dir)),
        _ => Some(dir_from("XDG_CONFIG_HOME", ".config")?.join("opencode")),
    }
}

pub fn copilot_dir() -> Option<PathBuf> {
    dir_from("COPILOT_HOME", ".copilot")
}

/// An app that starts from Finder has a short search path, so the usual places are added.
pub fn program_folders() -> Option<Vec<PathBuf>> {
    let home = std::env::home_dir()?;
    let path = std::env::var_os("PATH").unwrap_or_default();
    let mut folders: Vec<PathBuf> = std::env::split_paths(&path).collect();
    folders.extend(PROGRAM_FOLDERS.map(|folder| home.join(folder)));
    let versions = fs::read_dir(home.join(".nvm/versions/node"));
    let versions = versions.into_iter().flatten().flatten();
    folders.extend(versions.map(|version| version.path().join("bin")));
    folders.sort();
    folders.dedup();
    Some(folders)
}

fn dir_from(variable: &str, folder: &str) -> Option<PathBuf> {
    match std::env::var_os(variable) {
        Some(dir) if !dir.is_empty() => Some(PathBuf::from(dir)),
        _ => Some(std::env::home_dir()?.join(folder)),
    }
}

/// The path as it is written, and the place that its links lead to.
pub fn spellings(path: &Path) -> Vec<String> {
    let written = without_dots(path);
    let resolved = resolve(path);
    let mut spellings = vec![written.to_string_lossy().into_owned()];
    if resolved != written {
        spellings.push(resolved.to_string_lossy().into_owned());
    }
    spellings
}

fn without_dots(path: &Path) -> PathBuf {
    let mut plain = PathBuf::from("/");
    for component in path.components() {
        match component {
            Component::Normal(name) => plain.push(name),
            Component::ParentDir => {
                plain.pop();
            }
            _ => {}
        }
    }
    plain
}

/// Follows links like the system does, also when the last parts do not exist yet.
fn resolve(path: &Path) -> PathBuf {
    let mut real = PathBuf::from("/");
    let mut left = reversed(path);
    let mut links = 0;
    while let Some(name) = left.pop() {
        if name == ".." {
            real.pop();
            continue;
        }
        let next = real.join(&name);
        match fs::read_link(&next) {
            Ok(target) if links < MAX_LINKS => {
                links += 1;
                if target.is_absolute() {
                    real = PathBuf::from("/");
                }
                left.extend(reversed(&target));
            }
            _ => real = next,
        }
    }
    real
}

fn reversed(path: &Path) -> Vec<OsString> {
    let components = path.components().rev();
    let names = components.filter(|c| matches!(c, Component::Normal(_) | Component::ParentDir));
    names.map(|c| c.as_os_str().to_owned()).collect()
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use tempfile::tempdir;

    use super::*;

    #[test]
    fn a_built_app_uses_the_program_next_to_it() {
        let built = Path::new("/a/target/debug/bundle/macos/Ares AI.app/Contents/MacOS/ares-ai");
        let bare = PathBuf::from("/a/target/debug/ares-ai");
        assert_eq!(outside_bundle(built), Some(bare.clone()));
        assert_eq!(outside_bundle(&bare), None);
        let installed = Path::new("/Applications/Ares AI.app/Contents/MacOS/ares-ai");
        assert_eq!(outside_bundle(installed), None);
    }

    #[test]
    fn follows_links_and_dots_to_missing_files() {
        let dir = tempdir().unwrap();
        let root = fs::canonicalize(dir.path()).unwrap();
        fs::create_dir_all(root.join("keys/deep")).unwrap();
        fs::create_dir(root.join("work")).unwrap();
        symlink("../keys/deep", root.join("work/link")).unwrap();
        symlink(root.join("keys/new"), root.join("work/dangling")).unwrap();
        for (path, expected) in [
            ("work/link/id", "keys/deep/id"),
            ("work/link/../id", "keys/id"),
            ("work/dangling", "keys/new"),
            ("work/missing/./a/../b", "work/missing/b"),
        ] {
            assert_eq!(resolve(&root.join(path)), root.join(expected), "{path}");
        }
        let both = spellings(&root.join("work/link/../id"));
        assert_eq!(both.len(), 2);
        assert!(both[0].ends_with("/work/id"));
        assert!(both[1].ends_with("/keys/id"));
    }

    #[test]
    fn survives_a_loop_of_links() {
        let dir = tempdir().unwrap();
        symlink("b", dir.path().join("a")).unwrap();
        symlink("a", dir.path().join("b")).unwrap();
        assert!(resolve(&dir.path().join("a/x")).ends_with("x"));
    }
}
