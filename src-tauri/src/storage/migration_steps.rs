use std::path::Path;

use rusqlite::Connection;

use super::migrations::{MigrationSource, MigrationTarget, MigrationUnit};
use super::StorageError;

pub fn units(migrations_dir: &Path) -> Vec<MigrationUnit> {
    vec![
        unit(14, "llm_tools_toggle", MigrationTarget::Primary, v014),
        unit(15, "screen_state", MigrationTarget::Coordinated, v015_cache),
        unit(18, "widget_config", MigrationTarget::Primary, v018),
        unit(19, "sector_cache", MigrationTarget::Primary, v019),
        unit(22, "portfolio_broker_link", MigrationTarget::Primary, v022),
        unit(23, "algo_trading_deploy", MigrationTarget::Primary, v023),
        unit(24, "alpha_arena", MigrationTarget::Primary, v024),
        unit(25, "oi_snapshots", MigrationTarget::Primary, v025),
        unit(26, "strategies", MigrationTarget::Primary, v026),
        unit(27, "fii_dii", MigrationTarget::Primary, v027),
        unit(28, "iv_history", MigrationTarget::Primary, v028),
        unit(29, "secure_credentials", MigrationTarget::Primary, v029),
        unit(30, "max_tool_rounds", MigrationTarget::Primary, v030),
        unit(31, "rss_feeds", MigrationTarget::Primary, v031),
        unit(32, "pending_orders", MigrationTarget::Primary, v032),
        unit(33, "historify", MigrationTarget::Primary, v033),
        unit(34, "strategy_portfolio", MigrationTarget::Primary, v034),
        unit(35, "news_analysis", MigrationTarget::Primary, v035),
        unit(36, "instrument_broker_token", MigrationTarget::Primary, v036),
        unit(37, "cloud_sync", MigrationTarget::Primary, v037),
        unit(38, "notebooks", MigrationTarget::Primary, v038),
        unit(39, "algo_schema_fix", MigrationTarget::Primary, v039),
        unit(40, "paper_trading_realism", MigrationTarget::Primary, v040),
        unit(41, "scan_watches", MigrationTarget::Primary, v041),
        unit(42, "scan_watch_events", MigrationTarget::Primary, v042),
        unit(43, "feed_subscriptions", MigrationTarget::Primary, v043),
        unit(44, "feed_items", MigrationTarget::Primary, v044),
        unit(45, "scan_watch_universe", MigrationTarget::Primary, v045),
        unit(46, "fno_algo", MigrationTarget::Primary, v046),
        unit(47, "algo_multileg_trades", MigrationTarget::Primary, v047),
        unit(48, "instruments_exchange_unique", MigrationTarget::Primary, v048),
        unit(49, "order_baskets", MigrationTarget::Primary, v049),
        unit(50, "alpha_arena_rewrite", MigrationTarget::Primary, v050),
    ]
    .into_iter()
    .map(|mut migration| {
        if migration.version == 15 {
            migration.source = MigrationSource::Coordinated {
                cache: v015_cache,
                primary: None,
            };
        }
        let _ = migrations_dir;
        migration
    })
    .collect()
}

fn unit(
    version: i64,
    name: &str,
    target: MigrationTarget,
    step: fn(&Connection) -> Result<(), StorageError>,
) -> MigrationUnit {
    MigrationUnit {
        version,
        name: name.into(),
        target,
        source: MigrationSource::Rust(step),
    }
}

fn add_column_if_missing(
    conn: &Connection,
    table: &str,
    column: &str,
    definition: &str,
) -> Result<(), StorageError> {
    let exists: bool = conn.query_row(
        &format!(
            "SELECT EXISTS(SELECT 1 FROM pragma_table_info('{}') WHERE name = '{}')",
            table, column
        ),
        [],
        |row| row.get(0),
    )?;
    if !exists {
        conn.execute_batch(&format!(
            "ALTER TABLE {} ADD COLUMN {} {}",
            table, column, definition
        ))?;
    }
    Ok(())
}

/// v049: Order baskets — Zerodha-style saved order groups.
///
/// A basket is a named collection of order legs (symbol/side/qty/type/price/product)
/// stored as JSON. The same basket can execute on any broker account via UnifiedTrading
/// at runtime, enabling multi-broker or multi-account batch order placement.
fn v049(conn: &Connection) -> Result<(), StorageError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS order_baskets (
            id         TEXT PRIMARY KEY,
            name       TEXT NOT NULL,
            legs       TEXT NOT NULL DEFAULT '[]',
            created_at TEXT DEFAULT (datetime('now')),
            updated_at TEXT DEFAULT (datetime('now'))
        )",
    )?;
    Ok(())
}

