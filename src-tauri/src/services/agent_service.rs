use std::collections::{HashMap, HashSet};

use uuid::Uuid;

use crate::error::{AppError, AppResult};
use crate::models::agent::{AgentProfile, CreateAgentInput, UpdateAgentInput};
use crate::repositories::{
    agent_repository::{self, AgentRecord},
    category_repository,
    db::Database,
};
use crate::services::avatar_service;
use crate::utils::paths::{safe_remove_profile_dir, storage_key_from_uuid, AppPaths};
use crate::utils::time::now_millis;

const MAX_AGENT_NAME_LEN: usize = 40;
const MAX_SHORT_DESC_LEN: usize = 80;

fn to_model(paths: &AppPaths, rec: AgentRecord) -> AgentProfile {
    let avatar_url = avatar_service::load_image_data_url(paths, rec.avatar_path.as_deref());
    AgentProfile {
        id: rec.id,
        name: rec.name,
        short_description: rec.short_description,
        avatar_path: rec.avatar_path,
        avatar_url,
        category_id: rec.category_id,
        storage_key: rec.storage_key,
        sort_order: rec.sort_order,
        created_at: rec.created_at,
        updated_at: rec.updated_at,
        last_opened_at: rec.last_opened_at,
    }
}

pub fn list_agents(db: &Database, paths: &AppPaths) -> AppResult<Vec<AgentProfile>> {
    let records = db.with_conn(|conn| agent_repository::list_all(conn))?;
    Ok(records.into_iter().map(|r| to_model(paths, r)).collect())
}

pub fn get_agent(db: &Database, paths: &AppPaths, id: &str) -> AppResult<AgentProfile> {
    let rec = db.with_conn(|conn| {
        agent_repository::find_by_id(conn, id)?
            .ok_or_else(|| AppError::NotFound(format!("Agent '{id}' not found")))
    })?;
    Ok(to_model(paths, rec))
}

pub fn create_agent(
    db: &Database,
    paths: &AppPaths,
    input: CreateAgentInput,
) -> AppResult<AgentProfile> {
    let name = validate_agent_name(&input.name)?;
    let short_description = validate_short_description(input.short_description)?;

    let avatar_path = match input.avatar_source_path.as_deref().map(str::trim) {
        Some(src) if !src.is_empty() => {
            Some(avatar_service::import_image(paths, src, "agent_avatar")?)
        }
        _ => None,
    };

    let id = Uuid::new_v4().to_string();
    let storage_key = storage_key_from_uuid(&id);
    let now = now_millis();

    // Provision the isolated browser directory before any WebView navigates.
    paths.ensure_profile_dir(&storage_key)?;

    let insert_result = db.with_conn(|conn| {
        if category_repository::find_by_id(conn, &input.category_id)?.is_none() {
            return Err(AppError::NotFound(format!(
                "Category '{}' not found",
                input.category_id
            )));
        }

        let sort_order = agent_repository::next_sort_order(conn)?;
        let record = AgentRecord {
            id: id.clone(),
            name,
            short_description,
            avatar_path: avatar_path.clone(),
            category_id: input.category_id,
            storage_key: storage_key.clone(),
            sort_order,
            created_at: now,
            updated_at: now,
            last_opened_at: Some(now),
        };
        agent_repository::insert(conn, &record)?;
        Ok(record)
    });

    match insert_result {
        Ok(rec) => Ok(to_model(paths, rec)),
        Err(err) => {
            if let Ok(dir) = paths.resolve_profile_dir(&storage_key) {
                let _ = safe_remove_profile_dir(&paths.browser_profiles_dir, &dir);
            }
            if let Some(rel) = avatar_path.as_deref() {
                avatar_service::cleanup_unreferenced_image(db, paths, rel);
            }
            Err(err)
        }
    }
}

