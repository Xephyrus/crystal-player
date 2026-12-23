-- Phase 4: local media library and playback history.
-- Timestamps are UTC Unix milliseconds; positions/durations are milliseconds.

CREATE TABLE media_items (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    source_path TEXT NOT NULL UNIQUE,
    title TEXT NOT NULL,
    artist TEXT,
    album TEXT,
    duration_ms INTEGER,
    thumbnail_path TEXT,
    added_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
);

CREATE INDEX idx_media_items_title ON media_items(title COLLATE NOCASE);

CREATE TABLE playback_history_entries (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    source_path TEXT NOT NULL UNIQUE,
    title TEXT NOT NULL,
    position_ms INTEGER NOT NULL CHECK (position_ms >= 0),
    duration_ms INTEGER,
    last_played_at_ms INTEGER NOT NULL
);

CREATE INDEX idx_playback_history_recent
    ON playback_history_entries(last_played_at_ms DESC);

CREATE TABLE favorite_media (
    media_id INTEGER PRIMARY KEY REFERENCES media_items(id) ON DELETE CASCADE,
    added_at_ms INTEGER NOT NULL
);

CREATE INDEX idx_favorite_media_added ON favorite_media(added_at_ms DESC);
