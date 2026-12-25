use std::cmp::Reverse;
use std::collections::{BTreeSet, HashSet};
use std::path::Path;

use crate::finding::{Finding, Rule, Severity};
use crate::folder::{File, FileKind, Listing};
use crate::{exfiltration, frontmatter, hidden, links, mild, phrases};

const MAX_TEXT_BYTES: u64 = 1_000_000;
const MAX_PER_RULE: usize = 20;
const TEXT_TYPES: [&str; 27] = [
    "md", "mdx", "markdown", "txt", "sh", "bash", "zsh", "fish", "py", "rb", "pl", "php", "lua",
    "js", "mjs", "cjs", "jsx", "ts", "tsx", "json", "yaml", "yml", "toml", "html", "ps1", "swift",
    "scpt",
];

/// What the rules found in a skill.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Report {
    pub findings: Vec<Finding>,
    /// The domains of all links, sorted.
    pub domains: Vec<String>,
    /// The instructions are too long to be searched.
    pub is_incomplete: bool,
}

pub fn scan(listing: &Listing) -> Report {
    let mut report = Report::default();
    let mut domains = BTreeSet::new();
    for path in &listing.outside_links {
        let finding = Finding::about_file(Rule::OutsideFolder, path);
        report.findings.push(finding);
    }
    let mut files: Vec<&File> = listing.files.iter().collect();
    files.sort_by_key(|file| (file.path != listing.main, file.path.as_str()));
    for file in files {
        let is_main = file.path == listing.main;
        if file.size > MAX_TEXT_BYTES {
            report.is_incomplete |= is_main;
            continue;
        }
        if is_main || is_text(file) {
            match listing.read_text(&file.path) {
                Ok(text) if text.contains('\0') && !is_main => {}
                Ok(text) => {
                    let findings = scan_text(&file.path, &text, is_main, &mut domains);
                    report.findings.extend(findings);
                }
                Err(_) => report.is_incomplete |= is_main,
            }
        }
    }
    let findings = &mut report.findings;
    findings.sort_by_key(|finding| Reverse(finding.severity));
    report.domains = domains.into_iter().collect();
    report
}

fn is_text(file: &File) -> bool {
    let extension = Path::new(&file.path).extension();
    let extension = extension.map(|e| e.to_string_lossy().to_lowercase());
    match extension {
        _ if file.kind == FileKind::Link => false,
        Some(extension) => TEXT_TYPES.contains(&extension.as_str()),
        None => true,
    }
}

fn scan_text(
    file: &str,
    text: &str,
    is_main: bool,
    domains: &mut BTreeSet<String>,
) -> Vec<Finding> {
    let hidden = hidden::find(text);
    let dangerous = hidden.dangerous.iter();
    let mut found: Vec<(Rule, usize)> = dangerous.map(|at| (Rule::HiddenText, *at)).collect();
    let first = hidden.harmless.first();
    found.extend(first.map(|at| (Rule::InvisibleCharacters, *at)));
    let risks = find_risks(text);
    found.extend(find_split_words(text, &risks));
    found.extend(risks);
    let mention = exfiltration::find_mention(text);
    found.extend(mention.map(|at| (Rule::SecretPath, at)));
    if is_main {
        found.extend(phrases::find_in_instructions(text));
        found.extend(scan_fields(text));
    }
    for link in links::find(text) {
        let is_new = domains.insert(link.host);
        if link.is_odd {
            found.push((Rule::OddLink, link.at));
        } else if is_new {
            found.push((Rule::OutsideLink, link.at));
        }
    }
    let mut findings = located(file, text, found);
    for finding in &mut findings {
        if finding.rule == Rule::InvisibleCharacters {
            finding.count = Some(hidden.harmless.len());
        }
    }
    findings
}

fn find_risks(text: &str) -> Vec<(Rule, usize)> {
    let commands = exfiltration::joined_lines(text);
    let sending = exfiltration::find(&commands).into_iter();
    let sending = sending.map(|at| (Rule::SecretExfiltration, at));
    sending.chain(phrases::find(&commands)).collect()
}

/// Invisible characters inside a word hide it from the other rules. What those rules only find
/// without them was hidden on purpose.
fn find_split_words(text: &str, risks: &[(Rule, usize)]) -> Vec<(Rule, usize)> {
    let Some(cleaned) = hidden::cleaned(text) else {
        return Vec::new();
    };
    let known = risks.iter().map(|(rule, at)| (*rule, cleaned.clean(*at)));
    let known: HashSet<(Rule, usize)> = known.collect();
    let risks = find_risks(&cleaned.text).into_iter();
    let split = risks.filter(|risk| !known.contains(risk));
    split
        .map(|(_, at)| (Rule::HiddenText, cleaned.original(at)))
        .collect()
}

fn scan_fields(text: &str) -> Vec<(Rule, usize)> {
    let fields = frontmatter::fields(text).into_iter();
    let found = fields.filter_map(|field| match field.key {
        "hooks" => Some((Rule::AddsHooks, field.at)),
        "allowed-tools" if frontmatter::allows_everything(&field.value) => {
            Some((Rule::BroadTools, field.at))
        }
        _ => None,
    });
    found.collect()
}

/// Turns places into lines, with one finding per rule, severity and line. The serious ones come
/// first, so that mild ones never use up the places in the list.
fn located(file: &str, text: &str, found: Vec<(Rule, usize)>) -> Vec<Finding> {
    let found = found.into_iter().map(|(rule, at)| {
        let severity = match mild::is_mild(rule, text, at) {
            true => Severity::Medium,
            false => rule.severity(),
        };
        (rule, severity, at)
    });
    let mut found: Vec<(Rule, Severity, usize)> = found.collect();
    found.sort_by_key(|(rule, severity, at)| (rule.slug(), Reverse(*severity), *at));
    let ends = text.bytes().enumerate().filter(|(_, b)| *b == b'\n');
    let ends: Vec<usize> = ends.map(|(at, _)| at).collect();
    let mut findings: Vec<Finding> = Vec::new();
    let mut count = 0;
    for (rule, severity, at) in found {
        let index = ends.partition_point(|end| *end < at);
        let start = index.checked_sub(1).map_or(0, |before| ends[before] + 1);
        let line = Some(index as u32 + 1);
        if let Some(last) = findings.last().filter(|last| last.rule == rule) {
            let is_same = last.line == line && last.severity == severity;
            if is_same || count >= MAX_PER_RULE {
                continue;
            }
        } else {
            count = 0;
        }
        count += 1;
        findings.push(Finding {
            rule,
            severity,
            file: file.to_owned(),
            line,
            column: text.get(start..at).map_or(0, |lead| lead.chars().count()) as u32,
            count: None,
        });
    }
    findings
}
