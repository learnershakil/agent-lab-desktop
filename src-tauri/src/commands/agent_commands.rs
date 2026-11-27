use tauri::{AppHandle, Runtime, State, Webview};

use crate::commands::ensure_trusted_webview;
use crate::error::AppResult;
use crate::models::agent::{AgentProfile, CreateAgentInput, UpdateAgentInput};
use crate::services::{agent_service, browser_service};
use crate::state::AppState;

#[tauri::command]
pub async fn list_agents<R: Runtime>(
    webview: Webview<R>,
    state: State<'_, AppState>,
) -> AppResult<Vec<AgentProfile>> {
    ensure_trusted_webview(&webview)?;
    agent_service::list_agents(&state.db, &state.paths)
}

#[tauri::command]
pub async fn create_agent<R: Runtime>(
    webview: Webview<R>,
    state: State<'_, AppState>,
    input: CreateAgentInput,
) -> AppResult<AgentProfile> {
    ensure_trusted_webview(&webview)?;
    agent_service::create_agent(&state.db, &state.paths, input)
}

#[tauri::command]
pub async fn update_agent<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    state: State<'_, AppState>,
    input: UpdateAgentInput,
) -> AppResult<AgentProfile> {
    ensure_trusted_webview(&webview)?;
    let updated = agent_service::update_agent(&state.db, &state.paths, input)?;
    browser_service::sync_open_sessions(&app, &state);
    Ok(updated)
}

#[tauri::command]
pub async fn reorder_agents<R: Runtime>(
    webview: Webview<R>,
    state: State<'_, AppState>,
    ordered_ids: Vec<String>,
) -> AppResult<Vec<AgentProfile>> {
    ensure_trusted_webview(&webview)?;
    agent_service::reorder_agents(&state.db, &state.paths, ordered_ids)
}

#[tauri::command]
pub async fn clear_agent_browser_data<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    state: State<'_, AppState>,
    agent_id: String,
) -> AppResult<()> {
    ensure_trusted_webview(&webview)?;
    browser_service::clear_agent_browser_data(&app, &state, &agent_id).await
}

#[tauri::command]
pub async fn delete_agent<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    state: State<'_, AppState>,
    agent_id: String,
) -> AppResult<()> {
    ensure_trusted_webview(&webview)?;
    browser_service::delete_agent(&app, &state, &agent_id).await
}
