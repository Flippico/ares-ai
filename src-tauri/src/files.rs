use std::fs::{self, DirBuilder, File, Permissions};
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use serde::de::DeserializeOwned;
use tempfile::NamedTempFile;

const LOCK_ATTEMPTS: u32 = 400;
const LOCK_PAUSE: Duration = Duration::from_millis(5);

pub fn ensure_private_dir(dir: &Path) -> io::Result<()> {
    DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    fs::set_permissions(dir, Permissions::from_mode(0o700))
}

/// What is in a folder. Nothing when it can't be read.
pub fn entries(folder: &Path) -> impl Iterator<Item = PathBuf> + use<> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    entries.map(|entry| entry.path())
}

/// Writes a complete temporary file next to `target`, ready to be renamed over it.
pub fn staged(target: &Path, bytes: &[u8], mode: u32) -> io::Result<NamedTempFile> {
    let dir = target.parent().ok_or(io::ErrorKind::InvalidInput)?;
    let mut file = NamedTempFile::new_in(dir)?;
    file.write_all(bytes)?;
    let permissions = Permissions::from_mode(mode);
    file.as_file().set_permissions(permissions)?;
    file.as_file().sync_all()?;
    Ok(file)
}

pub fn replace(target: &Path, bytes: &[u8]) -> io::Result<()> {
    staged(target, bytes, 0o600)?.persist(target)?;
    Ok(())
}

/// Does not wait for the disk. Only for data that may be lost in a power cut.
pub fn replace_fast(target: &Path, bytes: &[u8]) -> io::Result<()> {
    let dir = target.parent().ok_or(io::ErrorKind::InvalidInput)?;
    let mut file = NamedTempFile::new_in(dir)?;
    file.write_all(bytes)?;
    file.persist(target)?;
    Ok(())
}

/// Waits for two seconds at most, so that a hook never hangs.
pub fn lock(file: &File) -> io::Result<()> {
    for _ in 0..LOCK_ATTEMPTS {
        if file.try_lock().is_ok() {
            return Ok(());
        }
        thread::sleep(LOCK_PAUSE);
    }
    Err(io::ErrorKind::TimedOut.into())
}

/// A missing file has the default content. A damaged one is an error that names the file.
pub fn read_json<T: DeserializeOwned + Default>(path: &Path) -> io::Result<T> {
    let Some(bytes) = read_if_exists(path)? else {
        return Ok(T::default());
    };
    serde_json::from_slice(&bytes).map_err(|_| {
        let file = path.display();
        let message = format!("{file} is damaged. Reset it, or repair the file.");
        io::Error::new(io::ErrorKind::InvalidData, message)
    })
}

pub fn is_damaged(error: &io::Error) -> bool {
    error.kind() == io::ErrorKind::InvalidData
}

/// For content that is about to be replaced: a damaged file is first copied to `….damaged`.
pub fn read_json_to_change<T>(path: &Path, after_damage: T) -> io::Result<T>
where
    T: DeserializeOwned + Default,
{
    match read_json(path) {
        Err(error) if is_damaged(&error) => {
            let bytes = read_if_exists(path)?.unwrap_or_default();
            let mut copy = path.as_os_str().to_owned();
            copy.push(".damaged");
            replace(Path::new(&copy), &bytes)?;
            Ok(after_damage)
        }
        result => result,
    }
}

pub fn read_if_exists(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}
