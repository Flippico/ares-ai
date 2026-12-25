use std::path::Path;
use std::str;

use toml_edit::{
    ArrayOfTables, DocumentMut, InlineTable, Item, RawString, Table, TableLike, Value,
};

use super::edit::Installed;
use super::{AppId, Error, TIMEOUT_SECONDS, command, settings};
use crate::files;

const APP: AppId = AppId::Kimi;
const KEY: &str = "hooks";

pub fn installed(path: &Path) -> Result<Installed, Error> {
    let bytes = files::read_if_exists(path)?;
    installed_in(&parse(bytes.as_deref())?)
}

/// Kimi Code refuses the whole file when a hook has a field that it does not know, so a hook has
/// only the ones below.
pub fn install(path: &Path, command: &str) -> Result<(), Error> {
    update(path, |document| {
        if is_current(document, command)? {
            return Ok(());
        }
        remove(document)?;
        for event in APP.events() {
            add(document, event, command)?;
        }
        Ok(())
    })
}

pub fn uninstall(path: &Path) -> Result<(), Error> {
    update(path, remove)
}

/// Keeps no copy of the file, because it can contain the keys of the user.
fn update(
    path: &Path,
    edit: impl FnOnce(&mut DocumentMut) -> Result<(), Error>,
) -> Result<(), Error> {
    settings::change(path, false, |original| {
        let mut document = parse(original)?;
        let before = document.to_string();
        edit(&mut document)?;
        let after = document.to_string();
        Ok((after != before).then(|| after.into_bytes()))
    })
}

fn parse(bytes: Option<&[u8]>) -> Result<DocumentMut, Error> {
    let text = str::from_utf8(bytes.unwrap_or_default()).map_err(|_| Error::Invalid)?;
    text.parse().map_err(|_| Error::Invalid)
}

fn installed_in(document: &DocumentMut) -> Result<Installed, Error> {
    let mut executables = Vec::new();
    let mut covered = Vec::new();
    for hook in hooks(document)? {
        if let Some(executable) = own_executable(hook) {
            executables.push(executable);
            if text(hook, "matcher").unwrap_or_default().is_empty() {
                covered.extend(text(hook, "event"));
            }
        }
    }
    let mut events = APP.events().iter();
    Ok(Installed {
        executables,
        complete: events.all(|event| covered.contains(event)),
    })
}

fn is_current(document: &DocumentMut, command: &str) -> Result<bool, Error> {
    let installed = installed_in(document)?;
    let mut executables = installed.executables.iter();
    let is_same = executables.all(|exe| command::build(exe, APP) == command);
    let is_single = installed.executables.len() == APP.events().len();
    Ok(installed.complete && is_same && is_single)
}

/// The hooks are tables, or one list of inline tables.
fn hooks(document: &DocumentMut) -> Result<Vec<&dyn TableLike>, Error> {
    let Some(item) = document.get(KEY) else {
        return Ok(Vec::new());
    };
    if let Some(tables) = item.as_array_of_tables() {
        let tables = tables.iter();
        return Ok(tables.map(|table| table as &dyn TableLike).collect());
    }
    let mut hooks: Vec<&dyn TableLike> = Vec::new();
    for value in item.as_array().ok_or(Error::Shape)? {
        hooks.push(value.as_inline_table().ok_or(Error::Shape)?);
    }
    Ok(hooks)
}

fn add(document: &mut DocumentMut, event: &str, command: &str) -> Result<(), Error> {
    let empty = || Item::ArrayOfTables(ArrayOfTables::new());
    let hooks = document.entry(KEY).or_insert_with(empty);
    let fields = [
        ("event", Value::from(event)),
        ("command", Value::from(command)),
        ("timeout", Value::from(TIMEOUT_SECONDS)),
    ];
    if let Some(tables) = hooks.as_array_of_tables_mut() {
        tables.push(Table::from_iter(fields));
    } else {
        let hooks = hooks.as_array_mut().ok_or(Error::Shape)?;
        hooks.push(InlineTable::from_iter(fields));
    }
    Ok(())
}

