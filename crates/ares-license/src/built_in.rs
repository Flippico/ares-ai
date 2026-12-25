use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::{Decision, PublicKey, Store};

const URL: Option<&str> = option_env!("ARES_BUILT_IN_URL");
const KEY: Option<&str> = option_env!("ARES_BUILT_IN_KEY");

/// Whether this build has the settings of the service. A build without them runs unchecked.
pub fn is_checked() -> bool {
    KEY.is_some()
}

pub fn service_url() -> Option<&'static str> {
    URL
}

pub fn service_key() -> Option<PublicKey> {
    PublicKey::from_base64(KEY?)
}

/// Whether Ares AI may run now. `device_id` is the id that the service gave to this Mac, and
/// `None` before the first sign-in.
pub fn may_run(dir: &Path, device_id: Option<&str>) -> Decision {
    if !is_checked() {
        return Decision::NotChecked;
    }
    let Some(key) = service_key() else {
        return Decision::Damaged;
    };
    match device_id {
        Some(device_id) => Store::new(dir, key, device_id).decide(now()),
        None => Decision::NoLicense,
    }
}

fn now() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |time| time.as_secs().cast_signed())
}
