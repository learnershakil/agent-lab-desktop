use rusqlite::{params, Connection, OptionalExtension};

use crate::error::{AppError, AppResult};

#[derive(Debug, Clone)]
pub struct AgentRecord {
    pub id: String,
    pub name: String,
    pub short_description: Option<String>,
    pub avatar_path: Option<String>,
    pub category_id: String,
    pub storage_key: String,
    pub sort_order: i64,
    pub created_at: i64,
    pub updated_at: i64,
    pub last_opened_at: Option<i64>,
}

fn map_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<AgentRecord> {
    Ok(AgentRecord {
        id: row.get("id")?,
        name: row.get("name")?,
        short_description: row.get("short_description")?,
        avatar_path: row.get("avatar_path")?,
        category_id: row.get("category_id")?,
        storage_key: row.get("storage_key")?,
        sort_order: row.get("sort_order")?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
        last_opened_at: row.get("last_opened_at")?,
    })
}

pub fn list_all(conn: &Connection) -> AppResult<Vec<AgentRecord>> {
    let mut stmt = conn.prepare("SELECT * FROM agents ORDER BY sort_order ASC, created_at ASC;")?;
    let rows = stmt.query_map([], map_row)?;
    let mut result = Vec::new();
    for item in rows {
        result.push(item?);
    }
    Ok(result)
}

pub fn find_by_id(conn: &Connection, id: &str) -> AppResult<Option<AgentRecord>> {
    let mut stmt = conn.prepare("SELECT * FROM agents WHERE id = ?1;")?;
    Ok(stmt.query_row(params![id], map_row).optional()?)
}

pub fn next_sort_order(conn: &Connection) -> AppResult<i64> {
    let max_order: Option<i64> =
        conn.query_row("SELECT MAX(sort_order) FROM agents;", [], |row| row.get(0))?;
    Ok(max_order.map(|m| m + 1).unwrap_or(0))
}

pub fn insert(conn: &Connection, agent: &AgentRecord) -> AppResult<()> {
    conn.execute(
        "INSERT INTO agents (id, name, short_description, avatar_path, category_id, storage_key, sort_order, created_at, updated_at, last_opened_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10);",
        params![
            agent.id,
            agent.name,
            agent.short_description,
            agent.avatar_path,
            agent.category_id,
            agent.storage_key,
            agent.sort_order,
            agent.created_at,
            agent.updated_at,
            agent.last_opened_at
        ],
    )?;
    Ok(())
}

pub fn update_details(
    conn: &Connection,
    id: &str,
    name: &str,
    short_description: Option<&str>,
    avatar_path: Option<&str>,
    category_id: &str,
    updated_at: i64,
) -> AppResult<()> {
    let affected = conn.execute(
        "UPDATE agents
         SET name = ?1, short_description = ?2, avatar_path = ?3, category_id = ?4, updated_at = ?5
         WHERE id = ?6;",
        params![
            name,
            short_description,
            avatar_path,
            category_id,
            updated_at,
            id
        ],
    )?;
    if affected == 0 {
        return Err(AppError::NotFound(format!("Agent '{id}' not found")));
    }
    Ok(())
}

pub fn update_last_opened(conn: &Connection, id: &str, timestamp: i64) -> AppResult<()> {
    let affected = conn.execute(
        "UPDATE agents SET last_opened_at = ?1, updated_at = ?2 WHERE id = ?3;",
        params![timestamp, timestamp, id],
    )?;
    if affected == 0 {
        return Err(AppError::NotFound(format!("Agent '{id}' not found")));
    }
    Ok(())
}

pub fn delete(conn: &Connection, id: &str) -> AppResult<()> {
    let affected = conn.execute("DELETE FROM agents WHERE id = ?1;", params![id])?;
    if affected == 0 {
        return Err(AppError::NotFound(format!("Agent '{id}' not found")));
    }
    Ok(())
}

/// Persists a complete canonical ordering of all agent IDs inside a single SQLite transaction.
pub fn reorder_all(
    conn: &mut Connection,
    ordered_ids: &[String],
    updated_at: i64,
) -> AppResult<()> {
    let tx = conn.transaction()?;
    for (idx, agent_id) in ordered_ids.iter().enumerate() {
        let affected = tx.execute(
            "UPDATE agents SET sort_order = ?1, updated_at = ?2 WHERE id = ?3;",
            params![idx as i64, updated_at, agent_id],
        )?;
        if affected == 0 {
            return Err(AppError::NotFound(format!(
                "Cannot reorder missing agent '{agent_id}'"
            )));
        }
    }
    tx.commit()?;
    Ok(())
}

pub fn count_avatar_references(conn: &Connection, avatar_path: &str) -> AppResult<i64> {
    Ok(conn.query_row(
        "SELECT COUNT(*) FROM agents WHERE avatar_path = ?1;",
        params![avatar_path],
        |row| row.get(0),
    )?)
}
