use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::{fs, io};

use ares_license::{PublicKey, open_document, remove_file, replace_file};
use serde::{Deserialize, Serialize};

use crate::Failure;

const FILE: &str = "ratings.json";
const RATINGS_TYPE: &str = "ares-ai/ratings/v1";
const SKILL: &str = "skill";
/// Another number makes the app read the whole list again.
const FORMAT: u32 = 1;

/// What the service says about one version of a skill.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Malicious,
    Suspicious,
    /// Ends the highlight of a skill when a person said so. It never hides a finding.
    Safe,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillRating {
    pub status: Status,
    pub reason: Option<String>,
    /// No person has checked it yet.
    pub is_from_ai: bool,
}

/// The list of known skills by their checksum, as far as this Mac has read it.
#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Ratings {
    format: u32,
    pub revision: i64,
    skills: BTreeMap<String, SkillRating>,
}

/// One answer of `GET /v1/device/ratings`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    #[serde(rename = "type")]
    document_type: String,
    device_id: String,
    from: i64,
    to: i64,
    more: bool,
    entries: Vec<Entry>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    kind: String,
    checksum: String,
    removed: bool,
    rating: Option<String>,
    reason: Option<String>,
    source: Option<String>,
}

impl Ratings {
    /// Applies the page that follows what is here. Returns whether there are more.
    pub fn apply(
        &mut self,
        document: &[u8],
        key: &PublicKey,
        device_id: &str,
    ) -> Result<bool, Failure> {
        let text = open_document(document, key).map_err(|_| Failure::Unreadable)?;
        let page: Page = serde_json::from_str(&text).map_err(|_| Failure::Unreadable)?;
        let is_ours = page.document_type == RATINGS_TYPE && page.device_id == device_id;
        let is_next = page.from == self.revision && page.to >= page.from;
        // Else it would ask for the same page forever.
        let moves = !page.more || page.to > page.from;
        if !(is_ours && is_next && moves) {
            return Err(Failure::Unreadable);
        }
        // The whole list follows, so nothing older counts.
        if page.from == 0 {
            self.skills.clear();
        }
        for entry in page.entries {
            if entry.kind != SKILL {
                continue;
            }
            match entry.removed {
                true => self.skills.remove(&entry.checksum),
                false => self.skills.insert(entry.checksum.clone(), entry.into()),
            };
        }
        self.revision = page.to;
        Ok(page.more)
    }
}

impl From<Entry> for SkillRating {
    fn from(entry: Entry) -> Self {
        Self {
            status: match entry.rating.as_deref() {
                Some("malicious") => Status::Malicious,
                Some("safe") => Status::Safe,
                // Also a word that only a newer version knows.
                _ => Status::Suspicious,
            },
            reason: entry.reason,
            is_from_ai: entry.source.as_deref() == Some("ai"),
        }
    }
}

/// An unknown or damaged list is an empty one, so it is read again from the start.
pub(crate) fn load(dir: &Path) -> Ratings {
    let ratings = fs::read(path(dir)).ok();
    let ratings = ratings.and_then(|bytes| serde_json::from_slice::<Ratings>(&bytes).ok());
    let ratings = ratings.filter(|ratings| ratings.format == FORMAT);
    ratings.unwrap_or_default()
}

pub(crate) fn save(dir: &Path, ratings: &mut Ratings) -> io::Result<()> {
    ratings.format = FORMAT;
    replace_file(&path(dir), &serde_json::to_vec(ratings)?)
}

pub(crate) fn forget(dir: &Path) -> io::Result<()> {
    remove_file(&path(dir))
}

/// What this Mac knows about skills, by checksum. One that is missing is unknown, not safe.
pub fn known_skills(dir: &Path) -> BTreeMap<String, SkillRating> {
    load(dir).skills
}

fn path(dir: &Path) -> PathBuf {
    dir.join(FILE)
}