pub fn update_agent(
    db: &Database,
    paths: &AppPaths,
    input: UpdateAgentInput,
) -> AppResult<AgentProfile> {
    let existing = db.with_conn(|conn| {
        agent_repository::find_by_id(conn, &input.id)?
            .ok_or_else(|| AppError::NotFound(format!("Agent '{}' not found", input.id)))
    })?;

    let new_name = match input.name {
        Some(n) => validate_agent_name(&n)?,
        None => existing.name.clone(),
    };

    let new_short_description = match input.short_description {
        Some(desc) => validate_short_description(Some(desc))?,
        None => existing.short_description.clone(),
    };

    let new_category_id = input
        .category_id
        .unwrap_or_else(|| existing.category_id.clone());

    let mut imported_new_avatar: Option<String> = None;
    let new_avatar_path = match input.avatar_source_path {
        Some(ref src) if src.trim().is_empty() => None,
        Some(ref src) => {
            let imported = avatar_service::import_image(paths, src, "agent_avatar")?;
            imported_new_avatar = Some(imported.clone());
            Some(imported)
        }
        None => existing.avatar_path.clone(),
    };

    let now = now_millis();
    let updated_res = db.with_conn(|conn| {
        if category_repository::find_by_id(conn, &new_category_id)?.is_none() {
            return Err(AppError::NotFound(format!(
                "Category '{new_category_id}' not found"
            )));
        }

        // Invariant: `id` and `storage_key` are NEVER modified on update.
        agent_repository::update_details(
            conn,
            &existing.id,
            &new_name,
            new_short_description.as_deref(),
            new_avatar_path.as_deref(),
            &new_category_id,
            now,
        )?;

        agent_repository::find_by_id(conn, &existing.id)?
            .ok_or_else(|| AppError::Internal("Updated agent disappeared".into()))
    });

    match updated_res {
        Ok(rec) => {
            if let Some(old_avatar) = existing.avatar_path.as_deref() {
                if rec.avatar_path.as_deref() != Some(old_avatar) {
                    avatar_service::cleanup_unreferenced_image(db, paths, old_avatar);
                }
            }
            Ok(to_model(paths, rec))
        }
        Err(err) => {
            if let Some(rel) = imported_new_avatar.as_deref() {
                avatar_service::cleanup_unreferenced_image(db, paths, rel);
            }
            Err(err)
        }
    }
}

pub fn mark_agent_opened(db: &Database, id: &str) -> AppResult<()> {
    let now = now_millis();
    db.with_conn(|conn| agent_repository::update_last_opened(conn, id, now))
}

/// Reorders agents persistently inside a single SQLite transaction.
///
/// Supports both:
/// - Full canonical list reordering (when `ordered_ids` contains every agent ID).
/// - Filtered category subset reordering (preserves canonical positions of agents outside
///   the subset while placing the reordered subset into their original canonical slots).
pub fn reorder_agents(
    db: &Database,
    paths: &AppPaths,
    ordered_ids: Vec<String>,
) -> AppResult<Vec<AgentProfile>> {
    if ordered_ids.is_empty() {
        return list_agents(db, paths);
    }

    let mut seen = HashSet::new();
    for id in &ordered_ids {
        if !seen.insert(id.as_str()) {
            return Err(AppError::Validation(format!(
                "Duplicate agent ID '{id}' in reorder payload"
            )));
        }
    }

    let now = now_millis();
    let updated_records = db.with_conn(|conn| {
        let current = agent_repository::list_all(conn)?;
        let current_map: HashMap<&str, usize> = current
            .iter()
            .enumerate()
            .map(|(idx, a)| (a.id.as_str(), idx))
            .collect();

        for id in &ordered_ids {
            if !current_map.contains_key(id.as_str()) {
                return Err(AppError::NotFound(format!(
                    "Cannot reorder unknown agent '{id}'"
                )));
            }
        }

        let canonical_ids: Vec<String> = if ordered_ids.len() == current.len() {
            ordered_ids
        } else {
            // Replace only the slots occupied by the subset in canonical order.
            let subset_set: HashSet<String> = ordered_ids.iter().cloned().collect();
            let mut subset_iter = ordered_ids.into_iter();
            current
                .iter()
                .map(|agent| {
                    if subset_set.contains(&agent.id) {
                        subset_iter.next().unwrap_or_else(|| agent.id.clone())
                    } else {
                        agent.id.clone()
                    }
                })
                .collect()
        };

        agent_repository::reorder_all(conn, &canonical_ids, now)?;
        agent_repository::list_all(conn)
    })?;

    Ok(updated_records
        .into_iter()
        .map(|r| to_model(paths, r))
        .collect())
}

/// Deletes an agent's metadata row AFTER its browser profile directory has been removed.
/// Browser window closure and WebKit data cleanup must be orchestrated by `browser_service`
/// before calling this persistence cleanup.
pub fn remove_agent_record_and_assets(
    db: &Database,
    paths: &AppPaths,
    agent_id: &str,
) -> AppResult<()> {
    let existing = db.with_conn(|conn| {
        agent_repository::find_by_id(conn, agent_id)?
            .ok_or_else(|| AppError::NotFound(format!("Agent '{agent_id}' not found")))
    })?;

    let profile_dir = paths.resolve_profile_dir(&existing.storage_key)?;
    safe_remove_profile_dir(&paths.browser_profiles_dir, &profile_dir)?;

    db.with_conn(|conn| agent_repository::delete(conn, &existing.id))?;

    if let Some(avatar_rel) = existing.avatar_path.as_deref() {
        avatar_service::cleanup_unreferenced_image(db, paths, avatar_rel);
    }

    Ok(())
}

