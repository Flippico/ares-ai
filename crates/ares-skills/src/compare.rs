use std::collections::BTreeMap;

use serde::Serialize;

use crate::folder::File;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ChangeKind {
    Added,
    Changed,
    Removed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Change {
    pub path: String,
    pub change: ChangeKind,
}

/// Lists what is different between two versions of a skill, sorted by path.
pub fn compare(before: &[File], after: &[File]) -> Vec<Change> {
    let mut files: BTreeMap<&str, (Option<&File>, Option<&File>)> = BTreeMap::new();
    for file in before {
        files.entry(&file.path).or_default().0 = Some(file);
    }
    for file in after {
        files.entry(&file.path).or_default().1 = Some(file);
    }
    let changes = files.into_iter().filter_map(|(path, versions)| {
        let change = match versions {
            (None, _) => ChangeKind::Added,
            (_, None) => ChangeKind::Removed,
            (Some(old), Some(new)) if old.hash == new.hash && old.kind == new.kind => return None,
            _ => ChangeKind::Changed,
        };
        let path = path.to_owned();
        Some(Change { path, change })
    });
    changes.collect()
}
