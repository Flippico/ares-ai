use std::collections::{HashMap, HashSet};
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use ares_license::Permit;
use ares_skills::{Change, Finding, Rule, Severity, compare, excerpt, lookalikes};
use serde::{Deserialize, Serialize};

use super::approvals::{self, Approvals, Approved};
use super::check::is_quiet;
use super::find::{self, Found, Source, SourceKind};
use super::problem::{has_checksum, problem};
use super::record::{self, Record};
use super::watch::may_scan;
use super::{Error, Ratings, findings_of, turned_off};
use crate::apps::AppId;
use crate::claude::{self, Overrides};
use crate::config;
use crate::policy::Places;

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
    finding_count: usize,
    can_turn_off: bool,
    pub turned_off: bool,
}

impl Summary {
    /// Whether the window lists it in Activity. An approval accepts what was found.
    pub fn needs_look(&self) -> bool {
        let is_open = self.state != State::Approved && !self.turned_off;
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
    has_scanned: AtomicBool,
    scanning: AtomicBool,
}

/// What the state of a skill depends on, apart from its content.
struct Context {
    approvals: Approvals,
    overrides: Overrides,
    ratings: Ratings,
}

impl Context {
    fn load(places: &Places) -> Result<Self, Error> {
        Ok(Self {
            approvals: approvals::load(&places.data)?,
            overrides: claude::overrides(&places.claude)?.unwrap_or_default(),
            ratings: Ratings::new(),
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
        if after == before && !is_first {
            return None;
        }
        let ids: HashSet<&str> = after.iter().map(|known| known.skill.id.as_str()).collect();
        record::keep_only(&places.data, &ids);
        let news = match is_first {
            true => Vec::new(),
            false => news(places, &before, &after),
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
            domains: known.record.domains.clone(),
            summary,
        })
    }

    /// Approves all or none. Every file is read again first, without the stored hashes.
    pub fn approve(&self, places: &Places, items: Vec<Item>) -> Result<(), Error> {
        let ratings = Ratings::new();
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
fn news(places: &Places, before: &[Known], after: &[Known]) -> Vec<News> {
    let approvals = approvals::load(&places.data).unwrap_or_default();
    let ratings = Ratings::new();
    let before = before.iter().map(|known| (&known.skill.id, &known.record));
    let before: HashMap<&String, &Arc<Record>> = before.collect();
    let news = after.iter().filter_map(|known| {
        let approval = approvals.get(&known.skill.id);
        let findings = findings_of(&known.record, &ratings);
        let now = problem(approval, &known.record, &findings)?;
        let reason = match before.get(&known.skill.id) {
            Some(old) => {
                let had_problem = problem(approval, old, &findings_of(old, &ratings)).is_some();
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

/// Adds the text of each finding, read from disk at this moment.
fn shown(skill: &Found, findings: Vec<Finding>) -> Vec<ShownFinding> {
    let folder = match skill.is_command {
        true => skill.place.parent().unwrap_or(&skill.place),
        false => &skill.place,
    };
    let mut texts: HashMap<String, io::Result<Vec<u8>>> = HashMap::new();
    let findings = findings.into_iter().map(|finding| {
        let excerpt = finding.line.and_then(|_| {
            let text = texts.entry(finding.file.clone());
            let text = text.or_insert_with(|| std::fs::read(folder.join(&finding.file)));
            let text = String::from_utf8_lossy(text.as_ref().ok()?);
            excerpt(&text, &finding)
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
