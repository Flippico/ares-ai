use std::collections::HashSet;
use std::fmt;
use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use serde::de::{MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::ser::{PrettyFormatter, Serializer};
use serde_json::{Map, Value};

use super::Error;
use crate::files;

const BACKUP_SUFFIX: &str = ".ares-backup";
const NEW_FILE_MODE: u32 = 0o600;

/// Some apps allow comments in their settings, so reading does too.
pub fn read(path: &Path) -> Result<Value, Error> {
    let bytes = files::read_if_exists(path)?;
    match parse(bytes.as_deref()) {
        Err(Error::Comments) => parse(bytes.as_deref().map(without_comments).as_deref()),
        result => result,
    }
}

pub fn update(
    path: &Path,
    edit: impl FnOnce(&mut Value) -> Result<(), Error>,
) -> Result<(), Error> {
    change(path, true, |original| {
        let before = parse(original)?;
        // Writing it again would keep only one of them.
        if original.is_some_and(has_equal_keys) {
            return Err(Error::DuplicateKeys);
        }
        let mut after = before.clone();
        edit(&mut after)?;
        if after == before {
            return Ok(None);
        }
        Ok(Some(render(&after, original.unwrap_or(b"\n"))?))
    })
}

/// Replaces a file in one step, unless `edit` returns nothing or someone else has changed it.
pub fn change(
    path: &Path,
    keeps_copy: bool,
    edit: impl FnOnce(Option<&[u8]>) -> Result<Option<Vec<u8>>, Error>,
) -> Result<(), Error> {
    let target = resolve(path)?;
    let original = files::read_if_exists(&target)?;
    let Some(after) = edit(original.as_deref())? else {
        return Ok(());
    };
    let Some(original) = original else {
        return create(&target, &after);
    };
    let copy = keeps_copy.then(|| backup_of(path));
    overwrite(&target, &original, &after, copy.as_deref())
}

fn parse(bytes: Option<&[u8]>) -> Result<Value, Error> {
    match bytes.filter(|bytes| !bytes.trim_ascii().is_empty()) {
        Some(bytes) => serde_json::from_slice(bytes).map_err(|_| {
            let clean = without_comments(bytes);
            match serde_json::from_slice::<Value>(&clean) {
                Ok(_) => Error::Comments,
                Err(_) => Error::Invalid,
            }
        }),
        None => Ok(Value::Object(Map::new())),
    }
}

/// Whether an object names something twice. Asked only for a text that can be read.
fn has_equal_keys(bytes: &[u8]) -> bool {
    let mut reader = serde_json::Deserializer::from_slice(bytes);
    Names::deserialize(&mut reader).is_err_and(|error| error.is_data())
}

/// Reads a value only to see that the names in each of its objects differ.
struct Names;

impl<'de> Deserialize<'de> for Names {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(Names)
    }
}

