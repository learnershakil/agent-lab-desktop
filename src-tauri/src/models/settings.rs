use serde::{Deserialize, Serialize};

/// Global application settings stored in SQLite `app_settings`.
///
/// Unlike the mobile edition, desktop has no global `defaultUrl`; each agent
/// derives its destination URL from its assigned `Category`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub strict_sandbox: bool,
    pub app_icon_path: Option<String>,
    pub app_icon_url: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSettingsInput {
    pub strict_sandbox: Option<bool>,
    /// `Some("")` resets to default bundled icon; `Some(source_path)` imports a new icon.
    pub app_icon_source_path: Option<String>,
}

/// Runtime diagnostics about the browser engine and persistent storage root.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineDiagnostics {
    pub engine_name: String,
    pub engine_version: String,
    pub isolation_mechanism: String,
    pub isolation_supported: bool,
    pub media_playback_enabled: bool,
    pub media_status_note: Option<String>,
    pub profiles_root_dir: String,
    pub database_path: String,
    pub open_agent_count: usize,
}
