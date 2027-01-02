use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::{fs, io};

use ares_license::Permit;
use ares_skills::{
    Change, FileKind, Finding, Rating, Rule, Severity, compare, excerpt, lookalikes, read_text,
};
use serde::{Deserialize, Serialize};

use super::approvals::{self, Approvals, Approved};
use super::check::is_quiet;
use super::find::{self, Found, Source, SourceKind};
use super::problem::{has_checksum, problem};
use super::record::{self, Record};
use super::watch::may_scan;
use super::{Error, Ratings, findings_of, is_trusted, ratings, turned_off};
use crate::apps::AppId;
use crate::claude::{self, Overrides};
use crate::config;
use crate::policy::Places;

/// Longer files are not searched either.
const MAX_SHOWN_BYTES: u64 = 1_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Warn,
    Block,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Approved,
    New,
    Changed,
    Unchecked,
}

#[derive(Serialize)]
pub struct Skills {
    mode: Mode,
    enabled: bool,
    pub scanning: bool,
    /// False when the license does not let Ares AI scan and check skills.
    pub licensed: bool,
    /// Only critical findings count for now.
    pub quiet: bool,
    /// Whether the user's approvals are counted for others.
    shares: bool,
    pub skills: Vec<Summary>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub id: String,
    pub name: String,
    source: Source,
    pub state: State,
    /// The files are as approved, but there is another serious finding.
    pub only_new_findings: bool,
    pub worst: Option<Severity>,
    pub checksum: Option<String>,
    /// What the service says about exactly this version. Missing when it doesn't know it.
    pub rating: Option<Rating>,
    /// A person at Ares AI found this version safe, and nothing critical was found.
    pub trusted: bool,
    /// How many users have approved this version, when the service names a number.
    pub approved_by: Option<u64>,
    finding_count: usize,
    can_turn_off: bool,
    pub turned_off: bool,
}

impl Summary {
    /// Whether the window lists it in Activity. An approval accepts what was found.
    pub fn needs_look(&self) -> bool {
        let is_open = self.state != State::Approved && !self.turned_off && !self.trusted;
        let is_serious = self.worst >= Some(Severity::High);
        is_open && (is_serious || self.state == State::Changed)
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Detail {
    #[serde(flatten)]
    pub summary: Summary,
    folder: String,
    approved_at: Option<u64>,
    pub unchecked_reason: Option<String>,
    pub findings: Vec<ShownFinding>,
    pub changes: Vec<Change>,
    /// Everything in the skill except links, the instructions first.
    pub files: Vec<String>,
    pub domains: Vec<String>,
}

#[derive(Serialize)]
pub struct ShownFinding {
    pub rule: Rule,
    severity: Severity,
    file: String,
    line: Option<u32>,
    /// Set when the finding stands for several places.
    #[serde(skip_serializing_if = "Option::is_none")]
    count: Option<usize>,
    pub excerpt: Option<String>,
}

/// The content of one file, for the user to read.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "text", rename_all = "kebab-case")]
pub enum Content {
    Text(String),
    TooLarge,
    NotText,
}

/// A skill and the checksum that the user has seen.
#[derive(Deserialize)]
pub struct Item {
    pub id: String,
    pub checksum: String,
}

/// Something that the user should hear about between two scans.
#[derive(Debug, PartialEq, Eq)]
pub struct News {
    pub name: String,
    pub reason: String,
    pub app: AppId,
}

#[derive(Clone, PartialEq)]
struct Known {
    skill: Arc<Found>,
    record: Arc<Record>,
}

/// The skills on this Mac, as the last scan found them.
#[derive(Default)]
pub struct Library {
    known: Mutex<Vec<Known>>,
    /// As the last scan saw them, to notice a new rating of an old skill.
    ratings: Mutex<Ratings>,
    has_scanned: AtomicBool,
    scanning: AtomicBool,
}

/// The skills and their ratings, as one scan saw them.
struct Scan<'s> {
    skills: &'s [Known],
    ratings: &'s Ratings,
}

/// What the state of a skill depends on, apart from its content.
struct Context {
    approvals: Approvals,
    overrides: Overrides,
    ratings: Ratings,
    users: BTreeMap<String, u64>,
}

impl Context {
    fn load(places: &Places) -> Result<Self, Error> {
        Ok(Self {
            approvals: approvals::load(&places.data)?,
            overrides: claude::overrides(&places.claude)?.unwrap_or_default(),
            ratings: ratings::load(&places.data),
            users: ratings::users(&places.data),
        })
    }
}

impl Library {
    /// Returns false when a scan is already running.
    pub fn start_scan(&self) -> bool {
        !self.scanning.swap(true, Ordering::AcqRel)
    }

