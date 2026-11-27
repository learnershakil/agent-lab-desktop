use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use tauri::{AppHandle, Emitter, Manager, Runtime};

use crate::browser::browser_events::BrowserSessionInfo;

pub const CHROME_BASE_HEIGHT: f64 = 60.0;

#[derive(Debug, Clone)]
pub struct AgentPolicySnapshot {
    pub agent_id: String,
    pub storage_key: String,
    pub strict_sandbox: bool,
    pub allowed_hosts: Vec<String>,
    pub homepage_url: String,
}

#[derive(Debug)]
pub struct OpenAgentWindow {
    pub agent_id: String,
    pub window_label: String,
    pub chrome_label: String,
    pub view_label: String,
    pub chrome_height: f64,
    pub policy: Arc<RwLock<AgentPolicySnapshot>>,
    pub session_info: BrowserSessionInfo,
}

/// Registry tracking currently open isolated agent browser windows and the most
/// recently focused agent ID (used by global keyboard shortcuts).
#[derive(Debug, Default)]
pub struct WindowRegistry {
    open_windows: HashMap<String, OpenAgentWindow>,
    active_agent_id: Option<String>,
}

impl WindowRegistry {
    pub fn is_open(&self, agent_id: &str) -> bool {
        self.open_windows.contains_key(agent_id)
    }

    pub fn open_agent_ids(&self) -> Vec<String> {
        self.open_windows.keys().cloned().collect()
    }

    pub fn open_count(&self) -> usize {
        self.open_windows.len()
    }

    pub fn insert(&mut self, entry: OpenAgentWindow) {
        let id = entry.agent_id.clone();
        self.open_windows.insert(id.clone(), entry);
        self.active_agent_id = Some(id);
    }

    pub fn remove(&mut self, agent_id: &str) -> Option<OpenAgentWindow> {
        let removed = self.open_windows.remove(agent_id);
        if self.active_agent_id.as_deref() == Some(agent_id) {
            self.active_agent_id = self.open_windows.keys().next().cloned();
        }
        removed
    }

    pub fn get(&self, agent_id: &str) -> Option<&OpenAgentWindow> {
        self.open_windows.get(agent_id)
    }

    pub fn get_mut(&mut self, agent_id: &str) -> Option<&mut OpenAgentWindow> {
        self.open_windows.get_mut(agent_id)
    }

    pub fn set_active(&mut self, agent_id: Option<String>) {
        self.active_agent_id = agent_id;
    }

    pub fn active_agent_id(&self) -> Option<&str> {
        self.active_agent_id.as_deref()
    }
}

pub fn window_label_for(agent_id: &str) -> String {
    format!("agent-win-{agent_id}")
}

pub fn chrome_label_for(agent_id: &str) -> String {
    format!("agent-chrome-{agent_id}")
}

pub fn view_label_for(agent_id: &str) -> String {
    format!("agent-view-{agent_id}")
}

pub fn emit_open_agents_to_main<R: Runtime>(app: &AppHandle<R>, open_ids: Vec<String>) {
    let _ = app.emit_to(
        tauri::EventTarget::webview("main"),
        "agents:open-windows-changed",
        open_ids,
    );
}

pub fn focus_existing_window<R: Runtime>(app: &AppHandle<R>, window_label: &str) -> bool {
    if let Some(win) = app.get_window(window_label) {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
        return true;
    }
    false
}
