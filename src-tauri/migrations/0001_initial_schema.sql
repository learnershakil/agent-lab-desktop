-- 0001_initial_schema.sql
-- Initial schema for Agents Lab Desktop:
-- Separates relational application metadata (categories, agents, app_settings)
-- from per-agent browser session storage directories on disk.

CREATE TABLE IF NOT EXISTS categories (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL UNIQUE COLLATE NOCASE,
    homepage_url TEXT NOT NULL,
    normalized_host TEXT NOT NULL,
    allowed_domains_json TEXT NOT NULL DEFAULT '[]',
    icon TEXT,
    color TEXT,
    is_preset INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS agents (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    short_description TEXT,
    avatar_path TEXT,
    category_id TEXT NOT NULL,
    storage_key TEXT NOT NULL UNIQUE,
    sort_order INTEGER NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    last_opened_at INTEGER,
    FOREIGN KEY (category_id)
        REFERENCES categories(id)
        ON DELETE RESTRICT
);

CREATE TABLE IF NOT EXISTS app_settings (
    key TEXT PRIMARY KEY NOT NULL,
    value TEXT NOT NULL
);
