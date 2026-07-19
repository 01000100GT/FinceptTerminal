use std::path::Path;

use rusqlite::Connection;
use tracing::info;

use super::StorageError;

pub fn run_migrations(conn: &Connection) -> Result<Vec<String>, StorageError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_version (
            version INTEGER PRIMARY KEY,
            applied_at TEXT NOT NULL DEFAULT (datetime('now'))
        );",
    )?;

    let current_version: i64 = conn
        .query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_version",
            [],
            |row| row.get(0),
        )
        .unwrap_or(0);

    let migrations_dir = Path::new("fincept-qt/src/storage/sqlite/migrations");
    if !migrations_dir.exists() {
        info!("No migrations directory found at {:?}, skipping", migrations_dir);
        return Ok(Vec::new());
    }

    let mut migration_files: Vec<_> = std::fs::read_dir(migrations_dir)
        .map_err(|e| StorageError::Migration(format!("Failed to read migrations dir: {}", e)))?
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.path().extension().map_or(false, |ext| ext == "sql"))
        .collect();

    migration_files.sort_by_key(|entry| entry.path());

    let mut applied = Vec::new();

    for entry in &migration_files {
        let path = entry.path();
        let sql = std::fs::read_to_string(&path)
            .map_err(|e| StorageError::Migration(format!("Failed to read {:?}: {}", path, e)))?;

        let version = extract_version(&path)
            .ok_or_else(|| StorageError::Migration(format!("Cannot extract version from {:?}", path)))?;

        if version <= current_version {
            continue;
        }

        info!("Applying migration {} ({:?})", version, path);
        conn.execute_batch(&sql)?;
        conn.execute("INSERT INTO schema_version (version) VALUES (?1)", [version])?;
        applied.push(path.to_string_lossy().to_string());
    }

    Ok(applied)
}

fn extract_version(path: &Path) -> Option<i64> {
    let stem = path.file_stem()?.to_str()?;
    let digits: String = stem.chars().filter(|c| c.is_ascii_digit()).collect();
    digits.parse::<i64>().ok()
}
