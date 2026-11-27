use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

use rusqlite::{params, Connection};
use uuid::Uuid;

use crate::error::{AppError, AppResult};
use crate::utils::time::now_millis;

const MIGRATIONS: &[(i64, &str, &str)] = &[
    (
        1,
        "0001_initial_schema",
        include_str!("../../migrations/0001_initial_schema.sql"),
    ),
    (
        2,
        "0002_indexes",
        include_str!("../../migrations/0002_indexes.sql"),
    ),
];

/// Thread-safe SQLite connection manager with WAL journaling, foreign keys,
/// versioned migrations, and first-install preset category seeding.
pub struct Database {
    conn: Mutex<Connection>,
}

impl Database {
    /// Opens (or creates) the SQLite database at `db_path`, configures pragmas,
    /// executes pending migrations, and seeds initial presets on first install.
    pub fn open(db_path: &Path) -> AppResult<Self> {
        let mut conn = Connection::open(db_path)?;
        conn.busy_timeout(Duration::from_secs(5))?;
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;",
        )?;

        run_migrations(&mut conn)?;
        seed_initial_categories(&mut conn)?;

        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    /// Executes a read or write closure with exclusive access to the SQLite connection.
    pub fn with_conn<F, T>(&self, f: F) -> AppResult<T>
    where
        F: FnOnce(&mut Connection) -> AppResult<T>,
    {
        let mut guard = self
            .conn
            .lock()
            .map_err(|_| AppError::Internal("SQLite connection mutex poisoned".into()))?;
        f(&mut guard)
    }
}

fn run_migrations(conn: &mut Connection) -> AppResult<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS _migrations (
            version INTEGER PRIMARY KEY NOT NULL,
            name TEXT NOT NULL,
            applied_at INTEGER NOT NULL
        );",
    )?;

    for &(version, name, sql) in MIGRATIONS {
        let already_applied: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM _migrations WHERE version = ?1);",
            params![version],
            |row| row.get(0),
        )?;

        if !already_applied {
            let tx = conn.transaction()?;
            tx.execute_batch(sql)?;
            tx.execute(
                "INSERT INTO _migrations (version, name, applied_at) VALUES (?1, ?2, ?3);",
                params![version, name, now_millis()],
            )?;
            tx.commit()?;
        }
    }

    Ok(())
}

fn seed_initial_categories(conn: &mut Connection) -> AppResult<()> {
    let seeded_flag: Option<String> = conn
        .query_row(
            "SELECT value FROM app_settings WHERE key = 'seeded_initial_categories';",
            [],
            |row| row.get(0),
        )
        .ok();

    if seeded_flag.as_deref() == Some("true") {
        return Ok(());
    }

    let existing_count: i64 =
        conn.query_row("SELECT COUNT(*) FROM categories;", [], |row| row.get(0))?;

    let tx = conn.transaction()?;
    if existing_count == 0 {
        struct PresetCategory<'a> {
            name: &'a str,
            url: &'a str,
            host: &'a str,
            auth_domains: &'a [&'a str],
            icon: &'a str,
            color: &'a str,
        }

        let now = now_millis();
        let presets = [
            PresetCategory {
                name: "Gemini",
                url: "https://gemini.google.com",
                host: "gemini.google.com",
                auth_domains: &["accounts.google.com", "accounts.youtube.com"],
                icon: "sparkles",
                color: "#3B82F6",
            },
            PresetCategory {
                name: "ChatGPT",
                url: "https://chatgpt.com",
                host: "chatgpt.com",
                auth_domains: &[
                    "openai.com",
                    "auth.openai.com",
                    "auth0.openai.com",
                    "accounts.google.com",
                    "appleid.apple.com",
                    "login.microsoftonline.com",
                ],
                icon: "bot",
                color: "#10B981",
            },
            PresetCategory {
                name: "Muse",
                url: "https://muse.ai",
                host: "muse.ai",
                auth_domains: &[
                    "auth.meta.com",
                    "meta.com",
                    "meta.ai",
                    "facebook.com",
                    "instagram.com",
                    "accounts.google.com",
                ],
                icon: "cpu",
                color: "#F97316",
            },
        ];

        for preset in presets {
            let id = Uuid::new_v4().to_string();
            let domains_json = serde_json::to_string(preset.auth_domains).map_err(|e| {
                AppError::Internal(format!("Failed to serialize seed domains: {e}"))
            })?;
            tx.execute(
                "INSERT INTO categories (id, name, homepage_url, normalized_host, allowed_domains_json, icon, color, is_preset, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 1, ?8, ?9);",
                params![
                    id,
                    preset.name,
                    preset.url,
                    preset.host,
                    domains_json,
                    preset.icon,
                    preset.color,
                    now,
                    now
                ],
            )?;
        }
    }

    tx.execute(
        "INSERT OR REPLACE INTO app_settings (key, value) VALUES ('seeded_initial_categories', 'true');",
        [],
    )?;
    tx.commit()?;

    Ok(())
}
