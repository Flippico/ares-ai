mod alerts;
mod app;
mod claude;
mod commands;
mod config;
mod events;
mod files;
mod hook;
mod notice;
mod paths;
mod policy;
mod sessions;
mod skills;
mod tail;
mod usage;
mod watcher;

fn main() {
    let mode = std::env::args_os().nth(1);
    if mode.is_some_and(|mode| mode == "hook") {
        hook::run();
    } else {
        app::run();
    }
}
