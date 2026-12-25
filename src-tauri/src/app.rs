use tauri::menu::MenuBuilder;
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, RunEvent, Window, WindowEvent};

use crate::account::Accounts;
use crate::policy::Places;
use crate::skills::{self, Library};
use crate::{account, commands, paths, sessions, watcher};

const MAIN_WINDOW: &str = "main";

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            show_main_window(app);
        }))
        .plugin(tauri_plugin_notification::init())
        .plugin(account::startup::plugin())
        .manage(Library::default())
        .manage(Accounts::default())
        .invoke_handler(tauri::generate_handler![
            commands::get_status,
            commands::set_protection,
            commands::list_apps,
            commands::set_app_protection,
            commands::show_app_settings,
            commands::set_blocking,
            commands::set_masking,
            commands::get_policy,
            commands::set_policy_enabled,
            commands::set_choice,
            commands::reset_damaged,
            commands::list_skills,
            commands::open_skills,
            commands::scan_skills,
            commands::get_skill,
            commands::approve_skills,
            commands::set_skill_mode,
            commands::set_skill_checks,
            commands::turn_off_skill,
            commands::list_alerts,
            commands::clear_alerts,
            commands::mark_alerts_done,
            commands::token_pages,
            commands::open_token_page,
            commands::check_text,
            account::commands::get_account,
            account::commands::start_sign_in,
            account::commands::cancel_sign_in,
            account::commands::enter_license_key,
            account::commands::refresh_license,
            account::commands::remove_mac,
            account::commands::set_device_name,
            account::commands::sign_out,
            account::commands::copy_license_key,
            account::commands::open_renew_page,
            account::commands::open_support_page,
            account::startup::get_startup,
            account::startup::set_startup,
        ])
        .setup(|app| {
            create_tray(app.handle())?;
            account::startup::repair(app.handle());
            let dir = paths::data_dir();
            account::start(app.handle(), dir.as_deref())?;
            if let Some(dir) = dir {
                sessions::clean(&dir);
                if let Some(places) = Places::current(&dir) {
                    skills::spawn(app.handle().clone(), places)?;
                }
                watcher::spawn(app.handle().clone(), dir)?;
            }
            if !account::startup::was_started_at_login() {
                show_main_window(app.handle());
            }
            Ok(())
        })
        .on_window_event(hide_instead_of_closing)
        .build(tauri::generate_context!())
        .expect("Ares AI could not start")
        .run(|app, event| {
            if let RunEvent::Reopen { .. } = event {
                show_main_window(app);
            }
        });
}

fn create_tray(app: &AppHandle) -> tauri::Result<()> {
    let menu = MenuBuilder::new(app)
        .text("open", "Open")
        .text("quit", "Quit")
        .build()?;
    TrayIconBuilder::new()
        .icon_templated(tauri::include_image!("icons/tray.png"))
        .tooltip("Ares AI")
        .menu(&menu)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show_main_window(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .build(app)?;
    Ok(())
}

fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn hide_instead_of_closing(window: &Window, event: &WindowEvent) {
    if let WindowEvent::CloseRequested { api, .. } = event {
        api.prevent_close();
        let _ = window.hide();
    }
}
