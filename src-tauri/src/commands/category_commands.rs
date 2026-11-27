use tauri::{AppHandle, Runtime, State, Webview};

use crate::commands::ensure_trusted_webview;
use crate::error::AppResult;
use crate::models::category::{Category, CreateCategoryInput, UpdateCategoryInput};
use crate::services::{browser_service, category_service};
use crate::state::AppState;

#[tauri::command]
pub async fn list_categories<R: Runtime>(
    webview: Webview<R>,
    state: State<'_, AppState>,
) -> AppResult<Vec<Category>> {
    ensure_trusted_webview(&webview)?;
    category_service::list_categories(&state.db)
}

#[tauri::command]
pub async fn create_category<R: Runtime>(
    webview: Webview<R>,
    state: State<'_, AppState>,
    input: CreateCategoryInput,
) -> AppResult<Category> {
    ensure_trusted_webview(&webview)?;
    category_service::create_category(&state.db, input)
}

#[tauri::command]
pub async fn update_category<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    state: State<'_, AppState>,
    input: UpdateCategoryInput,
) -> AppResult<Category> {
    ensure_trusted_webview(&webview)?;
    let updated = category_service::update_category(&state.db, input)?;
    browser_service::sync_open_sessions(&app, &state);
    Ok(updated)
}

#[tauri::command]
pub async fn delete_category<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    state: State<'_, AppState>,
    category_id: String,
    reassign_to_category_id: Option<String>,
) -> AppResult<()> {
    ensure_trusted_webview(&webview)?;
    category_service::delete_category(&state.db, &category_id, reassign_to_category_id.as_deref())?;
    browser_service::sync_open_sessions(&app, &state);
    Ok(())
}
