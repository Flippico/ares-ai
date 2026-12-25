use std::fs::{self, Permissions};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;

use ares_skills::{
    Change, ChangeKind, FileKind, Listing, Unchecked, checksum, compare, list_file, list_folder,
};
use tempfile::{TempDir, tempdir};

fn write(folder: &Path, path: &str, content: &str) {
    let place = folder.join(path);
    fs::create_dir_all(place.parent().unwrap()).unwrap();
    fs::write(place, content).unwrap();
}

fn make_executable(folder: &Path, path: &str) {
    fs::set_permissions(folder.join(path), Permissions::from_mode(0o755)).unwrap();
}

/// The example from the description of the format.
fn example() -> TempDir {
    let dir = tempdir().unwrap();
    write(dir.path(), "SKILL.md", "# Hello\n");
    write(dir.path(), "scripts/run.sh", "#!/bin/sh\necho hi\n");
    make_executable(dir.path(), "scripts/run.sh");
    symlink("SKILL.md", dir.path().join("latest.md")).unwrap();
    dir
}

fn list(folder: &Path) -> Listing {
    list_folder(folder, &[]).unwrap()
}

fn sum(folder: &Path) -> String {
    list(folder).checksum().unwrap()
}

#[test]
fn produces_the_checksum_of_the_format() {
    let expected = "f8137b6ca41298f20639710ef388911fc04780bfba603ea572eca48021a41e65";
    let dir = example();
    assert_eq!(sum(dir.path()), expected);
    let mut files = list(dir.path()).files;
    files.reverse();
    assert_eq!(checksum(&files), expected);
}

#[test]
fn leaves_out_only_what_the_format_names() {
    let dir = example();
    let before = sum(dir.path());
    write(dir.path(), ".git/config", "x");
    write(dir.path(), "scripts/.DS_Store", "x");
    fs::create_dir(dir.path().join("empty")).unwrap();
    assert_eq!(sum(dir.path()), before);
    write(dir.path(), ".gitignore", "x");
    assert_ne!(sum(dir.path()), before);
}

#[test]
fn every_change_counts() {
    let changes: [fn(&Path); 5] = [
        |dir| write(dir, "SKILL.md", "# hello\n"),
        |dir| write(dir, "new.md", ""),
        |dir| fs::remove_file(dir.join("latest.md")).unwrap(),
        |dir| fs::rename(dir.join("latest.md"), dir.join("other.md")).unwrap(),
        |dir| make_executable(dir, "SKILL.md"),
    ];
    for change in changes {
        let dir = example();
        let before = list(dir.path());
        change(dir.path());
        let after = list_folder(dir.path(), &before.files).unwrap();
        assert_ne!(after.checksum(), before.checksum());
        assert_eq!(after.checksum().unwrap(), sum(dir.path()));
    }
}

#[test]
fn follows_a_link_to_the_folder_itself() {
    let dir = example();
    let other = tempdir().unwrap();
    let link = other.path().join("skill");
    symlink(dir.path(), &link).unwrap();
    assert_eq!(sum(&link), sum(dir.path()));
}

#[test]
fn a_link_out_of_the_folder_cannot_be_checked() {
    for target in ["/etc/hosts", "../a.md", ".git/config", "scripts/../../x"] {
        let dir = example();
        write(dir.path(), ".git/config", "x");
        symlink(target, dir.path().join("link")).unwrap();
        let listing = list(dir.path());
        assert_eq!(listing.outside_links, ["link"], "{target}");
        assert_eq!(listing.checksum(), Err(Unchecked::OutsideFolder));
    }
}

#[test]
fn links_inside_the_folder_are_fine() {
    let dir = example();
    symlink("../SKILL.md", dir.path().join("scripts/up")).unwrap();
    symlink("missing", dir.path().join("dangling")).unwrap();
    symlink("loop", dir.path().join("loop")).unwrap();
    let listing = list(dir.path());
    assert!(listing.outside_links.is_empty());
    let links = listing.files.iter().filter(|f| f.kind == FileKind::Link);
    assert_eq!(links.count(), 4);
}

#[test]
fn says_why_a_folder_cannot_be_checked() {
    let dir = example();
    let missing = list_folder(&dir.path().join("missing"), &[]);
    assert_eq!(missing, Err(Unchecked::Unreadable));

    let socket = dir.path().join("socket");
    let listener = std::os::unix::net::UnixListener::bind(&socket).unwrap();
    assert_eq!(list_folder(dir.path(), &[]), Err(Unchecked::SpecialFile));
    drop(listener);
    fs::remove_file(socket).unwrap();

    let large = fs::File::create(dir.path().join("large")).unwrap();
    large.set_len(200_000_001).unwrap();
    assert_eq!(list_folder(dir.path(), &[]), Err(Unchecked::TooLarge));
}

#[test]
fn a_folder_may_have_five_thousand_files() {
    let dir = tempdir().unwrap();
    for n in 0..5_000 {
        fs::write(dir.path().join(n.to_string()), "").unwrap();
    }
    assert_eq!(list(dir.path()).files.len(), 5_000);
    fs::write(dir.path().join("one more"), "").unwrap();
    assert_eq!(list_folder(dir.path(), &[]), Err(Unchecked::TooLarge));
}

#[test]
fn a_command_file_is_one_entry() {
    let dir = tempdir().unwrap();
    write(dir.path(), "commands/SKILL.md", "# Hello\n");
    write(dir.path(), "skill/SKILL.md", "# Hello\n");
    let listing = list_file(&dir.path().join("commands/SKILL.md"), &[]).unwrap();
    assert_eq!(listing.checksum().unwrap(), sum(&dir.path().join("skill")));
}

#[test]
fn compares_two_versions() {
    let dir = example();
    let before = list(dir.path()).files;
    assert!(compare(&before, &before).is_empty());
    write(dir.path(), "SKILL.md", "changed");
    write(dir.path(), "a.md", "new");
    fs::remove_file(dir.path().join("latest.md")).unwrap();
    let changes = compare(&before, &list(dir.path()).files);
    let expected = [
        ("SKILL.md", ChangeKind::Changed),
        ("a.md", ChangeKind::Added),
        ("latest.md", ChangeKind::Removed),
    ];
    let expected = expected.map(|(path, change)| Change {
        path: path.to_owned(),
        change,
    });
    assert_eq!(changes, expected);
}

#[test]
fn a_stored_list_is_still_valid() {
    let files = list(example().path()).files;
    let stored = serde_json::to_string(&files).unwrap();
    let loaded: Vec<ares_skills::File> = serde_json::from_str(&stored).unwrap();
    assert_eq!(loaded, files);
    let damaged = stored.replace("\"hash\":\"", "\"hash\":\"zz");
    assert!(serde_json::from_str::<Vec<ares_skills::File>>(&damaged).is_err());
}
