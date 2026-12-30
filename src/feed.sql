-- One reservation per shared, bounded feed prompt. A failed attempt also
-- consumes a slot. No reader identity, private prompt or credential belongs here.
CREATE TABLE IF NOT EXISTS feed_entries (
    fingerprint text PRIMARY KEY,
    started timestamptz NOT NULL DEFAULT clock_timestamp(),
    result jsonb
);
CREATE INDEX IF NOT EXISTS feed_entries_started ON feed_entries(started);
INSERT INTO schema_migrations(revision,migration,oldest_compatible)
VALUES (2,'shared-event-briefs',1);
