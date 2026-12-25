use std::io;
use std::path::Path;

use crate::files;
use crate::store::{LICENSE, SEEN};
use crate::warning::WARNED;

const FILE: &str = "device-id";

/// The id that the service gave to this Mac. `None` before the first sign-in.
pub fn device_id(dir: &Path) -> io::Result<Option<String>> {
    let Some(bytes) = files::read_file(&dir.join(FILE))? else {
        return Ok(None);
    };
    match String::from_utf8(bytes) {
        Ok(id) if is_id(&id) => Ok(Some(id)),
        _ => Err(io::ErrorKind::InvalidData.into()),
    }
}

pub fn save_device_id(dir: &Path, id: &str) -> io::Result<()> {
    if !is_id(id) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    files::ensure_private_dir(dir)?;
    files::replace(&dir.join(FILE), id.as_bytes(), true)
}

/// Deletes the id and the license, because this Mac was signed out or removed.
pub fn forget(dir: &Path) -> io::Result<()> {
    for file in [FILE, LICENSE, SEEN, WARNED] {
        files::remove_file(&dir.join(file))?;
    }
    Ok(())
}

/// A UUID in lower case, as the service writes it.
fn is_id(text: &str) -> bool {
    let is_right = |(at, byte): (usize, u8)| match at {
        8 | 13 | 18 | 23 => byte == b'-',
        _ => byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte),
    };
    text.len() == 36 && text.bytes().enumerate().all(is_right)
}
