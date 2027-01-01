-- Replaced headlines were stored for a week and never read.
DROP TABLE IF EXISTS headline_history;
INSERT INTO schema_migrations(revision,migration,oldest_compatible)
VALUES (3,'retire-headline-history',3);