/// v050: Alpha Arena ground-up rewrite.
///
/// Drops all v024 aa_* tables (non-functional prototype: model picker never saw
/// Providers config, paper venue had no market data) and creates new arena_* schema.
/// Old competition data is intentionally NOT migrated.
///
/// New schema:
/// - arena_competitions: competition metadata (venue, instruments, capital, cadence)
/// - arena_agents: agent instances (provider, model_id, status, halt_reason)
/// - arena_rounds: round execution state (seq, market_snapshot_json, status)
/// - arena_decisions: agent LLM responses (prompt, actions_json, tokens, latency)
/// - arena_orders: executed orders (coin, side, action, qty, price, leverage, fee, pnl)
/// - arena_positions: current positions (coin, side, qty, entry_price, leverage, funding)
/// - arena_accounts: agent balances (balance)
/// - arena_equity_snapshots: historical equity curve (equity, balance, unrealized_pnl)
/// - arena_events: audit log (type, payload_json)
fn v050(conn: &Connection) -> Result<(), StorageError> {
    // 1. Drop old aa_* schema (children before parents, v024 data not migrated)
    conn.execute_batch(
        "DROP TABLE IF EXISTS aa_hitl_approvals;
         DROP TABLE IF EXISTS aa_events;
         DROP TABLE IF EXISTS aa_pnl_snapshots;
         DROP TABLE IF EXISTS aa_positions;
         DROP TABLE IF EXISTS aa_fills;
         DROP TABLE IF EXISTS aa_orders;
         DROP TABLE IF EXISTS aa_decisions;
         DROP TABLE IF EXISTS aa_ticks;
         DROP TABLE IF EXISTS aa_prompts;
         DROP TABLE IF EXISTS aa_agents;
         DROP TABLE IF EXISTS aa_competitions;",
    )?;

    // 2. Create new arena_* schema
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS arena_competitions (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            status TEXT NOT NULL DEFAULT 'created',
            venue TEXT NOT NULL DEFAULT 'paper',
            instruments_json TEXT NOT NULL DEFAULT '[]',
            capital_per_agent REAL NOT NULL DEFAULT 10000,
            cadence_seconds INTEGER NOT NULL DEFAULT 180,
            max_leverage REAL NOT NULL DEFAULT 10,
            system_prompt_override TEXT NOT NULL DEFAULT '',
            live_mode INTEGER NOT NULL DEFAULT 0,
            created_at INTEGER NOT NULL DEFAULT 0,
            started_at INTEGER NOT NULL DEFAULT 0,
            ended_at INTEGER NOT NULL DEFAULT 0
        );
        CREATE TABLE IF NOT EXISTS arena_agents (
            id TEXT PRIMARY KEY,
            competition_id TEXT NOT NULL,
            provider TEXT NOT NULL,
            model_id TEXT NOT NULL,
            display_name TEXT NOT NULL,
            color_hex TEXT NOT NULL DEFAULT '',
            source_kind TEXT NOT NULL DEFAULT 'provider',
            source_ref TEXT NOT NULL DEFAULT '',
            status TEXT NOT NULL DEFAULT 'active',
            halt_reason TEXT NOT NULL DEFAULT '',
            consecutive_failures INTEGER NOT NULL DEFAULT 0
        );
        CREATE TABLE IF NOT EXISTS arena_rounds (
            competition_id TEXT NOT NULL,
            seq INTEGER NOT NULL,
            started_at INTEGER NOT NULL DEFAULT 0,
            completed_at INTEGER NOT NULL DEFAULT 0,
            market_snapshot_json TEXT NOT NULL DEFAULT '',
            status TEXT NOT NULL DEFAULT 'running',
            PRIMARY KEY (competition_id, seq)
        );
        CREATE TABLE IF NOT EXISTS arena_decisions (
            id TEXT PRIMARY KEY,
            competition_id TEXT NOT NULL,
            agent_id TEXT NOT NULL,
            round_seq INTEGER NOT NULL,
            system_prompt TEXT NOT NULL DEFAULT '',
            user_prompt TEXT NOT NULL DEFAULT '',
            raw_response TEXT NOT NULL DEFAULT '',
            actions_json TEXT NOT NULL DEFAULT '[]',
            parse_error TEXT NOT NULL DEFAULT '',
            status TEXT NOT NULL DEFAULT 'ok',
            latency_ms INTEGER NOT NULL DEFAULT 0,
            prompt_tokens INTEGER NOT NULL DEFAULT 0,
            completion_tokens INTEGER NOT NULL DEFAULT 0,
            ts INTEGER NOT NULL DEFAULT 0
        );
        CREATE TABLE IF NOT EXISTS arena_orders (
            id TEXT PRIMARY KEY,
            competition_id TEXT NOT NULL,
            agent_id TEXT NOT NULL,
            round_seq INTEGER NOT NULL,
            coin TEXT NOT NULL,
            side TEXT NOT NULL DEFAULT '',
            action TEXT NOT NULL,
            qty REAL NOT NULL DEFAULT 0,
            price REAL NOT NULL DEFAULT 0,
            notional_usd REAL NOT NULL DEFAULT 0,
            leverage REAL NOT NULL DEFAULT 1,
            fee REAL NOT NULL DEFAULT 0,
            realized_pnl REAL NOT NULL DEFAULT 0,
            status TEXT NOT NULL DEFAULT 'filled',
            reject_reason TEXT NOT NULL DEFAULT '',
            ts INTEGER NOT NULL DEFAULT 0
        );
        CREATE TABLE IF NOT EXISTS arena_positions (
            competition_id TEXT NOT NULL,
            agent_id TEXT NOT NULL,
            coin TEXT NOT NULL,
            side TEXT NOT NULL,
            qty REAL NOT NULL DEFAULT 0,
            entry_price REAL NOT NULL DEFAULT 0,
            leverage REAL NOT NULL DEFAULT 1,
            funding_accrued REAL NOT NULL DEFAULT 0,
            PRIMARY KEY (competition_id, agent_id, coin)
        );
        CREATE TABLE IF NOT EXISTS arena_accounts (
            competition_id TEXT NOT NULL,
            agent_id TEXT NOT NULL,
            balance REAL NOT NULL DEFAULT 0,
            PRIMARY KEY (competition_id, agent_id)
        );
        CREATE TABLE IF NOT EXISTS arena_equity_snapshots (
            competition_id TEXT NOT NULL,
            agent_id TEXT NOT NULL,
            round_seq INTEGER NOT NULL,
            ts INTEGER NOT NULL DEFAULT 0,
            equity REAL NOT NULL DEFAULT 0,
            balance REAL NOT NULL DEFAULT 0,
            unrealized_pnl REAL NOT NULL DEFAULT 0,
            PRIMARY KEY (competition_id, agent_id, round_seq)
        );
        CREATE TABLE IF NOT EXISTS arena_events (
            seq INTEGER PRIMARY KEY AUTOINCREMENT,
            competition_id TEXT NOT NULL DEFAULT '',
            agent_id TEXT NOT NULL DEFAULT '',
            type TEXT NOT NULL,
            payload_json TEXT NOT NULL DEFAULT '{}',
            ts INTEGER NOT NULL DEFAULT 0
        );",
    )?;

    // 3. Create indices
    conn.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_arena_agents_comp ON arena_agents(competition_id);
         CREATE INDEX IF NOT EXISTS idx_arena_decisions_comp ON arena_decisions(competition_id, agent_id, round_seq);
         CREATE INDEX IF NOT EXISTS idx_arena_orders_comp ON arena_orders(competition_id, agent_id, round_seq);
         CREATE INDEX IF NOT EXISTS idx_arena_equity_comp ON arena_equity_snapshots(competition_id, round_seq);
         CREATE INDEX IF NOT EXISTS idx_arena_events_comp ON arena_events(competition_id, seq);",
    )?;

    Ok(())
}

