pub mod repositories;

mod database;
mod migrations;
mod migration_steps;
mod secure;

pub use database::Database;
pub use migrations::{
    default_migrations_dir, ensure_migration_version_tables, guard_legacy_database,
    run_coordinated_migrations,
};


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
            let mut primary_conn = primary.conn.lock().map_err(|e| {
                StorageError::Migration(format!("Failed to lock database: {}", e))
            })?;
            let mut cache_conn = cache.conn.lock().map_err(|e| {
                StorageError::Migration(format!("Failed to lock cache database: {}", e))
            })?;
            ensure_migration_version_tables(&primary_conn, &cache_conn)?;
            guard_legacy_database(&primary_conn, &primary_path)?;
            run_coordinated_migrations(&mut primary_conn, &mut cache_conn, &migrations_dir)?;
        }

        Ok(Self { primary, cache })
    }
}
