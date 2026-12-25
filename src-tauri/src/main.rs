mod account;
mod alerts;
mod app;
mod apps;
mod claude;
mod commands;
mod config;
mod done;
mod events;
mod files;
mod hook;
mod menu_bar;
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

use apps::AppId;

fn main() {
    let mut args = std::env::args_os().skip(1);
    match (args.next(), args.next()) {
        (Some(mode), app) if mode == "hook" => {
            // Settings from before the other apps name none.
            let app = app.map_or(Some(AppId::Claude), |app| AppId::from_id(app.to_str()?));
            if let Some(app) = app {
                hook::run(app);
            }
        }
        (Some(mode), Some(folder)) if mode == "scan" => {
            let _ = skills::developer::run(Path::new(&folder));
        }
        _ => app::run(),
    }
}
