use std::io;

use ares_license::SaveError;

/// Why the service could not be used. No message repeats an answer, a token or a key.
#[derive(Debug, thiserror::Error)]
pub enum Failure {
    #[error("The service of Ares AI can't be reached.")]
    Offline,
    #[error("The service of Ares AI answered with an error ({status}).")]
    Refused { status: u16, code: String },
    #[error("The service of Ares AI sent an answer that can't be read.")]
    Unreadable,
    #[error("The service sent a license that doesn't count: {0}.")]
    License(SaveError),
    #[error("This Mac is not signed in.")]
    SignedOut,
    #[error("This Mac was removed from the license.")]
    Removed,
    #[error("Your license is suspended, so another key can't replace it.")]
    Suspended,
    #[error("Sign-in isn't available in this version yet.")]
    NoSignIn,
    #[error("Use a name with 1 to 80 characters, without < or >.")]
    BadName,
    #[error("The sign-in was cancelled.")]
    Cancelled,
    #[error("The Keychain could not be used ({0}).")]
    Keychain(i32),
    #[error("Ares AI could not access its data folder: {0}")]
    Io(#[from] io::Error),
}

impl Failure {
    pub(crate) fn is(&self, expected: u16, name: &str) -> bool {
        matches!(self, Self::Refused { status, code } if *status == expected && code == name)
    }

    /// The service wants a license key before it gives this user a license.
    pub fn needs_key(&self) -> bool {
        self.is(403, "key_required")
    }

    /// The license has no place for another Mac.
    pub fn needs_room(&self) -> bool {
        self.is(429, "limit_reached")
    }
}

impl From<SaveError> for Failure {
    fn from(error: SaveError) -> Self {
        match error {
            SaveError::Io(error) => Self::Io(error),
            other => Self::License(other),
        }
    }
}
