-- New field to persist the total completed downloads reported by the tracker
ALTER TABLE torrust_torrent_tracker_stats ADD COLUMN completed INTEGER NOT NULL DEFAULT 0;
