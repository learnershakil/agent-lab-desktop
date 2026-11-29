use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};

use tauri::{
    webview::NewWindowResponse, AppHandle, Emitter, EventTarget, LogicalPosition, LogicalSize,
    Manager, Runtime, Webview, WebviewBuilder, WebviewUrl,
};
use url::Url;

use crate::browser::browser_events::{
    BrowserBlockedUrlEvent, BrowserDownloadEvent, BrowserErrorEvent, BrowserNavStateEvent,
    BrowserProgressEvent, BrowserSessionInfo, HostBounds, OpenAgentSessionPayload,
};
use crate::browser::profile_manager;
use crate::browser::window_manager::{
    emit_open_agents_to_main, view_label_for, AgentPolicySnapshot, OpenAgentView,
};
use crate::error::{AppError, AppResult};
use crate::models::agent::AgentProfile;
use crate::models::category::Category;
use crate::models::settings::AppSettings;
use crate::security::domain_policy::build_effective_allowed_hosts;
use crate::security::navigation_policy::{evaluate_navigation, NavigationVerdict};
use crate::state::AppState;

#[cfg(target_os = "linux")]
mod linux_host {
    use std::cell::RefCell;

    use gtk::prelude::*;
    use gtk::{Align, Overlay, Stack, StackTransitionType};

    thread_local! {
        // GTK widgets are main-thread-bound (`!Send`). Wrapping `main` inside `GtkOverlay`
        // and nesting live agent WebViews inside one `GtkStack` overlay child prevents
        // Wry's default vertical `GtkBox` from squishing `main`, eliminates `(0, 0)` Wayland
        // bounds glitches, and makes switching instant with zero reload or flicker.
        static AGENT_STACK: RefCell<Option<Stack>> = const { RefCell::new(None) };
    }

    pub fn init_overlay_with_main(main_wk: &webkit2gtk::WebView) {
        let Some(parent) = main_wk
            .parent()
            .and_then(|p| p.dynamic_cast::<gtk::Container>().ok())
        else {
            return;
        };

        parent.remove(main_wk);

        let overlay = Overlay::new();
        main_wk.set_hexpand(true);
        main_wk.set_vexpand(true);
        overlay.add(main_wk);

        let stack = Stack::new();
        stack.set_transition_type(StackTransitionType::None);
        stack.set_homogeneous(false);
        stack.set_halign(Align::Start);
        stack.set_valign(Align::Start);
        stack.set_no_show_all(true);
        stack.hide();

        overlay.add_overlay(&stack);

        if let Some(vbox) = parent.dynamic_cast_ref::<gtk::Box>() {
            vbox.pack_start(&overlay, true, true, 0);
        } else {
            parent.add(&overlay);
        }

        main_wk.show();
        overlay.show();

        AGENT_STACK.with(|cell| {
            *cell.borrow_mut() = Some(stack);
        });
    }

    pub fn attach_agent_webview(wk_wv: &webkit2gtk::WebView, view_label: &str) {
        AGENT_STACK.with(|cell| {
            let Some(stack) = cell.borrow().as_ref().cloned() else {
                return;
            };
            if let Some(parent) = wk_wv
                .parent()
                .and_then(|p| p.dynamic_cast::<gtk::Container>().ok())
            {
                parent.remove(wk_wv);
            }
            wk_wv.set_hexpand(true);
            wk_wv.set_vexpand(true);
            wk_wv.show();
            stack.add_named(wk_wv, view_label);
        });
    }

    pub fn remove_agent_webview(wk_wv: &webkit2gtk::WebView) {
        AGENT_STACK.with(|cell| {
            let Some(stack) = cell.borrow().as_ref().cloned() else {
                return;
            };
            if wk_wv.parent().as_ref() == Some(stack.upcast_ref::<gtk::Widget>()) {
                stack.remove(wk_wv);
            }
        });
    }

    pub fn set_active_stack_bounds(
        view_label: Option<&str>,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        visible: bool,
    ) {
        AGENT_STACK.with(|cell| {
            let Some(stack) = cell.borrow().as_ref().cloned() else {
                return;
            };
            if !visible || w <= 2 || h <= 2 {
                stack.hide();
                return;
            }
            if let Some(label) = view_label {
                stack.set_margin_start(x.max(0));
                stack.set_margin_top(y.max(0));
                stack.set_size_request(w.max(1), h.max(1));
                stack.set_visible_child_name(label);
                stack.show();
            } else {
                stack.hide();
            }
        });
    }
}