impl<'de> Visitor<'de> for Names {
    type Value = Self;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a value")
    }

    fn visit_bool<E>(self, _: bool) -> Result<Self, E> {
        Ok(self)
    }

    fn visit_i64<E>(self, _: i64) -> Result<Self, E> {
        Ok(self)
    }

    fn visit_u64<E>(self, _: u64) -> Result<Self, E> {
        Ok(self)
    }

    fn visit_f64<E>(self, _: f64) -> Result<Self, E> {
        Ok(self)
    }

    fn visit_str<E>(self, _: &str) -> Result<Self, E> {
        Ok(self)
    }

    fn visit_unit<E>(self) -> Result<Self, E> {
        Ok(self)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self, A::Error> {
        while seq.next_element::<Names>()?.is_some() {}
        Ok(self)
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self, A::Error> {
        let mut names = HashSet::new();
        while let Some(name) = map.next_key::<String>()? {
            if !names.insert(name) {
                return Err(serde::de::Error::custom("a name twice"));
            }
            map.next_value::<Names>()?;
        }
        Ok(self)
    }
}

fn without_comments(bytes: &[u8]) -> Vec<u8> {
    let mut clean = Vec::with_capacity(bytes.len());
    let mut in_text = false;
    let mut rest = bytes;
    while let Some(first) = rest.first() {
        let mut len = 1;
        if in_text {
            len = if *first == b'\\' { 2 } else { 1 };
            in_text = *first != b'"';
        } else if rest.starts_with(b"//") {
            let end = rest.iter().position(|b| *b == b'\n');
            rest = &rest[end.unwrap_or(rest.len())..];
            continue;
        } else if rest.starts_with(b"/*") {
            let end = rest.windows(2).skip(2).position(|pair| pair == b"*/");
            rest = &rest[end.map_or(rest.len(), |end| end + 4)..];
            continue;
        } else {
            in_text = *first == b'"';
        }
        let (part, after) = rest.split_at(len.min(rest.len()));
        clean.extend_from_slice(part);
        rest = after;
    }
    clean
}

fn resolve(path: &Path) -> io::Result<PathBuf> {
    match fs::symlink_metadata(path) {
        Ok(_) => fs::canonicalize(path),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(path.to_owned()),
        Err(error) => Err(error),
    }
}

fn overwrite(
    target: &Path,
    original: &[u8],
    after: &[u8],
    copy: Option<&Path>,
) -> Result<(), Error> {
    let permissions = fs::metadata(target)?.permissions();
    if permissions.readonly() {
        return Err(Error::ReadOnly);
    }
    let mode = permissions.mode() & 0o7777;
    if let Some(copy) = copy {
        back_up(copy, original, mode)?;
    }
    let staged = files::staged(target, after, mode)?;
    if files::read_if_exists(target)?.as_deref() != Some(original) {
        return Err(Error::Changed);
    }
    staged.persist(target).map_err(io::Error::from)?;
    Ok(())
}

fn create(target: &Path, after: &[u8]) -> Result<(), Error> {
    let staged = files::staged(target, after, NEW_FILE_MODE)?;
    match staged.persist_noclobber(target) {
        Ok(_) => Ok(()),
        Err(error) if error.error.kind() == io::ErrorKind::AlreadyExists => Err(Error::Changed),
        Err(error) => Err(Error::Io(error.error)),
    }
}

fn backup_of(path: &Path) -> PathBuf {
    let mut backup = path.as_os_str().to_owned();
    backup.push(BACKUP_SUFFIX);
    PathBuf::from(backup)
}

fn back_up(backup: &Path, original: &[u8], mode: u32) -> io::Result<()> {
    if fs::symlink_metadata(backup).is_ok() {
        return Ok(());
    }
    files::staged(backup, original, mode)?.persist_noclobber(backup)?;
    Ok(())
}

fn render(value: &Value, original: &[u8]) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let formatter = PrettyFormatter::with_indent(indent_of(original));
    value.serialize(&mut Serializer::with_formatter(&mut bytes, formatter))?;
    if original.ends_with(b"\n") {
        bytes.push(b'\n');
    }
    Ok(bytes)
}

fn indent_of(original: &[u8]) -> &[u8] {
    for line in original.split(|b| *b == b'\n') {
        let len = line.iter().take_while(|b| is_blank(**b)).count();
        if len > 0 && len < line.len() {
            return &line[..len];
        }
    }
    b"  "
}

