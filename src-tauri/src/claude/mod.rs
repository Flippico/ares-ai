mod overrides;
pub mod store;

use std::path::Path;

use serde_json::Value;

use crate::apps::{self, Error};
pub use overrides::Overrides;

const SETTINGS_FILE: &str = "settings.json";

/// The choices of the user about which skills Claude Code shows.
pub fn overrides(dir: &Path) -> Result<Option<Overrides>, Error> {
    overrides::read(&apps::read(&dir.join(SETTINGS_FILE))?)
}

/// Sets or removes choices. An empty list is removed too, unless `keeps_list` is set.
pub fn set_overrides(
    dir: &Path,
    changes: &[(String, Option<Value>)],
    keeps_list: bool,
) -> Result<(), Error> {
    apps::update(&dir.join(SETTINGS_FILE), |settings| {
        overrides::change(settings, changes, keeps_list)
    })
}
