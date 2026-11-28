use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use tauri::{AppHandle, Emitter, EventTarget, Runtime};

use crate::browser::browser_events::{
    BrowserErrorEvent, BrowserNavStateEvent, BrowserSessionInfo, HostBounds,
    WorkspaceSessionsSnapshot,
};

#[derive(Debug, Clone)]
pub struct AgentPolicySnapshot {
    pub agent_id: String,
    pub storage_key: String,
    pub strict_sandbox: bool,
    pub allowed_hosts: Vec<String>,
    pub homepage_url: String,
}

/// Live state for one opened agent WebView attached inside the main window.
/// Switching agents preserves this entire entry (and its live WebKitGTK WebView).
#[derive(Debug)]
pub struct OpenAgentView {
    pub agent_id: String,
    pub view_label: String,
    pub policy: Arc<RwLock<AgentPolicySnapshot>>,
    pub session_info: BrowserSessionInfo,
    pub nav_state: Arc<RwLock<BrowserNavStateEvent>>,
    pub last_error: Arc<RwLock<Option<BrowserErrorEvent>>>,
}

/// In-memory registry of all currently open isolated agent WebViews hosted
/// inside the single `main` application window.
#[derive(Debug, Default)]
pub struct WindowRegistry {
    open_views: HashMap<String, OpenAgentView>,
    active_agent_id: Option<String>,
    host_bounds: HostBounds,
}

impl WindowRegistry {
    pub fn is_open(&self, agent_id: &str) -> bool {
        self.open_views.contains_key(agent_id)
    }

    pub fn open_agent_ids(&self) -> Vec<String> {
        self.open_views.keys().cloned().collect()
    }

    pub fn open_count(&self) -> usize {
        self.open_views.len()
    }

    pub fn insert(&mut self, entry: OpenAgentView) {
        let id = entry.agent_id.clone();
        self.open_views.insert(id.clone(), entry);
        self.active_agent_id = Some(id);
    }

    pub fn remove(&mut self, agent_id: &str) -> Option<OpenAgentView> {
        let removed = self.open_views.remove(agent_id);
        if self.active_agent_id.as_deref() == Some(agent_id) {
            self.active_agent_id = self.open_views.keys().next().cloned();
        }
        removed
    }

    pub fn get(&self, agent_id: &str) -> Option<&OpenAgentView> {
        self.open_views.get(agent_id)
    }

    pub fn get_mut(&mut self, agent_id: &str) -> Option<&mut OpenAgentView> {
        self.open_views.get_mut(agent_id)
    }

    pub fn set_active(&mut self, agent_id: Option<String>) {
        self.active_agent_id = agent_id;
    }

    pub fn active_agent_id(&self) -> Option<&str> {
        self.active_agent_id.as_deref()
    }

    pub fn set_host_bounds(&mut self, bounds: HostBounds) {
        self.host_bounds = bounds;
    }

    pub fn host_bounds(&self) -> HostBounds {
        self.host_bounds
    }

    pub fn snapshot(&self) -> WorkspaceSessionsSnapshot {
        WorkspaceSessionsSnapshot {
            open_agent_ids: self.open_agent_ids(),
            active_agent_id: self.active_agent_id.clone(),
        }
    }
}

pub fn view_label_for(agent_id: &str) -> String {
    format!("agent-view-{agent_id}")
}

pub fn emit_open_agents_to_main<R: Runtime>(
    app: &AppHandle<R>,
    snapshot: WorkspaceSessionsSnapshot,
) {
    let _ = app.emit_to(
        EventTarget::webview("main"),
        "agents:open-windows-changed",
        snapshot,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dummy_entry(id: &str) -> OpenAgentView {
        OpenAgentView {
            agent_id: id.into(),
            view_label: view_label_for(id),
            policy: Arc::new(RwLock::new(AgentPolicySnapshot {
                agent_id: id.into(),
                storage_key: format!("agent_profile_{id}"),
                strict_sandbox: true,
                allowed_hosts: vec!["chatgpt.com".into()],
                homepage_url: "https://chatgpt.com".into(),
            })),
            session_info: BrowserSessionInfo {
                agent_id: id.into(),
                agent_name: id.into(),
                agent_avatar_url: None,
                category_id: "cat".into(),
                category_name: "ChatGPT".into(),
                category_color: None,
                category_homepage_url: "https://chatgpt.com".into(),
                category_host: "chatgpt.com".into(),
                storage_key: format!("agent_profile_{id}"),
                profile_dir: format!("/tmp/{id}"),
                strict_sandbox: true,
                allowed_hosts: vec!["chatgpt.com".into()],
                engine_verified: true,
                pending_destination_url: None,
            },
            nav_state: Arc::new(RwLock::new(BrowserNavStateEvent {
                agent_id: id.into(),
                url: "https://chatgpt.com".into(),
                title: "".into(),
                can_go_back: false,
                can_go_forward: false,
                loading: false,
            })),
            last_error: Arc::new(RwLock::new(None)),
        }
    }

    #[test]
    fn registry_tracks_multiple_live_views_and_falls_back_on_remove() {
        let mut reg = WindowRegistry::default();
        reg.insert(dummy_entry("a"));
        reg.insert(dummy_entry("b"));
        assert_eq!(reg.open_count(), 2);
        assert_eq!(reg.active_agent_id(), Some("b"));

        reg.set_active(Some("a".into()));
        assert_eq!(reg.open_count(), 2);

        let removed = reg.remove("a");
        assert!(removed.is_some());
        assert_eq!(reg.open_count(), 1);
        assert_eq!(reg.active_agent_id(), Some("b"));

        reg.remove("b");
        assert_eq!(reg.open_count(), 0);
        assert_eq!(reg.active_agent_id(), None);
    }
}