fn v014(conn: &Connection) -> Result<(), StorageError> {
    add_column_if_missing(conn, "llm_configs", "tools_enabled", "INTEGER DEFAULT 1")
}

fn v015_cache(conn: &Connection) -> Result<(), StorageError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS screen_state (
            screen_key TEXT PRIMARY KEY,
            state_version INTEGER NOT NULL DEFAULT 1,
            state_json TEXT NOT NULL DEFAULT '{}',
            updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
            session_id TEXT NOT NULL DEFAULT ''
        );
        CREATE INDEX IF NOT EXISTS idx_screen_state_updated ON screen_state(updated_at);",
    )?;
    Ok(())
}

fn v018(conn: &Connection) -> Result<(), StorageError> {
    add_column_if_missing(conn, "dashboard_widget_instances", "config_json", "TEXT DEFAULT '{}'")
}

fn v019(conn: &Connection) -> Result<(), StorageError> {
    add_column_if_missing(conn, "portfolio_assets", "sector", "TEXT DEFAULT ''")?;
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS sector_cache (
            symbol TEXT PRIMARY KEY,
            sector TEXT NOT NULL DEFAULT '',
            industry TEXT DEFAULT '',
            quote_type TEXT DEFAULT '',
            resolved_at INTEGER NOT NULL
        );",
    )?;
    Ok(())
}

fn v022(conn: &Connection) -> Result<(), StorageError> {
    add_column_if_missing(conn, "portfolios", "broker_account_id", "TEXT DEFAULT ''")?;
    add_column_if_missing(conn, "portfolio_assets", "broker_symbol", "TEXT DEFAULT ''")?;
    add_column_if_missing(conn, "portfolio_assets", "exchange", "TEXT DEFAULT ''")?;
    conn.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_portfolios_broker_account
         ON portfolios(broker_account_id);",
    )?;
    Ok(())
}

fn v023(conn: &Connection) -> Result<(), StorageError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS algo_strategies (
            id TEXT PRIMARY KEY, name TEXT NOT NULL, description TEXT DEFAULT '',
            timeframe TEXT DEFAULT '1d', entry_conditions TEXT DEFAULT '[]',
            exit_conditions TEXT DEFAULT '[]', entry_logic TEXT DEFAULT 'AND',
            exit_logic TEXT DEFAULT 'AND', stop_loss REAL DEFAULT 0,
            take_profit REAL DEFAULT 0, trailing_stop REAL DEFAULT 0,
            trailing_stop_type TEXT DEFAULT 'percent', is_active INTEGER DEFAULT 1,
            created_at TEXT DEFAULT CURRENT_TIMESTAMP, updated_at TEXT DEFAULT CURRENT_TIMESTAMP
        );
        CREATE TABLE IF NOT EXISTS algo_deployments (
            id TEXT PRIMARY KEY, strategy_id TEXT NOT NULL, strategy_name TEXT DEFAULT '',
            strategy_kind TEXT DEFAULT 'dsl', symbol TEXT NOT NULL, exchange TEXT DEFAULT '',
            product_type TEXT DEFAULT '', mode TEXT NOT NULL DEFAULT 'paper',
            backend TEXT NOT NULL DEFAULT 'paper', broker_id TEXT DEFAULT '',
            broker_account_id TEXT DEFAULT '', paper_portfolio_id TEXT DEFAULT '',
            timeframe TEXT DEFAULT '5m', quantity REAL NOT NULL DEFAULT 1,
            max_order_value REAL DEFAULT 0, max_daily_loss REAL DEFAULT 0,
            status TEXT NOT NULL DEFAULT 'pending', error_message TEXT DEFAULT '',
            pid INTEGER DEFAULT 0, created_at TEXT DEFAULT CURRENT_TIMESTAMP,
            updated_at TEXT DEFAULT CURRENT_TIMESTAMP
        );
        CREATE TABLE IF NOT EXISTS algo_order_signals (
            id TEXT PRIMARY KEY, deployment_id TEXT NOT NULL, symbol TEXT NOT NULL,
            exchange TEXT DEFAULT '', product_type TEXT DEFAULT '', side TEXT NOT NULL,
            quantity REAL NOT NULL, order_type TEXT NOT NULL DEFAULT 'MARKET',
            price REAL DEFAULT NULL, trigger_price REAL DEFAULT NULL,
            status TEXT NOT NULL DEFAULT 'pending', broker_order_id TEXT DEFAULT '',
            error TEXT DEFAULT '', attempt_count INTEGER DEFAULT 0,
            dispatched_at TEXT DEFAULT NULL, created_at TEXT DEFAULT CURRENT_TIMESTAMP,
            updated_at TEXT DEFAULT CURRENT_TIMESTAMP
        );
        CREATE TABLE IF NOT EXISTS algo_metrics (
            deployment_id TEXT PRIMARY KEY, total_pnl REAL DEFAULT 0,
            unrealized_pnl REAL DEFAULT 0, total_trades INTEGER DEFAULT 0,
            win_rate REAL DEFAULT 0, max_drawdown REAL DEFAULT 0,
            current_position_qty REAL DEFAULT 0, current_position_side TEXT DEFAULT '',
            current_position_entry REAL DEFAULT 0, updated_at TEXT DEFAULT CURRENT_TIMESTAMP
        );
        CREATE TABLE IF NOT EXISTS algo_trades (
            id TEXT PRIMARY KEY, deployment_id TEXT NOT NULL, symbol TEXT NOT NULL,
            side TEXT NOT NULL, quantity REAL NOT NULL, price REAL NOT NULL,
            pnl REAL DEFAULT 0, signal_reason TEXT DEFAULT '', broker_order_id TEXT DEFAULT '',
            created_at TEXT DEFAULT CURRENT_TIMESTAMP
        );
        CREATE TABLE IF NOT EXISTS algo_deployment_heartbeat (
            deployment_id TEXT PRIMARY KEY, pid INTEGER DEFAULT 0,
            last_beat TEXT DEFAULT CURRENT_TIMESTAMP
        );
        CREATE INDEX IF NOT EXISTS idx_algo_order_signals_status
            ON algo_order_signals(status, created_at);
        CREATE INDEX IF NOT EXISTS idx_algo_order_signals_deployment
            ON algo_order_signals(deployment_id);
        CREATE INDEX IF NOT EXISTS idx_algo_trades_deployment
            ON algo_trades(deployment_id, created_at);",
    )?;
    for (table, column, definition) in [
        ("algo_deployments", "strategy_kind", "TEXT DEFAULT 'dsl'"),
        ("algo_deployments", "exchange", "TEXT DEFAULT ''"),
        ("algo_deployments", "product_type", "TEXT DEFAULT ''"),
        ("algo_deployments", "backend", "TEXT DEFAULT 'paper'"),
        ("algo_deployments", "broker_id", "TEXT DEFAULT ''"),
        ("algo_deployments", "broker_account_id", "TEXT DEFAULT ''"),
        ("algo_deployments", "paper_portfolio_id", "TEXT DEFAULT ''"),
        ("algo_deployments", "max_order_value", "REAL DEFAULT 0"),
        ("algo_deployments", "max_daily_loss", "REAL DEFAULT 0"),
        ("algo_deployments", "entry_side", "TEXT DEFAULT 'BUY'"),
        ("algo_deployments", "pid", "INTEGER DEFAULT 0"),
        ("algo_order_signals", "exchange", "TEXT DEFAULT ''"),
        ("algo_order_signals", "product_type", "TEXT DEFAULT ''"),
        ("algo_order_signals", "trigger_price", "REAL DEFAULT NULL"),
        ("algo_order_signals", "broker_order_id", "TEXT DEFAULT ''"),
        ("algo_order_signals", "error", "TEXT DEFAULT ''"),
        ("algo_order_signals", "attempt_count", "INTEGER DEFAULT 0"),
        ("algo_order_signals", "dispatched_at", "TEXT DEFAULT NULL"),
        ("algo_metrics", "current_price", "REAL DEFAULT 0"),
        ("algo_metrics", "entry_side", "TEXT DEFAULT 'BUY'"),
        ("algo_trades", "broker_order_id", "TEXT DEFAULT ''"),
    ] {
        add_column_if_missing(conn, table, column, definition)?;
    }
    Ok(())
}

