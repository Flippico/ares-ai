//! With real folders, `tar` and `codesign`.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use ares_update::{Problem, Release, Signed, Version, bundle_of, install};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ed25519_dalek::{Signer, SigningKey};
use sha2::{Digest, Sha256};
use tempfile::{TempDir, tempdir};

const PROGRAM: &str = "Contents/MacOS/ares-ai";

fn key() -> SigningKey {
    SigningKey::from_bytes(&[8; 32])
}

fn run(command: &mut Command) {
    assert!(command.output().unwrap().status.success(), "{command:?}");
}

/// A small app whose program says its version.
fn app(folder: &Path, version: &str, id: &str) -> PathBuf {
    let bundle = folder.join("Ares AI.app");
    fs::create_dir_all(bundle.join("Contents/MacOS")).unwrap();
    let info = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict>
        <key>CFBundleIdentifier</key><string>{id}</string>
        <key>CFBundleExecutable</key><string>ares-ai</string>
        <key>CFBundlePackageType</key><string>APPL</string>
        <key>CFBundleShortVersionString</key><string>{version}</string></dict></plist>"#
    );
    fs::write(bundle.join("Contents/Info.plist"), info).unwrap();
    let program = bundle.join(PROGRAM);
    fs::write(&program, format!("#!/bin/sh\necho {version}\n")).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    run(Command::new("/usr/bin/codesign")
        .args(["-f", "-s", "-"])
        .arg(&bundle));
    bundle
}

fn pack(folder: &Path) -> Vec<u8> {
    let file = folder.with_extension("tar.gz");
    let mut tar = Command::new("/usr/bin/tar");
    run(tar
        .arg("-czf")
        .arg(&file)
        .arg("-C")
        .arg(folder)
        .arg("Ares AI.app"));
    fs::read(file).unwrap()
}

fn archive(version: &str, id: &str) -> Vec<u8> {
    let dir = tempdir().unwrap();
    let folder = dir.path().join("release");
    app(&folder, version, id);
    pack(&folder)
}

/// Written from the README and without the code of this crate.
fn signed(version: &str, archive: &[u8], key: &SigningKey) -> (String, String) {
    let sha256: String = Sha256::digest(archive)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let size = archive.len();
    let message = format!("ares-ai/release/v1\nmacos-arm64\n{version}\n{sha256}\n{size}");
    let signature = STANDARD.encode(key.sign(message.as_bytes()).to_bytes());
    (sha256, signature)
}

fn release(version: &str, archive: &[u8]) -> Release {
    let (sha256, signature) = signed(version, archive, &key());
    let signed = Signed {
        version,
        sha256: &sha256,
        size: archive.len() as u64,
        signature: &signature,
    };
    Release::check(signed, &key().verifying_key(), "0.8.0").unwrap()
}

fn installed() -> (TempDir, PathBuf) {
    let dir = tempdir().unwrap();
    let bundle = app(dir.path(), "0.8.0", "ai.example");
    (dir, bundle)
}

fn says(bundle: &Path) -> String {
    let output = Command::new(bundle.join(PROGRAM)).output().unwrap();
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

fn nothing_is_left(dir: &TempDir) {
    let names = fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name());
    assert_eq!(names.collect::<Vec<_>>(), ["Ares AI.app"]);
}

#[test]
fn replaces_the_app_and_gives_the_new_program() {
    let (dir, bundle) = installed();
    let archive = archive("0.9.0", "ai.example");
    let mut given = None;
    let result = install(&release("0.9.0", &archive), &archive, &bundle, |program| {
        given = Some((program.to_owned(), says(&bundle)));
        true
    });
    assert_eq!(result, Ok(()));
    assert_eq!(given, Some((bundle.join(PROGRAM), "0.9.0".to_owned())));
    assert_eq!(says(&bundle), "0.9.0");
    nothing_is_left(&dir);
}

#[test]
fn puts_the_old_app_back_when_the_key_is_not_taken() {
    let (dir, bundle) = installed();
    let archive = archive("0.9.0", "ai.example");
    let result = install(&release("0.9.0", &archive), &archive, &bundle, |_| false);
    assert_eq!(result, Err(Problem::KeyNotMoved));
    assert_eq!(says(&bundle), "0.8.0");
    nothing_is_left(&dir);
}

#[test]
fn refuses_what_is_not_the_release() {
    let (dir, bundle) = installed();
    let (good, renamed) = (
        archive("0.9.0", "ai.example"),
        archive("0.9.0", "ai.example"),
    );
    let other_app = archive("0.9.0", "ai.other");
    let mut changed = good.clone();
    changed[20] ^= 1;
    for (release, archive) in [
        (release("0.9.0", &good), &changed),
        (release("0.9.1", &renamed), &renamed),
        (release("0.9.0", &other_app), &other_app),
    ] {
        let result = install(&release, archive, &bundle, |_| panic!("installed"));
        assert_eq!(result, Err(Problem::NotValid));
    }
    let broken = b"not an archive";
    let result = install(&release("0.9.0", broken), broken, &bundle, |_| true);
    assert_eq!(result, Err(Problem::Install));
    assert_eq!(says(&bundle), "0.8.0");
    nothing_is_left(&dir);
}

#[test]
fn says_when_the_folder_can_not_be_changed() {
    let (dir, bundle) = installed();
    let archive = archive("0.9.0", "ai.example");
    fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o555)).unwrap();
    let result = install(&release("0.9.0", &archive), &archive, &bundle, |_| true);
    fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(result, Err(Problem::NotWritable));
    assert_eq!(says(&bundle), "0.8.0");
}

#[test]
fn only_a_newer_version_with_the_right_signature_counts() {
    let (sha256, signature) = signed("0.10.0", b"app", &key());
    let good = Signed {
        version: "0.10.0",
        sha256: &sha256,
        size: 3,
        signature: &signature,
    };
    let public = key().verifying_key();
    assert!(Release::check(good, &public, "0.9.9").is_ok());
    let other = SigningKey::from_bytes(&[9; 32]).verifying_key();
    for (signed, key, current) in [
        (good, &public, "0.10.0"),
        (good, &public, "1.0.0"),
        (good, &other, "0.9.0"),
        (
            Signed {
                version: "0.11.0",
                ..good
            },
            &public,
            "0.9.0",
        ),
        (Signed { size: 4, ..good }, &public, "0.9.0"),
        (
            Signed {
                signature: "x",
                ..good
            },
            &public,
            "0.9.0",
        ),
    ] {
        let result = Release::check(signed, key, current);
        assert_eq!(result, Err(Problem::NotValid));
    }
    for text in ["1.2", "1.2.3.4", "1.2.x", "01.2.3", "+1.2.3", ""] {
        assert_eq!(Version::parse(text), None, "{text}");
    }
}

#[test]
fn knows_the_app_of_a_program() {
    let (dir, bundle) = installed();
    assert_eq!(bundle_of(&bundle.join(PROGRAM)), Some(bundle));
    assert_eq!(bundle_of(&dir.path().join("a/b/ares-ai")), None);
    assert_eq!(bundle_of(Path::new("/ares-ai")), None);
}
