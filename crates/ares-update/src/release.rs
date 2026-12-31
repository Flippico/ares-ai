use std::fmt;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ed25519_dalek::{Signature, VerifyingKey};
use sha2::{Digest, Sha256};

use crate::Problem;

const DOMAIN: &str = "ares-ai/release/v1";
/// The only one that there are builds for.
const PLATFORM: &str = "macos-arm64";
const MAX_BYTES: u64 = 32 * 1024 * 1024;

/// The key in this build that releases are checked with.
pub fn release_key() -> Option<VerifyingKey> {
    let bytes = STANDARD
        .decode(option_env!("ARES_BUILT_IN_UPDATE_KEY")?)
        .ok()?;
    VerifyingKey::from_bytes(bytes.as_slice().try_into().ok()?).ok()
}

/// Three numbers, compared as numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(u32, u32, u32);

impl Version {
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.split('.').map(|part| part.parse().ok());
        let version = Self(parts.next()??, parts.next()??, parts.next()??);
        (version.to_string() == text).then_some(version)
    }
}

impl fmt::Display for Version {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}.{}.{}", self.0, self.1, self.2)
    }
}

/// What the service says about a release. Nothing in it is checked yet.
#[derive(Debug, Clone, Copy)]
pub struct Signed<'a> {
    pub version: &'a str,
    /// In lowercase hex.
    pub sha256: &'a str,
    pub size: u64,
    /// In base64.
    pub signature: &'a str,
}

/// A newer version with a valid signature.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    version: Version,
    sha256: String,
    size: u64,
}

impl Release {
    pub fn check(signed: Signed, key: &VerifyingKey, current: &str) -> Result<Self, Problem> {
        let release = Self::read(signed, key).ok_or(Problem::NotValid)?;
        let current = Version::parse(current).ok_or(Problem::NotValid)?;
        match release.version > current {
            true => Ok(release),
            false => Err(Problem::NotValid),
        }
    }

    fn read(signed: Signed, key: &VerifyingKey) -> Option<Self> {
        let version = Version::parse(signed.version)?;
        let (sha256, size) = (signed.sha256, signed.size);
        let message = format!("{DOMAIN}\n{PLATFORM}\n{version}\n{sha256}\n{size}");
        let signature = STANDARD.decode(signed.signature).ok()?;
        let signature = Signature::from_slice(&signature).ok()?;
        key.verify_strict(message.as_bytes(), &signature).ok()?;
        (size <= MAX_BYTES).then(|| Self {
            version,
            sha256: sha256.to_owned(),
            size,
        })
    }

    pub fn version(&self) -> Version {
        self.version
    }

    pub fn size(&self) -> u64 {
        self.size
    }

    pub(crate) fn is(&self, archive: &[u8]) -> bool {
        let hex = |bytes: &[u8]| -> String { bytes.iter().map(|b| format!("{b:02x}")).collect() };
        archive.len() as u64 == self.size && hex(&Sha256::digest(archive)) == self.sha256
    }
}
