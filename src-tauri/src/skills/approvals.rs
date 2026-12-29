use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use ares_skills::{File, Rule};
use serde::{Deserialize, Serialize};

use crate::{alerts, files};

const FOLDER: &str = "skills";
const FILE: &str = "approvals.json";
const FILE_LISTS: &str = "approved";

static CHANGING: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Approval {
    pub checksum: String,
    pub at: u64,
    /// The critical and high findings that the user saw and accepted.
    #[serde(default)]
    pub rules: Vec<Rule>,
}

/// By the ID of the skill.
pub type Approvals = BTreeMap<String, Approval>;

pub struct Approved {
    pub id: String,
    pub checksum: String,
    pub rules: Vec<Rule>,
    pub files: Vec<File>,
}

pub fn load(data: &Path) -> io::Result<Approvals> {
    files::read_json(&file(data))
}

/// True as soon as the user has approved anything, also after a reset.
pub fn exist(data: &Path) -> bool {
    file(data).exists()
}

pub fn add(data: &Path, approved: Vec<Approved>) -> io::Result<()> {
    let _guard = CHANGING.lock().unwrap_or_else(PoisonError::into_inner);
    let mut approvals: Approvals = files::read_json_to_change(&file(data), Approvals::new())?;
    let lists = data.join(FOLDER).join(FILE_LISTS);
    files::ensure_private_dir(data)?;
    files::ensure_private_dir(&data.join(FOLDER))?;
    files::ensure_private_dir(&lists)?;
    for skill in approved {
        let list = serde_json::to_vec(&skill.files)?;
        files::replace_fast(&list_file(data, &skill.id), &list)?;
        let approval = Approval {
            checksum: skill.checksum,
            at: alerts::now(),
            rules: skill.rules,
        };
        approvals.insert(skill.id, approval);
    }
    files::replace(&file(data), &serde_json::to_vec(&approvals)?)
}

/// The files as they were when the skill was approved.
pub fn approved_files(data: &Path, id: &str) -> Vec<File> {
    files::read_json(&list_file(data, id)).unwrap_or_default()
}

/// Keeps a copy of damaged approvals, and starts again without any.
pub fn reset_damaged(data: &Path) -> io::Result<()> {
    match load(data) {
        Err(error) if files::is_damaged(&error) => add(data, Vec::new()),
        _ => Ok(()),
    }
}

fn file(data: &Path) -> PathBuf {
    data.join(FOLDER).join(FILE)
}

fn list_file(data: &Path, id: &str) -> PathBuf {
    let name = format!("{id}.json");
    data.join(FOLDER).join(FILE_LISTS).join(name)
}