fn v024(conn: &Connection) -> Result<(), StorageError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS aa_competitions (
            id TEXT PRIMARY KEY, name TEXT NOT NULL, mode TEXT NOT NULL DEFAULT 'baseline',
            venue TEXT NOT NULL DEFAULT 'paper', instruments_json TEXT NOT NULL DEFAULT '[]',
            initial_capital REAL NOT NULL DEFAULT 10000, cadence_seconds INTEGER NOT NULL DEFAULT 180,
            live_mode INTEGER NOT NULL DEFAULT 0, live_mode_acked_at TEXT DEFAULT NULL,
            live_mode_acked_host TEXT DEFAULT '', status TEXT NOT NULL DEFAULT 'created',
            created_at TEXT DEFAULT CURRENT_TIMESTAMP, started_at TEXT DEFAULT NULL,
            ended_at TEXT DEFAULT NULL, cycle_count INTEGER NOT NULL DEFAULT 0
        );
        CREATE TABLE IF NOT EXISTS aa_agents (
            id TEXT PRIMARY KEY, competition_id TEXT NOT NULL, slot INTEGER NOT NULL,
            provider TEXT NOT NULL, model_id TEXT NOT NULL, display_name TEXT NOT NULL,
            color_hex TEXT NOT NULL DEFAULT '#888888', api_secret_handle TEXT DEFAULT '',
            state TEXT NOT NULL DEFAULT 'active', consecutive_parse_failures INTEGER NOT NULL DEFAULT 0,
            consecutive_risk_rejects INTEGER NOT NULL DEFAULT 0, created_at TEXT DEFAULT CURRENT_TIMESTAMP,
            UNIQUE(competition_id, slot)
        );
        CREATE INDEX IF NOT EXISTS idx_aa_agents_comp ON aa_agents(competition_id);
        CREATE TABLE IF NOT EXISTS aa_prompts (
            sha256 TEXT PRIMARY KEY, length INTEGER NOT NULL, text TEXT NOT NULL,
            first_seen_at TEXT DEFAULT CURRENT_TIMESTAMP
        );
        CREATE TABLE IF NOT EXISTS aa_ticks (
            id TEXT PRIMARY KEY, competition_id TEXT NOT NULL, seq INTEGER NOT NULL, utc_ms INTEGER NOT NULL,
            system_prompt_sha256 TEXT DEFAULT '', market_snapshot_json TEXT NOT NULL DEFAULT '{}',
            status TEXT NOT NULL DEFAULT 'open', closed_at TEXT DEFAULT NULL, UNIQUE(competition_id, seq)
        );
        CREATE INDEX IF NOT EXISTS idx_aa_ticks_comp_seq ON aa_ticks(competition_id, seq DESC);
        CREATE TABLE IF NOT EXISTS aa_decisions (
            id TEXT PRIMARY KEY, tick_id TEXT NOT NULL, agent_id TEXT NOT NULL,
            user_prompt_sha256 TEXT NOT NULL, raw_response TEXT NOT NULL DEFAULT '',
            parsed_actions_json TEXT NOT NULL DEFAULT '[]', parse_error TEXT DEFAULT '',
            risk_verdict_json TEXT NOT NULL DEFAULT '[]', latency_ms INTEGER DEFAULT 0,
            tokens_in INTEGER DEFAULT 0, tokens_out INTEGER DEFAULT 0, cost_usd REAL DEFAULT 0,
            created_at TEXT DEFAULT CURRENT_TIMESTAMP, UNIQUE(tick_id, agent_id)
        );
        CREATE INDEX IF NOT EXISTS idx_aa_decisions_agent ON aa_decisions(agent_id, created_at DESC);
        CREATE TABLE IF NOT EXISTS aa_orders (
            id TEXT PRIMARY KEY, decision_id TEXT NOT NULL, agent_id TEXT NOT NULL,
            competition_id TEXT NOT NULL, coin TEXT NOT NULL, side TEXT NOT NULL, qty REAL NOT NULL,
            leverage INTEGER NOT NULL DEFAULT 1, type TEXT NOT NULL DEFAULT 'market', tif TEXT NOT NULL DEFAULT 'ioc',
            price REAL DEFAULT NULL, status TEXT NOT NULL DEFAULT 'pending', venue_order_id TEXT DEFAULT '',
            error TEXT DEFAULT '', created_at TEXT DEFAULT CURRENT_TIMESTAMP, resolved_at TEXT DEFAULT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_aa_orders_agent ON aa_orders(agent_id, created_at DESC);
        CREATE TABLE IF NOT EXISTS aa_fills (
            id TEXT PRIMARY KEY, order_id TEXT NOT NULL, qty REAL NOT NULL, price REAL NOT NULL,
            fee REAL NOT NULL DEFAULT 0, ts TEXT DEFAULT CURRENT_TIMESTAMP
        );
        CREATE INDEX IF NOT EXISTS idx_aa_fills_order ON aa_fills(order_id);
        CREATE TABLE IF NOT EXISTS aa_positions (
            id TEXT PRIMARY KEY, agent_id TEXT NOT NULL, competition_id TEXT NOT NULL, coin TEXT NOT NULL,
            qty REAL NOT NULL, entry REAL NOT NULL, mark REAL NOT NULL DEFAULT 0, liq_price REAL NOT NULL DEFAULT 0,
            leverage INTEGER NOT NULL DEFAULT 1, profit_target REAL NOT NULL DEFAULT 0,
            stop_loss REAL NOT NULL DEFAULT 0, invalidation_condition TEXT NOT NULL DEFAULT '',
            opened_at TEXT DEFAULT CURRENT_TIMESTAMP, closed_at TEXT DEFAULT NULL, close_reason TEXT DEFAULT ''
        );
        CREATE UNIQUE INDEX IF NOT EXISTS idx_aa_positions_open ON aa_positions(agent_id, coin) WHERE closed_at IS NULL;
        CREATE INDEX IF NOT EXISTS idx_aa_positions_agent ON aa_positions(agent_id, opened_at DESC);
        CREATE TABLE IF NOT EXISTS aa_pnl_snapshots (
            id TEXT PRIMARY KEY, tick_id TEXT NOT NULL, agent_id TEXT NOT NULL, equity REAL NOT NULL,
            cash REAL NOT NULL, return_pct REAL NOT NULL DEFAULT 0, sharpe REAL NOT NULL DEFAULT 0,
            max_drawdown REAL NOT NULL DEFAULT 0, fees_paid REAL NOT NULL DEFAULT 0, win_rate REAL NOT NULL DEFAULT 0,
            trades_count INTEGER NOT NULL DEFAULT 0, avg_leverage REAL NOT NULL DEFAULT 0,
            created_at TEXT DEFAULT CURRENT_TIMESTAMP, UNIQUE(tick_id, agent_id)
        );
        CREATE INDEX IF NOT EXISTS idx_aa_pnl_agent ON aa_pnl_snapshots(agent_id, created_at DESC);
        CREATE TABLE IF NOT EXISTS aa_events (
            seq INTEGER PRIMARY KEY AUTOINCREMENT, competition_id TEXT NOT NULL, agent_id TEXT DEFAULT NULL,
            type TEXT NOT NULL, payload_json TEXT NOT NULL DEFAULT '{}', ts TEXT DEFAULT CURRENT_TIMESTAMP
        );
        CREATE INDEX IF NOT EXISTS idx_aa_events_comp ON aa_events(competition_id, seq);
        CREATE TABLE IF NOT EXISTS aa_hitl_approvals (
            id TEXT PRIMARY KEY, decision_id TEXT NOT NULL, agent_id TEXT NOT NULL, action_json TEXT NOT NULL,
            prompt_text TEXT NOT NULL DEFAULT '', status TEXT NOT NULL DEFAULT 'pending',
            requested_at TEXT DEFAULT CURRENT_TIMESTAMP, resolved_at TEXT DEFAULT NULL, resolved_by TEXT DEFAULT ''
        );
        CREATE INDEX IF NOT EXISTS idx_aa_hitl_status ON aa_hitl_approvals(status, requested_at);",
    )?;
    Ok(())
}

