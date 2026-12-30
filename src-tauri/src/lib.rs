mod ai_engine;
mod automation_agent;
mod dwm_theme;
mod system_bridge;
mod takeover_guard;
mod window_manager;

use std::sync::Arc;
use system_bridge::TelemetryState;
use takeover_guard::TakeoverState;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let takeover_state = Arc::new(TakeoverState::new());
    let telemetry_state = TelemetryState::new();
    let watcher_state = takeover_state.clone();

    tauri::Builder::default()
        .manage(takeover_state)
        .manage(telemetry_state)
        .setup(move |app| {
            let handle = app.handle().clone();
            takeover_guard::spawn_human_override_watcher(watcher_state, handle);

            // Reserve Windows workarea margins (top 40px / bottom 90px) so maximized native apps
            // never overlap Aether OS Menu Bar or Spatial Dock.
            window_manager::reserve_desktop_workarea();

            #[cfg(target_os = "windows")]
            if let Some(main_win) = app.get_webview_window("main") {
                if let Ok(hwnd) = main_win.hwnd() {
                    window_manager::pin_backdrop_to_bottom(hwnd.0 as isize);
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            system_bridge::get_system_telemetry,
            system_bridge::launch_app,
            system_bridge::winget_install,
            system_bridge::system_power_action,
            system_bridge::list_desktop_files,
            system_bridge::create_desktop_folder,
            system_bridge::scan_installed_apps,
            system_bridge::read_clipboard_text,
            window_manager::list_native_windows,
            window_manager::focus_native_window,
            window_manager::tile_native_windows,
            ai_engine::save_ai_config,
            ai_engine::load_ai_config,
            ai_engine::dispatch_ai_command,
            automation_agent::run_ai_agent_task,
            automation_agent::cancel_ai_agent_task,
            automation_agent::execute_approved_action,
            automation_agent::undo_last_organize,
            dwm_theme::set_dwm_unified,
            takeover_guard::set_ai_takeover,
            takeover_guard::get_ai_takeover
        ])
        .run(tauri::generate_context!())
        .expect("error while running Aether OS Desktop Shell");
}
