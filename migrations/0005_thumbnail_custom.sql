-- User-captured video covers must survive rescans and duration/metadata backfill.
ALTER TABLE media_items ADD COLUMN thumbnail_custom INTEGER NOT NULL DEFAULT 0;
-- Earlier builds stored captured covers as "<hash>.capture.png"; mark them so
-- the next automated probe/upsert does not replace them with a first frame.
UPDATE media_items SET thumbnail_custom = 1 WHERE thumbnail_path LIKE '%.capture.png';