fn v025(conn: &Connection) -> Result<(), StorageError> {
    conn.execute_batch("CREATE TABLE IF NOT EXISTS oi_snapshots (token INTEGER NOT NULL, ts_minute INTEGER NOT NULL, oi INTEGER NOT NULL DEFAULT 0, ltp REAL NOT NULL DEFAULT 0, vol INTEGER NOT NULL DEFAULT 0, iv REAL NOT NULL DEFAULT 0, PRIMARY KEY (token, ts_minute)) WITHOUT ROWID; CREATE INDEX IF NOT EXISTS idx_oi_snapshots_token_ts ON oi_snapshots(token, ts_minute DESC);")?;
    Ok(())
}

fn v026(conn: &Connection) -> Result<(), StorageError> {
    conn.execute_batch("CREATE TABLE IF NOT EXISTS strategies (id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, underlying TEXT NOT NULL DEFAULT '', expiry TEXT NOT NULL DEFAULT '', created_at TEXT NOT NULL DEFAULT (datetime('now')), modified_at TEXT NOT NULL DEFAULT (datetime('now')), notes TEXT NOT NULL DEFAULT '', legs_json TEXT NOT NULL DEFAULT '[]'); CREATE INDEX IF NOT EXISTS idx_strategies_underlying ON strategies(underlying, modified_at DESC);")?;
    Ok(())
}

