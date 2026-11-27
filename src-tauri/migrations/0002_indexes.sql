-- 0002_indexes.sql
-- Secondary indexes for deterministic ordering and fast category filtering.

CREATE INDEX IF NOT EXISTS idx_agents_sort_order
    ON agents(sort_order ASC, created_at ASC);

CREATE INDEX IF NOT EXISTS idx_agents_category_id
    ON agents(category_id);
