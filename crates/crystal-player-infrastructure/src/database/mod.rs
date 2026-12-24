//! SQLite connection setup and embedded schema migrations.

use crate::platform::app_data_dir;
use crystal_player_common::DATABASE_FILE_NAME;
use crystal_player_domain::LibraryError;
use rusqlite::Connection;
use std::fmt::Display;
use std::path::{Path, PathBuf};

/// Embedded migrations: `(version, SQL)`. `PRAGMA user_version` tracks the
/// applied version, so new schema changes add a file + entry and never edit an
/// already-released migration.
const MIGRATIONS: &[(i64, &str)] = &[
    (
        1,
        include_str!("../../../../migrations/0001_phase4_media_library.sql"),
    ),
    (
        2,
        include_str!("../../../../migrations/0002_media_item_fingerprints.sql"),
    ),
    (
        3,
        include_str!("../../../../migrations/0003_session_queue.sql"),
    ),
];

/// Returns the default SQLite database path inside the per-user data directory.
pub fn default_database_path() -> Result<PathBuf, LibraryError> {
    let data_dir = app_data_dir().ok_or_else(|| {
        LibraryError::Unavailable("application data directory is not available".into())
    })?;
    Ok(data_dir.join(DATABASE_FILE_NAME))
}

/// Opens (creating if necessary) and migrates the SQLite database at `path`.
pub fn open_connection(path: &Path) -> Result<Connection, LibraryError> {
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        std::fs::create_dir_all(parent).map_err(|error| {
            LibraryError::Storage(format!(
                "failed to create database directory {}: {error}",
                parent.display()
            ))
        })?;
    }
    let mut connection = Connection::open(path).map_err(storage_error)?;
    configure_connection(&connection)?;
    migrate(&mut connection)?;
    Ok(connection)
}

/// Opens and migrates a private in-memory database (used by tests).
pub fn open_in_memory_connection() -> Result<Connection, LibraryError> {
    let mut connection = Connection::open_in_memory().map_err(storage_error)?;
    configure_connection(&connection)?;
    migrate(&mut connection)?;
    Ok(connection)
}

fn configure_connection(connection: &Connection) -> Result<(), LibraryError> {
    connection
        .execute_batch("PRAGMA foreign_keys = ON; PRAGMA busy_timeout = 5000;")
        .map_err(storage_error)?;
    // WAL improves concurrent read/write behavior for the file database; the
    // in-memory connection simply keeps its current journal mode.
    let _ = connection.execute_batch("PRAGMA journal_mode = WAL;");
    Ok(())
}

/// Applies all migrations newer than the connection's `user_version`.
pub(crate) fn migrate(connection: &mut Connection) -> Result<(), LibraryError> {
    let current: i64 = connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(storage_error)?;
    for &(version, sql) in MIGRATIONS {
        if version <= current {
            continue;
        }
        let transaction = connection.transaction().map_err(storage_error)?;
        transaction.execute_batch(sql).map_err(storage_error)?;
        transaction
            .pragma_update(None, "user_version", version)
            .map_err(storage_error)?;
        transaction.commit().map_err(storage_error)?;
    }
    Ok(())
}

/// Maps a low-level SQLite error to the domain library error.
pub(crate) fn storage_error(error: impl Display) -> LibraryError {
    LibraryError::Storage(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_migrate_in_memory_database_to_latest_version() {
        let connection = open_in_memory_connection().expect("open in-memory database");
        let version: i64 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .expect("read user_version");
        assert_eq!(version, MIGRATIONS.last().map(|(v, _)| *v).unwrap_or(0));

        let tables: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' \
                 AND name IN ('media_items', 'playback_history_entries', 'favorite_media')",
                [],
                |row| row.get(0),
            )
            .expect("count tables");
        assert_eq!(tables, 3, "migration should create all Phase 4 tables");
    }

    #[test]
    fn should_reopen_migrated_file_database_idempotently() {
        let dir = std::env::temp_dir().join(format!(
            "crystal-player-database-test-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("nested").join("library.db");
        {
            let connection = open_connection(&path).expect("first open");
            let version: i64 = connection
                .pragma_query_value(None, "user_version", |row| row.get(0))
                .expect("read version");
            assert_eq!(version, MIGRATIONS.last().map(|(v, _)| *v).unwrap_or(0));
        }
        drop(open_connection(&path).expect("reopen without re-running migration"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn should_add_fingerprint_columns_in_migration_2() {
        let connection = open_in_memory_connection().expect("open in-memory database");
        let has_size: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM pragma_table_info('media_items') \
                 WHERE name = 'file_size_bytes'",
                [],
                |row| row.get(0),
            )
            .expect("check file_size_bytes");
        let has_mtime: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM pragma_table_info('media_items') \
                 WHERE name = 'mtime_ms'",
                [],
                |row| row.get(0),
            )
            .expect("check mtime_ms");
        assert_eq!(has_size, 1);
        assert_eq!(has_mtime, 1);
    }
}
