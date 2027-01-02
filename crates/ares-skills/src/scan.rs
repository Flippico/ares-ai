use std::cmp::Reverse;
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;

use crate::finding::{Finding, Rule, Severity};
use crate::folder::{File, FileKind, Listing, MAX_TEXT_BYTES, Unchecked};
use crate::risks::{find_risks, find_split_words};
use crate::{exfiltration, frontmatter, hidden, links, mild, phrases};

const MAX_PER_RULE: usize = 20;
const TEXT_TYPES: [&str; 27] = [
    "md", "mdx", "markdown", "txt", "sh", "bash", "zsh", "fish", "py", "rb", "pl", "php", "lua",
    "js", "mjs", "cjs", "jsx", "ts", "tsx", "json", "yaml", "yml", "toml", "html", "ps1", "swift",
    "scpt",
];

const SCRIPT_TYPES: [&str; 25] = [
    "sh",
    "bash",
    "zsh",
    "fish",
    "py",
    "rb",
    "pl",
    "php",
    "lua",
    "js",
    "mjs",
    "cjs",
    "ts",
    "ps1",
    "swift",
    "scpt",
    "command",
    "tool",
    "applescript",
    "tcl",
    "awk",
    "r",
    "bat",
    "cmd",
    "ksh",
];
const MEDIA_TYPES: [&str; 25] = [
    "png", "jpg", "jpeg", "gif", "webp", "bmp", "ico", "icns", "svg", "tif", "tiff", "heic",
    "avif", "ttf", "otf", "woff", "woff2", "eot", "mp3", "mp4", "mov", "m4a", "wav", "webm", "pdf",
];

/// A path in `.git`, or a step into it. Such files can change while the checksum stays.
/// Without a `.git` of its own, a skill means the one of the user's project.
static GIT_FOLDER: LazyLock<Regex> = LazyLock::new(|| {
    let path = r"(?:^|[^A-Za-z0-9_.-])(?P<folder>\.git/[A-Za-z0-9_.*${}-])";
    let step = r#"\bcd\s+["']?(?:[^\s"';&|]*/)?(?P<also>\.git)(?:$|[\s"';&|/])"#;
    Regex::new(&format!("(?m){path}|{step}")).expect("the pattern is valid")
});

/// What the rules found in a skill.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Report {
    pub findings: Vec<Finding>,
    /// The domains of all links, sorted.
    pub domains: Vec<String>,
    /// Why a file that matters was not searched. Such a skill is not shown as clean.
    pub unsearched: Option<Unchecked>,
}

pub fn scan(listing: &Listing) -> Report {
    let mut report = Report::default();
    let mut domains = BTreeSet::new();
    for path in listing.outside_links.iter().chain(&listing.followed_links) {
        let finding = Finding::about_file(Rule::OutsideFolder, path);
        report.findings.push(finding);
    }
    for path in &listing.broken_links {
        let finding = Finding::about_file(Rule::BrokenLink, path);
        report.findings.push(finding);
    }
    let mut files: Vec<&File> = listing.files.iter().collect();
    files.sort_by_key(|file| (file.path != listing.main, file.path.as_str()));
    for file in files {
        let is_main = file.path == listing.main;
        // What a link in the folder leads to is listed itself.
        if file.kind == FileKind::Link && !is_main {
            continue;
        }
        let can_run = can_run(listing, file);
        if !(is_main || can_run || is_text(file)) {
            continue;
        }
        if file.size > MAX_TEXT_BYTES {
            // The checksum covers it, so the user can accept it. The instructions are another matter.
            match is_main {
                true => report.unsearched = Some(Unchecked::TooLarge),
                false => {
                    let finding = Finding::about_file(Rule::NotSearched, &file.path);
                    report.findings.push(finding);
                }
            }
            continue;
        }
        match listing.read_text(&file.path) {
            Ok(text) if text.contains('\0') && !is_main => {
                if can_run {
                    let finding = Finding::about_file(Rule::NotSearched, &file.path);
                    report.findings.push(finding);
                }
            }
            Ok(text) => {
                let mut findings = scan_text(&file.path, &text, is_main, &mut domains);
                findings.retain(|found| found.rule != Rule::GitFolder || listing.has_git);
                report.findings.extend(findings);
            }
            Err(_) if is_main => report.unsearched = Some(Unchecked::TooLarge),
            Err(_) => {
                report.unsearched.get_or_insert(Unchecked::Unreadable);
            }
        }
    }
    let findings = &mut report.findings;
    findings.sort_by_key(|finding| Reverse(finding.severity));
    report.domains = domains.into_iter().collect();
    report
}

fn extension(file: &File) -> Option<String> {
    let extension = Path::new(&file.path).extension();
    extension.map(|e| e.to_string_lossy().to_lowercase())
}

/// A script or a program. Some file systems mark every file as executable, so images and the
/// like only count when they name a program.
fn can_run(listing: &Listing, file: &File) -> bool {
    let extension = extension(file).unwrap_or_default();
    let extension = extension.as_str();
    let is_marked = file.kind == FileKind::Executable && !MEDIA_TYPES.contains(&extension);
    is_marked || SCRIPT_TYPES.contains(&extension) || listing.names_its_program(&file.path)
}

fn is_text(file: &File) -> bool {
    match extension(file) {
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
    let in_git = GIT_FOLDER.captures_iter(text);
    let in_git = in_git.filter_map(|found| found.name("folder").or(found.name("also")));
    found.extend(in_git.map(|folder| (Rule::GitFolder, folder.start())));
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
