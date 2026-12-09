// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! SQLite under `DATA_DIR`: hourly status samples and share-link reports, nothing else
//! (no addresses). One connection behind a mutex; every call runs on a blocking thread.

use rusqlite::Connection;
use std::path::Path;
use std::sync::{Arc, Mutex};

/// File name inside `DATA_DIR`.
pub const FILE: &str = "whatsmyip.sqlite";
/// How long a call waits for the file lock held by another connection.
const BUSY_MS: u64 = 2_000;

const SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS samples (hour INTEGER PRIMARY KEY);
    CREATE TABLE IF NOT EXISTS reports (
        id TEXT PRIMARY KEY,
        body TEXT NOT NULL,
        expires INTEGER NOT NULL
    );
    CREATE INDEX IF NOT EXISTS reports_expires ON reports(expires);
";

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error("database: {0}")]
    Sql(#[from] rusqlite::Error),
    #[error("database lock poisoned")]
    Poisoned,
    #[error("database task failed")]
    Task,
}

#[derive(Debug)]
pub struct Db {
    conn: Mutex<Connection>,
}

impl Db {
    /// Opens (or creates) the database in `dir` with the current schema.
    pub fn open(dir: &Path) -> Result<Db, DbError> {
        let conn = Connection::open(dir.join(FILE))?;
        conn.busy_timeout(std::time::Duration::from_millis(BUSY_MS))?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.execute_batch(SCHEMA)?;
        Ok(Db {
            conn: Mutex::new(conn),
        })
    }

    /// Runs `f` on the connection on a blocking thread.
    pub async fn call<T, F>(self: &Arc<Self>, f: F) -> Result<T, DbError>
    where
        T: Send + 'static,
        F: FnOnce(&Connection) -> rusqlite::Result<T> + Send + 'static,
    {
        let db = Arc::clone(self);
        tokio::task::spawn_blocking(move || {
            let conn = db.conn.lock().map_err(|_| DbError::Poisoned)?;
            f(&conn).map_err(DbError::from)
        })
        .await
        .map_err(|_| DbError::Task)?
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp() -> std::path::PathBuf {
        let d =
            std::env::temp_dir().join(format!("wmi-db-{}-{}", std::process::id(), rand_suffix()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn rand_suffix() -> u64 {
        use std::hash::{BuildHasher, Hasher};
        std::hash::RandomState::new().build_hasher().finish()
    }

    #[tokio::test]
    async fn opens_twice_with_the_same_schema_and_runs_calls() {
        let dir = temp();
        let db = Arc::new(Db::open(&dir).unwrap());
        db.call(|c| c.execute("INSERT INTO samples(hour) VALUES (1)", []))
            .await
            .unwrap();
        drop(db);
        let db = Arc::new(Db::open(&dir).unwrap());
        let n: i64 = db
            .call(|c| c.query_row("SELECT COUNT(*) FROM samples", [], |r| r.get(0)))
            .await
            .unwrap();
        assert_eq!(n, 1);
        let reports: i64 = db
            .call(|c| c.query_row("SELECT COUNT(*) FROM reports", [], |r| r.get(0)))
            .await
            .unwrap();
        assert_eq!(reports, 0);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_missing_directory_is_an_error_not_a_panic() {
        let dir = std::path::Path::new("/nonexistent-wmi-dir/sub");
        assert!(Db::open(dir).is_err());
    }
}