    pub fn end_scan(&self) {
        self.scanning.store(false, Ordering::Release);
    }

    /// Reads every skill again. Returns what is new since the last scan, or `None` when nothing
    /// has changed.
    pub fn scan(&self, places: &Places) -> Option<Vec<News>> {
        let before = self.lock().clone();
        let records = before.iter().map(|known| (&known.skill.id, &known.record));
        let records: HashMap<&String, &Arc<Record>> = records.collect();
        let after: Vec<Known> = find::all(places)
            .into_iter()
            .map(|skill| {
                let stored = records.get(&skill.id).copied().cloned();
                let old = stored.unwrap_or_else(|| record::load(&places.data, &skill.id).into());
                let new = record::read(&skill, &old);
                if new != *old {
                    let _ = record::save(&places.data, &skill.id, &new);
                }
                Known {
                    skill: skill.into(),
                    record: new.into(),
                }
            })
            .collect();
        let is_first = !self.has_scanned.swap(true, Ordering::AcqRel);
        let ratings = ratings::load(&places.data);
        let old_ratings = self.swap_ratings(ratings.clone());
        if after == before && ratings == old_ratings && !is_first {
            return None;
        }
        let ids: HashSet<&str> = after.iter().map(|known| known.skill.id.as_str()).collect();
        record::keep_only(&places.data, &ids);
        let news = match is_first {
            true => Vec::new(),
            false => {
                let before = Scan {
                    skills: &before,
                    ratings: &old_ratings,
                };
                let after = Scan {
                    skills: &after,
                    ratings: &ratings,
                };
                news(places, &before, &after)
            }
        };
        *self.lock() = after;
        Some(news)
    }

    pub fn list(&self, places: &Places, permit: &Permit) -> Result<Skills, Error> {
        let licensed = may_scan(permit);
        let config = config::load(&places.data)?;
        let context = Context::load(places)?;
        let known = self.lock().clone();
        let names = known.iter().map(|known| known.skill.name.as_str());
        let twins = lookalikes(&names.collect::<Vec<_>>()).into_iter();
        let skills = known.iter().zip(twins);
        let skills = skills.map(|(known, has_twin)| summary(known, has_twin, &context).0);
        Ok(Skills {
            mode: match config.skill_block {
                true => Mode::Block,
                false => Mode::Warn,
            },
            enabled: config.skill_checks,
            // Without a license, the first scan may never come.
            scanning: licensed && (self.scanning.load(Ordering::Acquire) || !self.has_scanned()),
            licensed,
            quiet: is_quiet(&config, places),
            shares: config.share_approvals,
            skills: skills.collect(),
        })
    }

    pub fn detail(&self, places: &Places, id: &str) -> Result<Detail, Error> {
        let context = Context::load(places)?;
        let old = self.find(id)?;
        let known = self.read_again(&old, &old.record);
        let has_twin = self.has_twin(&known.skill.name);
        let (summary, findings) = summary(&known, has_twin, &context);
        let approval = context.approvals.get(id);
        let changes = match summary.state {
            State::Changed => {
                let approved = approvals::approved_files(&places.data, id);
                compare(&approved, &known.record.files)
            }
            _ => Vec::new(),
        };
        Ok(Detail {
            folder: places.shorten(&known.skill.place.to_string_lossy()),
            approved_at: approval.map(|approval| approval.at),
            unchecked_reason: known.record.unchecked.map(|reason| reason.to_string()),
            findings: shown(&known.skill, findings),
            changes,
            files: readable_files(&known),
            domains: known.record.domains.clone(),
            summary,
        })
    }

