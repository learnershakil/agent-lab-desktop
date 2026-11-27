use std::sync::{Arc, RwLock};
use std::time::Duration;

use tauri::{
    webview::NewWindowResponse, AppHandle, Emitter, EventTarget, LogicalPosition, LogicalSize,
    Manager, Runtime, Webview, WebviewBuilder, WebviewUrl, WindowBuilder, WindowEvent,
};
use url::Url;

use crate::browser::browser_events::{
    BrowserBlockedUrlEvent, BrowserDownloadEvent, BrowserErrorEvent, BrowserNavStateEvent,
    BrowserProgressEvent, BrowserSessionInfo,
};
use crate::browser::profile_manager;
use crate::browser::window_manager::{
    chrome_label_for, emit_open_agents_to_main, focus_existing_window, view_label_for,
    window_label_for, AgentPolicySnapshot, OpenAgentWindow, CHROME_BASE_HEIGHT,
};
use crate::error::{AppError, AppResult};
use crate::models::agent::AgentProfile;
use crate::models::category::Category;
use crate::models::settings::AppSettings;
use crate::security::domain_policy::build_effective_allowed_hosts;
use crate::security::navigation_policy::{evaluate_navigation, NavigationVerdict};
use crate::state::AppState;

const INITIAL_WIDTH: f64 = 1200.0;
const INITIAL_HEIGHT: f64 = 800.0;
const MIN_WIDTH: f64 = 760.0;
const MIN_HEIGHT: f64 = 520.0;

