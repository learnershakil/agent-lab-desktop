use tauri::{AppHandle, Runtime};

use crate::browser::browser_events::{OpenAgentSessionPayload, WorkspaceSessionsSnapshot};
use crate::browser::{browser_manager, profile_manager};
use crate::error::{AppError, AppResult};
use crate::models::settings::EngineDiagnostics;
use crate::services::{agent_service, category_service, settings_service};
use crate::state::AppState;

/// Opens or activates an agent's isolated WebView inside the main window and
/// updates `last_opened_at`.
pub async fn open_agent<R: Runtime>(
    app: &AppHandle<R>,
    state: &AppState,
    agent_id: &str,
) -> AppResult<OpenAgentSessionPayload> {
    let agent = agent_service::get_agent(&state.db, &state.paths, agent_id)?;
    let category = category_service::get_category(&state.db, &agent.category_id)?;
    let settings = settings_service::get_settings(&state.db, &state.paths)?;

    agent_service::mark_agent_opened(&state.db, agent_id)?;
    let updated_agent = agent_service::get_agent(&state.db, &state.paths, agent_id)?;

    browser_manager::open_or_select_agent_view(app, state, updated_agent, category, settings).await
}

pub fn get_open_session_info(
    state: &AppState,
    agent_id: &str,
) -> AppResult<OpenAgentSessionPayload> {
    let reg = state
        .windows
        .lock()
        .map_err(|_| AppError::Internal("WebView registry poisoned".into()))?;
    let entry = reg
        .get(agent_id)
        .ok_or_else(|| AppError::NotFound(format!("Agent '{agent_id}' is not open")))?;
    let nav_state = entry
        .nav_state
        .read()
        .map(|g| g.clone())
        .unwrap_or_else(|e| e.into_inner().clone());
    let last_error = entry
        .last_error
        .read()
        .map(|g| g.clone())
        .unwrap_or_else(|e| e.into_inner().clone());
    let snapshot = reg.snapshot();
    Ok(OpenAgentSessionPayload {
        session_info: entry.session_info.clone(),
        nav_state,
        last_error,
        active_agent_id: snapshot.active_agent_id,
        open_agent_ids: snapshot.open_agent_ids,
    })
}

/// Closes any open WebView for `agent_id`, clears its WebKitGTK data and isolated
/// profile directory contents, while keeping its SQLite metadata intact.
pub async fn clear_agent_browser_data<R: Runtime>(
    app: &AppHandle<R>,
    state: &AppState,
    agent_id: &str,
) -> AppResult<()> {
    let agent = agent_service::get_agent(&state.db, &state.paths, agent_id)?;

    browser_manager::exit_agent_view_and_wait(app, state, &agent.id).await?;
    profile_manager::clear_profile_storage(app, &state.paths, &agent.storage_key).await?;
    agent_service::mark_agent_opened(&state.db, &agent.id)?;

    Ok(())
}

/// Clears browser data for ALL agents without modifying metadata, categories, or ordering.
pub async fn clear_all_browser_data<R: Runtime>(
    app: &AppHandle<R>,
    state: &AppState,
) -> AppResult<()> {
    let agents = agent_service::list_agents(&state.db, &state.paths)?;
    for agent in agents {
        browser_manager::exit_agent_view_and_wait(app, state, &agent.id).await?;
        profile_manager::clear_profile_storage(app, &state.paths, &agent.storage_key).await?;
    }
    Ok(())
}

/// Deletes an agent in strict cleanup order:
/// 1. Exit open WebView and wait for teardown.
/// 2. Clear and unregister its WebKitGTK storage manager.
/// 3. Delete its isolated profile directory.
/// 4. Delete its SQLite metadata row and unreferenced avatar file.
pub async fn delete_agent<R: Runtime>(
    app: &AppHandle<R>,
    state: &AppState,
    agent_id: &str,
) -> AppResult<()> {
    let agent = agent_service::get_agent(&state.db, &state.paths, agent_id)?;

    browser_manager::exit_agent_view_and_wait(app, state, &agent.id).await?;
    profile_manager::clear_profile_storage(app, &state.paths, &agent.storage_key).await?;
    profile_manager::unregister_profile_manager(app, &agent.storage_key);
    agent_service::remove_agent_record_and_assets(&state.db, &state.paths, &agent.id)?;

    Ok(())
}

/// Explicitly exits a single live agent session (`X` button) while keeping its profile
/// cookies, localStorage, IndexedDB, and metadata intact.
pub async fn exit_agent<R: Runtime>(
    app: &AppHandle<R>,
    state: &AppState,
    agent_id: &str,
) -> AppResult<WorkspaceSessionsSnapshot> {
    browser_manager::exit_agent_view_and_wait(app, state, agent_id).await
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
    let media_ok = profile_manager::gstreamer_autoaudiosink_available();
    let media_note = if media_ok {
        None
    } else {
        Some(
            "HTML5 media elements guarded (GStreamer 'autoaudiosink' missing; install 'gst-plugins-good' for audio/video playback)"
                .into(),
        )
    };

    Ok(EngineDiagnostics {
        engine_name: "Tauri 2 / Wry (WebKitGTK)".into(),
        engine_version: profile_manager::webkit_engine_version(),
        isolation_mechanism: "Per-agent WebKitWebsiteDataManager + dedicated data_directory".into(),
        isolation_supported: true,
        media_playback_enabled: media_ok,
        media_status_note: media_note,
        profiles_root_dir: state
            .paths
            .browser_profiles_dir
            .to_string_lossy()
            .to_string(),
        database_path: state.paths.db_path.to_string_lossy().to_string(),
        open_agent_count: open_count,
    })
}
