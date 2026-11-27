use serde::{Deserialize, Serialize};

/// Persistent agent profile metadata.
///
/// `id` and `storage_key` are immutable for the lifetime of the agent so renaming,
/// editing descriptions, changing avatars, reordering, or reassigning categories
/// never invalidates the agent's browser session on disk.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentProfile {
    pub id: String,
    pub name: String,
    pub short_description: Option<String>,
    pub avatar_path: Option<String>,
    pub avatar_url: Option<String>,
    pub category_id: String,
    pub storage_key: String,
    pub sort_order: i64,
    pub created_at: i64,
    pub updated_at: i64,
    pub last_opened_at: Option<i64>,
}

/// Input payload for creating a new agent.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateAgentInput {
    pub name: String,
    pub short_description: Option<String>,
    pub avatar_source_path: Option<String>,
    pub category_id: String,
}

/// Input payload for updating an existing agent's mutable metadata.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateAgentInput {
    pub id: String,
    pub name: Option<String>,
    pub short_description: Option<String>,
    /// `Some("")` clears the avatar; `Some(source_path)` replaces it; `None` preserves it.
    pub avatar_source_path: Option<String>,
    pub category_id: Option<String>,
}
