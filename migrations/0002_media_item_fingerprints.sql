-- Phase 4.1: file fingerprints for incremental library rescans.
-- Size and mtime let the scanner skip unchanged files without re-probing.

ALTER TABLE media_items ADD COLUMN file_size_bytes INTEGER;
ALTER TABLE media_items ADD COLUMN mtime_ms INTEGER;
