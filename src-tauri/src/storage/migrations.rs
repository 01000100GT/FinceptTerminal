use std::path::Path;

use rusqlite::Connection;
use tracing::info;

use super::StorageError;

pub fn run_migrations(conn: &Connection) -> Result<Vec<String>, StorageError> {
    let current_version: i64 = conn
        .query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_version",
            [],
            |row| row.get(0),
        )
        .unwrap_or(0);

    let migrations_dir = if Path::new("src-tauri/migrations").exists() {
        Path::new("src-tauri/migrations").to_path_buf()
    } else if Path::new("../src-tauri/migrations").exists() {
        Path::new("../src-tauri/migrations").to_path_buf()
    } else if Path::new("migrations").exists() {
        Path::new("migrations").to_path_buf()
    } else {
        info!("No migrations directory found, skipping");
        return Ok(Vec::new());
    };

    info!("Using migrations directory: {:?}", migrations_dir);

    let mut migration_files: Vec<_> = std::fs::read_dir(&migrations_dir)
        .map_err(|e| StorageError::Migration(format!("Failed to read migrations dir: {}", e)))?
        .filter_map(|entry| entry.ok())
        .filter(|entry| {
            entry.path().extension().map_or(false, |ext| ext == "sql")
        })
        .collect();

    migration_files.sort_by_key(|entry| entry.path());

    let mut applied = Vec::new();

    for entry in &migration_files {
        let path = entry.path();
        let sql = std::fs::read_to_string(&path).map_err(|e| {
            StorageError::Migration(format!("Failed to read {:?}: {}", path, e))
        })?;

        let version = extract_version(&path).ok_or_else(|| {
            StorageError::Migration(format!("Cannot extract version from {:?}", path))
        })?;

        if version <= current_version {
            continue;
        }

        info!("Applying migration {} ({:?})", version, path);
        conn.execute_batch(&sql)?;
        conn.execute(
            "INSERT INTO schema_version (version) VALUES (?1)",
            [version],
        )?;
        applied.push(path.to_string_lossy().to_string());
        info!("Migration {} applied successfully", version);
    }

    Ok(applied)
}

fn extract_version(path: &Path) -> Option<i64> {
    let stem = path.file_stem()?.to_str()?;
    let digits: String = stem.chars().filter(|c| c.is_ascii_digit()).collect();
    digits.parse::<i64>().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;

    #[test]
    fn test_migration_applies_cleanly() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS schema_version (
                version INTEGER PRIMARY KEY,
                applied_at TEXT NOT NULL DEFAULT (datetime('now'))
            );",
        )
        .unwrap();

        let cwd = std::env::current_dir().unwrap();
        let result = if cwd.join("src-tauri/migrations").exists() {
            run_migrations(&conn)
        } else if cwd.join("migrations").exists() {
            run_migrations(&conn)
        } else {
            Err(StorageError::Migration(
                "Cannot find migrations directory from test CWD".into(),
            ))
        };

        assert!(result.is_ok(), "Migration failed: {:?}", result.err());

        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM schema_version", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count, 1, "Expected 1 migration to be applied");
    }
}
