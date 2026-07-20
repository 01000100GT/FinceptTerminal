pub mod repositories;

mod database;
mod migrations;
mod secure;

pub use database::Database;
pub use migrations::{default_migrations_dir, guard_legacy_database, run_migrations};


use std::path::PathBuf;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum StorageError {
    #[error("Database error: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("Migration error: {0}")]
    Migration(String),
    #[error("Secure storage error: {0}")]
    Secure(String),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

pub struct StorageManager {
    pub primary: Database,
    pub cache: Database,
}

impl StorageManager {
    pub fn new(
        primary_path: PathBuf,
        cache_path: PathBuf,
        migrations_dir: PathBuf,
    ) -> Result<Self, StorageError> {
        let primary = Database::open(&primary_path)?;
        let cache = Database::open(&cache_path)?;

        {
            let mut conn = primary.conn.lock().map_err(|e| {
                StorageError::Migration(format!("Failed to lock database: {}", e))
            })?;
            conn.execute_batch(
                "CREATE TABLE IF NOT EXISTS schema_version (
                    version INTEGER PRIMARY KEY,
                    applied_count INTEGER DEFAULT 0,
                    error_count INTEGER DEFAULT 0,
                    applied_at TEXT NOT NULL DEFAULT (datetime('now'))
                );",
            )?;
            guard_legacy_database(&conn, &primary_path)?;
            run_migrations(&mut conn, &migrations_dir)?;
        }

        Ok(Self { primary, cache })
    }
}
