-- Undo schema revision 3 so a version that expects revision 2 can start.
-- Stop the server first and set search_path to the selected schema.
BEGIN;
CREATE TABLE headline_history (
    article_id text NOT NULL REFERENCES articles(id) ON DELETE CASCADE,
    replaced_at timestamptz NOT NULL DEFAULT now(),
    title text NOT NULL,
    PRIMARY KEY (article_id, replaced_at)
);
DELETE FROM schema_migrations WHERE revision=3;
COMMIT;
