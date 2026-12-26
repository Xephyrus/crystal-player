//! SQLite-backed media library and playback history repositories.

use crate::database::{
    default_database_path, open_connection, open_in_memory_connection, storage_error,
};
use crate::filesystem::{
    is_under_library_root, normalize_library_path, normalize_library_path_str,
};
use crystal_player_domain::{
    LibraryError, LibraryMedia, MediaFingerprint, MediaLibrary, MediaSource, PlaybackHistoryEntry,
    PlaybackProgress, ScannedMedia, SessionQueue, SessionQueueEntry, SessionQueueLane,
};
use rusqlite::{Connection, OptionalExtension, params};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const HISTORY_LIMIT: i64 = 100;

/// SQLite expression that mirrors [`normalize_library_path_str`] closely enough
/// for a prefix prefilter. Windows lowercases; Unix preserves case.
#[cfg(windows)]
const PATH_KEY_SQL: &str = "replace(lower(source_path), '\\', '/')";
#[cfg(not(windows))]
const PATH_KEY_SQL: &str = "replace(source_path, '\\', '/')";

/// SQLite implementation of the [`MediaLibrary`] persistence port.
#[derive(Debug)]
pub struct SqliteMediaLibrary {
    connection: Mutex<Connection>,
}

impl SqliteMediaLibrary {
    /// Opens (or creates) the per-user library database and runs migrations.
    pub fn open_default() -> Result<Self, LibraryError> {
        Self::open_path(&default_database_path()?)
    }

    /// Opens (or creates) a file-backed database at `path` and runs migrations.
    pub fn open_path(path: &Path) -> Result<Self, LibraryError> {
        Ok(Self {
            connection: Mutex::new(open_connection(path)?),
        })
    }

    /// Opens a private in-memory database (used by tests).
    pub fn open_in_memory() -> Result<Self, LibraryError> {
        Ok(Self {
            connection: Mutex::new(open_in_memory_connection()?),
        })
    }

    fn lock(&self) -> Result<MutexGuard<'_, Connection>, LibraryError> {
        self.connection
            .lock()
            .map_err(|_| LibraryError::Storage("media library database lock poisoned".into()))
    }
}

