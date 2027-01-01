//! Ares AI for macOS. One binary is both the app with its window and menu bar icon, and the hook
//! that the AI coding tools call with each prompt and tool call. The first argument says which.

mod account;
mod alerts;
mod app;
mod apps;
mod claude;
mod commands;
mod config;
mod conversations;
mod counter;
mod done;
mod events;
mod files;
mod hook;
mod json;
mod menu_bar;
mod notice;
mod paths;
mod policy;
mod ps;
mod real;
mod reveal;
mod sessions;
mod skills;
mod tail;
mod tokens;
mod traffic;
mod update;
mod usage;
mod watcher;

use std::path::Path;

use apps::AppId;

fn main() {
    let mut args = std::env::args_os().skip(1);
    match (args.next(), args.next()) {
        (Some(mode), app) if mode == "hook" => {
            // Settings from when Ares AI only supported Claude Code name none.
            let app = app.map_or(Some(AppId::Claude), |app| AppId::from_id(app.to_str()?));
            if let Some(app) = app {
                hook::run(app);
            }
        }
        (Some(mode), Some(folder)) if mode == "scan" => {
            let _ = skills::developer::run(Path::new(&folder));
        }
        (Some(mode), None) if mode == update::TAKE_KEY => update::take_key(),
        _ => app::run(),
    }
}
