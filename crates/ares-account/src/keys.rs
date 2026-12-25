use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ed25519_dalek::{Signer, SigningKey};
use security_framework::passwords;
use zeroize::Zeroizing;

use crate::Failure;

const SERVICE: &str = "ai.flippico.ares";
const ACCOUNT: &str = "device-key";
const NOT_FOUND: i32 = -25300;

/// The private key of this Mac. It never leaves it.
pub struct DeviceKey(SigningKey);

impl DeviceKey {
    pub fn generate() -> Result<Self, Failure> {
        let mut seed = Zeroizing::new([0_u8; 32]);
        getrandom::fill(seed.as_mut_slice()).map_err(|_| std::io::Error::other("no random"))?;
        Ok(Self(SigningKey::from_bytes(&seed)))
    }

    pub fn copy(&self) -> Self {
        Self(self.0.clone())
    }

    /// The public half in base64.
    pub fn public(&self) -> String {
        STANDARD.encode(self.0.verifying_key().as_bytes())
    }

    pub(crate) fn sign(&self, message: &str) -> String {
        STANDARD.encode(self.0.sign(message.as_bytes()).to_bytes())
    }
}

/// Where the key is kept. Tests keep it in memory.
pub trait KeyStore: Send + Sync {
    fn load(&self) -> Result<Option<DeviceKey>, Failure>;
    fn save(&self, key: &DeviceKey) -> Result<(), Failure>;
    fn delete(&self) -> Result<(), Failure>;
}

/// The login keychain. It is not synchronised with iCloud. The stricter keychain, which also
/// refuses to move an entry to another Mac, needs an app that is signed with a developer account.
#[derive(Debug, Clone)]
pub struct Keychain {
    service: String,
}

impl Default for Keychain {
    fn default() -> Self {
        Self::named(SERVICE)
    }
}

impl Keychain {
    pub fn named(service: &str) -> Self {
        Self {
            service: service.to_owned(),
        }
    }
}

impl KeyStore for Keychain {
    fn load(&self) -> Result<Option<DeviceKey>, Failure> {
        let seed = match passwords::get_generic_password(&self.service, ACCOUNT) {
            Ok(seed) => Zeroizing::new(seed),
            Err(error) if error.code() == NOT_FOUND => return Ok(None),
            Err(error) => return Err(Failure::Keychain(error.code())),
        };
        // An entry of another length can't be ours, so a new key replaces it.
        let seed = <&[u8; 32]>::try_from(seed.as_slice()).ok();
        Ok(seed.map(|seed| DeviceKey(SigningKey::from_bytes(seed))))
    }

    fn save(&self, key: &DeviceKey) -> Result<(), Failure> {
        let seed = Zeroizing::new(key.0.to_bytes());
        passwords::set_generic_password(&self.service, ACCOUNT, seed.as_slice())
            .map_err(|error| Failure::Keychain(error.code()))
    }

    fn delete(&self) -> Result<(), Failure> {
        match passwords::delete_generic_password(&self.service, ACCOUNT) {
            Err(error) if error.code() != NOT_FOUND => Err(Failure::Keychain(error.code())),
            _ => Ok(()),
        }
    }
}