fn validate_agent_name(raw: &str) -> AppResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation("Agent name cannot be empty".into()));
    }
    if trimmed.chars().count() > MAX_AGENT_NAME_LEN {
        return Err(AppError::Validation(format!(
            "Agent name cannot exceed {MAX_AGENT_NAME_LEN} characters"
        )));
    }
    Ok(trimmed.to_string())
}

fn validate_short_description(raw: Option<String>) -> AppResult<Option<String>> {
    let Some(text) = raw else {
        return Ok(None);
    };
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed.chars().count() > MAX_SHORT_DESC_LEN {
        return Err(AppError::Validation(format!(
            "Short description cannot exceed {MAX_SHORT_DESC_LEN} characters"
        )));
    }
    Ok(Some(trimmed.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::category_service;
    use tempfile::TempDir;

    #[test]
    fn agent_lifecycle_preserves_immutable_storage_key_and_persists_ordering() {
        let tmp = TempDir::new().unwrap();
        let paths = AppPaths::initialize(tmp.path().to_path_buf()).unwrap();
        let db = Database::open(&paths.db_path).unwrap();
        let cats = category_service::list_categories(&db).unwrap();
        let gemini = cats.iter().find(|c| c.name == "Gemini").unwrap();
        let chatgpt = cats.iter().find(|c| c.name == "ChatGPT").unwrap();

        // Duplicate names still get unique IDs & storage keys
        let a1 = create_agent(
            &db,
            &paths,
            CreateAgentInput {
                name: "Work".into(),
                short_description: Some("Primary account".into()),
                avatar_source_path: None,
                category_id: gemini.id.clone(),
            },
        )
        .unwrap();
        let a2 = create_agent(
            &db,
            &paths,
            CreateAgentInput {
                name: "Work".into(),
                short_description: None,
                avatar_source_path: None,
                category_id: chatgpt.id.clone(),
            },
        )
        .unwrap();
        let a3 = create_agent(
            &db,
            &paths,
            CreateAgentInput {
                name: "Research".into(),
                short_description: None,
                avatar_source_path: None,
                category_id: gemini.id.clone(),
            },
        )
        .unwrap();

        assert_ne!(a1.id, a2.id);
        assert_ne!(a1.storage_key, a2.storage_key);

        // Editing name and category preserves storage_key
        let edited = update_agent(
            &db,
            &paths,
            UpdateAgentInput {
                id: a1.id.clone(),
                name: Some("Pegu".into()),
                short_description: Some("Renamed".into()),
                avatar_source_path: None,
                category_id: Some(chatgpt.id.clone()),
            },
        )
        .unwrap();
        assert_eq!(edited.storage_key, a1.storage_key);
        assert_eq!(edited.category_id, chatgpt.id);

        // Full reorder: [a3, a2, a1]
        let reordered = reorder_agents(
            &db,
            &paths,
            vec![a3.id.clone(), a2.id.clone(), a1.id.clone()],
        )
        .unwrap();
        let ids: Vec<String> = reordered.iter().map(|a| a.id.clone()).collect();
        assert_eq!(ids, vec![a3.id.clone(), a2.id.clone(), a1.id.clone()]);

        // Filtered reorder on ChatGPT subset [a2, a1] -> swap to [a1, a2]
        let after_subset = reorder_agents(&db, &paths, vec![a1.id.clone(), a2.id.clone()]).unwrap();
        let ids_after: Vec<String> = after_subset.iter().map(|a| a.id.clone()).collect();
        assert_eq!(ids_after, vec![a3.id.clone(), a1.id.clone(), a2.id.clone()]);

        // Invalid reorder rolls back cleanly
        assert!(reorder_agents(&db, &paths, vec![a1.id.clone(), "missing-id".into()]).is_err());
        let after_fail: Vec<String> = list_agents(&db, &paths)
            .unwrap()
            .into_iter()
            .map(|a| a.id)
            .collect();
        assert_eq!(
            after_fail,
            vec![a3.id.clone(), a1.id.clone(), a2.id.clone()]
        );

        // Deleting a2 removes only a2's directory
        let dir_a1 = paths.resolve_profile_dir(&a1.storage_key).unwrap();
        let dir_a2 = paths.resolve_profile_dir(&a2.storage_key).unwrap();
        std::fs::write(dir_a1.join("cookies"), b"A1").unwrap();
        std::fs::write(dir_a2.join("cookies"), b"A2").unwrap();

        remove_agent_record_and_assets(&db, &paths, &a2.id).unwrap();
        assert!(!dir_a2.exists());
        assert!(dir_a1.exists());
        assert_eq!(std::fs::read(dir_a1.join("cookies")).unwrap(), b"A1");
    }
}
