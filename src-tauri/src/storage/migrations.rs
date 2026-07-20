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

pub fn guard_legacy_database(conn: &Connection, database_path: &Path) -> Result<(), StorageError> {
    let version: Option<i64> = conn.query_row(
        "SELECT MAX(version) FROM schema_version",
        [],
        |row| row.get(0),
    )?;
    if version != Some(1) {
        return Ok(());
    }

    let error_count: i64 = conn.query_row(
        "SELECT COALESCE(error_count, 0) FROM schema_version WHERE version = 1",
        [],
        |row| row.get(0),
    )?;
    let missing_required = ["settings", "credentials", "watchlists", "watchlist_stocks"]
        .iter()
        .any(|name| !database_object_exists(conn, name).unwrap_or(false));

    if error_count == 0 && !missing_required {
        return Ok(());
    }

    conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")?;
    let backup_path = create_database_backup(database_path)?;
    Err(StorageError::Migration(format!(
        "Database requires recovery: legacy migration version 1 is incomplete ({}); backup: {}",
        if error_count > 0 { "recorded statement errors" } else { "required schema objects are missing" },
        backup_path.display()
    )))
}

fn database_object_exists(conn: &Connection, name: &str) -> rusqlite::Result<bool> {
    conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name = ?1)",
        [name],
        |row| row.get(0),
    )
}

fn create_database_backup(database_path: &Path) -> Result<PathBuf, StorageError> {
    if !database_path.exists() {
        return Err(StorageError::Migration(format!(
            "Cannot back up missing database {}",
            database_path.display()
        )));
    }
    let file_name = database_path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("fincept.db");
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| StorageError::Migration(format!("Failed to create backup timestamp: {}", e)))?
        .as_secs();
    let backup_path = database_path.with_file_name(format!("{}.{}.recovery-backup", file_name, timestamp));
    std::fs::copy(database_path, &backup_path).map_err(|e| {
        StorageError::Migration(format!(
            "Failed to create database backup {}: {}",
            backup_path.display(), e
        ))
    })?;
    Ok(backup_path)
}

pub fn default_migrations_dir() -> Result<PathBuf, StorageError> {
    let source_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("migrations");
    if source_dir.is_dir() {
        return Ok(source_dir);
    }
    Err(StorageError::Migration("No migrations directory found".into()))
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
        let sql = std::fs::read_to_string(&path).map_err(|e| {
            StorageError::Migration(format!("Failed to read {}: {}", path.display(), e))
        })?;
        if path.file_stem().and_then(|stem| stem.to_str()) == Some("v001_initial")
            && sql.contains("Generated from 32 C++ migration files")
        {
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
        fs::write(
            dir.join("v001_initial.sql"),
            "-- Generated from 32 C++ migration files\nCREATE TABLE broken (id INTEGER);",
        )
        .unwrap();
        let mut conn = Connection::open_in_memory().unwrap();
        schema_version(&mut conn);

        assert!(run_migrations(&mut conn, &dir).is_err());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn applies_qt_foundation_migrations_in_order() {
        let mut conn = Connection::open_in_memory().unwrap();
        schema_version(&mut conn);
        let migrations_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("migrations");

        let applied = run_migrations(&mut conn, &migrations_dir).unwrap();

        assert_eq!(applied.len(), 9);
        assert_eq!(conn.query_row("SELECT MAX(version) FROM schema_version", [], |row| row.get::<_, i64>(0)).unwrap(), 9);
        for table in [
            "settings", "watchlists", "financial_notes", "llm_configs", "mcp_servers",
            "dashboard_layouts", "portfolios", "news_baselines", "workflows", "instruments",
        ] {
            assert!(database_object_exists(&conn, table).unwrap(), "missing {}", table);
        }
    }

    #[test]
    fn detects_incomplete_legacy_database_and_creates_backup() {
        let dir = temp_dir();
        fs::create_dir_all(&dir).unwrap();
        let database_path = dir.join("fincept.db");
        let mut conn = Connection::open(&database_path).unwrap();
        schema_version(&mut conn);
        conn.execute(
            "INSERT INTO schema_version (version, applied_count, error_count) VALUES (1, 1, 86)",
            [],
        )
        .unwrap();

        let error = guard_legacy_database(&conn, &database_path).unwrap_err();
        assert!(error.to_string().contains("requires recovery"));
        let backup_count = fs::read_dir(&dir)
            .unwrap()
            .filter_map(|entry| entry.ok())
            .filter(|entry| entry.file_name().to_string_lossy().contains("recovery-backup"))
            .count();
        assert_eq!(backup_count, 1);
        fs::remove_dir_all(dir).unwrap();
    }
}
