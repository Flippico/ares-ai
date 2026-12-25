use std::collections::BTreeMap;
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::Error;
use crate::claude;
use crate::files;
use crate::policy::Places;

const FOLDER: &str = "skills";
const FILE: &str = "turned-off.json";
const OFF: &str = "off";

/// What was in the settings before, so that turning a skill on again restores it.
#[derive(Default, Serialize, Deserialize)]
struct Before {
    value: Option<Value>,
    had_list: bool,
}

type Stored = BTreeMap<String, Before>;

pub fn is_off(overrides: &claude::Overrides, names: &[String]) -> bool {
    let mut values = names.iter().filter_map(|name| overrides.get(name));
    values.any(|value| value == OFF)
}

/// Claude Code works by name, so this affects every skill with one of these names.
pub fn set(places: &Places, names: &[String], off: bool) -> Result<(), Error> {
    let mut stored = load(&places.data)?;
    let current = claude::overrides(&places.claude)?;
    let had_list = current.is_some();
    let current = current.unwrap_or_default();
    let mut changes = Vec::new();
    let mut keeps_list = off;
    for name in names {
        let value = current.get(name).cloned();
        let is_off = value.as_ref().is_some_and(|value| value == OFF);
        if off && !is_off {
            stored.insert(name.clone(), Before { value, had_list });
            changes.push((name.clone(), Some(Value::from(OFF))));
        } else if !off {
            let before = stored.remove(name);
            keeps_list |= before.as_ref().is_none_or(|before| before.had_list);
            if is_off {
                changes.push((name.clone(), before.and_then(|before| before.value)));
            }
        }
    }
    if off {
        save(&places.data, &stored)?;
    }
    if !changes.is_empty() {
        claude::set_overrides(&places.claude, &changes, keeps_list)?;
    }
    if !off {
        save(&places.data, &stored)?;
    }
    Ok(())
}

fn load(data: &Path) -> io::Result<Stored> {
    let file = data.join(FOLDER).join(FILE);
    files::read_json_to_change(&file, Stored::new())
}

fn save(data: &Path, stored: &Stored) -> io::Result<()> {
    let folder = data.join(FOLDER);
    files::ensure_private_dir(data)?;
    files::ensure_private_dir(&folder)?;
    files::replace(&folder.join(FILE), &serde_json::to_vec(stored)?)
}
