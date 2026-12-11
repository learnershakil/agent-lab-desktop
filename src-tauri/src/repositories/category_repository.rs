use rusqlite::{params, Connection, OptionalExtension};

use crate::error::{AppError, AppResult};
use crate::models::category::Category;

#[derive(Debug, Clone)]
pub struct CategoryRecord {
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

impl From<CategoryRecord> for Category {
    fn from(r: CategoryRecord) -> Self {
        Self {
            id: r.id,
            name: r.name,
            homepage_url: r.homepage_url,
            normalized_host: r.normalized_host,
            allowed_domains: r.allowed_domains,
            icon: r.icon,
            color: r.color,
            is_preset: r.is_preset,
            agent_count: r.agent_count,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

fn map_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<CategoryRecord> {
    let domains_json: String = row.get("allowed_domains_json")?;
    let allowed_domains: Vec<String> = serde_json::from_str(&domains_json).unwrap_or_default();
    let is_preset_int: i64 = row.get("is_preset")?;

    Ok(CategoryRecord {
        id: row.get("id")?,
        name: row.get("name")?,
        homepage_url: row.get("homepage_url")?,
        normalized_host: row.get("normalized_host")?,
        allowed_domains,
        icon: row.get("icon")?,
        color: row.get("color")?,
        is_preset: is_preset_int != 0,
        agent_count: row.get("agent_count")?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
    })
}

pub fn list_all(conn: &Connection) -> AppResult<Vec<CategoryRecord>> {
    let mut stmt = conn.prepare(
        "SELECT c.*, COUNT(a.id) AS agent_count
         FROM categories c
         LEFT JOIN agents a ON a.category_id = c.id
         GROUP BY c.id
         ORDER BY c.is_preset DESC, c.created_at ASC, c.name ASC;",
    )?;

    let rows = stmt.query_map([], map_row)?;
    let mut result = Vec::new();
    for item in rows {
        result.push(item?);
    }
    Ok(result)
}

pub fn find_by_id(conn: &Connection, id: &str) -> AppResult<Option<CategoryRecord>> {
    let mut stmt = conn.prepare(
        "SELECT c.*, COUNT(a.id) AS agent_count
         FROM categories c
         LEFT JOIN agents a ON a.category_id = c.id
         WHERE c.id = ?1
         GROUP BY c.id;",
    )?;
    Ok(stmt.query_row(params![id], map_row).optional()?)
}

pub fn insert(conn: &Connection, cat: &CategoryRecord) -> AppResult<()> {
    let domains_json = serde_json::to_string(&cat.allowed_domains)
        .map_err(|e| AppError::Internal(format!("Failed to serialize allowed domains: {e}")))?;
    conn.execute(
        "INSERT INTO categories (id, name, homepage_url, normalized_host, allowed_domains_json, icon, color, is_preset, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10);",
        params![
            cat.id,
            cat.name,
            cat.homepage_url,
            cat.normalized_host,
            domains_json,
            cat.icon,
            cat.color,
            if cat.is_preset { 1 } else { 0 },
            cat.created_at,
            cat.updated_at
        ],
    )
    .map_err(map_constraint_err)?;
    Ok(())
}

pub fn update(conn: &Connection, cat: &CategoryRecord) -> AppResult<()> {
    let domains_json = serde_json::to_string(&cat.allowed_domains)
        .map_err(|e| AppError::Internal(format!("Failed to serialize allowed domains: {e}")))?;
    let affected = conn
        .execute(
            "UPDATE categories
             SET name = ?1, homepage_url = ?2, normalized_host = ?3, allowed_domains_json = ?4, icon = ?5, color = ?6, updated_at = ?7
             WHERE id = ?8;",
            params![
                cat.name,
                cat.homepage_url,
                cat.normalized_host,
                domains_json,
                cat.icon,
                cat.color,
                cat.updated_at,
                cat.id
            ],
        )
        .map_err(map_constraint_err)?;

    if affected == 0 {
        return Err(AppError::NotFound(format!(
            "Category '{}' not found",
            cat.id
        )));
    }
    Ok(())
}

pub fn count_assigned_agents(conn: &Connection, category_id: &str) -> AppResult<i64> {
    Ok(conn.query_row(
        "SELECT COUNT(*) FROM agents WHERE category_id = ?1;",
        params![category_id],
        |row| row.get(0),
    )?)
}

pub fn delete_empty(conn: &Connection, id: &str) -> AppResult<()> {
    let affected = conn.execute("DELETE FROM categories WHERE id = ?1;", params![id])?;
    if affected == 0 {
        return Err(AppError::NotFound(format!("Category '{id}' not found")));
    }
    Ok(())
}

pub fn reassign_and_delete(
    conn: &mut Connection,
    source_category_id: &str,
    target_category_id: &str,
    now: i64,
) -> AppResult<()> {
    let tx = conn.transaction()?;
    tx.execute(
        "UPDATE agents SET category_id = ?1, updated_at = ?2 WHERE category_id = ?3;",
        params![target_category_id, now, source_category_id],
    )?;
    let deleted = tx.execute(
        "DELETE FROM categories WHERE id = ?1;",
        params![source_category_id],
    )?;
    if deleted == 0 {
        return Err(AppError::NotFound(format!(
            "Category '{source_category_id}' not found"
        )));
    }
    tx.commit()?;
    Ok(())
}

fn map_constraint_err(err: rusqlite::Error) -> AppError {
    if let rusqlite::Error::SqliteFailure(sqlite_err, _) = &err {
        if sqlite_err.code == rusqlite::ErrorCode::ConstraintViolation {
            return AppError::Conflict("A category with that name already exists".into());
        }
    }
    AppError::Database(err)
}
