use std::fmt::Write;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::folder::File;

const FORMAT: &str = "ares-skill-v1";

/// A SHA-256, written as 64 lower-case digits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Hash([u8; 32]);

impl Hash {
    pub fn of(content: &[u8]) -> Self {
        let mut hasher = Sha256::new();
        hasher.update(content);
        Self::finish(hasher)
    }

    pub(crate) fn finish(hasher: Sha256) -> Self {
        let mut hash = [0; 32];
        hash.copy_from_slice(&hasher.finalize()[..]);
        Self(hash)
    }
}

impl From<Hash> for String {
    fn from(hash: Hash) -> Self {
        let mut text = Self::with_capacity(64);
        for byte in hash.0 {
            let _ = write!(text, "{byte:02x}");
        }
        text
    }
}

impl TryFrom<String> for Hash {
    type Error = &'static str;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        let digits = text.as_bytes();
        let mut hash = [0; 32];
        if digits.len() != 64 || !digits.iter().all(u8::is_ascii_hexdigit) {
            return Err("not a SHA-256");
        }
        for (byte, at) in hash.iter_mut().zip((0..64).step_by(2)) {
            *byte = u8::from_str_radix(&text[at..at + 2], 16).map_err(|_| "not a SHA-256")?;
        }
        Ok(Self(hash))
    }
}

/// The checksum `ares-skill-v1`. The service computes the same one, so its bytes are fixed.
pub fn checksum(files: &[File]) -> String {
    let mut files: Vec<&File> = files.iter().collect();
    files.sort_by_key(|file| file.path.as_bytes());
    let mut bytes = Vec::new();
    push_text(&mut bytes, FORMAT);
    push_number(&mut bytes, files.len() as u64);
    for file in files {
        push_text(&mut bytes, &file.path);
        push_number(&mut bytes, file.size);
        bytes.push(file.kind.code());
        bytes.extend(file.hash.0);
    }
    Hash::of(&bytes).into()
}

fn push_number(bytes: &mut Vec<u8>, number: u64) {
    bytes.extend(number.to_be_bytes());
}

fn push_text(bytes: &mut Vec<u8>, text: &str) {
    push_number(bytes, text.len() as u64);
    bytes.extend(text.as_bytes());
}
