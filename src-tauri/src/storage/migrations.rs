use std::path::{Path, PathBuf};

use rusqlite::Connection;
use tracing::info;

use super::StorageError;

pub fn run_migrations(conn: &mut Connection, migrations_dir: &Path) -> Result<Vec<String>, StorageError> {
    let current_version: i64 = conn.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_version",
        [],
        |row| row.get(0),
    )?;

    let migration_files = load_migration_files(migrations_dir)?;
    let mut applied = Vec::new();
    let mut previous_version = 0;

    for (version, path) in migration_files {
        if version <= previous_version {
            return Err(StorageError::Migration(format!(
                "Migration versions must be strictly increasing: {}",
                path.display()
            )));
        }
        previous_version = version;

        if version <= current_version {
            continue;
        }

        let sql = std::fs::read_to_string(&path).map_err(|e| {
            StorageError::Migration(format!("Failed to read {}: {}", path.display(), e))
        })?;
        let transaction = conn.transaction().map_err(|e| {
            StorageError::Migration(format!("Failed to begin migration {}: {}", version, e))
        })?;

        info!(version, path = %path.display(), "Applying migration");
        transaction.execute_batch(&sql).map_err(|e| {
            StorageError::Migration(format!(
                "Migration {} failed and was rolled back ({}): {}",
                version,
                path.display(),
                e
            ))
        })?;

        transaction
            .execute(
                "INSERT INTO schema_version (version, applied_count, error_count) VALUES (?1, 1, 0)",
                rusqlite::params![version],
            )
            .map_err(|e| {
                StorageError::Migration(format!(
                    "Migration {} version record failed and was rolled back: {}",
                    version, e
                ))
            })?;

        transaction.commit().map_err(|e| {
            StorageError::Migration(format!("Migration {} commit failed: {}", version, e))
        })?;
        applied.push(format!("{} ({})", version, path.display()));
    }

    Ok(applied)
}

pub fn default_migrations_dir() -> Result<PathBuf, StorageError> {
    ["src-tauri/migrations", "../src-tauri/migrations", "migrations"]
        .iter()
        .map(PathBuf::from)
        .find(|path| path.is_dir())
        .ok_or_else(|| StorageError::Migration("No migrations directory found".into()))
}

fn load_migration_files(migrations_dir: &Path) -> Result<Vec<(i64, PathBuf)>, StorageError> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(migrations_dir).map_err(|e| {
        StorageError::Migration(format!("Failed to read {}: {}", migrations_dir.display(), e))
    })? {
        let path = entry
            .map_err(|e| StorageError::Migration(format!("Failed to inspect migration: {}", e)))?
            .path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("sql") {
            continue;
        }
        let version = extract_version(&path).ok_or_else(|| {
            StorageError::Migration(format!("Cannot extract migration version from {}", path.display()))
        })?;
        if path.file_stem().and_then(|stem| stem.to_str()) == Some("v001_initial") {
            return Err(StorageError::Migration(
                "Corrupted aggregate migration v001_initial.sql is not a runtime migration source".into(),
            ));
        }
        files.push((version, path));
    }
    files.sort_by_key(|(version, _)| *version);
    Ok(files)
}

fn extract_version(path: &Path) -> Option<i64> {
    let stem = path.file_stem()?.to_str()?;
    let prefix = stem.strip_prefix('v')?;
    let digits: String = prefix.chars().take_while(|c| c.is_ascii_digit()).collect();
    (!digits.is_empty()).then(|| digits.parse().ok()).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir() -> PathBuf {
        let suffix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("fincept-migrations-{}", suffix))
    }

    fn schema_version(conn: &mut Connection) {
        conn.execute_batch(
            "CREATE TABLE schema_version (
                version INTEGER PRIMARY KEY,
                applied_count INTEGER DEFAULT 0,
                error_count INTEGER DEFAULT 0,
                applied_at TEXT NOT NULL DEFAULT (datetime('now'))
            )",
        )
        .unwrap();
    }

    #[test]
    fn applies_complete_migration_atomically() {
        let dir = temp_dir();
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("v002_test.sql"),
            "CREATE TABLE example (id INTEGER PRIMARY KEY); CREATE TRIGGER example_trigger AFTER INSERT ON example BEGIN UPDATE example SET id = id WHERE id = new.id; END;",
        )
        .unwrap();
        let mut conn = Connection::open_in_memory().unwrap();
        schema_version(&mut conn);

        run_migrations(&mut conn, &dir).unwrap();

        assert!(conn
            .query_row("SELECT 1 FROM sqlite_master WHERE name = 'example_trigger'", [], |_| Ok(1))
            .is_ok());
        assert_eq!(conn.query_row("SELECT MAX(version) FROM schema_version", [], |row| row.get::<_, i64>(0)).unwrap(), 2);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn rolls_back_and_does_not_record_failed_migration() {
        let dir = temp_dir();
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("v002_test.sql"), "CREATE TABLE example (id INTEGER); THIS IS INVALID;").unwrap();
        let mut conn = Connection::open_in_memory().unwrap();
        schema_version(&mut conn);

        assert!(run_migrations(&mut conn, &dir).is_err());
        assert!(conn
            .query_row("SELECT 1 FROM sqlite_master WHERE name = 'example'", [], |_| Ok(1))
            .is_err());
        assert_eq!(conn.query_row("SELECT COUNT(*) FROM schema_version", [], |row| row.get::<_, i64>(0)).unwrap(), 0);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn rejects_corrupted_aggregate_source() {
        let dir = temp_dir();
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("v001_initial.sql"), "CREATE TABLE broken (id INTEGER);").unwrap();
        let mut conn = Connection::open_in_memory().unwrap();
        schema_version(&mut conn);

        assert!(run_migrations(&mut conn, &dir).is_err());
        fs::remove_dir_all(dir).unwrap();
    }
}
