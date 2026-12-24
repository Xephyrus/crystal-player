-- Explicit audio/video queue lane for session queue entries.
-- NULL is reserved for legacy rows written before migration 0004; restore
-- classifies those rows by source extension as before. New snapshots always
-- save a lane so engine-detected video in unusual containers survives restart.
ALTER TABLE session_queue_entries ADD COLUMN lane TEXT
    CHECK (lane IS NULL OR lane IN ('audio', 'video'));