/// Initializes the single-window Linux `GtkOverlay` + `GtkStack` container around `"main"`
/// so child agent WebViews never share `GtkBox` vertical space with the UI shell.
pub fn init_linux_overlay_host<R: Runtime>(main_webview: &Webview<R>) -> AppResult<()> {
    #[cfg(target_os = "linux")]
    {
        use std::sync::mpsc;
        let (tx, rx) = mpsc::channel();
        main_webview
            .with_webview(move |wv| {
                linux_host::init_overlay_with_main(&wv.inner());
                let _ = tx.send(());
            })
            .map_err(|e| AppError::Browser(format!("Failed to initialize overlay host: {e}")))?;
        let _ = rx.recv_timeout(Duration::from_secs(3));
    }
    #[cfg(not(target_os = "linux"))]
    let _ = main_webview;
    Ok(())
}

/// Opens an agent inside the single `main` window using an isolated child WebView,
/// or activates an existing live WebView without reloading, resetting scroll/inputs,
/// or discarding in-memory JavaScript state.
pub async fn open_or_select_agent_view<R: Runtime>(
    app: &AppHandle<R>,
    state: &AppState,
    agent: AgentProfile,
    category: Category,
    settings: AppSettings,
) -> AppResult<OpenAgentSessionPayload> {
    let view_label = view_label_for(&agent.id);

    // Fast path: if this agent already has a live WebView, preserve it intact,
    // hide only the previously visible remote WebView (without destroying or reloading it),
    // and reveal & focus the existing WebView immediately.
    let existing_match = {
        let mut reg = state
            .windows
            .lock()
            .map_err(|_| AppError::Internal("WebView registry mutex poisoned".into()))?;
        let prev_active_label = reg
            .active_agent_id()
            .filter(|id| *id != agent.id)
            .and_then(|id| reg.get(id).map(|e| e.view_label.clone()));

        if let Some(existing) = reg.get(&agent.id) {
            if app.get_webview(&existing.view_label).is_some() {
                let info = existing.session_info.clone();
                let nav_state = existing
                    .nav_state
                    .read()
                    .map(|g| g.clone())
                    .unwrap_or_else(|e| e.into_inner().clone());
                let last_error = existing
                    .last_error
                    .read()
                    .map(|g| g.clone())
                    .unwrap_or_else(|e| e.into_inner().clone());
                let target_label = existing.view_label.clone();
                let bounds = reg.host_bounds();
                reg.set_active(Some(agent.id.clone()));
                let snapshot = reg.snapshot();
                Some((
                    prev_active_label,
                    target_label,
                    bounds,
                    info,
                    nav_state,
                    last_error,
                    snapshot,
                ))
            } else {
                // Clean up stale entry if WebView vanished externally
                reg.remove(&agent.id);
                None
            }
        } else {
            None
        }
    };

    if let Some((prev_label, target_label, bounds, session_info, nav_state, last_error, snapshot)) =
        existing_match
    {
        if let Some(prev) = prev_label.and_then(|l| app.get_webview(&l)) {
            hide_agent_webview(&prev);
        }
        if let Some(target) = app.get_webview(&target_label) {
            if last_error.is_none() {
                apply_webview_bounds(app, &target, bounds);
                let _ = target.set_focus();
            } else {
                hide_agent_webview(&target);
            }
        }
        emit_open_agents_to_main(app, snapshot.clone());
        return Ok(OpenAgentSessionPayload {
            session_info,
            nav_state,
            last_error,
            active_agent_id: snapshot.active_agent_id,
            open_agent_ids: snapshot.open_agent_ids,
        });
    }

    // Hide previous active WebView BEFORE creating & inserting the new one
    let (prev_active_label, bounds) = {
        let reg = state
            .windows
            .lock()
            .map_err(|_| AppError::Internal("WebView registry mutex poisoned".into()))?;
        let prev = reg
            .active_agent_id()
            .filter(|id| *id != agent.id)
            .and_then(|id| reg.get(id).map(|e| e.view_label.clone()));
        (prev, reg.host_bounds())
    };
    if let Some(prev) = prev_active_label.and_then(|l| app.get_webview(&l)) {
        hide_agent_webview(&prev);
    }

    let profile_dir = state.paths.ensure_profile_dir(&agent.storage_key)?;
    let parsed_url = Url::parse(&category.homepage_url).map_err(|e| {
        AppError::Validation(format!(
            "Category '{}' has invalid URL '{}': {e}",
            category.name, category.homepage_url
        ))
    })?;

    let main_window = app
        .get_window("main")
        .ok_or_else(|| AppError::Browser("Main application window 'main' is missing".into()))?;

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

    let initial_nav_state = BrowserNavStateEvent {
        agent_id: agent.id.clone(),
        url: category.homepage_url.clone(),
        title: category.name.clone(),
        can_go_back: false,
        can_go_forward: false,
        loading: true,
    };
    let nav_state_lock = Arc::new(RwLock::new(initial_nav_state.clone()));
    let last_error_lock = Arc::new(RwLock::new(None));

    let agent_id_nav = agent.id.clone();
    let app_nav = app.clone();
    let policy_nav = policy.clone();
    let last_blocked_log = Arc::new(Mutex::new(Option::<(String, Instant)>::None));

    let agent_id_win = agent.id.clone();
    let app_win = app.clone();
    let view_label_win = view_label.clone();
    let policy_win = policy.clone();

    let agent_id_dl = agent.id.clone();
    let app_dl = app.clone();

    // Isolated remote content WebView attached as a child of `main`.
    // Configured with unique `data_directory` BEFORE initial navigation and ZERO Tauri capabilities.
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
                    let should_emit = {
                        let mut guard = last_blocked_log.lock().ok();
                        let now = Instant::now();
                        match guard.as_deref_mut() {
                            Some(Some((prev_host, prev_at)))
                                if *prev_host == host
                                    && now.duration_since(*prev_at) < Duration::from_secs(5) =>
                            {
                                false
                            }
                            Some(slot) => {
                                *slot = Some((host.clone(), now));
                                true
                            }
                            None => true,
                        }
                    };
                    if should_emit {
                        tracing::warn!(
                            agent_id = %agent_id_nav,
                            host = %host,
                            "Blocked unapproved navigation"
                        );
                        let _ = app_nav.emit_to(
                            EventTarget::webview("main"),
                            "browser:blocked-url",
                            BrowserBlockedUrlEvent {
                                agent_id: agent_id_nav.clone(),
                                url: url.to_string(),
                                host,
                                reason,
                            },
                        );
                    }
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
                        EventTarget::webview("main"),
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
            // Keep navigation strictly confined within this agent's embedded WebView.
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
                        EventTarget::webview("main"),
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
                        EventTarget::webview("main"),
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

    let init_pos = LogicalPosition::new(bounds.x.max(0.0), bounds.y.max(0.0));
    let init_size = LogicalSize::new(bounds.width.max(100.0), bounds.height.max(100.0));

    let content_webview = main_window
        .add_child(view_builder, init_pos, init_size)
        .map_err(|e| AppError::Browser(format!("Failed to attach isolated agent WebView: {e}")))?;

    // Verify isolation on WebKitGTK and connect progress, history, error, and crash handlers.
    if let Err(err) = verify_and_attach_native_signals(
        app,
        &content_webview,
        &agent.id,
        &agent.storage_key,
        &profile_dir,
        nav_state_lock.clone(),
        last_error_lock.clone(),
    ) {
        let _ = content_webview.close();
        return Err(err);
    }

    let snapshot = {
        let mut reg = state
            .windows
            .lock()
            .map_err(|_| AppError::Internal("WebView registry mutex poisoned".into()))?;
        reg.insert(OpenAgentView {
            agent_id: agent.id.clone(),
            view_label,
            policy,
            session_info: session_info.clone(),
            nav_state: nav_state_lock,
            last_error: last_error_lock,
        });
        reg.snapshot()
    };

    apply_webview_bounds(app, &content_webview, bounds);
    if bounds.visible && bounds.width > 2.0 && bounds.height > 2.0 {
        let _ = content_webview.set_focus();
    }

    emit_open_agents_to_main(app, snapshot.clone());

    Ok(OpenAgentSessionPayload {
        session_info,
        nav_state: initial_nav_state,
        last_error: None,
        active_agent_id: snapshot.active_agent_id,
        open_agent_ids: snapshot.open_agent_ids,
    })
}

