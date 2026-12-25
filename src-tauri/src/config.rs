use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::files;

const FILE: &str = "config.json";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub blocking: bool,
}

pub fn load(dir: &Path) -> io::Result<Config> {
    match files::read_if_exists(&dir.join(FILE))? {
        Some(bytes) => Ok(serde_json::from_slice(&bytes)?),
        None => Ok(Config::default()),
    }
}

/// The hook falls back to warning on an unreadable config; the app repairs the file.
pub fn load_or_reset(dir: &Path) -> io::Result<Config> {
    if let Ok(config) = load(dir) {
        return Ok(config);
    }
    let config = Config::default();
    save(dir, config)?;
    Ok(config)
}

pub fn save(dir: &Path, config: Config) -> io::Result<()> {
    files::ensure_private_dir(dir)?;
    files::replace(&dir.join(FILE), &serde_json::to_vec(&config)?)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    use tempfile::tempdir;

    use super::*;

    #[test]
    fn missing_file_means_defaults() {
        let dir = tempdir().unwrap();
        assert!(!load(dir.path()).unwrap().blocking);
    }

    #[test]
    fn saves_privately_and_loads_back() {
        let root = tempdir().unwrap();
        let dir = root.path().join("ares");
        save(&dir, Config { blocking: true }).unwrap();
        assert!(load(&dir).unwrap().blocking);
        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&dir), 0o700);
        assert_eq!(mode(&dir.join(FILE)), 0o600);
    }

    #[test]
    fn resets_a_corrupt_file() {
        let dir = tempdir().unwrap();
        fs::write(dir.path().join(FILE), "{oops").unwrap();
        assert!(load(dir.path()).is_err());
        assert!(!load_or_reset(dir.path()).unwrap().blocking);
        assert!(load(dir.path()).is_ok());
    }
}