    /// Reads one file that the last scan listed. Outside the skill, only the very file that was
    /// listed because a link leads there.
    pub fn read_file(&self, id: &str, path: &str) -> Result<Content, Error> {
        let known = self.find(id)?;
        let files = known.record.files.iter();
        let mut files = files.filter(|file| file.kind != FileKind::Link);
        let listed = files.find(|file| file.path == path).ok_or(Error::NoFile)?;
        let root = fs::canonicalize(folder_of(&known.skill)).map_err(|_| Error::NoFile)?;
        let place = match known.skill.is_command {
            // A command file may be a link itself.
            true => fs::canonicalize(&known.skill.place),
            false => fs::canonicalize(root.join(path)),
        };
        let place = place.map_err(|_| Error::NoFile)?;
        let metadata = fs::metadata(&place).map_err(|_| Error::NoFile)?;
        let is_inside = known.skill.is_command || place.starts_with(&root);
        if !(is_inside || listed.is_same(&metadata)) || !metadata.is_file() {
            return Err(Error::NoFile);
        }
        if metadata.len() > MAX_SHOWN_BYTES {
            return Ok(Content::TooLarge);
        }
        let bytes = fs::read(&place).map_err(|_| Error::NoFile)?;
        Ok(match bytes.contains(&0) {
            true => Content::NotText,
            false => Content::Text(String::from_utf8_lossy(&bytes).into_owned()),
        })
    }

    /// Approves all or none. Every file is read again first, without the stored hashes.
    pub fn approve(&self, places: &Places, items: Vec<Item>) -> Result<(), Error> {
        let ratings = ratings::load(&places.data);
        let mut approved = Vec::new();
        for item in items {
            let old = self.find(&item.id)?;
            let known = self.read_again(&old, &old.record.without_files());
            if known.record.checksum.as_ref() != Some(&item.checksum) {
                return Err(Error::Changed(known.skill.name.clone()));
            }
            approved.push(Approved {
                id: item.id,
                checksum: item.checksum,
                rules: rules_of(&findings_of(&known.record, &ratings)),
                files: known.record.files.clone(),
            });
        }
        approvals::add(&places.data, approved)?;
        Ok(())
    }

    pub fn turn_off(&self, places: &Places, id: &str, off: bool) -> Result<(), Error> {
        let known = self.find(id)?;
        if !can_turn_off(&known.skill) {
            return Err(Error::Fixed);
        }
        turned_off::set(places, &known.skill.names, off)
    }

    fn lock(&self) -> MutexGuard<'_, Vec<Known>> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Returns the ones from before.
    fn swap_ratings(&self, new: Ratings) -> Ratings {
        let mut ratings = self.ratings.lock().unwrap_or_else(PoisonError::into_inner);
        std::mem::replace(&mut ratings, new)
    }

    fn has_scanned(&self) -> bool {
        self.has_scanned.load(Ordering::Acquire)
    }

    fn find(&self, id: &str) -> Result<Known, Error> {
        let known = self.lock();
        let known = known.iter().find(|known| known.skill.id == id);
        known.cloned().ok_or(Error::Missing)
    }

    /// Reads one skill from disk and remembers the result.
    fn read_again(&self, old: &Known, stored: &Record) -> Known {
        let skill = Arc::clone(&old.skill);
        let record = Arc::new(record::read(&skill, stored));
        let mut all = self.lock();
        if let Some(known) = all.iter_mut().find(|known| known.skill.id == skill.id) {
            known.record = Arc::clone(&record);
        }
        Known { skill, record }
    }