fn v027(conn: &Connection) -> Result<(), StorageError> {
    conn.execute_batch("CREATE TABLE IF NOT EXISTS fii_dii_daily (date_iso TEXT PRIMARY KEY, fii_buy REAL NOT NULL DEFAULT 0, fii_sell REAL NOT NULL DEFAULT 0, fii_net REAL NOT NULL DEFAULT 0, dii_buy REAL NOT NULL DEFAULT 0, dii_sell REAL NOT NULL DEFAULT 0, dii_net REAL NOT NULL DEFAULT 0, fetched_at TEXT NOT NULL DEFAULT (datetime('now'))); CREATE INDEX IF NOT EXISTS idx_fii_dii_date ON fii_dii_daily(date_iso DESC);")?;
    Ok(())
}

fn v028(conn: &Connection) -> Result<(), StorageError> {
    conn.execute_batch("CREATE TABLE IF NOT EXISTS iv_history_daily (underlying TEXT NOT NULL, date_iso TEXT NOT NULL, atm_iv REAL NOT NULL, updated_at TEXT NOT NULL DEFAULT (datetime('now')), PRIMARY KEY (underlying, date_iso)) WITHOUT ROWID; CREATE INDEX IF NOT EXISTS idx_iv_history_underlying_date ON iv_history_daily(underlying, date_iso DESC);")?;
    Ok(())
}

fn v029(conn: &Connection) -> Result<(), StorageError> {
    conn.execute_batch("CREATE TABLE IF NOT EXISTS secure_credentials (key TEXT PRIMARY KEY, ciphertext BLOB NOT NULL, iv BLOB NOT NULL, tag BLOB NOT NULL, updated_at TEXT DEFAULT CURRENT_TIMESTAMP)")?;
    Ok(())
}

fn v030(conn: &Connection) -> Result<(), StorageError> {
    add_column_if_missing(conn, "llm_global_settings", "max_tool_rounds", "INTEGER DEFAULT 40")?;
    conn.execute("UPDATE llm_global_settings SET max_tool_rounds = 40 WHERE max_tool_rounds IS NULL", [])?;
    Ok(())
}

fn v031(conn: &Connection) -> Result<(), StorageError> {
    conn.execute_batch("CREATE TABLE IF NOT EXISTS rss_feeds (id TEXT PRIMARY KEY, name TEXT NOT NULL, url TEXT NOT NULL, category TEXT NOT NULL DEFAULT 'MARKETS', region TEXT NOT NULL DEFAULT 'GLOBAL', source TEXT NOT NULL, tier INTEGER NOT NULL DEFAULT 3, is_builtin INTEGER NOT NULL DEFAULT 0, enabled INTEGER NOT NULL DEFAULT 1, created_at TEXT DEFAULT (datetime('now')), updated_at TEXT DEFAULT (datetime('now'))); CREATE INDEX IF NOT EXISTS idx_rss_feeds_enabled ON rss_feeds(enabled);")?;
    Ok(())
}

fn v032(conn: &Connection) -> Result<(), StorageError> {
    conn.execute_batch("CREATE TABLE IF NOT EXISTS pending_orders (id TEXT PRIMARY KEY, account_id TEXT NOT NULL, order_type TEXT NOT NULL, order_data TEXT NOT NULL, status TEXT NOT NULL DEFAULT 'pending', created_at TEXT, approved_at TEXT, rejected_at TEXT, rejection_reason TEXT, broker_order_id TEXT); CREATE INDEX IF NOT EXISTS idx_pending_orders_account_status ON pending_orders(account_id, status); CREATE INDEX IF NOT EXISTS idx_pending_orders_status ON pending_orders(status);")?;
    Ok(())
}

fn v033(conn: &Connection) -> Result<(), StorageError> {
    conn.execute_batch("CREATE TABLE IF NOT EXISTS market_data (symbol TEXT NOT NULL, exchange TEXT NOT NULL, interval TEXT NOT NULL, timestamp_ms INTEGER NOT NULL, open REAL NOT NULL DEFAULT 0, high REAL NOT NULL DEFAULT 0, low REAL NOT NULL DEFAULT 0, close REAL NOT NULL DEFAULT 0, volume REAL NOT NULL DEFAULT 0, oi REAL NOT NULL DEFAULT 0, PRIMARY KEY (symbol, exchange, interval, timestamp_ms)); CREATE INDEX IF NOT EXISTS idx_market_data_series_time ON market_data(symbol, exchange, interval, timestamp_ms); CREATE TABLE IF NOT EXISTS historify_watchlist (symbol TEXT NOT NULL, exchange TEXT NOT NULL, interval TEXT NOT NULL, added_at TEXT DEFAULT (datetime('now')), PRIMARY KEY (symbol, exchange, interval));")?;
    Ok(())
}

