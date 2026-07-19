use std::sync::Mutex;

use rusqlite::Connection;
use tracing::warn;

use super::StorageError;

pub struct SecureStorage {
    conn: Mutex<Connection>,
}

impl SecureStorage {
    pub fn new(conn: Connection) -> Result<Self, StorageError> {
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS secure_store (
                key TEXT PRIMARY KEY,
                value BLOB NOT NULL,
                created_at TEXT NOT NULL DEFAULT (datetime('now'))
            );",
        )?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    pub fn set(&self, key: &str, value: &[u8]) -> Result<(), StorageError> {
        let conn = self.conn.lock().map_err(|e| {
            StorageError::Secure(format!("Failed to lock database: {}", e))
        })?;
        let encrypted = self.encrypt(value)?;
        conn.execute(
            "INSERT OR REPLACE INTO secure_store (key, value) VALUES (?1, ?2)",
            rusqlite::params![key, encrypted],
        )?;
        Ok(())
    }

    pub fn get(&self, key: &str) -> Result<Option<Vec<u8>>, StorageError> {
        let conn = self.conn.lock().map_err(|e| {
            StorageError::Secure(format!("Failed to lock database: {}", e))
        })?;
        let result: Result<Vec<u8>, rusqlite::Error> = conn.query_row(
            "SELECT value FROM secure_store WHERE key = ?1",
            rusqlite::params![key],
            |row| row.get(0),
        );

        match result {
            Ok(encrypted) => {
                let decrypted = self.decrypt(&encrypted)?;
                Ok(Some(decrypted))
            }
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(StorageError::Database(e)),
        }
    }

    fn encrypt(&self, data: &[u8]) -> Result<Vec<u8>, StorageError> {
        warn!("SecureStorage encrypt: using stub - NO real encryption in Phase 0");
        Ok(data.to_vec())
    }

    fn decrypt(&self, data: &[u8]) -> Result<Vec<u8>, StorageError> {
        warn!("SecureStorage decrypt: using stub - NO real encryption in Phase 0");
        Ok(data.to_vec())
    }
}
