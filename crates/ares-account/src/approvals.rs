use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::{fs, io};

use ares_license::{PublicKey, open_document, remove_file, replace_file};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::Failure;

const COUNTS: &str = "skill-approvals.json";
/// What this Mac has sent, so that the user can take it back.
const SENT: &str = "sent-approvals.json";
const APPROVALS_TYPE: &str = "ares-ai/skill-approvals/v1";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Document {
    #[serde(rename = "type")]
    document_type: String,
    device_id: String,
    skills: Vec<Skill>,
}

#[derive(Deserialize)]
struct Skill {
    checksum: String,
    users: u64,
}

/// How many users have approved a skill, by its checksum. The service names only skills that
/// enough users have approved.
pub fn skill_approvals(dir: &Path) -> BTreeMap<String, u64> {
    read(&dir.join(COUNTS))
}

pub(crate) fn save_counts(
    dir: &Path,
    document: &[u8],
    key: &PublicKey,
    device_id: &str,
) -> Result<(), Failure> {
    let text = open_document(document, key).map_err(|_| Failure::Unreadable)?;
    let list: Document = serde_json::from_str(&text).map_err(|_| Failure::Unreadable)?;
    if list.document_type != APPROVALS_TYPE || list.device_id != device_id {
        return Err(Failure::Unreadable);
    }
    let skills = list.skills.into_iter();
    let counts: BTreeMap<String, u64> = skills.map(|s| (s.checksum, s.users)).collect();
    Ok(write(&dir.join(COUNTS), &counts)?)
}

pub(crate) fn sent(dir: &Path) -> BTreeSet<String> {
    read(&dir.join(SENT))
}

pub(crate) fn save_sent(dir: &Path, sent: &BTreeSet<String>) -> io::Result<()> {
    write(&dir.join(SENT), sent)
}

pub(crate) fn forget(dir: &Path) -> io::Result<()> {
    remove_file(&dir.join(COUNTS))?;
    remove_file(&dir.join(SENT))
}

fn write(place: &Path, value: &impl Serialize) -> io::Result<()> {
    replace_file(place, &serde_json::to_vec(value)?)
}

fn read<T: Default + DeserializeOwned>(place: &Path) -> T {
    let bytes = fs::read(place).ok();
    let value = bytes.and_then(|bytes| serde_json::from_slice(&bytes).ok());
    value.unwrap_or_default()
}