/// Switches right-side browser pane back to All Agents overview by hiding any currently
/// visible remote agent WebView WITHOUT destroying, clearing, or reloading it.
pub fn show_all_agents_overview<R: Runtime>(
    app: &AppHandle<R>,
    state: &AppState,
) -> AppResult<crate::browser::browser_events::WorkspaceSessionsSnapshot> {
    let (prev_label, snapshot) = {
        let mut reg = state
            .windows
            .lock()
            .map_err(|_| AppError::Internal("WebView registry mutex poisoned".into()))?;
        let prev = reg
            .active_agent_id()
            .and_then(|id| reg.get(id).map(|e| e.view_label.clone()));
        reg.set_active(None);
        (prev, reg.snapshot())
    };

    if let Some(wv) = prev_label.and_then(|l| app.get_webview(&l)) {
        hide_agent_webview(&wv);
    }
    emit_open_agents_to_main(app, snapshot.clone());
    Ok(snapshot)
}

/// Explicitly closes/destroys only `agent_id`'s live child WebView (`X` Exit button)
/// while preserving its persistent browser directory, cookies, localStorage, and metadata.
pub async fn exit_agent_view_and_wait<R: Runtime>(
    app: &AppHandle<R>,
    state: &AppState,
    agent_id: &str,
) -> AppResult<crate::browser::browser_events::WorkspaceSessionsSnapshot> {
    let (view_label, storage_key, next_active_label, bounds, snapshot) = {
        let mut reg = state
            .windows
            .lock()
            .map_err(|_| AppError::Internal("WebView registry mutex poisoned".into()))?;
        let removed = reg.remove(agent_id);
        let Some(entry) = removed else {
            return Ok(reg.snapshot());
        };
        let next_label = reg
            .active_agent_id()
            .and_then(|id| reg.get(id).map(|e| e.view_label.clone()));
        (
            entry.view_label,
            entry.session_info.storage_key,
            next_label,
            reg.host_bounds(),
            reg.snapshot(),
        )
    };

    if let Some(wv) = app.get_webview(&view_label) {
        #[cfg(target_os = "linux")]
        {
            let _ = wv.with_webview(|inner| {
                linux_host::remove_agent_webview(&inner.inner());
            });
        }
        wv.close()
            .map_err(|e| AppError::Browser(format!("Failed to close agent WebView: {e}")))?;
    }

    // Release only the live WebKitGTK GObject manager handle cleanly (disk files stay intact).
    profile_manager::unregister_profile_manager(app, &storage_key);

    for _ in 0..20 {
        if app.get_webview(&view_label).is_none() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(15)).await;
    }

    // Reveal the fallback active open agent (if another open agent was selected automatically)
    if let Some(next_wv) = next_active_label.and_then(|l| app.get_webview(&l)) {
        apply_webview_bounds(app, &next_wv, bounds);
        let _ = next_wv.set_focus();
    }

    emit_open_agents_to_main(app, snapshot.clone());
    Ok(snapshot)
}

