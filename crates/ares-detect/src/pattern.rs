use std::sync::OnceLock;

use regex::{Match, Regex};

/// A regex compiled once, on first use. The unit tests of each detector prove that it compiles.
pub(crate) struct Pattern {
    source: &'static str,
    regex: OnceLock<Option<Regex>>,
}

impl Pattern {
    pub(crate) const fn new(source: &'static str) -> Self {
        Self {
            source,
            regex: OnceLock::new(),
        }
    }

    pub(crate) fn get(&self) -> Option<&Regex> {
        let compile = || Regex::new(self.source).ok();
        self.regex.get_or_init(compile).as_ref()
    }

    pub(crate) fn matches<'t>(&'static self, text: &'t str) -> impl Iterator<Item = Match<'t>> {
        let regex = self.get();
        regex.into_iter().flat_map(move |r| r.find_iter(text))
    }
}
