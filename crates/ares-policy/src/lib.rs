//! Rules for the tools and skills of AI coding tools, without any I/O.

mod command;
mod path;
mod rules;
mod shell;
mod target;

pub use command::{Commands, Program};
pub use path::{expand, is_inside, shorten};
pub use rules::{Active, Decision, Rules};
pub use target::{Choice, InvalidName, Rule, Target, TargetKind};
