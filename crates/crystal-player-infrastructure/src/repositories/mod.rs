//! SQLite-backed media library and playback history repositories.

use crate::database::{
    default_database_path, open_connection, open_in_memory_connection, storage_error,
};
use crystal_player_domain::{
    LibraryError, LibraryMedia, MediaLibrary, PlaybackHistoryEntry, PlaybackProgress, ScannedMedia,
};
use rusqlite::{Connection, OptionalExtension, params};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const HISTORY_LIMIT: i64 = 100;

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
                      added_at_ms, updated_at_ms) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7) \
                     ON CONFLICT(source_path) DO UPDATE SET \
                      title = excluded.title, artist = excluded.artist, \
                      album = excluded.album, duration_ms = excluded.duration_ms, \
                      thumbnail_path = excluded.thumbnail_path, \
                      updated_at_ms = excluded.updated_at_ms",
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
                    ])
                    .map_err(storage_error)?;
                written += 1;
            }
        }
        transaction.commit().map_err(storage_error)?;
        Ok(written)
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
    path.to_string_lossy().into_owned()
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
mod tests {
    use super::*;

    fn scanned(path: &str, title: &str, seconds: u64) -> ScannedMedia {
        ScannedMedia {
            source_path: PathBuf::from(path),
            title: title.into(),
            artist: Some("Artist".into()),
            album: Some("Album".into()),
            duration: Some(Duration::from_secs(seconds)),
            thumbnail: None,
        }
    }

    #[test]
    fn should_upsert_and_update_library_media() {
        let library = SqliteMediaLibrary::open_in_memory().expect("in-memory library");
        assert!(library.list_library().expect("empty list").is_empty());

        let written = library
            .upsert_scanned_media(&[scanned("F:/music/a.wav", "Alpha", 12)])
            .expect("first upsert");
        assert_eq!(written, 1);
        let items = library.list_library().expect("list");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].title, "Alpha");
        assert_eq!(items[0].duration, Some(Duration::from_secs(12)));
        let original_id = items[0].id;

        library
            .upsert_scanned_media(&[scanned("F:/music/a.wav", "Alpha (remastered)", 13)])
            .expect("second upsert");
        let items = library.list_library().expect("list after update");
        assert_eq!(items.len(), 1, "same source path must not duplicate");
        assert_eq!(items[0].id, original_id);
        assert_eq!(items[0].title, "Alpha (remastered)");
        assert_eq!(items[0].duration, Some(Duration::from_secs(13)));

        let by_path = library
            .find_media_by_path(Path::new("F:/music/a.wav"))
            .expect("find by path")
            .expect("row exists");
        assert_eq!(by_path.id, original_id);
        assert!(
            library
                .get_library_item(original_id)
                .expect("get by id")
                .is_some()
        );
        assert!(
            library
                .find_media_by_path(Path::new("F:/music/missing.wav"))
                .expect("missing lookup")
                .is_none()
        );
    }

    #[test]
    fn should_record_progress_and_keep_one_history_row_per_path() {
        let library = SqliteMediaLibrary::open_in_memory().expect("in-memory library");
        let path = Path::new("F:/music/a.wav");
        assert_eq!(library.resume_position(path).expect("empty resume"), None);

        let mut progress = PlaybackProgress {
            source_path: path.to_path_buf(),
            title: "Alpha".into(),
            position: Duration::from_millis(12_345),
            duration: Some(Duration::from_secs(180)),
        };
        library.record_progress(&progress).expect("record progress");
        assert_eq!(
            library.resume_position(path).expect("resume"),
            Some(Duration::from_millis(12_345))
        );
        let history = library.list_history().expect("history");
        assert_eq!(history.len(), 1);
        let entry_id = history[0].id;
        assert_eq!(history[0].position, Duration::from_millis(12_345));
        assert_eq!(history[0].duration, Some(Duration::from_secs(180)));

        progress.position = Duration::from_millis(45_000);
        progress.title = "Alpha 2".into();
        library.record_progress(&progress).expect("update progress");
        let history = library.list_history().expect("history after update");
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].id, entry_id);
        assert_eq!(history[0].position, Duration::from_millis(45_000));
        assert_eq!(history[0].title, "Alpha 2");
        assert_eq!(
            library.resume_position(path).expect("resume after update"),
            Some(Duration::from_millis(45_000))
        );

        let entry = library
            .get_history_entry(entry_id)
            .expect("get history entry")
            .expect("row exists");
        assert_eq!(entry.source_path, path);
        assert!(
            library
                .get_history_entry(999_999)
                .expect("unknown history lookup")
                .is_none()
        );
    }

    #[test]
    fn should_add_list_and_remove_favorites() {
        let library = SqliteMediaLibrary::open_in_memory().expect("in-memory library");
        library
            .upsert_scanned_media(&[
                scanned("F:/music/a.wav", "Alpha", 30),
                scanned("F:/music/b.wav", "Beta", 40),
            ])
            .expect("seed library");
        let items = library.list_library().expect("list library");
        let alpha_id = items
            .iter()
            .find(|item| item.title == "Alpha")
            .expect("Alpha row")
            .id;
        let beta_id = items
            .iter()
            .find(|item| item.title == "Beta")
            .expect("Beta row")
            .id;
        assert!(
            library
                .list_favorites()
                .expect("empty favorites")
                .is_empty()
        );

        library.set_favorite(beta_id, true).expect("favorite Beta");
        library
            .set_favorite(alpha_id, true)
            .expect("favorite Alpha");
        let favorites = library.list_favorites().expect("list favorites");
        assert_eq!(
            favorites
                .iter()
                .map(|item| item.title.as_str())
                .collect::<Vec<_>>(),
            vec!["Alpha", "Beta"]
        );

        library
            .set_favorite(alpha_id, false)
            .expect("unfavorite Alpha");
        let favorites = library.list_favorites().expect("favorites after remove");
        assert_eq!(favorites.len(), 1);
        assert_eq!(favorites[0].id, beta_id);

        // Favoriting an unknown row is rejected by the foreign key.
        assert!(library.set_favorite(999_999, true).is_err());
    }

    #[test]
    fn should_persist_library_and_history_in_file_database() {
        let dir = std::env::temp_dir().join(format!(
            "crystal-player-repository-test-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("library.db");
        let entry_id;
        {
            let library = SqliteMediaLibrary::open_path(&path).expect("open file library");
            library
                .upsert_scanned_media(&[scanned("F:/music/a.wav", "Alpha", 30)])
                .expect("upsert");
            let items = library.list_library().expect("list");
            entry_id = items[0].id;
            library
                .record_progress(&PlaybackProgress {
                    source_path: PathBuf::from("F:/music/a.wav"),
                    title: "Alpha".into(),
                    position: Duration::from_secs(10),
                    duration: Some(Duration::from_secs(30)),
                })
                .expect("record");
        }
        {
            let reopened = SqliteMediaLibrary::open_path(&path).expect("reopen file library");
            let items = reopened.list_library().expect("list after reopen");
            assert_eq!(items.len(), 1);
            assert_eq!(items[0].id, entry_id);
            assert_eq!(
                reopened
                    .resume_position(Path::new("F:/music/a.wav"))
                    .expect("resume after reopen"),
                Some(Duration::from_secs(10))
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
