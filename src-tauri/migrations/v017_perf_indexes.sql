CREATE INDEX IF NOT EXISTS idx_inst_broker ON instruments(broker_id);
CREATE INDEX IF NOT EXISTS idx_news_sort_ts ON news_articles(sort_ts);
