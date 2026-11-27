use serde::{Deserialize, Serialize};

/// First-class category entity mapping an AI service or custom website to agents.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Category {
    pub id: String,
    pub name: String,
    pub homepage_url: String,
    pub normalized_host: String,
    pub allowed_domains: Vec<String>,
    pub icon: Option<String>,
    pub color: Option<String>,
    pub is_preset: bool,
    pub agent_count: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

/// Input payload for creating a new category.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateCategoryInput {
    pub name: String,
    pub homepage_url: String,
    pub allowed_domains: Vec<String>,
    pub icon: Option<String>,
    pub color: Option<String>,
}

/// Input payload for updating an existing category.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCategoryInput {
    pub id: String,
    pub name: Option<String>,
    pub homepage_url: Option<String>,
    pub allowed_domains: Option<Vec<String>>,
    pub icon: Option<String>,
    pub color: Option<String>,
}
