-- New field to persist the total completed downloads reported by the tracker
ALTER TABLE torrust_torrent_tracker_stats ADD COLUMN completed BIGINT NOT NULL DEFAULT 0;
