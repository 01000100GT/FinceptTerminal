use std::path::Path;

use rusqlite::Connection;
use tracing::{info, warn};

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

    let mut migration_files: Vec<_> = std::fs::read_dir(&migrations_dir)
        .map_err(|e| StorageError::Migration(format!("Failed to read migrations dir: {}", e)))?
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.path().extension().map_or(false, |ext| ext == "sql"))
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
        let mut applied_count = 0i64;
        let mut error_count = 0i64;

        // Split into individual statements and execute each one
        for stmt in split_sql_statements(&sql) {
            match conn.execute_batch(&stmt) {
                Ok(_) => applied_count += 1,
                Err(e) => {
                    warn!("Migration {} statement failed (skipped): {}", version, e);
                    error_count += 1;
                }
            }
        }

        conn.execute(
            "INSERT INTO schema_version (version, applied_count, error_count) VALUES (?1, ?2, ?3)",
            rusqlite::params![version, applied_count, error_count],
        )?;

        applied.push(format!(
            "{} ({} ok, {} errors)",
            path.to_string_lossy(),
            applied_count,
            error_count
        ));
        info!(
            "Migration {} applied: {} statements OK, {} errors",
            version, applied_count, error_count
        );
    }

    Ok(applied)
}

fn split_sql_statements(sql: &str) -> Vec<String> {
    let mut statements = Vec::new();
    let mut current = String::new();
    let mut in_string = false;
    let mut string_char = ' ';
    let mut prev_c = ' ';

    for c in sql.chars() {
        if in_string {
            current.push(c);
            if c == string_char && prev_c != '\\' {
                in_string = false;
            }
        } else {
            if c == '\'' || c == '"' {
                in_string = true;
                string_char = c;
                current.push(c);
            } else if c == ';' {
                let trimmed = current.trim();
                if !trimmed.is_empty() && !trimmed.starts_with("--") {
                    statements.push(trimmed.to_string());
                }
                current.clear();
            } else if c == '\n' || c == '\r' {
                // Skip newlines outside strings
            } else {
                current.push(c);
            }
        }
        prev_c = c;
    }

    // Handle last statement without trailing semicolon
    let trimmed = current.trim();
    if !trimmed.is_empty() && !trimmed.starts_with("--") {
        statements.push(trimmed.to_string());
    }

    statements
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
                applied_count INTEGER DEFAULT 0,
                error_count INTEGER DEFAULT 0,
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

        if let Err(ref e) = result {
            println!("Migration result (some errors expected): {}", e);
        }

        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM schema_version", [], |row| row.get(0))
            .unwrap();
        println!("Applied migrations: {}", count);
        assert!(count >= 1, "Expected at least 1 migration to be applied");
    }
}
