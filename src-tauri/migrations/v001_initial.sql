-- Fincept Terminal Schema Migration
-- Generated from 32 C++ migration files
-- Note: Data migration logic (INSERT...SELECT, DROP, etc.) kept as-is

-- === v001: v001_initial.cpp ===
CREATE TABLE IF NOT EXISTS settings (  key TEXT PRIMARY KEY,  value TEXT,  category TEXT DEFAULT 'general',  updated_at TEXT DEFAULT (datetime('now'));
CREATE TABLE IF NOT EXISTS credentials (  id INTEGER PRIMARY KEY AUTOINCREMENT,  service_name TEXT NOT NULL UNIQUE,  username TEXT,  password TEXT,  api_key TEXT,  api_secret TEXT,  additional_data TEXT,  created_at TEXT DEFAULT (datetime('now')),  updated_at TEXT DEFAULT (datetime('now'));
CREATE TABLE IF NOT EXISTS key_value_storage (  key TEXT PRIMARY KEY,  value TEXT NOT NULL,  updated_at INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS watchlists (  id TEXT PRIMARY KEY,  name TEXT NOT NULL,  description TEXT DEFAULT '',  color TEXT DEFAULT '#FF6600',  sort_order INTEGER DEFAULT 0,  is_default INTEGER DEFAULT 0,  created_at TEXT DEFAULT (datetime('now')),  updated_at TEXT DEFAULT (datetime('now'));
CREATE TABLE IF NOT EXISTS watchlist_stocks (  id INTEGER PRIMARY KEY AUTOINCREMENT,  watchlist_id TEXT NOT NULL REFERENCES watchlists(id) ON DELETE CASCADE,  symbol TEXT NOT NULL,  name TEXT DEFAULT '',  exchange TEXT DEFAULT '',  notes TEXT,  sort_order INTEGER DEFAULT 0,  added_at TEXT DEFAULT (datetime('now')),  UNIQUE(watchlist_id, symbol);
CREATE INDEX IF NOT EXISTS idx_wl_stocks_wl ON watchlist_stocks(watchlist_id);
CREATE TABLE IF NOT EXISTS financial_notes (  id INTEGER PRIMARY KEY AUTOINCREMENT,  title TEXT NOT NULL,  content TEXT NOT NULL DEFAULT '',  category TEXT NOT NULL DEFAULT 'general',  priority TEXT DEFAULT 'MEDIUM',  tags TEXT,  tickers TEXT,  sentiment TEXT DEFAULT 'NEUTRAL',  is_favorite INTEGER DEFAULT 0,  is_archived INTEGER DEFAULT 0,  color_code TEXT DEFAULT '#FF8800',  attachments TEXT,  created_at TEXT DEFAULT (datetime('now')),  updated_at TEXT DEFAULT (datetime('now')),  reminder_date TEXT,  word_count INTEGER DEFAULT 0);
CREATE INDEX IF NOT EXISTS idx_notes_category ON financial_notes(category);
CREATE TABLE IF NOT EXISTS note_templates (  id INTEGER PRIMARY KEY AUTOINCREMENT,  name TEXT NOT NULL,  description TEXT,  content TEXT NOT NULL,  category TEXT NOT NULL DEFAULT 'general',  created_at TEXT DEFAULT (datetime('now'));
CREATE TABLE IF NOT EXISTS reports (  id INTEGER PRIMARY KEY AUTOINCREMENT,  title TEXT NOT NULL,  content_json TEXT,  created_at TEXT DEFAULT (datetime('now')),  updated_at TEXT DEFAULT (datetime('now'));
CREATE TABLE IF NOT EXISTS report_templates (  id TEXT PRIMARY KEY,  name TEXT NOT NULL,  description TEXT,  template_data TEXT NOT NULL,  created_at TEXT DEFAULT (datetime('now')),  updated_at TEXT DEFAULT (datetime('now'));
CREATE TABLE IF NOT EXISTS portfolio_holdings (  id INTEGER PRIMARY KEY AUTOINCREMENT,  symbol TEXT NOT NULL,  name TEXT DEFAULT '',  shares REAL NOT NULL DEFAULT 0,  avg_cost REAL NOT NULL DEFAULT 0,  active INTEGER DEFAULT 1,  added_at TEXT DEFAULT (datetime('now')),  updated_at TEXT DEFAULT (datetime('now'));
CREATE TABLE IF NOT EXISTS pt_portfolios (  id TEXT PRIMARY KEY,  name TEXT NOT NULL,  initial_balance REAL NOT NULL,  balance REAL NOT NULL,  currency TEXT DEFAULT 'USD',  leverage REAL DEFAULT 1.0,  margin_mode TEXT DEFAULT 'cross',  fee_rate REAL DEFAULT 0.001,  exchange TEXT DEFAULT '',  created_at TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS pt_orders (  id TEXT PRIMARY KEY,  portfolio_id TEXT NOT NULL REFERENCES pt_portfolios(id) ON DELETE CASCADE,  symbol TEXT NOT NULL,  side TEXT NOT NULL,  order_type TEXT NOT NULL,  quantity REAL NOT NULL,  price REAL,  stop_price REAL,  filled_qty REAL DEFAULT 0,  avg_price REAL,  status TEXT DEFAULT 'pending',  reduce_only INTEGER DEFAULT 0,  time_in_force TEXT DEFAULT 'GTC',  product TEXT,  exchange TEXT,  created_at TEXT NOT NULL,  filled_at TEXT);
CREATE TABLE IF NOT EXISTS pt_positions (  id TEXT PRIMARY KEY,  portfolio_id TEXT NOT NULL REFERENCES pt_portfolios(id) ON DELETE CASCADE,  symbol TEXT NOT NULL,  side TEXT NOT NULL,  quantity REAL NOT NULL,  entry_price REAL NOT NULL,  current_price REAL DEFAULT 0,  unrealized_pnl REAL DEFAULT 0,  realized_pnl REAL DEFAULT 0,  leverage REAL DEFAULT 1.0,  margin_mode TEXT DEFAULT 'cross',  liquidation_price REAL,  opened_at TEXT NOT NULL,  closed_at TEXT,  status TEXT DEFAULT 'open');
CREATE TABLE IF NOT EXISTS pt_trades (  id TEXT PRIMARY KEY,  portfolio_id TEXT NOT NULL REFERENCES pt_portfolios(id) ON DELETE CASCADE,  order_id TEXT NOT NULL REFERENCES pt_orders(id) ON DELETE CASCADE,  symbol TEXT NOT NULL,  side TEXT NOT NULL,  price REAL NOT NULL,  quantity REAL NOT NULL,  fee REAL DEFAULT 0,  pnl REAL DEFAULT 0,  timestamp TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS pt_margin_blocks (  id TEXT PRIMARY KEY,  portfolio_id TEXT NOT NULL REFERENCES pt_portfolios(id) ON DELETE CASCADE,  order_id TEXT NOT NULL UNIQUE REFERENCES pt_orders(id) ON DELETE CASCADE,  symbol TEXT NOT NULL,  blocked_amount REAL NOT NULL,  created_at TEXT DEFAULT (datetime('now'));
CREATE TABLE IF NOT EXISTS pt_holdings (  id TEXT PRIMARY KEY,  portfolio_id TEXT NOT NULL REFERENCES pt_portfolios(id) ON DELETE CASCADE,  symbol TEXT NOT NULL,  quantity REAL NOT NULL DEFAULT 0,  average_price REAL NOT NULL DEFAULT 0,  invested_value REAL NOT NULL DEFAULT 0,  current_price REAL NOT NULL DEFAULT 0,  current_value REAL NOT NULL DEFAULT 0,  pnl REAL DEFAULT 0,  pnl_percent REAL DEFAULT 0,  t1_quantity REAL DEFAULT 0,  available_quantity REAL DEFAULT 0,  created_at TEXT DEFAULT (datetime('now')),  updated_at TEXT DEFAULT (datetime('now')),  UNIQUE(portfolio_id, symbol);
CREATE INDEX IF NOT EXISTS idx_pt_orders_portfolio ON pt_orders(portfolio_id);
CREATE INDEX IF NOT EXISTS idx_pt_orders_status ON pt_orders(status);
CREATE INDEX IF NOT EXISTS idx_pt_positions_portfolio ON pt_positions(portfolio_id);
CREATE INDEX IF NOT EXISTS idx_pt_positions_status ON pt_positions(status);
CREATE INDEX IF NOT EXISTS idx_pt_trades_portfolio ON pt_trades(portfolio_id);
CREATE INDEX IF NOT EXISTS idx_pt_margin_blocks_portfolio ON pt_margin_blocks(portfolio_id);
CREATE INDEX IF NOT EXISTS idx_pt_holdings_portfolio ON pt_holdings(portfolio_id);
CREATE TABLE IF NOT EXISTS news_monitors (  id TEXT PRIMARY KEY,  label TEXT NOT NULL,  keywords TEXT NOT NULL,  color TEXT NOT NULL,  enabled INTEGER NOT NULL DEFAULT 1,  created_at TEXT DEFAULT (datetime('now')),  updated_at TEXT DEFAULT (datetime('now'));
CREATE TABLE IF NOT EXISTS user_rss_feeds (  id TEXT PRIMARY KEY,  name TEXT NOT NULL,  url TEXT NOT NULL UNIQUE,  category TEXT NOT NULL DEFAULT 'GENERAL',  region TEXT NOT NULL DEFAULT 'GLOBAL',  source_name TEXT NOT NULL DEFAULT '',  enabled INTEGER DEFAULT 1,  is_default INTEGER DEFAULT 0,  created_at TEXT DEFAULT (datetime('now')),  updated_at TEXT DEFAULT (datetime('now'));
INSERT OR IGNORE INTO watchlist_stocks (watchlist_id, symbol, name, added_at);
DROP TABLE IF EXISTS watchlist;
DROP TABLE IF EXISTS migrations;
DROP TABLE IF EXISTS notes;

-- === v002: v002_llm_chat.cpp ===
CREATE TABLE IF NOT EXISTS llm_configs (  provider TEXT PRIMARY KEY,  api_key TEXT,  base_url TEXT,  model TEXT NOT NULL,  is_active INTEGER DEFAULT 0,  created_at TEXT DEFAULT (datetime('now')),  updated_at TEXT DEFAULT (datetime('now'));
INSERT OR IGNORE INTO llm_configs (provider, api_key, base_url, model, is_active);
CREATE TABLE IF NOT EXISTS llm_global_settings (  id INTEGER PRIMARY KEY CHECK (id = 1),  temperature REAL DEFAULT 0.7,  max_tokens INTEGER DEFAULT 2000,  system_prompt TEXT DEFAULT '');
INSERT OR IGNORE INTO llm_global_settings (id, temperature, max_tokens, system_prompt);
CREATE TABLE IF NOT EXISTS llm_model_configs (  id TEXT PRIMARY KEY,  provider TEXT NOT NULL,  model_id TEXT NOT NULL,  display_name TEXT NOT NULL,  api_key TEXT,  base_url TEXT,  is_enabled INTEGER DEFAULT 1,  is_default INTEGER DEFAULT 0,  created_at TEXT DEFAULT (datetime('now')),  updated_at TEXT DEFAULT (datetime('now'));
CREATE INDEX IF NOT EXISTS idx_llm_models_provider ON llm_model_configs(provider);
CREATE TABLE IF NOT EXISTS chat_sessions (  id TEXT PRIMARY KEY,  title TEXT NOT NULL,  provider TEXT,  model TEXT,  message_count INTEGER DEFAULT 0,  created_at TEXT DEFAULT (datetime('now')),  updated_at TEXT DEFAULT (datetime('now'));
CREATE TABLE IF NOT EXISTS chat_messages (  id TEXT PRIMARY KEY,  session_id TEXT NOT NULL REFERENCES chat_sessions(id) ON DELETE CASCADE,  role TEXT NOT NULL CHECK (role IN ('user', 'assistant', 'system')),  content TEXT NOT NULL,  provider TEXT,  model TEXT,  tokens_used INTEGER,  timestamp TEXT DEFAULT (datetime('now'));
CREATE INDEX IF NOT EXISTS idx_chat_msg_session ON chat_messages(session_id);
CREATE TABLE IF NOT EXISTS chat_context_links (  session_id TEXT NOT NULL REFERENCES chat_sessions(id) ON DELETE CASCADE,  context_id TEXT NOT NULL,  is_active INTEGER DEFAULT 1,  added_at TEXT DEFAULT (datetime('now')),  PRIMARY KEY (session_id, context_id);

-- === v003: v003_data_mcp_agents.cpp ===
CREATE TABLE IF NOT EXISTS data_sources (  id TEXT PRIMARY KEY,  alias TEXT NOT NULL UNIQUE,  display_name TEXT NOT NULL,  description TEXT,  type TEXT NOT NULL CHECK (type IN ('websocket', 'rest_api')),  provider TEXT NOT NULL,  category TEXT,  config TEXT NOT NULL DEFAULT '{}',  enabled INTEGER DEFAULT 1,  tags TEXT,  created_at TEXT DEFAULT (datetime('now')),  updated_at TEXT DEFAULT (datetime('now'));
CREATE TABLE IF NOT EXISTS ws_provider_configs (  id INTEGER PRIMARY KEY AUTOINCREMENT,  provider_name TEXT NOT NULL UNIQUE,  enabled INTEGER DEFAULT 1,  api_key TEXT,  api_secret TEXT,  endpoint TEXT,  config_data TEXT,  created_at TEXT DEFAULT (datetime('now')),  updated_at TEXT DEFAULT (datetime('now'));
CREATE TABLE IF NOT EXISTS data_source_connections (  id TEXT PRIMARY KEY,  name TEXT NOT NULL,  type TEXT NOT NULL,  category TEXT NOT NULL,  config TEXT NOT NULL DEFAULT '{}',  status TEXT NOT NULL DEFAULT 'disconnected',  last_tested TEXT,  error_message TEXT,  created_at TEXT DEFAULT (datetime('now')),  updated_at TEXT DEFAULT (datetime('now'));
CREATE TABLE IF NOT EXISTS mcp_servers (  id TEXT PRIMARY KEY,  name TEXT NOT NULL,  description TEXT,  command TEXT NOT NULL,  args TEXT,  env TEXT,  category TEXT,  icon TEXT,  enabled INTEGER DEFAULT 1,  auto_start INTEGER DEFAULT 0,  status TEXT DEFAULT 'stopped',  created_at TEXT DEFAULT (datetime('now')),  updated_at TEXT DEFAULT (datetime('now'));
CREATE TABLE IF NOT EXISTS mcp_tools (  id TEXT PRIMARY KEY,  server_id TEXT NOT NULL REFERENCES mcp_servers(id) ON DELETE CASCADE,  name TEXT NOT NULL,  description TEXT,  input_schema TEXT,  created_at TEXT DEFAULT (datetime('now'));
CREATE INDEX IF NOT EXISTS idx_mcp_tools_server ON mcp_tools(server_id);
CREATE TABLE IF NOT EXISTS mcp_tool_usage_logs (  id INTEGER PRIMARY KEY AUTOINCREMENT,  server_id TEXT NOT NULL,  tool_name TEXT NOT NULL,  args TEXT,  result TEXT,  success INTEGER,  execution_time INTEGER,  error TEXT,  timestamp TEXT DEFAULT (datetime('now'));
CREATE TABLE IF NOT EXISTS internal_mcp_tool_settings (  tool_name TEXT PRIMARY KEY,  category TEXT NOT NULL,  is_enabled INTEGER DEFAULT 1,  updated_at TEXT DEFAULT (datetime('now'));
CREATE TABLE IF NOT EXISTS recorded_contexts (  id TEXT PRIMARY KEY,  tab_name TEXT NOT NULL,  data_type TEXT NOT NULL,  label TEXT,  raw_data TEXT NOT NULL,  metadata TEXT,  data_size INTEGER,  tags TEXT,  created_at TEXT DEFAULT (datetime('now'));
CREATE INDEX IF NOT EXISTS idx_contexts_tab ON recorded_contexts(tab_name);
CREATE TABLE IF NOT EXISTS recording_sessions (  id TEXT PRIMARY KEY,  tab_name TEXT NOT NULL,  is_active INTEGER DEFAULT 1,  auto_record INTEGER DEFAULT 0,  filters TEXT,  started_at TEXT DEFAULT (datetime('now')),  ended_at TEXT);
CREATE TABLE IF NOT EXISTS agent_configs (  id TEXT PRIMARY KEY,  name TEXT NOT NULL,  description TEXT,  config_json TEXT NOT NULL DEFAULT '{}',  category TEXT DEFAULT 'general',  is_default INTEGER DEFAULT 0,  is_active INTEGER DEFAULT 0,  created_at TEXT DEFAULT (datetime('now')),  updated_at TEXT DEFAULT (datetime('now'));

-- === v005: v005_dashboard_layout.cpp ===
CREATE TABLE IF NOT EXISTS dashboard_layouts (  id           INTEGER PRIMARY KEY AUTOINCREMENT,  profile_name TEXT NOT NULL DEFAULT 'default',  cols         INTEGER NOT NULL DEFAULT 12,  row_height   INTEGER NOT NULL DEFAULT 60,  margin       INTEGER NOT NULL DEFAULT 4,  is_active    INTEGER NOT NULL DEFAULT 0,  updated_at   TEXT DEFAULT (datetime('now')),  UNIQUE(profile_name);
CREATE TABLE IF NOT EXISTS dashboard_widget_instances (  instance_id   TEXT PRIMARY KEY,  layout_id     INTEGER NOT NULL REFERENCES dashboard_layouts(id) ON DELETE CASCADE,  widget_type   TEXT NOT NULL,  grid_x        INTEGER NOT NULL DEFAULT 0,  grid_y        INTEGER NOT NULL DEFAULT 0,  grid_w        INTEGER NOT NULL DEFAULT 4,  grid_h        INTEGER NOT NULL DEFAULT 3,  min_w         INTEGER NOT NULL DEFAULT 1,  min_h         INTEGER NOT NULL DEFAULT 2,  sort_order    INTEGER NOT NULL DEFAULT 0,  created_at    TEXT DEFAULT (datetime('now'));
CREATE INDEX IF NOT EXISTS idx_dwi_layout ON dashboard_widget_instances(layout_id);

-- === v006: v006_portfolio_multi.cpp ===
CREATE TABLE IF NOT EXISTS portfolios (  id          TEXT PRIMARY KEY,  name        TEXT NOT NULL,  owner       TEXT NOT NULL DEFAULT '',  currency    TEXT NOT NULL DEFAULT 'USD',  description TEXT DEFAULT '',  created_at  TEXT DEFAULT (datetime('now')),  updated_at  TEXT DEFAULT (datetime('now'));
CREATE TABLE IF NOT EXISTS portfolio_assets (  id                  INTEGER PRIMARY KEY AUTOINCREMENT,  portfolio_id        TEXT NOT NULL REFERENCES portfolios(id) ON DELETE CASCADE,  symbol              TEXT NOT NULL,  quantity            REAL NOT NULL DEFAULT 0,  avg_buy_price       REAL NOT NULL DEFAULT 0,  first_purchase_date TEXT DEFAULT (datetime('now')),  last_updated        TEXT DEFAULT (datetime('now')),  UNIQUE(portfolio_id, symbol);
CREATE INDEX IF NOT EXISTS idx_pa_portfolio ON portfolio_assets(portfolio_id);
CREATE TABLE IF NOT EXISTS portfolio_transactions (  id                TEXT PRIMARY KEY,  portfolio_id      TEXT NOT NULL REFERENCES portfolios(id) ON DELETE CASCADE,  symbol            TEXT NOT NULL,  transaction_type  TEXT NOT NULL CHECK(transaction_type IN ('BUY','SELL','DIVIDEND','SPLIT')),  quantity          REAL NOT NULL,  price             REAL NOT NULL,  total_value       REAL NOT NULL,  transaction_date  TEXT NOT NULL,  notes             TEXT DEFAULT '',  created_at        TEXT DEFAULT (datetime('now'));
CREATE INDEX IF NOT EXISTS idx_ptx_portfolio ON portfolio_transactions(portfolio_id);
CREATE INDEX IF NOT EXISTS idx_ptx_date ON portfolio_transactions(transaction_date);
CREATE TABLE IF NOT EXISTS portfolio_snapshots (  id                INTEGER PRIMARY KEY AUTOINCREMENT,  portfolio_id      TEXT NOT NULL REFERENCES portfolios(id) ON DELETE CASCADE,  total_value       REAL NOT NULL,  total_cost_basis  REAL NOT NULL,  total_pnl         REAL NOT NULL,  total_pnl_percent REAL NOT NULL,  snapshot_date     TEXT NOT NULL,  created_at        TEXT DEFAULT (datetime('now')),  UNIQUE(portfolio_id, snapshot_date);
CREATE INDEX IF NOT EXISTS idx_ps_portfolio ON portfolio_snapshots(portfolio_id);

-- === v007: v007_news_baselines.cpp ===
CREATE TABLE IF NOT EXISTS news_baselines (  category TEXT PRIMARY KEY,  hourly_counts TEXT,  mean REAL DEFAULT 0,  stddev REAL DEFAULT 0,  sample_size INTEGER DEFAULT 0,  updated_at INTEGER DEFAULT (strftime('%s','now'));
CREATE TABLE IF NOT EXISTS news_entity_cache (  article_id TEXT PRIMARY KEY,  entities_json TEXT,  geo_lat REAL,  geo_lon REAL,  cached_at INTEGER DEFAULT (strftime('%s','now'));
CREATE TABLE IF NOT EXISTS news_instability (  country_code TEXT PRIMARY KEY,  cii_score INTEGER DEFAULT 0,  level TEXT DEFAULT 'STABLE',  signal_data TEXT,  updated_at INTEGER DEFAULT (strftime('%s','now'));

-- === v008: v008_workflows.cpp ===
CREATE TABLE IF NOT EXISTS workflows (  id           TEXT PRIMARY KEY,  name         TEXT NOT NULL DEFAULT 'Untitled Workflow',  description  TEXT DEFAULT '',  status       TEXT NOT NULL DEFAULT 'draft',  static_data  TEXT DEFAULT '{}',  created_at   TEXT DEFAULT (datetime('now')),  updated_at   TEXT DEFAULT (datetime('now'));
CREATE TABLE IF NOT EXISTS workflow_nodes (  id               TEXT PRIMARY KEY,  workflow_id      TEXT NOT NULL REFERENCES workflows(id) ON DELETE CASCADE,  type             TEXT NOT NULL,  name             TEXT NOT NULL,  type_version     INTEGER NOT NULL DEFAULT 1,  pos_x            REAL NOT NULL DEFAULT 0,  pos_y            REAL NOT NULL DEFAULT 0,  parameters       TEXT DEFAULT '{}',  credentials      TEXT DEFAULT '{}',  disabled         INTEGER NOT NULL DEFAULT 0,  continue_on_fail INTEGER NOT NULL DEFAULT 0,  retry_on_fail    INTEGER NOT NULL DEFAULT 0,  max_tries        INTEGER NOT NULL DEFAULT 1,  sort_order       INTEGER NOT NULL DEFAULT 0);
CREATE INDEX IF NOT EXISTS idx_wn_workflow ON workflow_nodes(workflow_id);
CREATE TABLE IF NOT EXISTS workflow_edges (  id           TEXT PRIMARY KEY,  workflow_id  TEXT NOT NULL REFERENCES workflows(id) ON DELETE CASCADE,  source_node  TEXT NOT NULL,  target_node  TEXT NOT NULL,  source_port  TEXT NOT NULL,  target_port  TEXT NOT NULL,  animated     INTEGER NOT NULL DEFAULT 0);
CREATE INDEX IF NOT EXISTS idx_we_workflow ON workflow_edges(workflow_id);

-- === v009: v009_instruments.cpp ===
CREATE INDEX IF NOT EXISTS idx_inst_symbol ON instruments(symbol, exchange, broker_id);
CREATE INDEX IF NOT EXISTS idx_inst_token ON instruments(instrument_token, broker_id);
CREATE INDEX IF NOT EXISTS idx_inst_brsymbol ON instruments(brsymbol, brexchange, broker_id);
CREATE INDEX IF NOT EXISTS idx_inst_exchange ON instruments(exchange, broker_id, instrument_type);
CREATE INDEX IF NOT EXISTS idx_inst_name ON instruments(name, broker_id);

-- === v013: v013_news_articles.cpp ===
CREATE TABLE IF NOT EXISTS news_articles (  id           TEXT PRIMARY KEY,  headline     TEXT NOT NULL,  summary      TEXT,  source       TEXT,  region       TEXT,  category     TEXT,  link         TEXT,  sort_ts      INTEGER,  priority     TEXT,  sentiment    TEXT,  impact       TEXT,  tickers      TEXT,  tier         INTEGER DEFAULT 4,  lang         TEXT,  threat_level TEXT,  threat_cat   TEXT,  threat_conf  REAL DEFAULT 0,  source_flag  INTEGER DEFAULT 0,  fetched_at   INTEGER DEFAULT (strftime('%s','now'));
CREATE INDEX IF NOT EXISTS idx_news_articles_sort_ts ON news_articles(sort_ts DESC);
CREATE INDEX IF NOT EXISTS idx_news_articles_category ON news_articles(category);
CREATE INDEX IF NOT EXISTS idx_news_articles_source ON news_articles(source);
CREATE VIRTUAL TABLE IF NOT EXISTS news_fts USING fts5(  id UNINDEXED,  headline,  summary,  source UNINDEXED,  content='news_articles',  content_rowid='rowid',  tokenize='porter unicode61');
CREATE TRIGGER IF NOT EXISTS news_fts_ai AFTER INSERT ON news_articles BEGIN  INSERT INTO news_fts(rowid, id, headline, summary, source);
CREATE TRIGGER IF NOT EXISTS news_fts_ad AFTER DELETE ON news_articles BEGIN  INSERT INTO news_fts(news_fts, rowid, id, headline, summary, source);
CREATE TRIGGER IF NOT EXISTS news_fts_au AFTER UPDATE ON news_articles BEGIN  INSERT INTO news_fts(news_fts, rowid, id, headline, summary, source);

-- === v014: v014_llm_tools_toggle.cpp ===
ALTER TABLE llm_configs ADD COLUMN tools_enabled INTEGER DEFAULT 1;

-- === v016: v016_broker_accounts.cpp ===
CREATE TABLE IF NOT EXISTS broker_accounts (  id TEXT PRIMARY KEY,  broker_id TEXT NOT NULL,  display_name TEXT NOT NULL,  paper_portfolio_id TEXT,  trading_mode TEXT DEFAULT 'paper',  is_active INTEGER DEFAULT 1,  created_at TEXT NOT NULL,  FOREIGN KEY (paper_portfolio_id) REFERENCES pt_portfolios(id) ON DELETE SET NULL);
CREATE INDEX IF NOT EXISTS idx_broker_accounts_broker ON broker_accounts(broker_id);

-- === v017: v017_perf_indexes.cpp ===
CREATE INDEX IF NOT EXISTS idx_inst_broker ON instruments(broker_id);
CREATE INDEX IF NOT EXISTS idx_news_sort_ts ON news_articles(sort_ts);

-- === v018: v018_widget_config.cpp ===
ALTER TABLE dashboard_widget_instances ADD COLUMN config_json TEXT DEFAULT '{}';

-- === v019: v019_sector_cache.cpp ===
ALTER TABLE portfolio_assets ADD COLUMN sector TEXT DEFAULT '';
CREATE TABLE IF NOT EXISTS sector_cache (  symbol      TEXT PRIMARY KEY,  sector      TEXT NOT NULL DEFAULT '',  industry    TEXT DEFAULT '',  quote_type  TEXT DEFAULT '',  resolved_at INTEGER NOT NULL);

-- === v020: v020_security_audit_log.cpp ===
CREATE TABLE IF NOT EXISTS security_audit_log (  id     INTEGER PRIMARY KEY AUTOINCREMENT,  ts     INTEGER NOT NULL,  event  TEXT    NOT NULL,  detail TEXT    DEFAULT '');
CREATE INDEX IF NOT EXISTS idx_security_audit_ts ON security_audit_log(ts DESC);

-- === v021: v021_max_tokens_default.cpp ===
UPDATE llm_global_settings SET max_tokens = 0 WHERE max_tokens = 2000;
UPDATE llm_profiles SET max_tokens = 0 WHERE max_tokens = 2000;

-- === v022: v022_portfolio_broker_link.cpp ===
ALTER TABLE portfolios ADD COLUMN broker_account_id TEXT DEFAULT '';
ALTER TABLE portfolio_assets ADD COLUMN broker_symbol TEXT DEFAULT '';
ALTER TABLE portfolio_assets ADD COLUMN exchange TEXT DEFAULT '';
CREATE INDEX IF NOT EXISTS idx_portfolios_broker_account ON portfolios(broker_account_id);

-- === v023: v023_algo_trading_deploy.cpp ===
CREATE INDEX IF NOT EXISTS idx_algo_order_signals_status ON algo_order_signals(status, created_at);
CREATE INDEX IF NOT EXISTS idx_algo_order_signals_deployment ON algo_order_signals(deployment_id);
CREATE INDEX IF NOT EXISTS idx_algo_trades_deployment ON algo_trades(deployment_id, created_at);

-- === v024: v024_alpha_arena.cpp ===
CREATE INDEX IF NOT EXISTS idx_aa_agents_comp ON aa_agents(competition_id);
CREATE INDEX IF NOT EXISTS idx_aa_ticks_comp_seq ON aa_ticks(competition_id, seq DESC);
CREATE INDEX IF NOT EXISTS idx_aa_decisions_agent ON aa_decisions(agent_id, created_at DESC);
CREATE INDEX IF NOT EXISTS idx_aa_orders_agent ON aa_orders(agent_id, created_at DESC);
CREATE INDEX IF NOT EXISTS idx_aa_fills_order ON aa_fills(order_id);
CREATE UNIQUE INDEX IF NOT EXISTS idx_aa_positions_open ON aa_positions(agent_id, coin) WHERE closed_at IS NULL;
CREATE INDEX IF NOT EXISTS idx_aa_positions_agent ON aa_positions(agent_id, opened_at DESC);
CREATE INDEX IF NOT EXISTS idx_aa_pnl_agent ON aa_pnl_snapshots(agent_id, created_at DESC);
CREATE INDEX IF NOT EXISTS idx_aa_events_comp ON aa_events(competition_id, seq);
CREATE INDEX IF NOT EXISTS idx_aa_hitl_status ON aa_hitl_approvals(status, requested_at);

-- === v025: v025_oi_snapshots.cpp ===
CREATE INDEX IF NOT EXISTS idx_oi_snapshots_token_ts ON oi_snapshots(token, ts_minute DESC);

-- === v026: v026_strategies.cpp ===
CREATE INDEX IF NOT EXISTS idx_strategies_underlying ON strategies(underlying, modified_at DESC);

-- === v027: v027_fii_dii.cpp ===
CREATE INDEX IF NOT EXISTS idx_fii_dii_date ON fii_dii_daily(date_iso DESC);

-- === v028: v028_iv_history.cpp ===
CREATE INDEX IF NOT EXISTS idx_iv_history_underlying_date ON iv_history_daily(underlying, date_iso DESC);

-- === v030: v030_max_tool_rounds.cpp ===
ALTER TABLE llm_global_settings ADD COLUMN max_tool_rounds INTEGER DEFAULT 40;
UPDATE llm_global_settings SET max_tool_rounds = 40 WHERE max_tool_rounds IS NULL;

-- === v031: v031_rss_feeds.cpp ===
CREATE TABLE IF NOT EXISTS rss_feeds (  id TEXT PRIMARY KEY,  name TEXT NOT NULL,  url TEXT NOT NULL,  category TEXT NOT NULL DEFAULT 'MARKETS',  region TEXT NOT NULL DEFAULT 'GLOBAL',  source TEXT NOT NULL,  tier INTEGER NOT NULL DEFAULT 3,  is_builtin INTEGER NOT NULL DEFAULT 0,  enabled INTEGER NOT NULL DEFAULT 1,  created_at TEXT DEFAULT (datetime('now')),  updated_at TEXT DEFAULT (datetime('now'));
CREATE INDEX IF NOT EXISTS idx_rss_feeds_enabled ON rss_feeds(enabled);

-- === v032: v032_pending_orders.cpp ===
CREATE TABLE IF NOT EXISTS pending_orders (  id TEXT PRIMARY KEY,  account_id TEXT NOT NULL,  order_type TEXT NOT NULL,  order_data TEXT NOT NULL,  status TEXT NOT NULL DEFAULT 'pending',  created_at TEXT,  approved_at TEXT,  rejected_at TEXT,  rejection_reason TEXT,  broker_order_id TEXT);
CREATE INDEX IF NOT EXISTS idx_pending_orders_account_status ON pending_orders(account_id, status);
CREATE INDEX IF NOT EXISTS idx_pending_orders_status ON pending_orders(status);

-- === v033: v033_historify.cpp ===
CREATE TABLE IF NOT EXISTS market_data (  symbol TEXT NOT NULL,  exchange TEXT NOT NULL,  interval TEXT NOT NULL,  timestamp_ms INTEGER NOT NULL,  open REAL NOT NULL DEFAULT 0,  high REAL NOT NULL DEFAULT 0,  low REAL NOT NULL DEFAULT 0,  close REAL NOT NULL DEFAULT 0,  volume REAL NOT NULL DEFAULT 0,  oi REAL NOT NULL DEFAULT 0,  PRIMARY KEY (symbol, exchange, interval, timestamp_ms);
CREATE INDEX IF NOT EXISTS idx_market_data_series_time ON market_data (symbol, exchange, interval, timestamp_ms);
CREATE TABLE IF NOT EXISTS historify_watchlist (  symbol TEXT NOT NULL,  exchange TEXT NOT NULL,  interval TEXT NOT NULL,  added_at TEXT DEFAULT (datetime('now')),  PRIMARY KEY (symbol, exchange, interval);

-- === v034: v034_strategy_portfolio.cpp ===
CREATE TABLE IF NOT EXISTS saved_strategies (  id TEXT PRIMARY KEY,  name TEXT NOT NULL,  underlying TEXT,  notes TEXT,  legs_json TEXT NOT NULL DEFAULT '[]',  created_at TEXT);
CREATE INDEX IF NOT EXISTS idx_saved_strategies_underlying ON saved_strategies(underlying);
CREATE TABLE IF NOT EXISTS qty_freeze (  symbol TEXT NOT NULL,  exchange TEXT NOT NULL,  freeze_qty INTEGER NOT NULL,  PRIMARY KEY (symbol, exchange);
INSERT OR IGNORE INTO qty_freeze (symbol, exchange, freeze_qty) VALUES   ('NIFTY',      'NFO', 1800),  ('BANKNIFTY',  'NFO', 900),  ('FINNIFTY',   'NFO', 1800),  ('MIDCPNIFTY', 'NFO', 4200);

-- === v035: v035_news_analysis.cpp ===
CREATE TABLE IF NOT EXISTS news_analysis (  url TEXT PRIMARY KEY,  analysis_json TEXT NOT NULL,  created_at INTEGER NOT NULL DEFAULT (strftime('%s','now'));

-- === v043: v043_feed_subscriptions.cpp ===
CREATE TABLE IF NOT EXISTS feed_subscriptions (  id TEXT PRIMARY KEY,  name TEXT NOT NULL,  url TEXT NOT NULL,  refresh_sec INTEGER NOT NULL DEFAULT 300,  parse_mode TEXT NOT NULL DEFAULT 'auto',  format TEXT NOT NULL DEFAULT 'auto',  field_map TEXT NOT NULL DEFAULT '{}',  display_mode TEXT NOT NULL DEFAULT 'cards',  headers TEXT NOT NULL DEFAULT '{}',  enabled INTEGER NOT NULL DEFAULT 1,  sort_order INTEGER NOT NULL DEFAULT 0,  created_at TEXT DEFAULT (datetime('now')),  updated_at TEXT DEFAULT (datetime('now'));
CREATE INDEX IF NOT EXISTS idx_feed_subs_order ON feed_subscriptions(sort_order);

-- === v044: v044_feed_items.cpp ===
CREATE TABLE IF NOT EXISTS feed_items (  feed_id TEXT NOT NULL,  item_id TEXT NOT NULL,  title TEXT,  summary TEXT,  link TEXT,  source TEXT,  sort_ts INTEGER NOT NULL DEFAULT 0,  time TEXT,  fields_json TEXT NOT NULL DEFAULT '{}',  fetched_at INTEGER NOT NULL DEFAULT 0,  PRIMARY KEY (feed_id, item_id);
CREATE INDEX IF NOT EXISTS idx_feed_items_feed_ts ON feed_items(feed_id, sort_ts DESC);

-- === v048: v048_instruments_exchange_unique.cpp ===
ALTER TABLE instruments RENAME TO instruments_old_v048;
CREATE TABLE instruments (  id               INTEGER PRIMARY KEY AUTOINCREMENT,  instrument_token INTEGER NOT NULL,  exchange_token   INTEGER NOT NULL DEFAULT 0,  symbol           TEXT    NOT NULL,  brsymbol         TEXT    NOT NULL,  name             TEXT    NOT NULL DEFAULT '',  exchange         TEXT    NOT NULL,  brexchange       TEXT    NOT NULL DEFAULT '',  expiry           TEXT    NOT NULL DEFAULT '',  strike           REAL    NOT NULL DEFAULT 0,  lot_size         INTEGER NOT NULL DEFAULT 1,  instrument_type  TEXT    NOT NULL DEFAULT 'EQ',  tick_size        REAL    NOT NULL DEFAULT 0.05,  broker_id        TEXT    NOT NULL,  updated_at       TEXT    DEFAULT (datetime('now')),  broker_token     TEXT    NOT NULL DEFAULT '',  UNIQUE(instrument_token, exchange, broker_id);
INSERT OR IGNORE INTO instruments (instrument_token, exchange_token, symbol, brsymbol, name, exchange, brexchange,  expiry, strike, lot_size, instrument_type, tick_size, broker_id, updated_at, broker_token);
DROP TABLE instruments_old_v048;
