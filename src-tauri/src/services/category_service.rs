use uuid::Uuid;

use crate::error::{AppError, AppResult};
use crate::models::category::{Category, CreateCategoryInput, UpdateCategoryInput};
use crate::repositories::{
    category_repository::{self, CategoryRecord},
    db::Database,
};
use crate::security::url_validator::{normalize_domain_entry, normalize_website_url};
use crate::utils::time::now_millis;

const MAX_CATEGORY_NAME_LEN: usize = 40;

pub fn list_categories(db: &Database) -> AppResult<Vec<Category>> {
    db.with_conn(|conn| {
        let records = category_repository::list_all(conn)?;
        Ok(records.into_iter().map(Category::from).collect())
    })
}

pub fn get_category(db: &Database, id: &str) -> AppResult<Category> {
    db.with_conn(|conn| {
        category_repository::find_by_id(conn, id)?
            .map(Category::from)
            .ok_or_else(|| AppError::NotFound(format!("Category '{id}' not found")))
    })
}

pub fn create_category(db: &Database, input: CreateCategoryInput) -> AppResult<Category> {
    let name = validate_category_name(&input.name)?;
    let normalized = normalize_website_url(&input.homepage_url)?;
    let allowed_domains = normalize_allowed_domains(&input.allowed_domains)?;
    let icon = normalize_optional_str(input.icon);
    let color = normalize_optional_color(input.color)?;

    let now = now_millis();
    let id = Uuid::new_v4().to_string();

    let record = CategoryRecord {
        id: id.clone(),
        name,
        homepage_url: normalized.url,
        normalized_host: normalized.host,
        allowed_domains,
        icon,
        color,
        is_preset: false,
        agent_count: 0,
        created_at: now,
        updated_at: now,
    };

    db.with_conn(|conn| {
        category_repository::insert(conn, &record)?;
        category_repository::find_by_id(conn, &id)?
            .map(Category::from)
            .ok_or_else(|| AppError::Internal("Created category disappeared".into()))
    })
}

pub fn update_category(db: &Database, input: UpdateCategoryInput) -> AppResult<Category> {
    let now = now_millis();
    db.with_conn(|conn| {
        let mut existing = category_repository::find_by_id(conn, &input.id)?
            .ok_or_else(|| AppError::NotFound(format!("Category '{}' not found", input.id)))?;

        if let Some(raw_name) = input.name {
            existing.name = validate_category_name(&raw_name)?;
        }
        if let Some(raw_url) = input.homepage_url {
            let normalized = normalize_website_url(&raw_url)?;
            existing.homepage_url = normalized.url;
            existing.normalized_host = normalized.host;
        }
        if let Some(domains) = input.allowed_domains {
            existing.allowed_domains = normalize_allowed_domains(&domains)?;
        }
        if let Some(icon) = input.icon {
            existing.icon = normalize_optional_str(Some(icon));
        }
        if let Some(color) = input.color {
            existing.color = normalize_optional_color(Some(color))?;
        }
        existing.updated_at = now;

        category_repository::update(conn, &existing)?;
        category_repository::find_by_id(conn, &input.id)?
            .map(Category::from)
            .ok_or_else(|| AppError::Internal("Updated category disappeared".into()))
    })
}

/// Deletes a category safely.
///
/// Invariant: Never silently deletes assigned agents. If agents belong to this category,
/// the caller must provide a valid `reassign_to_category_id` (which runs in a transaction);
/// otherwise `AppError::CategoryInUse` is returned.
pub fn delete_category(
    db: &Database,
    category_id: &str,
    reassign_to_category_id: Option<&str>,
) -> AppResult<()> {
    let now = now_millis();
    db.with_conn(|conn| {
        let existing = category_repository::find_by_id(conn, category_id)?
            .ok_or_else(|| AppError::NotFound(format!("Category '{category_id}' not found")))?;

        let assigned_count = category_repository::count_assigned_agents(conn, &existing.id)?;
        if assigned_count == 0 {
            return category_repository::delete_empty(conn, &existing.id);
        }

        let Some(target_id) = reassign_to_category_id.filter(|s| !s.trim().is_empty()) else {
            return Err(AppError::CategoryInUse(format!(
                "Category '{}' still has {} assigned agent(s). Reassign them before deleting.",
                existing.name, assigned_count
            )));
        };

        if target_id == existing.id {
            return Err(AppError::Validation(
                "Cannot reassign agents to the category being deleted".into(),
            ));
        }

        if category_repository::find_by_id(conn, target_id)?.is_none() {
            return Err(AppError::NotFound(format!(
                "Target reassignment category '{target_id}' not found"
            )));
        }

        category_repository::reassign_and_delete(conn, &existing.id, target_id, now)
    })
}

