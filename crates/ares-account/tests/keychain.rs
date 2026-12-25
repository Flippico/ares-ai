//! Uses the real login keychain, so it only runs when it is asked for.

use ares_account::{DeviceKey, KeyStore, Keychain};

#[test]
#[ignore = "writes to the login keychain"]
fn the_key_is_kept_until_it_is_deleted() {
    let keychain = Keychain::named("ai.flippico.ares.test");
    keychain.delete().unwrap();
    assert!(keychain.load().unwrap().is_none());
    let key = DeviceKey::generate().unwrap();
    keychain.save(&key).unwrap();
    let loaded = keychain.load().unwrap().unwrap();
    assert_eq!(loaded.public(), key.public());
    let other = DeviceKey::generate().unwrap();
    assert_ne!(other.public(), key.public());
    keychain.save(&other).unwrap();
    assert_eq!(keychain.load().unwrap().unwrap().public(), other.public());
    keychain.delete().unwrap();
    keychain.delete().unwrap();
    assert!(keychain.load().unwrap().is_none());
}
