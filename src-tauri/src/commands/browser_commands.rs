use serde::Serialize;
use tauri::{AppHandle, Runtime, State, Webview};

use crate::browser::browser_events::BrowserSessionInfo;
use crate::browser::{browser_manager, profile_manager};
use crate::commands::ensure_trusted_webview;
use crate::error::{AppError, AppResult};
use crate::services::{agent_service, browser_service};
use crate::state::AppState;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentStorageStats {
    pub storage_key: String,
    pub profile_dir: String,
    pub disk_size_bytes: u64,
    pub file_count: usize,
}

#[tauri::command]
pub async fn open_agent_browser<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    state: State<'_, AppState>,
    agent_id: String,
) -> AppResult<BrowserSessionInfo> {
    ensure_trusted_webview(&webview)?;
    browser_service::open_agent(&app, &state, &agent_id).await
}

#[tauri::command]
pub async fn list_open_agent_ids<R: Runtime>(
    webview: Webview<R>,
    state: State<'_, AppState>,
) -> AppResult<Vec<String>> {
    ensure_trusted_webview(&webview)?;
    let reg = state
        .windows
        .lock()
        .map_err(|_| AppError::Internal("Window registry poisoned".into()))?;
    Ok(reg.open_agent_ids())
}

#[tauri::command]
pub async fn get_browser_session_info<R: Runtime>(
    webview: Webview<R>,
    state: State<'_, AppState>,
    agent_id: String,
) -> AppResult<BrowserSessionInfo> {
    ensure_trusted_webview(&webview)?;
    browser_service::get_open_session_info(&state, &agent_id)
}

#[tauri::command]
pub async fn browser_navigate_back<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    state: State<'_, AppState>,
    agent_id: String,
) -> AppResult<()> {
    ensure_trusted_webview(&webview)?;
    browser_manager::navigate_back(&app, &state, &agent_id)
}

#[tauri::command]
pub async fn browser_navigate_forward<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    state: State<'_, AppState>,
    agent_id: String,
) -> AppResult<()> {
    ensure_trusted_webview(&webview)?;
    browser_manager::navigate_forward(&app, &state, &agent_id)
}

#[tauri::command]
pub async fn browser_reload<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    state: State<'_, AppState>,
    agent_id: String,
) -> AppResult<()> {
    ensure_trusted_webview(&webview)?;
    browser_manager::reload_agent_view(&app, &state, &agent_id)
}

#[tauri::command]
pub async fn browser_reload_active<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    state: State<'_, AppState>,
) -> AppResult<()> {
    ensure_trusted_webview(&webview)?;
    let active_id = {
        let reg = state
            .windows
            .lock()
            .map_err(|_| AppError::Internal("Window registry poisoned".into()))?;
        reg.active_agent_id().map(str::to_string)
    };
    if let Some(id) = active_id {
        browser_manager::reload_agent_view(&app, &state, &id)?;
    }
    Ok(())
}

#[tauri::command]
pub async fn browser_load_destination<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    state: State<'_, AppState>,
    agent_id: String,
    url: String,
) -> AppResult<()> {
    ensure_trusted_webview(&webview)?;
    browser_manager::load_url_in_open_agent(&app, &state, &agent_id, &url)
}

#[tauri::command]
pub async fn browser_set_chrome_height<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    state: State<'_, AppState>,
    agent_id: String,
    height: f64,
) -> AppResult<()> {
    ensure_trusted_webview(&webview)?;
    browser_manager::set_chrome_height(&app, &state, &agent_id, height)
}

#[tauri::command]
pub async fn close_agent_browser<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    state: State<'_, AppState>,
    agent_id: String,
) -> AppResult<()> {
    ensure_trusted_webview(&webview)?;
    browser_manager::close_agent_window_and_wait(&app, &state, &agent_id).await
}

#[tauri::command]
pub async fn get_agent_storage_stats<R: Runtime>(
    webview: Webview<R>,
    state: State<'_, AppState>,
    agent_id: String,
) -> AppResult<AgentStorageStats> {
    ensure_trusted_webview(&webview)?;
    let agent = agent_service::get_agent(&state.db, &state.paths, &agent_id)?;
    let dir = state.paths.resolve_profile_dir(&agent.storage_key)?;
    let (disk_size_bytes, file_count) = profile_manager::profile_disk_stats(&dir);
    Ok(AgentStorageStats {
        storage_key: agent.storage_key,
        profile_dir: dir.to_string_lossy().to_string(),
        disk_size_bytes,
        file_count,
    })
}