/// Opens an isolated browser window for `agent` using its `category` website URL,
/// or focuses the existing window if already open.
pub async fn open_or_focus_agent_window<R: Runtime>(
    app: &AppHandle<R>,
    state: &AppState,
    agent: AgentProfile,
    category: Category,
    settings: AppSettings,
) -> AppResult<BrowserSessionInfo> {
    let win_label = window_label_for(&agent.id);
    let chrome_label = chrome_label_for(&agent.id);
    let view_label = view_label_for(&agent.id);

    // If already open, focus the existing window rather than spawning a duplicate
    // WebView against the same storage directory.
    {
        let mut reg = state
            .windows
            .lock()
            .map_err(|_| AppError::Internal("Window registry mutex poisoned".into()))?;
        if let Some(existing) = reg.get(&agent.id) {
            if focus_existing_window(app, &existing.window_label) {
                let info = existing.session_info.clone();
                reg.set_active(Some(agent.id.clone()));
                return Ok(info);
            }
            // Stale entry if window was closed externally
            reg.remove(&agent.id);
        }
    }

    let profile_dir = state.paths.ensure_profile_dir(&agent.storage_key)?;
    let parsed_url = Url::parse(&category.homepage_url).map_err(|e| {
        AppError::Validation(format!(
            "Category '{}' has invalid URL '{}': {e}",
            category.name, category.homepage_url
        ))
    })?;

    let allowed_hosts =
        build_effective_allowed_hosts(&category.homepage_url, &category.allowed_domains);

    let session_info = BrowserSessionInfo {
        agent_id: agent.id.clone(),
        agent_name: agent.name.clone(),
        agent_avatar_url: agent.avatar_url.clone(),
        category_id: category.id.clone(),
        category_name: category.name.clone(),
        category_color: category.color.clone(),
        category_homepage_url: category.homepage_url.clone(),
        category_host: category.normalized_host.clone(),
        storage_key: agent.storage_key.clone(),
        profile_dir: profile_dir.to_string_lossy().to_string(),
        strict_sandbox: settings.strict_sandbox,
        allowed_hosts: allowed_hosts.clone(),
        engine_verified: true,
        pending_destination_url: None,
    };

    let policy = Arc::new(RwLock::new(AgentPolicySnapshot {
        agent_id: agent.id.clone(),
        storage_key: agent.storage_key.clone(),
        strict_sandbox: settings.strict_sandbox,
        allowed_hosts,
        homepage_url: category.homepage_url.clone(),
    }));

    let window_title = format!("{} — {} | Agents Lab", agent.name, category.name);
    let window = WindowBuilder::new(app, &win_label)
        .title(window_title)
        .inner_size(INITIAL_WIDTH, INITIAL_HEIGHT)
        .min_inner_size(MIN_WIDTH, MIN_HEIGHT)
        .build()
        .map_err(|e| AppError::Browser(format!("Failed to create agent window: {e}")))?;

    // 1. Trusted local Chrome toolbar WebView (receives Tauri capabilities via `agent-chrome-*`)
    let chrome_url =
        WebviewUrl::App(format!("index.html?view=browser-chrome&agentId={}", agent.id).into());
    let chrome_builder = WebviewBuilder::new(&chrome_label, chrome_url)
        .transparent(false)
        .background_color(tauri::window::Color(20, 20, 24, 255));

    let chrome_webview = window
        .add_child(
            chrome_builder,
            LogicalPosition::new(0.0, 0.0),
            LogicalSize::new(INITIAL_WIDTH, CHROME_BASE_HEIGHT),
        )
        .map_err(|e| {
            let _ = window.close();
            AppError::Browser(format!("Failed to attach trusted browser toolbar: {e}"))
        })?;

    // 2. Untrusted remote content WebView with isolated per-agent `data_directory`
    //    configured BEFORE navigation and ZERO Tauri IPC capabilities.
    let agent_id_nav = agent.id.clone();
    let chrome_label_nav = chrome_label.clone();
    let app_nav = app.clone();
    let policy_nav = policy.clone();

    let agent_id_win = agent.id.clone();
    let chrome_label_win = chrome_label.clone();
    let app_win = app.clone();
    let view_label_win = view_label.clone();
    let policy_win = policy.clone();

    let agent_id_dl = agent.id.clone();
    let chrome_label_dl = chrome_label.clone();
    let app_dl = app.clone();

    let view_builder = WebviewBuilder::new(&view_label, WebviewUrl::External(parsed_url))
        .data_directory(profile_dir.clone())
        .background_color(tauri::window::Color(10, 10, 13, 255))
        .on_navigation(move |url| {
            let snap = policy_nav
                .read()
                .map(|g| g.clone())
                .unwrap_or_else(|e| e.into_inner().clone());
            match evaluate_navigation(url.as_str(), snap.strict_sandbox, &snap.allowed_hosts, true)
            {
                NavigationVerdict::Allow => true,
                NavigationVerdict::Block { host, reason } => {
                    tracing::warn!(
                        agent_id = %agent_id_nav,
                        host = %host,
                        "Blocked unapproved navigation"
                    );
                    let _ = app_nav.emit_to(
                        EventTarget::webview(&chrome_label_nav),
                        "browser:blocked-url",
                        BrowserBlockedUrlEvent {
                            agent_id: agent_id_nav.clone(),
                            url: url.to_string(),
                            host,
                            reason,
                        },
                    );
                    false
                }
            }
        })
        .on_new_window(move |url, _features| {
            let snap = policy_win
                .read()
                .map(|g| g.clone())
                .unwrap_or_else(|e| e.into_inner().clone());
            match evaluate_navigation(url.as_str(), snap.strict_sandbox, &snap.allowed_hosts, true)
            {
                NavigationVerdict::Allow => {
                    if let Some(wv) = app_win.get_webview(&view_label_win) {
                        let _ = wv.navigate(url);
                    }
                }
                NavigationVerdict::Block { host, reason } => {
                    tracing::warn!(
                        agent_id = %agent_id_win,
                        host = %host,
                        "Blocked popup navigation"
                    );
                    let _ = app_win.emit_to(
                        EventTarget::webview(&chrome_label_win),
                        "browser:blocked-url",
                        BrowserBlockedUrlEvent {
                            agent_id: agent_id_win.clone(),
                            url: url.to_string(),
                            host,
                            reason,
                        },
                    );
                }
            }
            // Never allow WebKitGTK to spawn an untracked external popup window.
            NewWindowResponse::Deny
        })
        .on_download(move |_wv, event| {
            use tauri::webview::DownloadEvent;
            match event {
                DownloadEvent::Requested { url, destination } => {
                    let filename = url
                        .path_segments()
                        .and_then(|mut s| s.next_back())
                        .filter(|s| !s.is_empty())
                        .unwrap_or("download")
                        .to_string();
                    if let Ok(dl_dir) = app_dl.path().download_dir() {
                        *destination = dl_dir.join(&filename);
                    }
                    let _ = app_dl.emit_to(
                        EventTarget::webview(&chrome_label_dl),
                        "browser:download",
                        BrowserDownloadEvent {
                            agent_id: agent_id_dl.clone(),
                            file_name: filename,
                            path: Some(destination.to_string_lossy().to_string()),
                            status: "started".into(),
                        },
                    );
                    true
                }
                DownloadEvent::Finished {
                    url: _,
                    path,
                    success,
                } => {
                    let file_name = path
                        .as_ref()
                        .and_then(|p| p.file_name())
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| "file".into());
                    let _ = app_dl.emit_to(
                        EventTarget::webview(&chrome_label_dl),
                        "browser:download",
                        BrowserDownloadEvent {
                            agent_id: agent_id_dl.clone(),
                            file_name,
                            path: path.map(|p| p.to_string_lossy().to_string()),
                            status: if success { "completed" } else { "failed" }.into(),
                        },
                    );
                    true
                }
                _ => true,
            }
        });

    let content_webview = window
        .add_child(
            view_builder,
            LogicalPosition::new(0.0, CHROME_BASE_HEIGHT),
            LogicalSize::new(INITIAL_WIDTH, INITIAL_HEIGHT - CHROME_BASE_HEIGHT),
        )
        .map_err(|e| {
            let _ = window.close();
            AppError::Browser(format!("Failed to attach isolated browser WebView: {e}"))
        })?;

    // Verify isolation on WebKitGTK and connect native signals for progress, history, and errors.
    let verify_result = verify_and_attach_native_signals(
        app,
        &content_webview,
        &agent.id,
        &agent.storage_key,
        &chrome_label,
        &profile_dir,
    );

    if let Err(err) = verify_result {
        let _ = window.close();
        return Err(err);
    }

    // Register open window
    let open_ids = {
        let mut reg = state
            .windows
            .lock()
            .map_err(|_| AppError::Internal("Window registry mutex poisoned".into()))?;
        reg.insert(OpenAgentWindow {
            agent_id: agent.id.clone(),
            window_label: win_label.clone(),
            chrome_label: chrome_label.clone(),
            view_label: view_label.clone(),
            chrome_height: CHROME_BASE_HEIGHT,
            policy,
            session_info: session_info.clone(),
        });
        reg.open_agent_ids()
    };
    emit_open_agents_to_main(app, open_ids);

    // Handle window resize, focus, and cleanup lifecycle
    let app_evt = app.clone();
    let agent_id_evt = agent.id.clone();
    let window_evt = window.clone();
    let chrome_evt = chrome_webview.clone();
    let view_evt = content_webview.clone();

    window.on_window_event(move |event| match event {
        WindowEvent::Resized(physical) => {
            let scale = window_evt.scale_factor().unwrap_or(1.0);
            let logical = physical.to_logical::<f64>(scale);
            let state_ref = app_evt.state::<AppState>();
            let chrome_h = state_ref
                .windows
                .lock()
                .ok()
                .and_then(|reg| reg.get(&agent_id_evt).map(|w| w.chrome_height))
                .unwrap_or(CHROME_BASE_HEIGHT);
            apply_child_layout(
                &chrome_evt,
                &view_evt,
                logical.width,
                logical.height,
                chrome_h,
            );
        }
        WindowEvent::Focused(true) => {
            let state_ref = app_evt.state::<AppState>();
            if let Ok(mut reg) = state_ref.windows.lock() {
                reg.set_active(Some(agent_id_evt.clone()));
            };
        }
        WindowEvent::Destroyed => {
            let state_ref = app_evt.state::<AppState>();
            let open_ids = {
                if let Ok(mut reg) = state_ref.windows.lock() {
                    reg.remove(&agent_id_evt);
                    reg.open_agent_ids()
                } else {
                    Vec::new()
                }
            };
            emit_open_agents_to_main(&app_evt, open_ids);
        }
        _ => {}
    });

    Ok(session_info)
}

