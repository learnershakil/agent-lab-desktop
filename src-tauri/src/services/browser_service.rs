use tauri::{AppHandle, Runtime};

use crate::browser::browser_events::BrowserSessionInfo;
use crate::browser::{browser_manager, profile_manager};
use crate::error::AppResult;
use crate::models::settings::EngineDiagnostics;
use crate::services::{agent_service, category_service, settings_service};
use crate::state::AppState;

/// Opens an agent's isolated browser window (or focuses it if already open) and
/// updates `last_opened_at`.
pub async fn open_agent<R: Runtime>(
    app: &AppHandle<R>,
    state: &AppState,
    agent_id: &str,
) -> AppResult<BrowserSessionInfo> {
    let agent = agent_service::get_agent(&state.db, &state.paths, agent_id)?;
    let category = category_service::get_category(&state.db, &agent.category_id)?;
    let settings = settings_service::get_settings(&state.db, &state.paths)?;

    agent_service::mark_agent_opened(&state.db, agent_id)?;
    let updated_agent = agent_service::get_agent(&state.db, &state.paths, agent_id)?;

    browser_manager::open_or_focus_agent_window(app, state, updated_agent, category, settings).await
}

pub fn get_open_session_info(state: &AppState, agent_id: &str) -> AppResult<BrowserSessionInfo> {
    let reg = state
        .windows
        .lock()
        .map_err(|_| crate::error::AppError::Internal("Window registry poisoned".into()))?;
    reg.get(agent_id)
        .map(|entry| entry.session_info.clone())
        .ok_or_else(|| crate::error::AppError::NotFound(format!("Agent '{agent_id}' is not open")))
}

/// Safely closes any open browser window for `agent_id`, clears its WebKitGTK data
/// and isolated profile directory contents, while keeping its SQLite metadata intact.
pub async fn clear_agent_browser_data<R: Runtime>(
    app: &AppHandle<R>,
    state: &AppState,
    agent_id: &str,
) -> AppResult<()> {
    let agent = agent_service::get_agent(&state.db, &state.paths, agent_id)?;

    browser_manager::close_agent_window_and_wait(app, state, &agent.id).await?;
    profile_manager::clear_profile_storage(app, &state.paths, &agent.storage_key).await?;
    agent_service::mark_agent_opened(&state.db, &agent.id)?;

    Ok(())
}

/// Safely clears browser data for ALL agents without modifying metadata, categories, or ordering.
pub async fn clear_all_browser_data<R: Runtime>(
    app: &AppHandle<R>,
    state: &AppState,
) -> AppResult<()> {
    let agents = agent_service::list_agents(&state.db, &state.paths)?;
    for agent in agents {
        browser_manager::close_agent_window_and_wait(app, state, &agent.id).await?;
        profile_manager::clear_profile_storage(app, &state.paths, &agent.storage_key).await?;
    }
    Ok(())
}

/// Safely deletes an agent in strict cleanup order:
/// 1. Close open browser window and wait for WebView teardown.
/// 2. Clear and unregister its WebKitGTK storage manager.
/// 3. Delete its isolated profile directory.
/// 4. Delete its SQLite metadata row and unreferenced avatar file.
pub async fn delete_agent<R: Runtime>(
    app: &AppHandle<R>,
    state: &AppState,
    agent_id: &str,
) -> AppResult<()> {
    let agent = agent_service::get_agent(&state.db, &state.paths, agent_id)?;

    browser_manager::close_agent_window_and_wait(app, state, &agent.id).await?;
    profile_manager::clear_profile_storage(app, &state.paths, &agent.storage_key).await?;
    profile_manager::unregister_profile_manager(app, &agent.storage_key);
    agent_service::remove_agent_record_and_assets(&state.db, &state.paths, &agent.id)?;

    Ok(())
}

pub fn sync_open_sessions<R: Runtime>(app: &AppHandle<R>, state: &AppState) {
    let Ok(agents) = agent_service::list_agents(&state.db, &state.paths) else {
        return;
    };
    let Ok(categories) = category_service::list_categories(&state.db) else {
        return;
    };
    let Ok(settings) = settings_service::get_settings(&state.db, &state.paths) else {
        return;
    };
    browser_manager::refresh_open_sessions(app, state, &agents, &categories, &settings);
}

pub fn get_engine_diagnostics(state: &AppState) -> AppResult<EngineDiagnostics> {
    let open_count = state
        .windows
        .lock()
        .map(|reg| reg.open_count())
        .unwrap_or(0);

    Ok(EngineDiagnostics {
        engine_name: "Tauri 2 / Wry (WebKitGTK)".into(),
        engine_version: profile_manager::webkit_engine_version(),
        isolation_mechanism: "Per-agent WebKitWebsiteDataManager + dedicated data_directory".into(),
        isolation_supported: true,
        profiles_root_dir: state
            .paths
            .browser_profiles_dir
            .to_string_lossy()
            .to_string(),
        database_path: state.paths.db_path.to_string_lossy().to_string(),
        open_agent_count: open_count,
    })
}
