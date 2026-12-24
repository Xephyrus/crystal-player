-- Phase 5.1: persist the in-memory playback queue across restarts.

CREATE TABLE session_queue_entries (
    position INTEGER PRIMARY KEY NOT NULL CHECK (position >= 0),
    source_kind TEXT NOT NULL CHECK (source_kind IN ('file', 'url')),
    source_path TEXT NOT NULL,
    title TEXT NOT NULL
);

CREATE TABLE session_state (
    id INTEGER PRIMARY KEY NOT NULL CHECK (id = 1),
    current_index INTEGER,
    updated_at_ms INTEGER NOT NULL
);
