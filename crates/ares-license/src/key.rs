use std::fmt::Write;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ed25519_dalek::{Signature, VerifyingKey};
use sha2::{Digest, Sha256};

/// The key of the service. Everything it signs can be checked without a network.
#[derive(Debug, Clone)]
pub struct PublicKey {
    key: VerifyingKey,
    id: String,
}

impl PublicKey {
    pub fn from_base64(text: &str) -> Option<Self> {
        let bytes: [u8; 32] = STANDARD.decode(text).ok()?.try_into().ok()?;
        let key = VerifyingKey::from_bytes(&bytes).ok()?;
        let mut id = String::with_capacity(16);
        for byte in &Sha256::digest(bytes)[..8] {
            let _ = write!(id, "{byte:02x}");
        }
        (!key.is_weak()).then_some(Self { key, id })
    }

    /// The first 8 bytes of its SHA-256, as `keyId` in a signed document.
    pub fn id(&self) -> &str {
        &self.id
    }

    pub(crate) fn has_signed(&self, message: &[u8], signature: &str) -> bool {
        let Ok(bytes) = STANDARD.decode(signature) else {
            return false;
        };
        let Ok(signature) = Signature::from_slice(&bytes) else {
            return false;
        };
        self.key.verify_strict(message, &signature).is_ok()
    }
}
