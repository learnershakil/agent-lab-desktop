use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserNavStateEvent {
    pub agent_id: String,
    pub url: String,
    pub title: String,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub loading: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserProgressEvent {
    pub agent_id: String,
    pub progress: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserErrorEvent {
    pub agent_id: String,
    pub code: i32,
    pub description: String,
    pub failing_url: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserBlockedUrlEvent {
    pub agent_id: String,
    pub url: String,
    pub host: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserDownloadEvent {
    pub agent_id: String,
    pub file_name: String,
    pub path: Option<String>,
    pub status: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserSessionInfo {
    pub agent_id: String,
    pub agent_name: String,
    pub agent_avatar_url: Option<String>,
    pub category_id: String,
    pub category_name: String,
    pub category_color: Option<String>,
    pub category_homepage_url: String,
    pub category_host: String,
    pub storage_key: String,
    pub profile_dir: String,
    pub strict_sandbox: bool,
    pub allowed_hosts: Vec<String>,
    pub engine_verified: bool,
    pub pending_destination_url: Option<String>,
}
