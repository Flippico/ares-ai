//! Finds credentials and personal data in text, without any I/O.

mod assignment;
mod aws;
mod card;
mod code;
mod dummy;
mod finding;
mod heuristics;
mod iban;
mod jwt;
mod leads;
mod locate;
mod mask;
mod pattern;
mod pem;
mod polish;
mod prose;
mod resolve;
mod services;
mod tokens;
mod url;

pub use finding::{Finding, Kind, Severity};
pub use locate::Location;

use finding::Candidate;

type Detector = fn(&str, &mut Vec<Candidate>);

const DETECTORS: [Detector; 12] = [
    pem::detect,
    tokens::detect,
    services::detect,
    aws::detect,
    jwt::detect,
    url::detect,
    detect_named,
    leads::detect,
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
    resolve::resolve(text, detect(text))
}

/// Returns the place of every sensitive value, repeated ones too, in order of appearance.
/// Places never overlap. For a URL with a password, it is the place of the password.
///
/// ```
/// let text = "https://bob:k9Zt4q@host.dev";
/// let found = ares_detect::locate(text);
/// assert_eq!(found[0].value(text), "k9Zt4q");
/// ```
pub fn locate(text: &str) -> Vec<Location> {
    locate::locate(text, detect(text))
}

fn detect(text: &str) -> Vec<Candidate> {
    let mut found = Vec::new();
    for detect in DETECTORS {
        detect(text, &mut found);
    }
    found.retain(|candidate| !dummy::is_dummy(candidate.kind, &text[candidate.value.clone()]));
    found
}

fn detect_named(text: &str, out: &mut Vec<Candidate>) {
    for name_end in assignment::name_ends(text) {
        let assigned = assignment::find_value(text, name_end);
        let mentioned = prose::find_value(text, name_end);
        let spans = assigned.into_iter().chain(mentioned);
        out.extend(spans.map(|span| Candidate::new(Kind::GenericSecret, span)));
    }
}
