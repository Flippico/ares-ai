//! Finds credentials and personal data in text, without any I/O.

mod assignment;
mod aws;
mod card;
mod finding;
mod heuristics;
mod iban;
mod jwt;
mod mask;
mod pattern;
mod pem;
mod polish;
mod prose;
mod resolve;
mod tokens;
mod url;

pub use finding::{Finding, Kind, Severity};

use finding::Candidate;

type Detector = fn(&str, &mut Vec<Candidate>);

const DETECTORS: [Detector; 11] = [
    pem::detect,
    tokens::detect,
    aws::detect,
    jwt::detect,
    url::detect,
    assignment::detect,
    prose::detect,
    card::detect,
    iban::detect,
    polish::detect_pesel,
    polish::detect_nip,
];

/// Returns masked findings, most severe first, then in order of appearance.
///
/// ```
/// assert!(ares_detect::scan("nothing to see here").is_empty());
/// ```
pub fn scan(text: &str) -> Vec<Finding> {
    let mut found = Vec::new();
    for detect in DETECTORS {
        detect(text, &mut found);
    }
    resolve::resolve(text, found)
}