/// Updates the active remote WebView's host bounds from the main window's React layout.
pub fn set_host_bounds<R: Runtime>(
    app: &AppHandle<R>,
    state: &AppState,
    bounds: HostBounds,
) -> AppResult<()> {
    let active_label = {
        let mut reg = state
            .windows
            .lock()
            .map_err(|_| AppError::Internal("WebView registry mutex poisoned".into()))?;
        reg.set_host_bounds(bounds);
        reg.active_agent_id()
            .and_then(|id| reg.get(id))
            .and_then(|entry| {
                let has_err = entry
                    .last_error
                    .read()
                    .map(|g| g.is_some())
                    .unwrap_or(false);
                if has_err {
                    None
                } else {
                    Some(entry.view_label.clone())
                }
            })
    };

    if let Some(wv) = active_label.and_then(|l| app.get_webview(&l)) {
        apply_webview_bounds(app, &wv, bounds);
    }
    Ok(())
}

/// Reapplies active child WebView overlay bounds on native OS window resize.
/// `"main"` itself stretches natively via `GtkOverlay` base child sizing on Linux.
pub fn handle_main_window_resized<R: Runtime>(app: &AppHandle<R>, logical_w: f64, logical_h: f64) {
    #[cfg(not(target_os = "linux"))]
    if let Some(main_wv) = app.get_webview("main") {
        let _ = main_wv.set_bounds(tauri::Rect {
            position: LogicalPosition::new(0.0, 0.0).into(),
            size: LogicalSize::new(logical_w.max(100.0), logical_h.max(100.0)).into(),
        });
    }
    #[cfg(target_os = "linux")]
    let _ = (logical_w, logical_h);

    let state = app.state::<AppState>();
    let target = state.windows.lock().ok().and_then(|reg| {
        let bounds = reg.host_bounds();
        reg.active_agent_id()
            .and_then(|id| reg.get(id))
            .map(|e| (e.view_label.clone(), bounds))
    });
    if let Some((label, bounds)) = target {
        if let Some(wv) = app.get_webview(&label) {
            apply_webview_bounds(app, &wv, bounds);
        }
    }
}