fn v034(conn: &Connection) -> Result<(), StorageError> {
    conn.execute_batch("CREATE TABLE IF NOT EXISTS saved_strategies (id TEXT PRIMARY KEY, name TEXT NOT NULL, underlying TEXT, notes TEXT, legs_json TEXT NOT NULL DEFAULT '[]', created_at TEXT); CREATE INDEX IF NOT EXISTS idx_saved_strategies_underlying ON saved_strategies(underlying); CREATE TABLE IF NOT EXISTS qty_freeze (symbol TEXT NOT NULL, exchange TEXT NOT NULL, freeze_qty INTEGER NOT NULL, PRIMARY KEY (symbol, exchange)); INSERT OR IGNORE INTO qty_freeze (symbol, exchange, freeze_qty) VALUES ('NIFTY','NFO',1800),('BANKNIFTY','NFO',900),('FINNIFTY','NFO',1800),('MIDCPNIFTY','NFO',4200);")?;
    Ok(())
}

fn v035(conn: &Connection) -> Result<(), StorageError> {
    conn.execute_batch("CREATE TABLE IF NOT EXISTS news_analysis (url TEXT PRIMARY KEY, analysis_json TEXT NOT NULL, created_at INTEGER NOT NULL DEFAULT (strftime('%s','now')))")?;
    Ok(())
}

fn v036(conn: &Connection) -> Result<(), StorageError> {
    add_column_if_missing(conn, "instruments", "broker_token", "TEXT NOT NULL DEFAULT ''")
}

fn v037(conn: &Connection) -> Result<(), StorageError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS sync_outbox (
            id INTEGER PRIMARY KEY AUTOINCREMENT, entity TEXT NOT NULL, local_id TEXT NOT NULL,
            op TEXT NOT NULL, payload TEXT, created_at TEXT NOT NULL DEFAULT (datetime('now')),
            attempts INTEGER NOT NULL DEFAULT 0, last_error TEXT
        );
        CREATE INDEX IF NOT EXISTS idx_sync_outbox_entity ON sync_outbox(entity, id);
        CREATE TABLE IF NOT EXISTS sync_map (
            entity TEXT NOT NULL, local_id TEXT NOT NULL, remote_id TEXT NOT NULL,
            remote_updated_at TEXT, PRIMARY KEY (entity, local_id)
        );
        CREATE UNIQUE INDEX IF NOT EXISTS idx_sync_map_remote ON sync_map(entity, remote_id);",
    )?;
    Ok(())
}

fn v038(conn: &Connection) -> Result<(), StorageError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS notebooks (
            id TEXT PRIMARY KEY, name TEXT NOT NULL DEFAULT 'Untitled', description TEXT,
            cells TEXT NOT NULL DEFAULT '[]', metadata TEXT NOT NULL DEFAULT '{}',
            execution_counter INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            updated_at TEXT NOT NULL DEFAULT (datetime('now'))
        )",
    )?;
    Ok(())
}

fn v039(conn: &Connection) -> Result<(), StorageError> {
    for (table, column, definition) in [
        ("algo_deployments", "entry_side", "TEXT DEFAULT 'BUY'"),
        ("algo_metrics", "current_price", "REAL DEFAULT 0"),
        ("algo_metrics", "entry_side", "TEXT DEFAULT 'BUY'"),
    ] {
        add_column_if_missing(conn, table, column, definition)?;
    }
    Ok(())
}

fn v040(conn: &Connection) -> Result<(), StorageError> {
    add_column_if_missing(conn, "pt_positions", "product", "TEXT DEFAULT 'CNC'")?;
    add_column_if_missing(conn, "pt_positions", "held_margin", "REAL DEFAULT 0")
}

fn v041(conn: &Connection) -> Result<(), StorageError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS scan_watches (
            id TEXT PRIMARY KEY, name TEXT NOT NULL,
            conditions_json TEXT NOT NULL DEFAULT '[]', logic TEXT NOT NULL DEFAULT 'AND',
            symbols TEXT NOT NULL DEFAULT '', timeframe TEXT NOT NULL DEFAULT '1m',
            lookback_days INTEGER NOT NULL DEFAULT 5, data_source TEXT NOT NULL DEFAULT 'Broker',
            broker_id TEXT NOT NULL DEFAULT '', account_id TEXT NOT NULL DEFAULT '',
            mode TEXT NOT NULL DEFAULT 'poll', interval_sec INTEGER NOT NULL DEFAULT 60,
            cooldown_min INTEGER NOT NULL DEFAULT 15, actions_json TEXT NOT NULL DEFAULT '{}',
            active INTEGER NOT NULL DEFAULT 1, status TEXT NOT NULL DEFAULT 'idle',
            last_eval_at INTEGER NOT NULL DEFAULT 0, last_fired_at INTEGER NOT NULL DEFAULT 0,
            created_at INTEGER NOT NULL DEFAULT 0, updated_at INTEGER NOT NULL DEFAULT 0
        )",
    )?;
    Ok(())
}

fn v042(conn: &Connection) -> Result<(), StorageError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS scan_watch_events (
            id TEXT PRIMARY KEY, watch_id TEXT NOT NULL DEFAULT '',
            symbol TEXT NOT NULL DEFAULT '', detail TEXT NOT NULL DEFAULT '',
            fired_at INTEGER NOT NULL DEFAULT 0
        );
        CREATE INDEX IF NOT EXISTS idx_scan_watch_events_watch ON scan_watch_events(watch_id);",
    )?;
    Ok(())
}

fn v043(conn: &Connection) -> Result<(), StorageError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS feed_subscriptions (
            id TEXT PRIMARY KEY, name TEXT NOT NULL, url TEXT NOT NULL,
            refresh_sec INTEGER NOT NULL DEFAULT 300, parse_mode TEXT NOT NULL DEFAULT 'auto',
            format TEXT NOT NULL DEFAULT 'auto', field_map TEXT NOT NULL DEFAULT '{}',
            display_mode TEXT NOT NULL DEFAULT 'cards', headers TEXT NOT NULL DEFAULT '{}',
            enabled INTEGER NOT NULL DEFAULT 1, sort_order INTEGER NOT NULL DEFAULT 0,
            created_at TEXT DEFAULT (datetime('now')), updated_at TEXT DEFAULT (datetime('now'))
        );
        CREATE INDEX IF NOT EXISTS idx_feed_subs_order ON feed_subscriptions(sort_order);",
    )?;
    Ok(())
}

