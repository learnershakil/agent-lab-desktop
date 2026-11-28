use serde::Serialize;
use tauri::{AppHandle, Runtime, State, Webview};

use crate::browser::browser_events::{
    HostBounds, OpenAgentSessionPayload, WorkspaceSessionsSnapshot,
};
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
) -> AppResult<OpenAgentSessionPayload> {
    ensure_trusted_webview(&webview)?;
    browser_service::open_agent(&app, &state, &agent_id).await
}

#[tauri::command]
pub async fn exit_agent_browser<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    state: State<'_, AppState>,
    agent_id: String,
) -> AppResult<WorkspaceSessionsSnapshot> {
    ensure_trusted_webview(&webview)?;
    browser_service::exit_agent(&app, &state, &agent_id).await
}

#[tauri::command]
pub async fn set_active_agent_overview<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    state: State<'_, AppState>,
) -> AppResult<WorkspaceSessionsSnapshot> {
    ensure_trusted_webview(&webview)?;
    browser_manager::show_all_agents_overview(&app, &state)
}

#[tauri::command]
pub async fn get_workspace_sessions<R: Runtime>(
    webview: Webview<R>,
    state: State<'_, AppState>,
) -> AppResult<WorkspaceSessionsSnapshot> {
    ensure_trusted_webview(&webview)?;
    let reg = state
        .windows
        .lock()
        .map_err(|_| AppError::Internal("WebView registry poisoned".into()))?;
    Ok(reg.snapshot())
}

#[tauri::command]
pub async fn get_browser_session_info<R: Runtime>(
    webview: Webview<R>,
    state: State<'_, AppState>,
    agent_id: String,
) -> AppResult<OpenAgentSessionPayload> {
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
            .map_err(|_| AppError::Internal("WebView registry poisoned".into()))?;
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
pub async fn browser_set_host_bounds<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    state: State<'_, AppState>,
    bounds: HostBounds,
) -> AppResult<()> {
    ensure_trusted_webview(&webview)?;
    browser_manager::set_host_bounds(&app, &state, bounds)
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