fn validate_category_name(raw: &str) -> AppResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation("Category name cannot be empty".into()));
    }
    if trimmed.chars().count() > MAX_CATEGORY_NAME_LEN {
        return Err(AppError::Validation(format!(
            "Category name cannot exceed {MAX_CATEGORY_NAME_LEN} characters"
        )));
    }
    Ok(trimmed.to_string())
}

fn normalize_allowed_domains(raw_domains: &[String]) -> AppResult<Vec<String>> {
    let mut normalized = Vec::new();
    for raw in raw_domains {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let domain = normalize_domain_entry(trimmed)?;
        if !normalized.contains(&domain) {
            normalized.push(domain);
        }
    }
    Ok(normalized)
}

fn normalize_optional_str(raw: Option<String>) -> Option<String> {
    raw.and_then(|s| {
        let t = s.trim();
        if t.is_empty() {
            None
        } else {
            Some(t.to_string())
        }
    })
}

fn normalize_optional_color(raw: Option<String>) -> AppResult<Option<String>> {
    let Some(s) = normalize_optional_str(raw) else {
        return Ok(None);
    };
    let valid_hex = s.starts_with('#')
        && (s.len() == 4 || s.len() == 7)
        && s[1..].chars().all(|c| c.is_ascii_hexdigit());
    if !valid_hex {
        return Err(AppError::Validation(
            "Category color must be a valid hex color (e.g. #F97316)".into(),
        ));
    }
    Ok(Some(s.to_ascii_uppercase()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::agent::CreateAgentInput;
    use crate::services::agent_service;
    use crate::utils::paths::AppPaths;
    use tempfile::TempDir;

    #[test]
    fn seeds_presets_and_enforces_deletion_safeguards() {
        let tmp = TempDir::new().unwrap();
        let paths = AppPaths::initialize(tmp.path().to_path_buf()).unwrap();
        let db = Database::open(&paths.db_path).unwrap();

        let cats = list_categories(&db).unwrap();
        assert_eq!(cats.len(), 3);
        assert!(cats
            .iter()
            .any(|c| c.name == "Gemini" && c.homepage_url == "https://gemini.google.com"));
        assert!(cats
            .iter()
            .any(|c| c.name == "ChatGPT" && c.homepage_url == "https://chatgpt.com"));
        assert!(cats
            .iter()
            .any(|c| c.name == "Muse" && c.homepage_url == "https://muse.ai"));

        // Create custom category
        let custom = create_category(
            &db,
            CreateCategoryInput {
                name: "Claude".into(),
                homepage_url: "claude.ai".into(),
                allowed_domains: vec!["accounts.google.com".into()],
                icon: Some("sparkles".into()),
                color: Some("#f97316".into()),
            },
        )
        .unwrap();
        assert_eq!(custom.homepage_url, "https://claude.ai");
        assert_eq!(custom.normalized_host, "claude.ai");

        // Duplicate name rejected
        assert!(matches!(
            create_category(
                &db,
                CreateCategoryInput {
                    name: "claude".into(),
                    homepage_url: "https://claude.ai".into(),
                    allowed_domains: vec![],
                    icon: None,
                    color: None,
                },
            ),
            Err(AppError::Conflict(_))
        ));

        // Assign an agent to custom category
        let agent = agent_service::create_agent(
            &db,
            &paths,
            CreateAgentInput {
                name: "Research".into(),
                short_description: None,
                avatar_source_path: None,
                category_id: custom.id.clone(),
            },
        )
        .unwrap();

        // Deleting non-empty category without reassignment must fail
        assert!(matches!(
            delete_category(&db, &custom.id, None),
            Err(AppError::CategoryInUse(_))
        ));

        // Reassigning to Muse and deleting succeeds without losing the agent
        let muse = cats.iter().find(|c| c.name == "Muse").unwrap();
        delete_category(&db, &custom.id, Some(&muse.id)).unwrap();

        let updated_agent = agent_service::get_agent(&db, &paths, &agent.id).unwrap();
        assert_eq!(updated_agent.category_id, muse.id);
        assert_eq!(updated_agent.storage_key, agent.storage_key);
    }
}
