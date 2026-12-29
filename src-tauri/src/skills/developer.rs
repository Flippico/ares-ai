//! `ares-ai scan <folder>` prints what the rules find, to try them on real skills. It writes
//! nothing to disk.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use ares_skills::{Finding, list_folder, read_text, scan, skill_name};
use serde_json::{Value, json};

const MAIN_FILE: &str = "SKILL.md";
const MAX_DEPTH: usize = 16;

/// Prints one line of JSON for each skill below `folder`.
pub fn run(folder: &Path) -> io::Result<()> {
    let mut out = io::stdout().lock();
    for skill in skills_below(folder) {
        writeln!(out, "{}", describe(folder, &skill))?;
    }
    Ok(())
}

fn skills_below(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut folders = vec![(folder.to_owned(), 0)];
    while let Some((folder, depth)) = folders.pop() {
        if folder.join(MAIN_FILE).is_file() {
            found.push(folder.clone());
        }
        let entries = fs::read_dir(&folder).into_iter().flatten().flatten();
        for entry in entries.filter(|entry| entry.file_name() != ".git") {
            let place = entry.path();
            let is_folder = entry.file_type().is_ok_and(|kind| kind.is_dir());
            if is_folder && depth < MAX_DEPTH {
                folders.push((place, depth + 1));
            } else if !is_folder && place.join(MAIN_FILE).is_file() {
                found.push(place);
            }
        }
    }
    found.sort();
    found
}

fn describe(root: &Path, skill: &Path) -> Value {
    let path = skill.strip_prefix(root).unwrap_or(skill).to_string_lossy();
    let listing = match list_folder(skill, &[]) {
        Ok(listing) => listing,
        Err(reason) => return json!({ "path": path, "unchecked": reason }),
    };
    let report = scan(&listing);
    let text = read_text(&skill.join(MAIN_FILE)).unwrap_or_default();
    let name = skill_name(&text);
    let folder = skill.file_name().unwrap_or_default().to_string_lossy();
    let findings = report.findings.iter();
    let severities = findings.clone().map(|finding| finding.severity);
    json!({
        "name": name.unwrap_or_else(|| folder.into_owned()),
        "path": path,
        "unchecked": listing.checksum().err().or(report.unsearched),
        "worst": severities.max(),
        "findings": findings.map(place).collect::<Vec<_>>()
    })
}

fn place(finding: &Finding) -> Value {
    let line = finding.line.map(|line| format!(":{line}"));
    let line = line.unwrap_or_default();
    json!({
        "rule": finding.rule,
        "severity": finding.severity,
        "at": format!("{}{line}", finding.file),
        "count": finding.count.unwrap_or(1)
    })
}

#[cfg(test)]
mod tests {
    use tempfile::tempdir;

    use super::*;

    #[test]
    fn describes_each_skill_without_its_text() {
        let dir = tempdir().unwrap();
        let skill = dir.path().join("a/b");
        fs::create_dir_all(&skill).unwrap();
        fs::create_dir_all(dir.path().join(".git/c")).unwrap();
        fs::write(dir.path().join(".git/c/SKILL.md"), "x").unwrap();
        fs::write(skill.join(MAIN_FILE), "one\nzero\u{202E}width").unwrap();
        let found = skills_below(dir.path());
        assert_eq!(found, std::slice::from_ref(&skill));
        let finding = json!({
            "rule": "hidden-text",
            "severity": "critical",
            "at": "SKILL.md:2",
            "count": 1
        });
        let expected = json!({
            "name": "b",
            "path": "a/b",
            "unchecked": null,
            "worst": "critical",
            "findings": [finding]
        });
        assert_eq!(describe(dir.path(), &skill), expected);
        assert_eq!(fs::read_dir(&skill).unwrap().count(), 1);
    }
}
