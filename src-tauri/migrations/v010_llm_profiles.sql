CREATE TABLE IF NOT EXISTS llm_profiles (
    id TEXT PRIMARY KEY, name TEXT NOT NULL UNIQUE, provider TEXT NOT NULL,
    model_id TEXT NOT NULL, api_key TEXT NOT NULL DEFAULT '', base_url TEXT NOT NULL DEFAULT '',
    temperature REAL NOT NULL DEFAULT 0.7, max_tokens INTEGER NOT NULL DEFAULT 4096,
    system_prompt TEXT NOT NULL DEFAULT '', is_default INTEGER NOT NULL DEFAULT 0,
    created_at TEXT DEFAULT (datetime('now')), updated_at TEXT DEFAULT (datetime('now'))
);
CREATE UNIQUE INDEX IF NOT EXISTS idx_llm_profiles_default
    ON llm_profiles(is_default) WHERE is_default = 1;
CREATE TABLE IF NOT EXISTS llm_profile_assignments (
    id INTEGER PRIMARY KEY AUTOINCREMENT, context_type TEXT NOT NULL, context_id TEXT,
    profile_id TEXT NOT NULL REFERENCES llm_profiles(id) ON DELETE CASCADE,
    created_at TEXT DEFAULT (datetime('now')), updated_at TEXT DEFAULT (datetime('now')),
    UNIQUE(context_type, context_id)
);
CREATE INDEX IF NOT EXISTS idx_llm_assignments_context
    ON llm_profile_assignments(context_type, context_id);
INSERT OR IGNORE INTO llm_profiles
    (id, name, provider, model_id, api_key, base_url, temperature, max_tokens, is_default)
SELECT lower(hex(randomblob(16))), 'Default', c.provider,
       COALESCE(NULLIF(c.model, ''), 'gpt-4o'), COALESCE(c.api_key, ''),
       COALESCE(c.base_url, ''), COALESCE(gs.temperature, 0.7),
       COALESCE(gs.max_tokens, 4096), 1
FROM llm_configs c
LEFT JOIN llm_global_settings gs ON gs.id = 1
WHERE c.is_active = 1
LIMIT 1;