pub fn hide_agent_webview<R: Runtime>(view: &Webview<R>) {
    #[cfg(target_os = "linux")]
    {
        let app = view.app_handle();
        let _ = app.run_on_main_thread(|| {
            linux_host::set_active_stack_bounds(None, 0, 0, 0, 0, false);
        });
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = view.hide();
    }
}

pub fn apply_webview_bounds<R: Runtime>(app: &AppHandle<R>, view: &Webview<R>, bounds: HostBounds) {
    if !bounds.visible || bounds.width <= 2.0 || bounds.height <= 2.0 {
        hide_agent_webview(view);
        return;
    }

    let (max_w, max_h) = app
        .get_window("main")
        .and_then(|w| {
            let scale = w.scale_factor().unwrap_or(1.0);
            w.inner_size()
                .ok()
                .map(|p| p.to_logical::<f64>(scale))
                .map(|l| (l.width, l.height))
        })
        .unwrap_or((4096.0, 4096.0));

    let x = bounds.x.max(0.0).min((max_w - 20.0).max(0.0));
    let y = bounds.y.max(0.0).min((max_h - 20.0).max(0.0));
    let w = bounds.width.min((max_w - x).max(0.0));
    let h = bounds.height.min((max_h - y).max(0.0));

    if w <= 2.0 || h <= 2.0 {
        hide_agent_webview(view);
        return;
    }

    #[cfg(target_os = "linux")]
    {
        let label = view.label().to_string();
        let x_i = x.round() as i32;
        let y_i = y.round() as i32;
        let w_i = w.round().max(1.0) as i32;
        let h_i = h.round().max(1.0) as i32;
        let _ = app.run_on_main_thread(move || {
            linux_host::set_active_stack_bounds(Some(&label), x_i, y_i, w_i, h_i, true);
        });
    }

    #[cfg(not(target_os = "linux"))]
    {
        let _ = view.set_bounds(tauri::Rect {
            position: LogicalPosition::new(x, y).into(),
            size: LogicalSize::new(w, h).into(),
        });
        let _ = view.show();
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
    let (view, fallback_url, bounds, should_clear_err) = {
        let reg = state
            .windows
            .lock()
            .map_err(|_| AppError::Internal("WebView registry mutex poisoned".into()))?;
        let entry = reg.get(agent_id).ok_or_else(|| {
            AppError::NotFound(format!("No open browser session for agent '{agent_id}'"))
        })?;
        let fallback = entry.session_info.category_homepage_url.clone();
        let label = entry.view_label.clone();
        let bounds = reg.host_bounds();
        let is_active = reg.active_agent_id() == Some(agent_id);
        let had_err = entry
            .last_error
            .read()
            .map(|g| g.is_some())
            .unwrap_or(false);
        if let Ok(mut err_guard) = entry.last_error.write() {
            *err_guard = None;
        }
        let view = app
            .get_webview(&label)
            .ok_or_else(|| AppError::NotFound(format!("Agent WebView '{label}' not found")))?;
        (view, fallback, (bounds, is_active), had_err)
    };

    // If a prior WebKitWebProcess crash cleared the view's URI to empty/`about:blank`,
    // explicitly navigate back to the category homepage URL so Retry recovers cleanly.
    let current_uri = view.url().map(|u| u.to_string()).unwrap_or_default();
    if current_uri.is_empty() || current_uri == "about:blank" || should_clear_err {
        let target = if current_uri.starts_with("http") {
            Url::parse(&current_uri).unwrap_or_else(|_| Url::parse(&fallback_url).unwrap())
        } else {
            Url::parse(&fallback_url)
                .map_err(|e| AppError::Validation(format!("Invalid category homepage URL: {e}")))?
        };
        view.navigate(target)
            .map_err(|e| AppError::Browser(format!("Failed to recover agent URL: {e}")))?;
    } else {
        view.reload()
            .map_err(|e| AppError::Browser(format!("Failed to reload browser: {e}")))?;
    }

    if bounds.1 {
        apply_webview_bounds(app, &view, bounds.0);
    }
    Ok(())
}

pub fn load_url_in_open_agent<R: Runtime>(
    app: &AppHandle<R>,
    state: &AppState,
    agent_id: &str,
    url_str: &str,
) -> AppResult<()> {
    let parsed = Url::parse(url_str)
        .map_err(|e| AppError::Validation(format!("Invalid destination URL '{url_str}': {e}")))?;
    let (view, bounds, is_active) = {
        let mut reg = state
            .windows
            .lock()
            .map_err(|_| AppError::Internal("WebView registry mutex poisoned".into()))?;
        let bounds = reg.host_bounds();
        let is_active = reg.active_agent_id() == Some(agent_id);
        let entry = reg.get_mut(agent_id).ok_or_else(|| {
            AppError::NotFound(format!("No open browser session for agent '{agent_id}'"))
        })?;
        if let Ok(mut err_guard) = entry.last_error.write() {
            *err_guard = None;
        }
        entry.session_info.pending_destination_url = None;
        let _ = app.emit_to(
            EventTarget::webview("main"),
            "browser:session-updated",
            entry.session_info.clone(),
        );
        let view = app
            .get_webview(&entry.view_label)
            .ok_or_else(|| AppError::NotFound("Agent WebView not found".into()))?;
        (view, bounds, is_active)
    };

    view.navigate(parsed)
        .map_err(|e| AppError::Browser(format!("Failed to navigate to destination: {e}")))?;
    if is_active {
        apply_webview_bounds(app, &view, bounds);
    }
    Ok(())
}

/// Refreshes open agent policies and session metadata after category, agent, or settings updates.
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

        let _ = app.emit_to(
            EventTarget::webview("main"),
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
            .map_err(|_| AppError::Internal("WebView registry mutex poisoned".into()))?;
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
    profile_dir: &std::path::Path,
    nav_state_lock: Arc<RwLock<BrowserNavStateEvent>>,
    last_error_lock: Arc<RwLock<Option<BrowserErrorEvent>>>,
) -> AppResult<()> {
    #[cfg(target_os = "linux")]
    {
        use gtk::prelude::*;
        use std::sync::mpsc;
        use webkit2gtk::{LoadEvent, SettingsExt, WebProcessTerminationReason, WebViewExt};

        let media_supported = profile_manager::gstreamer_autoaudiosink_available();
        let (tx, rx) = mpsc::channel();
        let expected_dir = profile_dir.to_path_buf();
        let storage_key_owned = storage_key.to_string();
        let agent_id_owned = agent_id.to_string();
        let view_label_owned = content_webview.label().to_string();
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

                linux_host::attach_agent_webview(&wk_wv, &view_label_owned);

                // Configure WebKitSettings defensively:
                // Only enable GStreamer HTML5 audio/media pipelines when `autoaudiosink`
                // exists on the host; otherwise `WebKitWebProcess` hits a NULL GObject
                // crash when pages like `muse.ai` mount `<video>` elements.
                if let Some(settings) = WebViewExt::settings(&wk_wv) {
                    settings.set_enable_javascript(true);
                    settings.set_javascript_can_access_clipboard(true);
                    settings.set_enable_webgl(true);
                    settings.set_enable_media(media_supported);
                    settings.set_enable_media_capabilities(media_supported);
                    settings.set_enable_media_stream(media_supported);
                    settings.set_enable_mediasource(media_supported);
                    settings.set_enable_webaudio(media_supported);
                    #[cfg(debug_assertions)]
                    settings.set_enable_developer_extras(true);
                }

                // When GStreamer media is disabled (`!media_supported`), WebKitGTK creates
                // `<video>`/`<audio>` elements without `play`/`pause`/`load` methods,
                // causing apps like `muse.ai` to throw `TypeError: e.pause is not a function`
                // on unmount/transition. Polyfill safe no-ops on the element prototype so
                // page scripts never crash.
                if !media_supported {
                    if let Some(ucm) = WebViewExt::user_content_manager(&wk_wv) {
                        let stub = webkit2gtk::UserScript::new(
                            r#"
                            (function() {
                              var v = document.createElement('video');
                              if (typeof v.pause !== 'function') {
                                var proto = Object.getPrototypeOf(v);
                                if (proto) {
                                  if (typeof proto.pause !== 'function') proto.pause = function() {};
                                  if (typeof proto.play !== 'function') proto.play = function() { return Promise.resolve(); };
                                  if (typeof proto.load !== 'function') proto.load = function() {};
                                }
                              }
                            })();
                            "#,
                            webkit2gtk::UserContentInjectedFrames::AllFrames,
                            webkit2gtk::UserScriptInjectionTime::Start,
                            &[],
                            &[],
                        );
                        webkit2gtk::UserContentManagerExt::add_script(&ucm, &stub);
                    }
                }

                // Loading progress signal (0.0..1.0)
                let app_prog = app_handle.clone();
                let agent_prog = agent_id_owned.clone();
                wk_wv.connect_estimated_load_progress_notify(move |web| {
                    let progress = web.estimated_load_progress();
                    let _ = app_prog.emit_to(
                        EventTarget::webview("main"),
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
                    let nav_lock = nav_state_lock.clone();
                    let err_lock = last_error_lock.clone();
                    move |web: &webkit2gtk::WebView, loading: bool| {
                        let url = web.uri().map(|u| u.to_string()).unwrap_or_default();
                        let title = web.title().map(|t| t.to_string()).unwrap_or_default();
                        let evt = BrowserNavStateEvent {
                            agent_id: agent_n.clone(),
                            url,
                            title,
                            can_go_back: web.can_go_back(),
                            can_go_forward: web.can_go_forward(),
                            loading,
                        };
                        if loading {
                            if let Ok(mut g) = err_lock.write() {
                                *g = None;
                            }
                        }
                        if let Ok(mut g) = nav_lock.write() {
                            *g = evt.clone();
                        }
                        let _ =
                            app_n.emit_to(EventTarget::webview("main"), "browser:nav-state", evt);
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

                // Helper to emit error AND hide active WebView so React renders the Retry card cleanly
                let publish_error = {
                    let app_e = app_handle.clone();
                    let agent_e = agent_id_owned.clone();
                    let err_lock = last_error_lock.clone();
                    move |_web: &webkit2gtk::WebView, evt: BrowserErrorEvent| {
                        if let Ok(mut g) = err_lock.write() {
                            *g = Some(evt.clone());
                        }
                        linux_host::set_active_stack_bounds(None, 0, 0, 0, 0, false);
                        let _ = app_e.emit_to(EventTarget::webview("main"), "browser:error", evt);
                        tracing::warn!(agent_id = %agent_e, "Surfaced browser error state to UI");
                    }
                };

                // Network / DNS / HTTP load failure
                let pub_err_load = publish_error.clone();
                let agent_err = agent_id_owned.clone();
                wk_wv.connect_load_failed(move |web, _evt, failing_uri, gerr| {
                    // Ignore benign cancellation errors (e.g., navigation superseded by redirect/policy)
                    if gerr.message().contains("cancelled") || gerr.message().contains("canceled") {
                        return false;
                    }
                    pub_err_load(
                        web,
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
                let pub_err_tls = publish_error.clone();
                let agent_tls = agent_id_owned.clone();
                wk_wv.connect_load_failed_with_tls_errors(
                    move |web, failing_uri, _cert, tls_flags| {
                        pub_err_tls(
                            web,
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

                // WebProcess termination (prevents unexplained silent blank gray WebViews)
                let pub_err_proc = publish_error;
                let agent_proc = agent_id_owned.clone();
                let nav_proc = nav_state_lock.clone();
                wk_wv.connect_web_process_terminated(move |web, reason| {
                    let desc = match reason {
                        WebProcessTerminationReason::Crashed => {
                            "The browser renderer process crashed while rendering this page."
                        }
                        WebProcessTerminationReason::ExceededMemoryLimit => {
                            "The browser renderer process exceeded memory limits."
                        }
                        WebProcessTerminationReason::TerminatedByApi => {
                            "The browser renderer process was terminated."
                        }
                        _ => "The browser renderer process terminated unexpectedly.",
                    };
                    let failing_url = nav_proc.read().map(|g| g.url.clone()).unwrap_or_default();
                    tracing::error!(
                        agent_id = %agent_proc,
                        reason = ?reason,
                        "WebKitWebProcess terminated"
                    );
                    pub_err_proc(
                        web,
                        BrowserErrorEvent {
                            agent_id: agent_proc.clone(),
                            code: -3,
                            description: desc.to_string(),
                            failing_url,
                        },
                    );
                });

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
            profile_dir,
            nav_state_lock,
            last_error_lock,
        );
        Ok(())
    }
}
