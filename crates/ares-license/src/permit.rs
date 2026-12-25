use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::{Decision, License, Store, device, is_checked, service_key};

const WARN_BEFORE: i64 = 7 * 24 * 60 * 60;

/// The parts of Ares AI that a license can leave out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Feature {
    PromptCheck,
    PromptBlocking,
    Masking,
    LocalProxy,
    SkillScanner,
    Permits,
    Receipts,
}

impl Feature {
    pub const ALL: [Self; 7] = [
        Self::PromptCheck,
        Self::PromptBlocking,
        Self::Masking,
        Self::LocalProxy,
        Self::SkillScanner,
        Self::Permits,
        Self::Receipts,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::PromptCheck => "prompt_check",
            Self::PromptBlocking => "prompt_blocking",
            Self::Masking => "masking",
            Self::LocalProxy => "local_proxy",
            Self::SkillScanner => "skill_scanner",
            Self::Permits => "permits",
            Self::Receipts => "receipts",
        }
    }
}

/// What Ares AI may do now. Reading it once answers every question of one tool call.
#[derive(Debug, Clone)]
pub struct Permit {
    pub decision: Decision,
    pub license: Option<License>,
    /// The time that counted, which never goes back.
    pub time: i64,
}

impl Permit {
    pub fn allows(&self, feature: Feature) -> bool {
        let is_listed = |license: &License| license.features.iter().any(|f| f == feature.name());
        match self.decision {
            Decision::NotChecked => true,
            Decision::Allowed => self.license.as_ref().is_some_and(is_listed),
            _ => false,
        }
    }

    /// The moment when protection stops because Ares AI could not connect, in the last seven days
    /// before it. `None` when connecting wouldn't help, because the license itself ends earlier.
    pub fn connect_before(&self) -> Option<i64> {
        let license = self.license.as_ref()?;
        let end = license.check_again_before;
        let ends_earlier = license.ends_at.is_some_and(|own| own <= end);
        let is_near = end - self.time <= WARN_BEFORE;
        let is_useful = self.decision == Decision::Allowed && !ends_earlier;
        (is_useful && is_near).then_some(end)
    }
}

impl From<Decision> for Permit {
    fn from(decision: Decision) -> Self {
        Self {
            decision,
            license: None,
            time: 0,
        }
    }
}

/// Reads the license in the data folder. Never uses the network.
pub fn permit(dir: &Path) -> Permit {
    if !is_checked() {
        return Decision::NotChecked.into();
    }
    let Some(key) = service_key() else {
        return Decision::Damaged.into();
    };
    match device::device_id(dir) {
        Ok(Some(id)) => Store::new(dir, key, &id).permit(now()),
        Ok(None) => Decision::NoLicense.into(),
        Err(_) => Decision::Damaged.into(),
    }
}

/// Whether Ares AI may run now, and why not.
pub fn may_run(dir: &Path) -> Decision {
    permit(dir).decision
}

/// Whether one part of it may run now.
pub fn may_use(dir: &Path, feature: Feature) -> bool {
    permit(dir).allows(feature)
}

pub fn now() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |time| time.as_secs().cast_signed())
}