/// Adjusts the height of the trusted chrome toolbar (for info drawer, blocked banner,
/// or error overlay) and reflows the child WebViews synchronously.
pub fn set_chrome_height<R: Runtime>(
    app: &AppHandle<R>,
    state: &AppState,
    agent_id: &str,
    requested_height: f64,
) -> AppResult<()> {
    let (win_label, chrome_label, view_label) = {
        let mut reg = state
            .windows
            .lock()
            .map_err(|_| AppError::Internal("Window registry mutex poisoned".into()))?;
        let entry = reg.get_mut(agent_id).ok_or_else(|| {
            AppError::NotFound(format!("No open browser window for '{agent_id}'"))
        })?;
        entry.chrome_height = requested_height.max(CHROME_BASE_HEIGHT);
        (
            entry.window_label.clone(),
            entry.chrome_label.clone(),
            entry.view_label.clone(),
        )
    };

    if let (Some(win), Some(chrome), Some(view)) = (
        app.get_window(&win_label),
        app.get_webview(&chrome_label),
        app.get_webview(&view_label),
    ) {
        let scale = win.scale_factor().unwrap_or(1.0);
        let physical = win
            .inner_size()
            .map_err(|e| AppError::Browser(format!("Failed to read window size: {e}")))?;
        let logical = physical.to_logical::<f64>(scale);
        let clamped_h = requested_height
            .max(CHROME_BASE_HEIGHT)
            .min(logical.height.max(CHROME_BASE_HEIGHT));
        apply_child_layout(&chrome, &view, logical.width, logical.height, clamped_h);
    }
    Ok(())
}

