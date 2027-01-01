use tauri::{ActivationPolicy, AppHandle, Manager, RunEvent, Window, WindowEvent};

use crate::account::Accounts;
use crate::conversations::Cache;
use crate::policy::Places;
use crate::skills::{self, Library};
use crate::traffic::Traffic;
use crate::{account, commands, menu_bar, paths, sessions, update, watcher};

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
        .manage(Cache::default())
        .manage(Traffic::default())
        .manage(menu_bar::Meter::default())
        .invoke_handler(tauri::generate_handler![
            commands::get_status,
            commands::set_protection,
            commands::list_apps,
            commands::set_app_protection,
            commands::show_app_settings,
            commands::set_blocking,
            commands::set_masking,
            commands::set_replaces,
            commands::set_real,
            commands::forget_real_values,
            commands::count_replaced,
            commands::set_messages,
            commands::get_policy,
            commands::set_policy_enabled,
            commands::set_choice,
            commands::reset_damaged,
            commands::list_skills,
            commands::open_skills,
            commands::scan_skills,
            commands::get_skill,
            commands::read_skill_file,
            commands::approve_skills,
            commands::set_skill_mode,
            commands::set_skill_checks,
            commands::set_share_approvals,
            commands::turn_off_skill,
            commands::get_traffic,
            commands::list_sessions,
            commands::list_sent,
            commands::read_sent,
            commands::list_alerts,
            commands::reveal_values,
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
            menu_bar::create(app.handle())?;
            account::startup::repair(app.handle());
            let was_hidden = update::finish(app.handle());
            let dir = paths::data_dir();
            account::start(app.handle(), dir.as_deref())?;
            if let Some(dir) = dir {
                sessions::clean(&dir);
                if let Some(places) = Places::current(&dir) {
                    skills::spawn(app.handle().clone(), places)?;
                }
                if let Some(places) = Places::current(&dir) {
                    menu_bar::spawn(app.handle().clone(), places)?;
                }
                watcher::spawn(app.handle().clone(), dir)?;
            }
            match was_hidden.unwrap_or_else(account::startup::was_started_at_login) {
                true => show_in_dock(app.handle(), false),
                false => show_main_window(app.handle()),
            }
            Ok(())
        })
        .on_window_event(on_window_event)
        .build(tauri::generate_context!())
        .expect("Ares AI could not start")
        .run(|app, event| {
            if let RunEvent::Reopen { .. } = event {
                show_main_window(app);
            }
        });
}

pub fn is_main_window_open(app: &AppHandle) -> bool {
    let window = app.get_webview_window(MAIN_WINDOW);
    window.is_some_and(|window| window.is_visible().unwrap_or_default())
}

pub fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
        show_in_dock(app, true);
        fill_screen(&window.as_ref().window());
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

/// Without its window, Ares AI is only in the menu bar.
fn show_in_dock(app: &AppHandle, is_shown: bool) {
    let policy = match is_shown {
        true => ActivationPolicy::Regular,
        false => ActivationPolicy::Accessory,
    };
    let _ = app.set_activation_policy(policy);
}

/// The window always has the size of the screen, without the menu bar and the Dock.
fn fill_screen(window: &Window) {
    let Ok(Some(monitor)) = window.current_monitor() else {
        return;
    };
    let area = monitor.work_area();
    if window.outer_size().ok() != Some(area.size) {
        let _ = window.set_size(area.size);
    }
    if window.outer_position().ok() != Some(area.position) {
        let _ = window.set_position(area.position);
    }
}

fn on_window_event(window: &Window, event: &WindowEvent) {
    match event {
        // Hides instead of closing, because the menu bar opens it again.
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            let _ = window.hide();
            show_in_dock(window.app_handle(), false);
        }
        // The user may have connected another screen, or moved the Dock.
        WindowEvent::Focused(true) | WindowEvent::ScaleFactorChanged { .. } => fill_screen(window),
        _ => {}
    }
}
