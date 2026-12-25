mod account;
mod alerts;
mod app;
mod claude;
mod commands;
mod config;
mod done;
mod events;
mod files;
mod hook;
mod notice;
mod paths;
mod policy;
mod sessions;
mod skills;
mod tail;
mod tokens;
mod usage;
mod watcher;

use std::path::Path;

fn main() {
    let mut args = std::env::args_os().skip(1);
    match (args.next(), args.next()) {
        (Some(mode), _) if mode == "hook" => hook::run(),
        (Some(mode), Some(folder)) if mode == "scan" => {
            let _ = skills::developer::run(Path::new(&folder));
        }
        _ => app::run(),
    }
}