pub fn apply_child_layout<R: Runtime>(
    chrome: &Webview<R>,
    view: &Webview<R>,
    total_width: f64,
    total_height: f64,
    chrome_height: f64,
) {
    let w = total_width.max(100.0);
    let ch = chrome_height
        .max(CHROME_BASE_HEIGHT)
        .min(total_height.max(CHROME_BASE_HEIGHT));
    let vh = (total_height - ch).max(0.0);

    let _ = chrome.set_position(LogicalPosition::new(0.0, 0.0));
    let _ = chrome.set_size(LogicalSize::new(w, ch));

    if vh <= 1.0 {
        let _ = view.hide();
    } else {
        let _ = view.show();
        let _ = view.set_position(LogicalPosition::new(0.0, ch));
        let _ = view.set_size(LogicalSize::new(w, vh));
    }

    #[cfg(target_os = "linux")]
    {
        use gtk::prelude::*;
        let w_i = w.round() as i32;
        let ch_i = ch.round() as i32;
        let vh_i = vh.round().max(1.0) as i32;

        let _ = chrome.with_webview(move |wv| {
            let wk_wv = wv.inner();
            wk_wv.set_size_request(w_i, ch_i);
            if let Some(parent) = wk_wv.parent() {
                if let Ok(fixed) = parent.downcast::<gtk::Fixed>() {
                    fixed.move_(&wk_wv, 0, 0);
                }
            }
        });
        let _ = view.with_webview(move |wv| {
            let wk_wv = wv.inner();
            wk_wv.set_size_request(w_i, vh_i);
            if let Some(parent) = wk_wv.parent() {
                if let Ok(fixed) = parent.downcast::<gtk::Fixed>() {
                    fixed.move_(&wk_wv, 0, ch_i);
                }
            }
        });
    }
}

pub fn navigate_back<R: Runtime>(
    app: &AppHandle<R>,
    state: &AppState,
    agent_id: &str,
) -> AppResult<()> {
    let view = resolve_open_view(app, state, agent_id)?;
    #[cfg(target_os = "linux")]
    {
        use webkit2gtk::WebViewExt;
        view.with_webview(|wv| {
            let wk = wv.inner();
            if wk.can_go_back() {
                wk.go_back();
            }
        })
        .map_err(|e| AppError::Browser(format!("Failed to navigate back: {e}")))?;
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = view.eval("window.history.back()");
    }
    Ok(())
}

