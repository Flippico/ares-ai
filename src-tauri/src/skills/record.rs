use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::{fs, io};

use ares_skills::{File, Finding, Listing, RULES_VERSION, Unchecked};
use serde::{Deserialize, Serialize};

use super::find::Found;
use crate::files;

const FOLDER: &str = "skills";
const SCANS: &str = "scans";

/// What is known about the content of a skill. It is stored, so that a later check only reads
/// the files that have changed.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Record {
    version: u32,
    /// Missing when the skill can't be checked.
    pub checksum: Option<String>,
    pub unchecked: Option<Unchecked>,
    pub files: Vec<File>,
    pub findings: Vec<Finding>,
    pub domains: Vec<String>,
}

impl Record {
    /// For a check that must not rely on stored hashes. The findings stay valid, because they
    /// belong to the checksum.
    pub fn without_files(&self) -> Self {
        Self {
            files: Vec::new(),
            ..self.clone()
        }
    }

    fn unchecked(reason: Unchecked) -> Self {
        Self {
            version: RULES_VERSION,
            unchecked: Some(reason),
            ..Self::default()
        }
    }
}

pub fn list(skill: &Found, known: &[File]) -> Result<Listing, Unchecked> {
    match skill.is_command {
        true => ares_skills::list_file(&skill.place, known),
        false => ares_skills::list_folder(&skill.place, known),
    }
}

/// Reads the skill now. The rules only run again if its checksum is not the known one.
pub fn read(skill: &Found, known: &Record) -> Record {
    let listing = match list(skill, &known.files) {
        Ok(listing) => listing,
        Err(reason) => return Record::unchecked(reason),
    };
    let checksum = listing.checksum();
    if let Ok(checksum) = &checksum
        && known.version == RULES_VERSION
        && known.checksum.as_ref() == Some(checksum)
    {
        return Record {
            files: listing.files,
            ..known.clone()
        };
    }
    let report = ares_skills::scan(&listing);
    let checksum = match report.is_incomplete {
        true => Err(Unchecked::TooLarge),
        false => checksum,
    };
    Record {
        version: RULES_VERSION,
        unchecked: checksum.as_ref().err().copied(),
        checksum: checksum.ok(),
        files: listing.files,
        findings: report.findings,
        domains: report.domains,
    }
}

pub fn load(data: &Path, id: &str) -> Record {
    files::read_json(&file(data, id)).unwrap_or_default()
}

pub fn save(data: &Path, id: &str, record: &Record) -> io::Result<()> {
    files::ensure_private_dir(data)?;
    files::ensure_private_dir(&data.join(FOLDER))?;
    files::ensure_private_dir(&data.join(FOLDER).join(SCANS))?;
    files::replace_fast(&file(data, id), &serde_json::to_vec(record)?)
}

/// Removes what is stored about skills that are gone.
pub fn keep_only(data: &Path, ids: &HashSet<&str>) {
    let entries = fs::read_dir(data.join(FOLDER).join(SCANS));
    for entry in entries.into_iter().flatten().flatten() {
        let name = entry.file_name();
        let id = name.to_str().and_then(|name| name.strip_suffix(".json"));
        if id.is_some_and(|id| !ids.contains(id)) {
            let _ = fs::remove_file(entry.path());
        }
    }
}

fn file(data: &Path, id: &str) -> PathBuf {
    let name = format!("{id}.json");
    data.join(FOLDER).join(SCANS).join(name)
}
