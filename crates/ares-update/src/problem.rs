/// Why an update was not installed. The old version is still in its place then.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Problem {
    #[error("The update could not be downloaded.")]
    Download,
    #[error("The update is not a newer version with a valid signature.")]
    NotValid,
    #[error("Ares AI may not change the folder that it is in.")]
    NotWritable,
    #[error("The key of this Mac could not be passed to the new version.")]
    KeyNotMoved,
    #[error("The update could not be installed.")]
    Install,
}

impl Problem {
    /// The name that the service knows.
    pub fn code(self) -> &'static str {
        match self {
            Self::Download => "download_failed",
            Self::NotValid => "not_valid",
            Self::NotWritable => "not_writable",
            Self::KeyNotMoved => "key_not_moved",
            Self::Install => "install_failed",
        }
    }
}
