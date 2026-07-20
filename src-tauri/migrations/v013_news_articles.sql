CREATE TABLE IF NOT EXISTS news_articles (
    id TEXT PRIMARY KEY, headline TEXT NOT NULL, summary TEXT, source TEXT, region TEXT,
    category TEXT, link TEXT, sort_ts INTEGER, priority TEXT, sentiment TEXT, impact TEXT,
    tickers TEXT, tier INTEGER DEFAULT 4, lang TEXT, threat_level TEXT, threat_cat TEXT,
    threat_conf REAL DEFAULT 0, source_flag INTEGER DEFAULT 0,
    fetched_at INTEGER DEFAULT (strftime('%s','now'))
);
CREATE INDEX IF NOT EXISTS idx_news_articles_sort_ts ON news_articles(sort_ts DESC);
CREATE INDEX IF NOT EXISTS idx_news_articles_category ON news_articles(category);
CREATE INDEX IF NOT EXISTS idx_news_articles_source ON news_articles(source);
CREATE VIRTUAL TABLE IF NOT EXISTS news_fts USING fts5(
    id UNINDEXED, headline, summary, source UNINDEXED,
    content='news_articles', content_rowid='rowid', tokenize='porter unicode61'
);
CREATE TRIGGER IF NOT EXISTS news_fts_ai AFTER INSERT ON news_articles BEGIN
    INSERT INTO news_fts(rowid, id, headline, summary, source)
    VALUES (new.rowid, new.id, new.headline, new.summary, new.source);
END;
CREATE TRIGGER IF NOT EXISTS news_fts_ad AFTER DELETE ON news_articles BEGIN
    INSERT INTO news_fts(news_fts, rowid, id, headline, summary, source)
    VALUES ('delete', old.rowid, old.id, old.headline, old.summary, old.source);
END;
CREATE TRIGGER IF NOT EXISTS news_fts_au AFTER UPDATE ON news_articles BEGIN
    INSERT INTO news_fts(news_fts, rowid, id, headline, summary, source)
    VALUES ('delete', old.rowid, old.id, old.headline, old.summary, old.source);
    INSERT INTO news_fts(rowid, id, headline, summary, source)
    VALUES (new.rowid, new.id, new.headline, new.summary, new.source);
END;