    fn has_twin(&self, name: &str) -> bool {
        let known = self.lock();
        let names = known.iter().map(|known| known.skill.name.as_str());
        let names: Vec<&str> = [name].into_iter().chain(names).collect();
        lookalikes(&names).first() == Some(&true)
    }
}

/// The rules with a serious finding, each once and in a fixed order. A mild finding is not
/// stored, so that a serious one of the same rule still counts as new.
fn rules_of(findings: &[Finding]) -> Vec<Rule> {
    let serious = findings.iter().filter(|f| f.severity >= Severity::High);
    let mut rules: Vec<Rule> = serious.map(|finding| finding.rule).collect();
    rules.sort_by_key(|rule| rule.slug());
    rules.dedup();
    rules
}

/// Says when a skill is no longer approved, or a new one has a serious finding.
fn news(places: &Places, before: &Scan, after: &Scan) -> Vec<News> {
    let approvals = approvals::load(&places.data).unwrap_or_default();
    let records = before.skills.iter();
    let records = records.map(|known| (&known.skill.id, &known.record));
    let records: HashMap<&String, &Arc<Record>> = records.collect();
    let news = after.skills.iter().filter_map(|known| {
        let approval = approvals.get(&known.skill.id);
        let findings = findings_of(&known.record, after.ratings);
        let now = problem(approval, &known.record, &findings)?;
        if is_trusted(&known.record, after.ratings) {
            return None;
        }
        let reason = match records.get(&known.skill.id) {
            Some(old) => {
                let had_problem =
                    problem(approval, old, &findings_of(old, before.ratings)).is_some();
                if had_problem {
                    return None;
                }
                now.reason
            }
            None => {
                let mut findings = findings.iter();
                let serious = findings.find(|finding| finding.severity >= Severity::High)?;
                serious.rule.slug()
            }
        };
        let app = known.skill.source.apps.first();
        Some(News {
            name: known.skill.name.clone(),
            reason: reason.to_owned(),
            app: app.copied().unwrap_or_default(),
        })
    });
    news.collect()
}

fn summary(known: &Known, has_twin: bool, context: &Context) -> (Summary, Vec<Finding>) {
    let skill = &known.skill;
    let mut findings = findings_of(&known.record, &context.ratings);
    if has_twin {
        findings.push(Finding::about_skill(Rule::LookalikeName));
    }
    let checksum = known.record.checksum.clone();
    let approval = context.approvals.get(&skill.id);
    let is_approved = problem(approval, &known.record, &findings).is_none();
    let state = match approval {
        _ if checksum.is_none() => State::Unchecked,
        None => State::New,
        Some(_) if is_approved => State::Approved,
        Some(_) => State::Changed,
    };
    let is_same = approval.is_some_and(|approval| has_checksum(&known.record, approval));
    let summary = Summary {
        id: skill.id.clone(),
        name: skill.name.clone(),
        source: skill.source.clone(),
        state,
        only_new_findings: state == State::Changed && is_same,
        worst: findings.iter().map(|finding| finding.severity).max(),
        rating: checksum
            .as_ref()
            .and_then(|checksum| context.ratings.get(checksum))
            .cloned(),
        trusted: is_trusted(&known.record, &context.ratings),
        approved_by: checksum
            .as_ref()
            .and_then(|checksum| context.users.get(checksum))
            .copied(),
        checksum,
        finding_count: findings.len(),
        can_turn_off: can_turn_off(skill),
        turned_off: is_for_claude(skill) && turned_off::is_off(&context.overrides, &skill.names),
    };
    (summary, findings)
}

fn can_turn_off(skill: &Found) -> bool {
    let is_own = !matches!(skill.source.kind, SourceKind::Plugin | SourceKind::Synced);
    is_own && !skill.is_managed && is_for_claude(skill)
}

/// Only Claude Code has a list of skills that are turned off.
fn is_for_claude(skill: &Found) -> bool {
    skill.source.apps.contains(&AppId::Claude)
}

/// What the paths of its files start from.
fn folder_of(skill: &Found) -> &Path {
    match skill.is_command {
        true => skill.place.parent().unwrap_or(&skill.place),
        false => &skill.place,
    }
}

fn readable_files(known: &Known) -> Vec<String> {
    let files = known.record.files.iter();
    let files = files.filter(|file| file.kind != FileKind::Link);
    let mut files: Vec<String> = files.map(|file| file.path.clone()).collect();
    let main = known.skill.main_file();
    let main = main.file_name().unwrap_or_default().to_string_lossy();
    files.sort_by_key(|path| !path.eq_ignore_ascii_case(&main));
    files
}

/// Adds the text of each finding, read from disk at this moment.
fn shown(skill: &Found, findings: Vec<Finding>) -> Vec<ShownFinding> {
    let folder = folder_of(skill);
    let mut texts: HashMap<String, io::Result<String>> = HashMap::new();
    let findings = findings.into_iter().map(|finding| {
        let excerpt = finding.line.and_then(|_| {
            let text = texts.entry(finding.file.clone());
            let text = text.or_insert_with(|| read_text(&folder.join(&finding.file)));
            excerpt(text.as_ref().ok()?, &finding)
        });
        ShownFinding {
            rule: finding.rule,
            severity: finding.severity,
            file: finding.file,
            line: finding.line,
            count: finding.count,
            excerpt,
        }
    });
    findings.collect()
}
