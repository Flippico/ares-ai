use std::collections::BTreeMap;
use std::path::Path;

use ares_account::{Approvals, SkillRating, Status};
use ares_skills::{Level, Rating};

use super::{Ratings, approvals};
use crate::config;

/// The list that the service sent, as saved on this Mac. Without one, every skill is unknown.
pub fn load(data: &Path) -> Ratings {
    let known = ares_account::known_skills(data).into_iter();
    known
        .map(|(checksum, rating)| (checksum, convert(rating)))
        .collect()
}

/// How many users have approved a skill, by its checksum.
pub fn users(data: &Path) -> BTreeMap<String, u64> {
    ares_account::skill_approvals(data)
}

/// The approvals that the service may count.
pub fn to_share(data: &Path) -> Approvals {
    match (config::load(data), approvals::load(data)) {
        (Ok(config), _) if !config.share_approvals => Approvals::TakeBack,
        (Ok(_), Ok(all)) => {
            let checksums = all.into_values().map(|approval| approval.checksum);
            Approvals::Count(checksums.collect())
        }
        _ => Approvals::Unknown,
    }
}

fn convert(rating: SkillRating) -> Rating {
    Rating {
        level: match rating.status {
            Status::Malicious => Level::Malicious,
            Status::Suspicious => Level::Suspicious,
            Status::Safe => Level::Safe,
        },
        reason: rating.reason,
        is_from_ai: rating.is_from_ai,
    }
}
