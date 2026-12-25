#![allow(dead_code, unused_imports)]

mod http;
mod service;

use std::path::Path;
use std::sync::{Arc, Mutex};

use ares_account::{Client, DeviceKey, Failure, KeyStore, MacInfo, Session, UserToken};
use ares_license::PublicKey;

pub use service::{MAC, Service, seconds_from_now};

/// The test key of the example in the README of the service.
pub fn service_key() -> PublicKey {
    PublicKey::from_base64("6kpsY+KcUgq+9VB7Ey7F+ZVHdq6+vnuSQh7qaRRG0iw=").unwrap()
}

/// A keychain in memory.
#[derive(Clone, Default)]
pub struct Memory(Arc<Mutex<Option<Arc<DeviceKey>>>>);

impl Memory {
    pub fn is_empty(&self) -> bool {
        self.0.lock().unwrap().is_none()
    }
}

impl KeyStore for Memory {
    fn load(&self) -> Result<Option<DeviceKey>, Failure> {
        let key = self.0.lock().unwrap();
        Ok(key.as_deref().map(DeviceKey::copy))
    }

    fn save(&self, key: &DeviceKey) -> Result<(), Failure> {
        *self.0.lock().unwrap() = Some(Arc::new(key.copy()));
        Ok(())
    }

    fn delete(&self) -> Result<(), Failure> {
        *self.0.lock().unwrap() = None;
        Ok(())
    }
}

pub fn session(service: &Service, dir: &Path) -> (Session<Memory>, Memory) {
    let keys = Memory::default();
    let client = Client::new(&service.url);
    let session = Session::new(client, keys.clone(), dir, service_key());
    (session, keys)
}

pub fn user() -> UserToken {
    UserToken::new("user-token".into())
}

pub fn mac() -> MacInfo {
    MacInfo {
        name: "Test Mac".into(),
        app_version: "0.4.0".into(),
        os_version: "26.1".into(),
    }
}