fn v044(conn: &Connection) -> Result<(), StorageError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS feed_items (
            feed_id TEXT NOT NULL, item_id TEXT NOT NULL, title TEXT, summary TEXT, link TEXT,
            source TEXT, sort_ts INTEGER NOT NULL DEFAULT 0, time TEXT,
            fields_json TEXT NOT NULL DEFAULT '{}', fetched_at INTEGER NOT NULL DEFAULT 0,
            PRIMARY KEY (feed_id, item_id)
        );
        CREATE INDEX IF NOT EXISTS idx_feed_items_feed_ts ON feed_items(feed_id, sort_ts DESC);",
    )?;
    add_column_if_missing(conn, "feed_subscriptions", "persist", "INTEGER NOT NULL DEFAULT 1")
}

fn v045(conn: &Connection) -> Result<(), StorageError> {
    add_column_if_missing(conn, "scan_watches", "universe", "TEXT NOT NULL DEFAULT ''")
}

fn v046(conn: &Connection) -> Result<(), StorageError> {
    for (table, column, definition) in [
        ("algo_strategies", "instrument_type", "TEXT NOT NULL DEFAULT 'equity'"),
        ("algo_strategies", "legs_json", "TEXT NOT NULL DEFAULT '[]'"),
        ("algo_deployments", "instrument_type", "TEXT NOT NULL DEFAULT 'equity'"),
        ("algo_deployments", "underlying", "TEXT NOT NULL DEFAULT ''"),
        ("algo_deployments", "resolved_expiry", "TEXT NOT NULL DEFAULT ''"),
        ("algo_deployments", "resolved_legs_json", "TEXT NOT NULL DEFAULT '[]'"),
    ] {
        add_column_if_missing(conn, table, column, definition)?;
    }
    Ok(())
}

fn v047(conn: &Connection) -> Result<(), StorageError> {
    add_column_if_missing(conn, "algo_trades", "leg_symbol", "TEXT NOT NULL DEFAULT ''")?;
    add_column_if_missing(conn, "algo_trades", "leg_index", "INTEGER NOT NULL DEFAULT -1")
}

/// v048: Fix Dhan securityId collision by widening instruments UNIQUE key.
///
/// Dhan reuses numeric securityId across exchange segments (e.g., 2885 is RELIANCE
/// on NSE_EQ and an expired EURINR option on CDS). The old UNIQUE(instrument_token,
/// broker_id) constraint caused INSERT OR IGNORE to drop colliding equities, breaking
/// quotes/charts/orderbook resolution.
///
/// Widen the uniqueness key to UNIQUE(instrument_token, exchange, broker_id). SQLite
/// cannot ALTER a UNIQUE constraint, so we rebuild the table:
/// 1. Rename instruments → instruments_old_v048
/// 2. CREATE new instruments table with widened UNIQUE constraint
/// 3. Copy all rows EXCEPT Dhan (broker_id <> 'dhan') — force Dhan re-download
/// 4. DROP instruments_old_v048
/// 5. Recreate 5 indices
fn v048(conn: &Connection) -> Result<(), StorageError> {
    // 1. Rename existing table
    conn.execute_batch("ALTER TABLE instruments RENAME TO instruments_old_v048")?;

    // 2. Create new table with widened UNIQUE(instrument_token, exchange, broker_id)
    conn.execute_batch(
        "CREATE TABLE instruments (
            id               INTEGER PRIMARY KEY AUTOINCREMENT,
            instrument_token INTEGER NOT NULL,
            exchange_token   INTEGER NOT NULL DEFAULT 0,
            symbol           TEXT    NOT NULL,
            brsymbol         TEXT    NOT NULL,
            name             TEXT    NOT NULL DEFAULT '',
            exchange         TEXT    NOT NULL,
            brexchange       TEXT    NOT NULL DEFAULT '',
            expiry           TEXT    NOT NULL DEFAULT '',
            strike           REAL    NOT NULL DEFAULT 0,
            lot_size         INTEGER NOT NULL DEFAULT 1,
            instrument_type  TEXT    NOT NULL DEFAULT 'EQ',
            tick_size        REAL    NOT NULL DEFAULT 0.05,
            broker_id        TEXT    NOT NULL,
            updated_at       TEXT    DEFAULT (datetime('now')),
            broker_token     TEXT    NOT NULL DEFAULT '',
            UNIQUE(instrument_token, exchange, broker_id)
        )",
    )?;

    // 3. Copy non-Dhan rows (Dhan will re-download fresh master under new key)
    conn.execute_batch(
        "INSERT OR IGNORE INTO instruments
            (instrument_token, exchange_token, symbol, brsymbol, name, exchange, brexchange,
             expiry, strike, lot_size, instrument_type, tick_size, broker_id, updated_at, broker_token)
         SELECT instrument_token, exchange_token, symbol, brsymbol, name, exchange, brexchange,
             expiry, strike, lot_size, instrument_type, tick_size, broker_id, updated_at, broker_token
         FROM instruments_old_v048
         WHERE broker_id <> 'dhan'",
    )?;

    // 4. Drop old table
    conn.execute_batch("DROP TABLE instruments_old_v048")?;

    // 5. Recreate indices (vanished with old table)
    conn.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_inst_symbol   ON instruments(symbol, exchange, broker_id);
         CREATE INDEX IF NOT EXISTS idx_inst_token    ON instruments(instrument_token, broker_id);
         CREATE INDEX IF NOT EXISTS idx_inst_brsymbol ON instruments(brsymbol, brexchange, broker_id);
         CREATE INDEX IF NOT EXISTS idx_inst_exchange ON instruments(exchange, broker_id, instrument_type);
         CREATE INDEX IF NOT EXISTS idx_inst_name     ON instruments(name, broker_id);",
    )?;

    Ok(())
}
