use std::sync::Mutex;

use crate::browser::window_manager::WindowRegistry;
use crate::repositories::db::Database;
use crate::utils::paths::AppPaths;

/// Shared Tauri managed application state.
pub struct AppState {
    pub db: Database,
    pub paths: AppPaths,
    pub windows: Mutex<WindowRegistry>,
}
