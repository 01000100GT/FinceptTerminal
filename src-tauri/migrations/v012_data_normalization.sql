CREATE TABLE IF NOT EXISTS data_mappings (
    id TEXT PRIMARY KEY, name TEXT NOT NULL, source_id TEXT
        REFERENCES data_sources(id) ON DELETE SET NULL,
    schema_name TEXT NOT NULL, base_url TEXT NOT NULL DEFAULT '', endpoint TEXT NOT NULL DEFAULT '',
    method TEXT NOT NULL DEFAULT 'GET', auth_type TEXT NOT NULL DEFAULT 'None',
    auth_token TEXT NOT NULL DEFAULT '', headers TEXT NOT NULL DEFAULT '', body TEXT NOT NULL DEFAULT '',
    parser TEXT NOT NULL DEFAULT 'JSONPath', cache_enabled INTEGER NOT NULL DEFAULT 1,
    cache_ttl INTEGER NOT NULL DEFAULT 300, field_mappings_json TEXT NOT NULL DEFAULT '[]',
    created_at TEXT DEFAULT (datetime('now')), updated_at TEXT DEFAULT (datetime('now'))
);
CREATE INDEX IF NOT EXISTS idx_data_mappings_source ON data_mappings(source_id);
CREATE INDEX IF NOT EXISTS idx_data_mappings_schema ON data_mappings(schema_name);
CREATE TABLE IF NOT EXISTS normalized_data (
    id TEXT PRIMARY KEY, mapping_id TEXT NOT NULL
        REFERENCES data_mappings(id) ON DELETE CASCADE,
    source_id TEXT REFERENCES data_sources(id) ON DELETE SET NULL, schema_name TEXT NOT NULL,
    normalized_json TEXT NOT NULL DEFAULT '{}', raw_json TEXT NOT NULL DEFAULT '{}',
    validation_errors TEXT NOT NULL DEFAULT '[]', data_hash TEXT NOT NULL DEFAULT '',
    extracted_at TEXT DEFAULT (datetime('now'))
);
CREATE INDEX IF NOT EXISTS idx_normalized_data_mapping
    ON normalized_data(mapping_id, extracted_at DESC);
CREATE INDEX IF NOT EXISTS idx_normalized_data_schema
    ON normalized_data(schema_name, extracted_at DESC);