pub fn navigate_forward<R: Runtime>(
    app: &AppHandle<R>,
    state: &AppState,
    agent_id: &str,
) -> AppResult<()> {
    let view = resolve_open_view(app, state, agent_id)?;
    #[cfg(target_os = "linux")]
    {
        use webkit2gtk::WebViewExt;
        view.with_webview(|wv| {
            let wk = wv.inner();
            if wk.can_go_forward() {
                wk.go_forward();
            }
        })
        .map_err(|e| AppError::Browser(format!("Failed to navigate forward: {e}")))?;
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = view.eval("window.history.forward()");
    }
    Ok(())
}

pub fn reload_agent_view<R: Runtime>(
    app: &AppHandle<R>,
    state: &AppState,
    agent_id: &str,
) -> AppResult<()> {
    let view = resolve_open_view(app, state, agent_id)?;
    view.reload()
        .map_err(|e| AppError::Browser(format!("Failed to reload browser: {e}")))
}

pub fn load_url_in_open_agent<R: Runtime>(
    app: &AppHandle<R>,
    state: &AppState,
    agent_id: &str,
    url_str: &str,
) -> AppResult<()> {
    let parsed = Url::parse(url_str)
        .map_err(|e| AppError::Validation(format!("Invalid destination URL '{url_str}': {e}")))?;
    let view = resolve_open_view(app, state, agent_id)?;
    view.navigate(parsed)
        .map_err(|e| AppError::Browser(format!("Failed to navigate to destination: {e}")))?;

    if let Ok(mut reg) = state.windows.lock() {
        if let Some(entry) = reg.get_mut(agent_id) {
            entry.session_info.pending_destination_url = None;
            let _ = app.emit_to(
                EventTarget::webview(&entry.chrome_label),
                "browser:session-updated",
                entry.session_info.clone(),
            );
        }
    }
    Ok(())
}

