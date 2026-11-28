pub mod browser;
pub mod commands;
pub mod error;
pub mod models;
pub mod repositories;
pub mod security;
pub mod services;
pub mod state;
pub mod utils;

use std::sync::Mutex;

use tauri::{
    LogicalPosition, LogicalSize, Manager, WebviewBuilder, WebviewUrl, WindowBuilder, WindowEvent,
};
use tracing_subscriber::EnvFilter;

use crate::browser::browser_manager;
use crate::browser::window_manager::WindowRegistry;
use crate::repositories::db::Database;
use crate::state::AppState;
use crate::utils::paths::AppPaths;

#[cfg_attr(mobile, mobile_entry_point)]
pub fn run() {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("agents_lab_desktop_lib=info,tauri=warn"));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .try_init();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let app_data_dir = app
                .path()
                .app_data_dir()
                .map_err(|e| format!("Failed to resolve Tauri app data directory: {e}"))?;

            let paths = AppPaths::initialize(app_data_dir)
                .map_err(|e| format!("Failed to initialize storage directories: {e}"))?;

            let db = Database::open(&paths.db_path)
                .map_err(|e| format!("Failed to initialize SQLite database: {e}"))?;

            tracing::info!(
                db_path = %paths.db_path.display(),
                profiles_dir = %paths.browser_profiles_dir.display(),
                "Agents Lab Desktop initialized"
            );

            app.manage(AppState {
                db,
                paths,
                windows: Mutex::new(WindowRegistry::default()),
            });

            // Single top-level desktop window using GtkFixed on Linux so child agent
            // WebViews (`agent-view-*`) can be attached, positioned, hidden, shown,
            // and exited inside the integrated right-side browser area.
            let initial_w = 1280.0;
            let initial_h = 840.0;
            let main_window = WindowBuilder::new(app, "main")
                .title("Agents Lab")
                .inner_size(initial_w, initial_h)
                .min_inner_size(940.0, 640.0)
                .build()
                .map_err(|e| format!("Failed to build main application window: {e}"))?;

            let main_webview = WebviewBuilder::new("main", WebviewUrl::App("index.html".into()))
                .background_color(tauri::window::Color(10, 10, 13, 255));

            let attached_main = main_window
                .add_child(
                    main_webview,
                    LogicalPosition::new(0.0, 0.0),
                    LogicalSize::new(initial_w, initial_h),
                )
                .map_err(|e| format!("Failed to attach trusted main UI webview: {e}"))?;

            browser_manager::init_linux_overlay_host(&attached_main)?;

            let app_handle = app.handle().clone();
            let win_clone = main_window.clone();
            main_window.on_window_event(move |event| match event {
                WindowEvent::Resized(physical) => {
                    let scale = win_clone.scale_factor().unwrap_or(1.0);
                    let logical = physical.to_logical::<f64>(scale);
                    browser_manager::handle_main_window_resized(
                        &app_handle,
                        logical.width,
                        logical.height,
                    );
                }
                WindowEvent::Destroyed => {
                    if let Ok(mut reg) = app_handle.state::<AppState>().windows.lock() {
                        for id in reg.open_agent_ids() {
                            reg.remove(&id);
                        }
                    }
                }
                _ => {}
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::agent_commands::list_agents,
            commands::agent_commands::create_agent,
            commands::agent_commands::update_agent,
            commands::agent_commands::reorder_agents,
            commands::agent_commands::clear_agent_browser_data,
            commands::agent_commands::delete_agent,
            commands::category_commands::list_categories,
            commands::category_commands::create_category,
            commands::category_commands::update_category,
            commands::category_commands::delete_category,
            commands::settings_commands::get_settings,
            commands::settings_commands::update_settings,
            commands::settings_commands::clear_all_browser_data,
            commands::settings_commands::get_engine_diagnostics,
            commands::browser_commands::open_agent_browser,
            commands::browser_commands::exit_agent_browser,
            commands::browser_commands::set_active_agent_overview,
            commands::browser_commands::get_workspace_sessions,
            commands::browser_commands::get_browser_session_info,
            commands::browser_commands::browser_navigate_back,
            commands::browser_commands::browser_navigate_forward,
            commands::browser_commands::browser_reload,
            commands::browser_commands::browser_reload_active,
            commands::browser_commands::browser_load_destination,
            commands::browser_commands::browser_set_host_bounds,
            commands::browser_commands::get_agent_storage_stats,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Agents Lab Desktop");
}
