use crate::PublicKey;

const URL: Option<&str> = option_env!("ARES_BUILT_IN_URL");
const KEY: Option<&str> = option_env!("ARES_BUILT_IN_KEY");
const LINK_HOST: Option<&str> = option_env!("ARES_BUILT_IN_LINK_HOST");

/// Whether this build has the settings of the service. Only a test build has none, and runs unchecked.
pub fn is_checked() -> bool {
    KEY.is_some()
}

pub fn service_url() -> Option<&'static str> {
    URL
}

pub fn service_key() -> Option<PublicKey> {
    PublicKey::from_base64(KEY?)
}

/// The domain whose pages the app may open, with its subdomains.
pub fn link_host() -> Option<&'static str> {
    LINK_HOST
}
