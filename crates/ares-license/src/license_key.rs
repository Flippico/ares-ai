use std::fmt;

/// The license key. Only its last group is meant for the screen.
#[derive(Clone, PartialEq, Eq)]
pub struct LicenseKey(String);

impl LicenseKey {
    pub(crate) fn new(text: String) -> Self {
        Self(text)
    }

    pub fn expose(&self) -> &str {
        &self.0
    }

    /// The last group. `None` for a key that has only one.
    pub fn hint(&self) -> Option<&str> {
        self.0.rsplit_once('-').map(|(_, last)| last)
    }
}

impl fmt::Debug for LicenseKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("LicenseKey")
    }
}