impl MediaLibrary for SqliteMediaLibrary {
    fn list_library(&self) -> Result<Vec<LibraryMedia>, LibraryError> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare(
                "SELECT id, source_path, title, artist, album, duration_ms, \
                 thumbnail_path, added_at_ms, updated_at_ms \
                 FROM media_items ORDER BY title COLLATE NOCASE ASC, id ASC",
            )
            .map_err(storage_error)?;
        let rows = statement
            .query_map([], row_to_library_media)
            .map_err(storage_error)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(storage_error)
    }

    fn list_history(&self) -> Result<Vec<PlaybackHistoryEntry>, LibraryError> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare(
                "SELECT id, source_path, title, position_ms, duration_ms, \
                 last_played_at_ms FROM playback_history_entries \
                 ORDER BY last_played_at_ms DESC, id DESC LIMIT ?1",
            )
            .map_err(storage_error)?;
        let rows = statement
            .query_map(params![HISTORY_LIMIT], row_to_history_entry)
            .map_err(storage_error)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(storage_error)
    }

    fn get_library_item(&self, id: i64) -> Result<Option<LibraryMedia>, LibraryError> {
        let connection = self.lock()?;
        connection
            .query_row(
                "SELECT id, source_path, title, artist, album, duration_ms, \
                 thumbnail_path, added_at_ms, updated_at_ms \
                 FROM media_items WHERE id = ?1",
                params![id],
                row_to_library_media,
            )
            .optional()
            .map_err(storage_error)
    }

    fn get_history_entry(&self, id: i64) -> Result<Option<PlaybackHistoryEntry>, LibraryError> {
        let connection = self.lock()?;
        connection
            .query_row(
                "SELECT id, source_path, title, position_ms, duration_ms, \
                 last_played_at_ms FROM playback_history_entries WHERE id = ?1",
                params![id],
                row_to_history_entry,
            )
            .optional()
            .map_err(storage_error)
    }

    fn find_media_by_path(&self, source_path: &Path) -> Result<Option<LibraryMedia>, LibraryError> {
        let connection = self.lock()?;
        connection
            .query_row(
                "SELECT id, source_path, title, artist, album, duration_ms, \
                 thumbnail_path, added_at_ms, updated_at_ms \
                 FROM media_items WHERE source_path = ?1",
                params![path_to_db_string(source_path)],
                row_to_library_media,
            )
            .optional()
            .map_err(storage_error)
    }

    fn list_favorites(&self) -> Result<Vec<LibraryMedia>, LibraryError> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare(
                "SELECT m.id, m.source_path, m.title, m.artist, m.album, m.duration_ms, \
                 m.thumbnail_path, m.added_at_ms, m.updated_at_ms \
                 FROM media_items m INNER JOIN favorite_media f ON f.media_id = m.id \
                 ORDER BY m.title COLLATE NOCASE ASC, m.id ASC",
            )
            .map_err(storage_error)?;
        let rows = statement
            .query_map([], row_to_library_media)
            .map_err(storage_error)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(storage_error)
    }

    fn set_favorite(&self, media_id: i64, is_favorite: bool) -> Result<(), LibraryError> {
        let connection = self.lock()?;
        if is_favorite {
            connection
                .execute(
                    "INSERT INTO favorite_media (media_id, added_at_ms) VALUES (?1, ?2) \
                     ON CONFLICT(media_id) DO NOTHING",
                    params![media_id, now_ms()],
                )
                .map_err(storage_error)?;
        } else {
            connection
                .execute(
                    "DELETE FROM favorite_media WHERE media_id = ?1",
                    params![media_id],
                )
                .map_err(storage_error)?;
        }
        Ok(())
    }

    fn upsert_scanned_media(&self, items: &[ScannedMedia]) -> Result<usize, LibraryError> {
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(storage_error)?;
        let now = now_ms();
        let mut written = 0usize;
        {
            let mut statement = transaction
                .prepare(
                    "INSERT INTO media_items \
                     (source_path, title, artist, album, duration_ms, thumbnail_path, \
                      added_at_ms, updated_at_ms, file_size_bytes, mtime_ms) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7, ?8, ?9) \
                     ON CONFLICT(source_path) DO UPDATE SET \
                      title = excluded.title, artist = excluded.artist, \
                      album = excluded.album, duration_ms = excluded.duration_ms, \
                      thumbnail_path = CASE \
                        WHEN media_items.thumbnail_custom = 1 \
                          AND media_items.thumbnail_path IS NOT NULL \
                        THEN media_items.thumbnail_path \
                        ELSE excluded.thumbnail_path \
                      END, \
                      updated_at_ms = excluded.updated_at_ms, \
                      file_size_bytes = excluded.file_size_bytes, \
                      mtime_ms = excluded.mtime_ms",
                )
                .map_err(storage_error)?;
            for item in items {
                statement
                    .execute(params![
                        path_to_db_string(&item.source_path),
                        item.title,
                        item.artist,
                        item.album,
                        duration_to_ms(item.duration),
                        item.thumbnail.as_deref().map(path_to_db_string),
                        now,
                        item.file_size_bytes.map(|size| size as i64),
                        item.mtime_ms,
                    ])
                    .map_err(storage_error)?;
                written += 1;
            }
        }
        transaction.commit().map_err(storage_error)?;
        Ok(written)
    }

    fn list_fingerprints_under(&self, root: &Path) -> Result<Vec<MediaFingerprint>, LibraryError> {
        let connection = self.lock()?;
        let root_prefix = path_to_db_string(root);
        let mut statement = connection
            .prepare(&format!(
                "SELECT source_path, file_size_bytes, mtime_ms FROM media_items \
                 WHERE {PATH_KEY_SQL} = ?1 OR {PATH_KEY_SQL} LIKE ?1 || '/%'"
            ))
            .map_err(storage_error)?;
        let rows = statement
            .query_map(params![root_prefix], |row| {
                let source_path: String = row.get(0)?;
                let size: Option<i64> = row.get(1)?;
                let mtime_ms: Option<i64> = row.get(2)?;
                Ok((source_path, size, mtime_ms))
            })
            .map_err(storage_error)?;
        let mut fingerprints = Vec::new();
        for row in rows {
            let (source_path, size, mtime_ms) = row.map_err(storage_error)?;
            // Defend against SQL `LIKE` edge cases (e.g. roots that share a prefix).
            if !is_under_library_root(&source_path, &root_prefix) {
                continue;
            }
            fingerprints.push(MediaFingerprint {
                source_path: PathBuf::from(normalize_library_path_str(&source_path)),
                file_size_bytes: size.filter(|value| *value >= 0).map(|value| value as u64),
                mtime_ms,
            });
        }
        Ok(fingerprints)
    }

    fn update_thumbnail_path(
        &self,
        source_path: &Path,
        thumbnail: Option<&Path>,
    ) -> Result<(), LibraryError> {
        let connection = self.lock()?;
        connection
            .execute(
                "UPDATE media_items SET thumbnail_path = ?2, updated_at_ms = ?3 \
                 WHERE source_path = ?1 AND thumbnail_custom = 0",
                params![
                    path_to_db_string(source_path),
                    thumbnail.map(path_to_db_string),
                    now_ms(),
                ],
            )
            .map_err(storage_error)?;
        Ok(())
    }

    fn set_user_thumbnail_path(
        &self,
        source_path: &Path,
        thumbnail: Option<&Path>,
    ) -> Result<(), LibraryError> {
        let connection = self.lock()?;
        connection
            .execute(
                "UPDATE media_items SET thumbnail_path = ?2, \
                 thumbnail_custom = CASE WHEN ?2 IS NULL THEN 0 ELSE 1 END, \
                 updated_at_ms = ?3 WHERE source_path = ?1",
                params![
                    path_to_db_string(source_path),
                    thumbnail.map(path_to_db_string),
                    now_ms(),
                ],
            )
            .map_err(storage_error)?;
        Ok(())
    }

    fn remove_media_by_path(&self, source_path: &Path) -> Result<bool, LibraryError> {
        let connection = self.lock()?;
        let deleted = connection
            .execute(
                "DELETE FROM media_items WHERE source_path = ?1",
                params![path_to_db_string(source_path)],
            )
            .map_err(storage_error)?;
        Ok(deleted > 0)
    }

    fn prune_missing_under(
        &self,
        root: &Path,
        present_paths: &[PathBuf],
    ) -> Result<usize, LibraryError> {
        let connection = self.lock()?;
        let root_prefix = path_to_db_string(root);
        let present: std::collections::HashSet<String> = present_paths
            .iter()
            .map(|path| path_to_db_string(path))
            .collect();
        let mut statement = connection
            .prepare(&format!(
                "SELECT id, source_path FROM media_items \
                 WHERE {PATH_KEY_SQL} = ?1 OR {PATH_KEY_SQL} LIKE ?1 || '/%'"
            ))
            .map_err(storage_error)?;
        let rows = statement
            .query_map(params![root_prefix], |row| {
                let id: i64 = row.get(0)?;
                let source_path: String = row.get(1)?;
                Ok((id, source_path))
            })
            .map_err(storage_error)?;
        let mut stale_ids = Vec::new();
        for row in rows {
            let (id, source_path) = row.map_err(storage_error)?;
            let normalized = normalize_library_path_str(&source_path);
            if is_under_library_root(&normalized, &root_prefix) && !present.contains(&normalized) {
                stale_ids.push(id);
            }
        }
        let mut deleted = 0usize;
        for id in stale_ids {
            deleted += connection
                .execute("DELETE FROM media_items WHERE id = ?1", params![id])
                .map_err(storage_error)?;
        }
        Ok(deleted)
    }

    fn record_progress(&self, progress: &PlaybackProgress) -> Result<(), LibraryError> {
        let connection = self.lock()?;
        connection
            .execute(
                "INSERT INTO playback_history_entries \
                 (source_path, title, position_ms, duration_ms, last_played_at_ms) \
                 VALUES (?1, ?2, ?3, ?4, ?5) \
                 ON CONFLICT(source_path) DO UPDATE SET \
                  title = excluded.title, position_ms = excluded.position_ms, \
                  duration_ms = excluded.duration_ms, \
                  last_played_at_ms = excluded.last_played_at_ms",
                params![
                    path_to_db_string(&progress.source_path),
                    progress.title,
                    duration_to_ms(Some(progress.position)).unwrap_or(0),
                    duration_to_ms(progress.duration),
                    now_ms(),
                ],
            )
            .map_err(storage_error)?;
        Ok(())
    }

    fn delete_history_entry(&self, id: i64) -> Result<bool, LibraryError> {
        let connection = self.lock()?;
        let deleted = connection
            .execute(
                "DELETE FROM playback_history_entries WHERE id = ?1",
                params![id],
            )
            .map_err(storage_error)?;
        Ok(deleted > 0)
    }

    fn clear_history(&self) -> Result<usize, LibraryError> {
        let connection = self.lock()?;
        let deleted = connection
            .execute("DELETE FROM playback_history_entries", [])
            .map_err(storage_error)?;
        Ok(deleted)
    }

    fn resume_position(&self, source_path: &Path) -> Result<Option<Duration>, LibraryError> {
        let connection = self.lock()?;
        let position_ms: Option<i64> = connection
            .query_row(
                "SELECT position_ms FROM playback_history_entries WHERE source_path = ?1",
                params![path_to_db_string(source_path)],
                |row| row.get(0),
            )
            .optional()
            .map_err(storage_error)?;
        Ok(ms_to_duration(position_ms))
    }

    fn list_resume_positions(&self) -> Result<Vec<(PathBuf, Duration)>, LibraryError> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare("SELECT source_path, position_ms FROM playback_history_entries")
            .map_err(storage_error)?;
        let rows = statement
            .query_map([], |row| {
                Ok((
                    PathBuf::from(row.get::<_, String>(0)?),
                    row.get::<_, i64>(1)?,
                ))
            })
            .map_err(storage_error)?;
        let mut positions = Vec::new();
        for row in rows {
            let (source_path, position_ms) = row.map_err(storage_error)?;
            if let Some(position) = ms_to_duration(Some(position_ms)) {
                positions.push((source_path, position));
            }
        }
        Ok(positions)
    }

    fn save_session_queue(&self, queue: &SessionQueue) -> Result<(), LibraryError> {
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(storage_error)?;
        transaction
            .execute("DELETE FROM session_queue_entries", [])
            .map_err(storage_error)?;
        {
            let mut statement = transaction
                .prepare(
                    "INSERT INTO session_queue_entries \
                     (position, source_kind, source_path, title, lane) \
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                )
                .map_err(storage_error)?;
            for (position, entry) in queue.entries.iter().enumerate() {
                let (kind, path) = match &entry.source {
                    MediaSource::File(path) => ("file", path_to_db_string(path)),
                    MediaSource::Url(url) => ("url", url.clone()),
                };
                let lane = match entry.lane {
                    Some(SessionQueueLane::Audio) => Some("audio"),
                    Some(SessionQueueLane::Video) => Some("video"),
                    None => None,
                };
                statement
                    .execute(params![position as i64, kind, path, entry.title, lane])
                    .map_err(storage_error)?;
            }
        }
        let current_index = queue
            .current_index
            .map(|index| i64::try_from(index).unwrap_or(i64::MAX));
        transaction
            .execute(
                "INSERT INTO session_state (id, current_index, updated_at_ms) \
                 VALUES (1, ?1, ?2) \
                 ON CONFLICT(id) DO UPDATE SET \
                  current_index = excluded.current_index, \
                  updated_at_ms = excluded.updated_at_ms",
                params![current_index, now_ms()],
            )
            .map_err(storage_error)?;
        transaction.commit().map_err(storage_error)?;
        Ok(())
    }

    fn load_session_queue(&self) -> Result<SessionQueue, LibraryError> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare(
                "SELECT position, source_kind, source_path, title, lane \
                 FROM session_queue_entries ORDER BY position ASC",
            )
            .map_err(storage_error)?;
        let rows = statement
            .query_map([], |row| {
                let position: i64 = row.get(0)?;
                let kind: String = row.get(1)?;
                let path: String = row.get(2)?;
                let title: String = row.get(3)?;
                let lane: Option<String> = row.get(4)?;
                Ok((position, kind, path, title, lane))
            })
            .map_err(storage_error)?;
        let mut entries = Vec::new();
        for row in rows {
            let (_position, kind, path, title, lane) = row.map_err(storage_error)?;
            let source = match kind.as_str() {
                "url" => MediaSource::Url(path),
                _ => MediaSource::File(PathBuf::from(path)),
            };
            let lane = match lane.as_deref() {
                Some("audio") => Some(SessionQueueLane::Audio),
                Some("video") => Some(SessionQueueLane::Video),
                _ => None,
            };
            entries.push(SessionQueueEntry {
                source,
                title,
                lane,
            });
        }
        let current_index: Option<i64> = connection
            .query_row(
                "SELECT current_index FROM session_state WHERE id = 1",
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(storage_error)?
            .flatten();
        let current_index = current_index.and_then(|index| {
            let index = usize::try_from(index).ok()?;
            (index < entries.len()).then_some(index)
        });
        Ok(SessionQueue {
            entries,
            current_index,
        })
    }
}

