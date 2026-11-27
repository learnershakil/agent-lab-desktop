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

use tauri::Manager;
use tracing_subscriber::EnvFilter;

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
            commands::browser_commands::list_open_agent_ids,
            commands::browser_commands::get_browser_session_info,
            commands::browser_commands::browser_navigate_back,
            commands::browser_commands::browser_navigate_forward,
            commands::browser_commands::browser_reload,
            commands::browser_commands::browser_reload_active,
            commands::browser_commands::browser_load_destination,
            commands::browser_commands::browser_set_chrome_height,
            commands::browser_commands::close_agent_browser,
            commands::browser_commands::get_agent_storage_stats,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Agents Lab Desktop");
}
