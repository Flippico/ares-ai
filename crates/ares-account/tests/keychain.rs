//! Uses the real login keychain, so it only runs when it is asked for.

use std::process::Command;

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

#[test]
#[ignore = "writes to the login keychain"]
fn the_key_goes_to_the_new_version_or_stays() {
    let keychain = Keychain::named("ai.flippico.ares.test-update");
    keychain.delete().unwrap();
    let nothing = keychain.hand_over(&mut Command::new("/usr/bin/false"));
    assert!(nothing.is_ok(), "there is no key to pass on");
    let key = DeviceKey::generate().unwrap();
    keychain.save(&key).unwrap();
    for refusing in ["/usr/bin/false", "/not/there"] {
        assert!(keychain.hand_over(&mut Command::new(refusing)).is_err());
        assert_eq!(keychain.load().unwrap().unwrap().public(), key.public());
    }
    keychain.hand_over(&mut Command::new("/bin/cat")).unwrap();
    assert!(keychain.load().unwrap().is_none(), "the old entry is gone");
    keychain.take_over([7_u8; 32].as_slice()).unwrap();
    assert!(keychain.load().unwrap().is_some());
    for wrong in [&[7_u8; 31][..], &[7; 33]] {
        assert!(keychain.take_over(wrong).is_err());
    }
    keychain.delete().unwrap();
}
