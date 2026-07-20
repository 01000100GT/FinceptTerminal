CREATE TABLE IF NOT EXISTS broker_accounts (
    id TEXT PRIMARY KEY, broker_id TEXT NOT NULL, display_name TEXT NOT NULL,
    paper_portfolio_id TEXT, trading_mode TEXT DEFAULT 'paper', is_active INTEGER DEFAULT 1,
    created_at TEXT NOT NULL,
    FOREIGN KEY (paper_portfolio_id) REFERENCES pt_portfolios(id) ON DELETE SET NULL
);
CREATE INDEX IF NOT EXISTS idx_broker_accounts_broker ON broker_accounts(broker_id);
