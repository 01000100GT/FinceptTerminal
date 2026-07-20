CREATE TABLE IF NOT EXISTS custom_indices (
    id TEXT PRIMARY KEY, name TEXT NOT NULL UNIQUE, method TEXT NOT NULL,
    base_value REAL NOT NULL DEFAULT 1000, portfolio_id TEXT,
    constituents_json TEXT NOT NULL DEFAULT '[]',
    created_at TEXT DEFAULT (datetime('now')), updated_at TEXT DEFAULT (datetime('now'))
);
CREATE INDEX IF NOT EXISTS idx_custom_indices_name ON custom_indices(name);
CREATE TABLE IF NOT EXISTS custom_index_values (
    id INTEGER PRIMARY KEY AUTOINCREMENT, index_id TEXT NOT NULL
        REFERENCES custom_indices(id) ON DELETE CASCADE,
    date TEXT NOT NULL, value REAL NOT NULL, UNIQUE(index_id, date)
);
CREATE INDEX IF NOT EXISTS idx_custom_index_values_index_date
    ON custom_index_values(index_id, date DESC);