/// Looks at every hook first, so that an unexpected shape is refused before any change.
fn remove(document: &mut DocumentMut) -> Result<(), Error> {
    hooks(document)?;
    let Some(item) = document.get_mut(KEY) else {
        return Ok(());
    };
    let mut comments = String::new();
    if let Some(tables) = item.as_array_of_tables_mut() {
        tables.retain(|table| {
            let is_own = own_executable(table).is_some();
            if is_own {
                let before = table.decor().prefix().and_then(RawString::as_str);
                comments.extend(before.filter(|text| text.contains('#')));
            }
            !is_own
        });
        if tables.is_empty() {
            document.remove(KEY);
        }
    } else if let Some(hooks) = item.as_array_mut() {
        hooks.retain(|hook| {
            let hook = hook.as_inline_table();
            hook.is_none_or(|hook| own_executable(hook).is_none())
        });
    }
    // A comment above our hook is not ours.
    if !comments.is_empty() {
        comments.push_str(document.trailing().as_str().unwrap_or_default());
        document.set_trailing(comments);
    }
    Ok(())
}

fn own_executable(hook: &dyn TableLike) -> Option<String> {
    command::executable(text(hook, "command")?, APP)
}

fn text<'h>(hook: &'h dyn TableLike, key: &str) -> Option<&'h str> {
    hook.get(key)?.as_str()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::{TempDir, tempdir};

    use super::*;

    const EXE: &str = "/Applications/Ares AI.app/Contents/MacOS/ares-ai";
    const OLD: &str = "/Users/dev/Downloads/ares-ai";
    const OTHER: &str = "# Mine\nmodel = \"k2\" # fast\n\n[[hooks]]\nevent = \"Stop\"\n\
                         command = \"say done\"\n\n[theme]\nname = 'dark'\n# The end\n";

    struct File(TempDir);

    impl File {
        fn new(content: &str) -> Self {
            let file = Self(tempdir().unwrap());
            fs::write(file.path(), content).unwrap();
            file
        }

        fn path(&self) -> std::path::PathBuf {
            self.0.path().join("config.toml")
        }

        fn install(&self, exe: &str) {
            install(&self.path(), &command::build(exe, APP)).unwrap();
        }

        fn content(&self) -> String {
            fs::read_to_string(self.path()).unwrap()
        }

        fn installed(&self) -> Installed {
            installed(&self.path()).unwrap()
        }
    }

    #[test]
    fn adds_only_known_fields_and_removes_only_its_own_hooks() {
        for content in ["", OTHER, "hooks = []\n", "model = \"k2\"\n"] {
            let file = File::new(content);
            file.install(EXE);
            let installed = file.installed();
            assert!(installed.complete, "{content}");
            assert_eq!(installed.executables, [EXE; 4]);
            let document: DocumentMut = file.content().parse().unwrap();
            for hook in hooks(&document).unwrap() {
                if own_executable(hook).is_some() {
                    let keys: Vec<&str> = hook.iter().map(|(key, _)| key).collect();
                    assert_eq!(keys, ["event", "command", "timeout"]);
                }
            }
            let once = file.content();
            file.install(EXE);
            assert_eq!(file.content(), once);
            uninstall(&file.path()).unwrap();
            assert_eq!(file.content(), content);
            assert_eq!(fs::read_dir(file.0.path()).unwrap().count(), 1);
        }
    }

    #[test]
    fn repairs_a_stale_path_and_a_limited_hook() {
        let file = File::new(OTHER);
        file.install(OLD);
        assert_eq!(file.installed().executables, [OLD; 4]);
        file.install(EXE);
        assert_eq!(file.installed().executables, [EXE; 4]);

        let limited = "event = \"PreToolUse\"\nmatcher = \"Bash\"";
        let content = file.content().replace("event = \"PreToolUse\"", limited);
        fs::write(file.path(), content).unwrap();
        assert!(!file.installed().complete);
        file.install(EXE);
        assert!(file.installed().complete);
        uninstall(&file.path()).unwrap();
        assert_eq!(file.content(), OTHER);
    }

    #[test]
    fn keeps_a_comment_above_its_own_hook() {
        let file = File::new("a = 1\n");
        file.install(EXE);
        let content = file.content();
        let content = content.replacen("[[hooks]]", "# keep = \"this\"\n[[hooks]]", 1);
        fs::write(file.path(), content).unwrap();
        uninstall(&file.path()).unwrap();
        assert_eq!(file.content(), "a = 1\n\n# keep = \"this\"\n");
    }

    #[test]
    fn never_changes_a_file_that_it_does_not_understand() {
        for content in [
            "model = ",
            "hooks = 1\n",
            "[hooks]\na = 1\n",
            "hooks = [1]\n",
        ] {
            let file = File::new(content);
            assert!(install(&file.path(), "x").is_err());
            assert!(uninstall(&file.path()).is_err());
            assert!(installed(&file.path()).is_err());
            assert_eq!(file.content(), content);
        }
    }
}
