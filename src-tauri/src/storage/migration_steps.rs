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
