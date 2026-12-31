use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use rustix::fs::{CWD, RenameFlags, renameat_with};
use tempfile::Builder;

use crate::{Problem, Release};

const INFO: &str = "Contents/Info.plist";

/// The app that a program belongs to, such as `/Applications/Ares AI.app`.
pub fn bundle_of(program: &Path) -> Option<PathBuf> {
    let bundle = program.ancestors().nth(3)?;
    let is_app = bundle
        .extension()
        .is_some_and(|extension| extension == "app");
    (is_app && bundle.join(INFO).is_file()).then(|| bundle.to_owned())
}

/// Replaces the app in one step, so it is there at every moment: the AI tools start it for each
/// prompt. `hand_over` then gets the program of the new version. When it fails, the old version is
/// put back.
pub fn install(
    release: &Release,
    archive: &[u8],
    bundle: &Path,
    hand_over: impl FnOnce(&Path) -> bool,
) -> Result<(), Problem> {
    if !release.is(archive) {
        return Err(Problem::NotValid);
    }
    let folder = bundle.parent().ok_or(Problem::NotWritable)?;
    // On the same disk as the app, because only there two folders can change places.
    let temporary = Builder::new().prefix(".ares-ai-update-").tempdir_in(folder);
    let temporary = temporary.map_err(|_| Problem::NotWritable)?;
    let new = unpack(archive, temporary.path()).ok_or(Problem::Install)?;
    if !is_expected(&new, bundle, release) {
        return Err(Problem::NotValid);
    }
    let program = executable(&new).ok_or(Problem::NotValid)?;
    swap(&new, bundle)?;
    if !hand_over(&bundle.join(program)) {
        swap(&new, bundle)?;
        return Err(Problem::KeyNotMoved);
    }
    Ok(())
}

fn swap(one: &Path, other: &Path) -> Result<(), Problem> {
    renameat_with(CWD, one, CWD, other, RenameFlags::EXCHANGE).map_err(|_| Problem::NotWritable)
}

/// The one app in the archive.
fn unpack(archive: &[u8], folder: &Path) -> Option<PathBuf> {
    let (file, content) = (folder.join("app.tar.gz"), folder.join("new"));
    fs::write(&file, archive).ok()?;
    fs::create_dir(&content).ok()?;
    let mut tar = Command::new("/usr/bin/tar");
    tar.arg("-xzf").arg(&file).arg("-C").arg(&content);
    if !succeeds(&mut tar) {
        return None;
    }
    let mut entries = fs::read_dir(&content).ok()?;
    let (first, second) = (entries.next()?.ok()?, entries.next());
    second.is_none().then(|| first.path())
}

/// The signature already covers all of this. It finds mistakes of the release build.
fn is_expected(new: &Path, old: &Path, release: &Release) -> bool {
    let id = |bundle: &Path| info(bundle, "CFBundleIdentifier");
    let version = info(new, "CFBundleShortVersionString");
    let mut codesign = Command::new("/usr/bin/codesign");
    codesign.args(["--verify", "--deep", "--strict"]).arg(new);
    version == Some(release.version().to_string())
        && id(new).is_some_and(|new| id(old) == Some(new))
        && succeeds(&mut codesign)
}

/// Inside the app.
fn executable(bundle: &Path) -> Option<PathBuf> {
    let program = Path::new("Contents/MacOS").join(info(bundle, "CFBundleExecutable")?);
    bundle.join(&program).is_file().then_some(program)
}

fn info(bundle: &Path, name: &str) -> Option<String> {
    let mut plutil = Command::new("/usr/bin/plutil");
    plutil.args(["-extract", name, "raw", "-o", "-"]);
    let output = plutil.arg(bundle.join(INFO)).output().ok()?;
    let text = String::from_utf8(output.stdout).ok()?;
    output.status.success().then(|| text.trim().to_owned())
}

fn succeeds(command: &mut Command) -> bool {
    let quiet = command.stdin(Stdio::null()).stdout(Stdio::null());
    quiet
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}