/// Closes an open agent window gracefully and waits until its entry leaves the registry.
pub async fn close_agent_window_and_wait<R: Runtime>(
    app: &AppHandle<R>,
    state: &AppState,
    agent_id: &str,
) -> AppResult<()> {
    let win_label = {
        let reg = state
            .windows
            .lock()
            .map_err(|_| AppError::Internal("Window registry mutex poisoned".into()))?;
        reg.get(agent_id).map(|w| w.window_label.clone())
    };

    let Some(label) = win_label else {
        return Ok(());
    };

    if let Some(win) = app.get_window(&label) {
        win.close()
            .map_err(|e| AppError::Browser(format!("Failed to close agent window: {e}")))?;
    }

    for _ in 0..30 {
        let still_open = state
            .windows
            .lock()
            .map(|reg| reg.is_open(agent_id))
            .unwrap_or(false);
        if !still_open {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }

    // Force-clean stale registry handle if window already vanished
    if let Ok(mut reg) = state.windows.lock() {
        reg.remove(agent_id);
        emit_open_agents_to_main(app, reg.open_agent_ids());
    }
    Ok(())
}

/// Refreshes open agent window policies and session info after category, agent, or settings changes.
pub fn refresh_open_sessions<R: Runtime>(
    app: &AppHandle<R>,
    state: &AppState,
    agents: &[AgentProfile],
    categories: &[Category],
    settings: &AppSettings,
) {
    let Ok(mut reg) = state.windows.lock() else {
        return;
    };

    let open_ids = reg.open_agent_ids();
    for id in open_ids {
        let Some(agent) = agents.iter().find(|a| a.id == id) else {
            continue;
        };
        let Some(cat) = categories.iter().find(|c| c.id == agent.category_id) else {
            continue;
        };
        let Some(entry) = reg.get_mut(&id) else {
            continue;
        };

        let allowed_hosts = build_effective_allowed_hosts(&cat.homepage_url, &cat.allowed_domains);
        let destination_changed = entry.session_info.category_homepage_url != cat.homepage_url;

        if let Ok(mut snap) = entry.policy.write() {
            snap.strict_sandbox = settings.strict_sandbox;
            snap.allowed_hosts = allowed_hosts.clone();
            snap.homepage_url = cat.homepage_url.clone();
        }

        entry.session_info.agent_name = agent.name.clone();
        entry.session_info.agent_avatar_url = agent.avatar_url.clone();
        entry.session_info.category_id = cat.id.clone();
        entry.session_info.category_name = cat.name.clone();
        entry.session_info.category_color = cat.color.clone();
        entry.session_info.category_homepage_url = cat.homepage_url.clone();
        entry.session_info.category_host = cat.normalized_host.clone();
        entry.session_info.strict_sandbox = settings.strict_sandbox;
        entry.session_info.allowed_hosts = allowed_hosts;
        if destination_changed {
            entry.session_info.pending_destination_url = Some(cat.homepage_url.clone());
        }

        if let Some(win) = app.get_window(&entry.window_label) {
            let _ = win.set_title(&format!("{} — {} | Agents Lab", agent.name, cat.name));
        }
        let _ = app.emit_to(
            EventTarget::webview(&entry.chrome_label),
            "browser:session-updated",
            entry.session_info.clone(),
        );
    }
}

fn resolve_open_view<R: Runtime>(
    app: &AppHandle<R>,
    state: &AppState,
    agent_id: &str,
) -> AppResult<Webview<R>> {
    let view_label = {
        let reg = state
            .windows
            .lock()
            .map_err(|_| AppError::Internal("Window registry mutex poisoned".into()))?;
        reg.get(agent_id)
            .map(|e| e.view_label.clone())
            .ok_or_else(|| AppError::NotFound(format!("No open browser for agent '{agent_id}'")))?
    };
    app.get_webview(&view_label)
        .ok_or_else(|| AppError::NotFound(format!("Agent WebView '{view_label}' not found")))
}

fn verify_and_attach_native_signals<R: Runtime>(
    app: &AppHandle<R>,
    content_webview: &Webview<R>,
    agent_id: &str,
    storage_key: &str,
    chrome_label: &str,
    profile_dir: &std::path::Path,
) -> AppResult<()> {
    #[cfg(target_os = "linux")]
    {
        use gtk::prelude::*;
        use std::sync::mpsc;
        use webkit2gtk::{LoadEvent, SettingsExt, WebViewExt};

        let (tx, rx) = mpsc::channel();
        let expected_dir = profile_dir.to_path_buf();
        let storage_key_owned = storage_key.to_string();
        let agent_id_owned = agent_id.to_string();
        let chrome_label_owned = chrome_label.to_string();
        let app_handle = app.clone();

        content_webview
            .with_webview(move |wv| {
                let wk_wv = wv.inner();

                if let Err(err) = profile_manager::verify_and_register_linux_manager(
                    &wk_wv,
                    &storage_key_owned,
                    &expected_dir,
                ) {
                    let _ = tx.send(Err(err));
                    return;
                }

                // Configure WebKitSettings for AI web apps (clipboard, media, developer tools in debug)
                if let Some(settings) = WebViewExt::settings(&wk_wv) {
                    settings.set_enable_javascript(true);
                    settings.set_javascript_can_access_clipboard(true);
                    settings.set_enable_media(true);
                    settings.set_enable_media_capabilities(true);
                    settings.set_enable_media_stream(true);
                    settings.set_enable_mediasource(true);
                    settings.set_enable_webgl(true);
                    settings.set_enable_webaudio(true);
                    #[cfg(debug_assertions)]
                    settings.set_enable_developer_extras(true);
                }

                // Loading progress signal (0.0..1.0)
                let app_prog = app_handle.clone();
                let agent_prog = agent_id_owned.clone();
                let chrome_prog = chrome_label_owned.clone();
                wk_wv.connect_estimated_load_progress_notify(move |web| {
                    let progress = web.estimated_load_progress();
                    let _ = app_prog.emit_to(
                        EventTarget::webview(&chrome_prog),
                        "browser:progress",
                        BrowserProgressEvent {
                            agent_id: agent_prog.clone(),
                            progress,
                        },
                    );
                });

                // Load state changes
                let emit_nav = {
                    let app_n = app_handle.clone();
                    let agent_n = agent_id_owned.clone();
                    let chrome_n = chrome_label_owned.clone();
                    move |web: &webkit2gtk::WebView, loading: bool| {
                        let url = web.uri().map(|u| u.to_string()).unwrap_or_default();
                        let title = web.title().map(|t| t.to_string()).unwrap_or_default();
                        let _ = app_n.emit_to(
                            EventTarget::webview(&chrome_n),
                            "browser:nav-state",
                            BrowserNavStateEvent {
                                agent_id: agent_n.clone(),
                                url,
                                title,
                                can_go_back: web.can_go_back(),
                                can_go_forward: web.can_go_forward(),
                                loading,
                            },
                        );
                    }
                };

                let emit_nav_load = emit_nav.clone();
                wk_wv.connect_load_changed(move |web, evt| match evt {
                    LoadEvent::Started | LoadEvent::Redirected | LoadEvent::Committed => {
                        emit_nav_load(web, true);
                    }
                    LoadEvent::Finished => {
                        emit_nav_load(web, false);
                    }
                    _ => {}
                });

                let emit_nav_title = emit_nav.clone();
                wk_wv.connect_title_notify(move |web| {
                    emit_nav_title(web, web.is_loading());
                });

                let emit_nav_uri = emit_nav;
                wk_wv.connect_uri_notify(move |web| {
                    emit_nav_uri(web, web.is_loading());
                });

                // Network / DNS / HTTP load failure
                let app_err = app_handle.clone();
                let agent_err = agent_id_owned.clone();
                let chrome_err = chrome_label_owned.clone();
                wk_wv.connect_load_failed(move |_web, _evt, failing_uri, gerr| {
                    // Ignore cancellation errors (code 302 in WebKitNetworkError: Load request cancelled)
                    if gerr.message().contains("cancelled") || gerr.message().contains("canceled") {
                        return false;
                    }
                    let _ = app_err.emit_to(
                        EventTarget::webview(&chrome_err),
                        "browser:error",
                        BrowserErrorEvent {
                            agent_id: agent_err.clone(),
                            code: -1,
                            description: gerr.message().to_string(),
                            failing_url: failing_uri.to_string(),
                        },
                    );
                    false
                });

                // TLS certificate failure
                let app_tls = app_handle.clone();
                let agent_tls = agent_id_owned.clone();
                let chrome_tls = chrome_label_owned.clone();
                wk_wv.connect_load_failed_with_tls_errors(
                    move |_web, failing_uri, _cert, tls_flags| {
                        let _ = app_tls.emit_to(
                            EventTarget::webview(&chrome_tls),
                            "browser:error",
                            BrowserErrorEvent {
                                agent_id: agent_tls.clone(),
                                code: -2,
                                description: format!(
                                    "TLS certificate verification failed ({tls_flags:?})"
                                ),
                                failing_url: failing_uri.to_string(),
                            },
                        );
                        false
                    },
                );

                // Desktop browser shortcuts inside the active WebView: Ctrl+R, Alt+Left, Alt+Right
                wk_wv.connect_key_press_event(move |web, key| {
                    use gtk::gdk::{keys::constants, ModifierType};
                    let state = key.state();
                    let keyval = key.keyval();

                    let ctrl = state.contains(ModifierType::CONTROL_MASK);
                    let alt = state.contains(ModifierType::MOD1_MASK);

                    if ctrl && (keyval == constants::r || keyval == constants::R) {
                        web.reload();
                        return gtk::glib::Propagation::Stop;
                    }
                    if alt && keyval == constants::Left {
                        if web.can_go_back() {
                            web.go_back();
                        }
                        return gtk::glib::Propagation::Stop;
                    }
                    if alt && keyval == constants::Right {
                        if web.can_go_forward() {
                            web.go_forward();
                        }
                        return gtk::glib::Propagation::Stop;
                    }
                    gtk::glib::Propagation::Proceed
                });

                let _ = tx.send(Ok(()));
            })
            .map_err(|e| AppError::Browser(format!("Failed to attach WebKitGTK signals: {e}")))?;

        rx.recv_timeout(Duration::from_secs(5))
            .map_err(|_| AppError::Browser("Timed out verifying WebKitGTK isolation".into()))?
    }

    #[cfg(not(target_os = "linux"))]
    {
        let _ = (
            app,
            content_webview,
            agent_id,
            storage_key,
            chrome_label,
            profile_dir,
        );
        Ok(())
    }
}
