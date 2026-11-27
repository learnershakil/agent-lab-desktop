use tauri::{AppHandle, Runtime, State, Webview};

use crate::commands::ensure_trusted_webview;
use crate::error::AppResult;
use crate::models::settings::{AppSettings, EngineDiagnostics, UpdateSettingsInput};
use crate::services::{browser_service, settings_service};
use crate::state::AppState;

#[tauri::command]
pub async fn get_settings<R: Runtime>(
    webview: Webview<R>,
    state: State<'_, AppState>,
) -> AppResult<AppSettings> {
    ensure_trusted_webview(&webview)?;
    settings_service::get_settings(&state.db, &state.paths)
}

#[tauri::command]
pub async fn update_settings<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    state: State<'_, AppState>,
    input: UpdateSettingsInput,
) -> AppResult<AppSettings> {
    ensure_trusted_webview(&webview)?;
    let updated = settings_service::update_settings(&state.db, &state.paths, input)?;
    browser_service::sync_open_sessions(&app, &state);
    Ok(updated)
}

#[tauri::command]
pub async fn clear_all_browser_data<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    state: State<'_, AppState>,
) -> AppResult<()> {
    ensure_trusted_webview(&webview)?;
    browser_service::clear_all_browser_data(&app, &state).await
}

#[tauri::command]
pub async fn get_engine_diagnostics<R: Runtime>(
    webview: Webview<R>,
    state: State<'_, AppState>,
) -> AppResult<EngineDiagnostics> {
    ensure_trusted_webview(&webview)?;
    browser_service::get_engine_diagnostics(&state)
}