fn is_blank(b: u8) -> bool {
    matches!(b, b' ' | b'\t')
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use serde_json::json;
    use tempfile::tempdir;

    use super::*;

    #[test]
    fn reads_comments_but_does_not_remove_them() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let content = r#"{ // one
            "url": "https://a/*b*/\"//", /* two
            */ "a": 1 }"#;
        fs::write(&path, content).unwrap();
        let expected = json!({ "url": "https://a/*b*/\"//", "a": 1 });
        assert_eq!(read(&path).unwrap(), expected);
        assert!(matches!(update(&path, add_key), Err(Error::Comments)));
        assert_eq!(fs::read_to_string(&path).unwrap(), content);
        for damaged in ["{ // one", "{ /* }", "// \"", "{ \"a\\"] {
            fs::write(&path, damaged).unwrap();
            assert!(matches!(read(&path), Err(Error::Invalid)), "{damaged}");
        }
    }

    const BACKUP_FILE: &str = "settings.json.ares-backup";

    fn add_key(settings: &mut Value) -> Result<(), Error> {
        settings["added"] = json!(1);
        Ok(())
    }

    fn file_names(dir: &Path) -> Vec<String> {
        let entries = fs::read_dir(dir).unwrap();
        let mut names: Vec<String> = entries
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn creates_a_missing_file() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("settings.json");
        assert_eq!(read(&path).unwrap(), json!({}));
        update(&path, add_key).unwrap();
        let written = fs::read_to_string(&path).unwrap();
        assert_eq!(written, "{\n  \"added\": 1\n}\n");
        assert_eq!(file_names(dir.path()), ["settings.json"]);
    }

    #[test]
    fn keeps_order_indent_and_mode() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("settings.json");
        fs::write(&path, "{\n\t\"z\": 1,\n\t\"a\": 2\n}").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
        update(&path, add_key).unwrap();
        let written = fs::read_to_string(&path).unwrap();
        assert_eq!(written, "{\n\t\"z\": 1,\n\t\"a\": 2,\n\t\"added\": 1\n}");
        let mode = fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o640);
    }

    #[test]
    fn backs_up_only_the_first_original() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("settings.json");
        fs::write(&path, "{\"first\": true}").unwrap();
        update(&path, add_key).unwrap();
        fs::write(&path, "{\"second\": true}").unwrap();
        update(&path, add_key).unwrap();
        let backup = fs::read_to_string(dir.path().join(BACKUP_FILE)).unwrap();
        assert_eq!(backup, "{\"first\": true}");
        assert_eq!(file_names(dir.path()), ["settings.json", BACKUP_FILE]);
    }

    #[test]
    fn writes_nothing_without_a_change() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("settings.json");
        fs::write(&path, "{ \"a\":1 }").unwrap();
        update(&path, |_| Ok(())).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "{ \"a\":1 }");
        assert_eq!(file_names(dir.path()), ["settings.json"]);
    }

    #[test]
    fn refuses_invalid_json() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("settings.json");
        fs::write(&path, "{ damaged\n}").unwrap();
        assert!(matches!(update(&path, add_key), Err(Error::Invalid)));
        assert_eq!(fs::read_to_string(&path).unwrap(), "{ damaged\n}");
        assert_eq!(file_names(dir.path()), ["settings.json"]);
    }

    #[test]
    fn refuses_a_read_only_file() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("settings.json");
        fs::write(&path, "{}").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o444)).unwrap();
        assert!(matches!(update(&path, add_key), Err(Error::ReadOnly)));
        assert_eq!(fs::read_to_string(&path).unwrap(), "{}");
    }

    #[test]
    fn follows_a_symlink() {
        let dir = tempdir().unwrap();
        let dotfiles = tempdir().unwrap();
        let target = dotfiles.path().join("claude.json");
        let link = dir.path().join("settings.json");
        fs::write(&target, "{}").unwrap();
        symlink(&target, &link).unwrap();
        update(&link, add_key).unwrap();
        assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
        assert_eq!(read(&target).unwrap(), json!({ "added": 1 }));
        assert_eq!(file_names(dotfiles.path()), ["claude.json"]);
    }

    #[test]
    fn refuses_a_dangling_symlink() {
        let dir = tempdir().unwrap();
        let link = dir.path().join("settings.json");
        symlink(dir.path().join("gone.json"), &link).unwrap();
        assert!(update(&link, add_key).is_err());
        assert_eq!(file_names(dir.path()), ["settings.json"]);
    }

    #[test]
    fn refuses_when_the_file_changes_meanwhile() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("settings.json");
        fs::write(&path, "{}").unwrap();
        let result = update(&path, |settings| {
            fs::write(&path, "{\"theirs\": 1}").unwrap();
            add_key(settings)
        });
        assert!(matches!(result, Err(Error::Changed)));
        assert_eq!(fs::read_to_string(&path).unwrap(), "{\"theirs\": 1}");
    }

    #[test]
    fn refuses_when_the_file_appears_meanwhile() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let result = update(&path, |settings| {
            fs::write(&path, "{\"theirs\": 1}").unwrap();
            add_key(settings)
        });
        assert!(matches!(result, Err(Error::Changed)));
        assert_eq!(fs::read_to_string(&path).unwrap(), "{\"theirs\": 1}");
    }

    #[test]
    fn keeps_numbers_as_they_are_written() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let numbers = "[123456789012345678901234567890, 1.10, 1e+400, -0.0]";
        fs::write(&path, format!("{{\"n\": {numbers}}}")).unwrap();
        update(&path, add_key).unwrap();
        let written = fs::read_to_string(&path).unwrap();
        for number in ["123456789012345678901234567890", "1.10", "1e+400", "-0.0"] {
            assert!(written.contains(number), "{number}: {written}");
        }
    }

    #[test]
    fn a_blank_file_is_empty_settings() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("settings.json");
        for blank in ["", " \n\n"] {
            fs::write(&path, blank).unwrap();
            assert_eq!(read(&path).unwrap(), json!({}), "{blank:?}");
            update(&path, add_key).unwrap();
            assert_ne!(read(&path).unwrap(), json!({}), "{blank:?}");
        }
    }

    #[test]
    fn leaves_a_file_with_a_name_twice_alone() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("settings.json");
        for content in [r#"{"a": 1, "a": 2}"#, r#"{"x": [{"a": 1, "a": 1}]}"#] {
            fs::write(&path, content).unwrap();
            let result = update(&path, add_key);
            assert!(matches!(result, Err(Error::DuplicateKeys)), "{content}");
            assert_eq!(fs::read_to_string(&path).unwrap(), content);
        }
    }
}
