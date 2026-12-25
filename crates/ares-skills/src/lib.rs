//! Reads one skill: its files, their checksum and what looks dangerous in them. No settings and
//! no network.

mod checksum;
mod compare;
mod excerpt;
mod exfiltration;
mod finding;
mod folder;
mod frontmatter;
mod hidden;
mod links;
mod lookalike;
mod mild;
mod phrases;
mod rating;
mod scan;

pub use checksum::{Hash, checksum};
pub use compare::{Change, ChangeKind, compare};
pub use excerpt::excerpt;
pub use finding::{Finding, Rule, Severity};
pub use folder::{File, FileKind, Listing, Unchecked, list_file, list_folder};
pub use frontmatter::skill_name;
pub use lookalike::lookalikes;
pub use rating::{Level, Rating};
pub use scan::{Report, scan};

/// Goes up when the rules change, so that stored findings are not used again.
pub const RULES_VERSION: u32 = 3;