fn row_to_library_media(row: &rusqlite::Row<'_>) -> rusqlite::Result<LibraryMedia> {
    Ok(LibraryMedia {
        id: row.get(0)?,
        source_path: PathBuf::from(row.get::<_, String>(1)?),
        title: row.get(2)?,
        artist: row.get(3)?,
        album: row.get(4)?,
        duration: ms_to_duration(row.get::<_, Option<i64>>(5)?),
        thumbnail: row.get::<_, Option<String>>(6)?.map(PathBuf::from),
        added_at_ms: row.get(7)?,
        updated_at_ms: row.get(8)?,
    })
}

fn row_to_history_entry(row: &rusqlite::Row<'_>) -> rusqlite::Result<PlaybackHistoryEntry> {
    let position_ms: i64 = row.get(3)?;
    Ok(PlaybackHistoryEntry {
        id: row.get(0)?,
        source_path: PathBuf::from(row.get::<_, String>(1)?),
        title: row.get(2)?,
        position: Duration::from_millis(position_ms.max(0) as u64),
        duration: ms_to_duration(row.get::<_, Option<i64>>(4)?),
        last_played_at_ms: row.get(5)?,
    })
}

fn path_to_db_string(path: &Path) -> String {
    let raw = path.to_string_lossy();
    if looks_like_url(&raw) {
        raw.into_owned()
    } else {
        normalize_library_path(path)
    }
}

fn looks_like_url(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://")
}

fn duration_to_ms(duration: Option<Duration>) -> Option<i64> {
    duration.map(|duration| i64::try_from(duration.as_millis()).unwrap_or(i64::MAX))
}

fn ms_to_duration(ms: Option<i64>) -> Option<Duration> {
    ms.filter(|ms| *ms >= 0)
        .map(|ms| Duration::from_millis(ms as u64))
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| i64::try_from(duration.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

#[cfg(test)]
mod tests;
