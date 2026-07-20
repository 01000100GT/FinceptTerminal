CREATE TABLE IF NOT EXISTS news_baselines (category TEXT PRIMARY KEY, hourly_counts TEXT, mean REAL DEFAULT 0, stddev REAL DEFAULT 0, sample_size INTEGER DEFAULT 0, updated_at INTEGER DEFAULT (strftime('%s','now')));
CREATE TABLE IF NOT EXISTS news_entity_cache (article_id TEXT PRIMARY KEY, entities_json TEXT, geo_lat REAL, geo_lon REAL, cached_at INTEGER DEFAULT (strftime('%s','now')));
CREATE TABLE IF NOT EXISTS news_instability (country_code TEXT PRIMARY KEY, cii_score INTEGER DEFAULT 0, level TEXT DEFAULT 'STABLE', signal_data TEXT, updated_at INTEGER DEFAULT (strftime('%s','now')));
