-- Only for the disposable CI schema. Every change rolls back.
BEGIN;
INSERT INTO attempts(reader,automatic,fingerprint,state,result)
SELECT 'drill',false,(i%100)::text,'done','[]' FROM generate_series(1,50000)i;
ANALYZE attempts;
EXPLAIN (ANALYZE,BUFFERS,TIMING OFF)
SELECT result FROM attempts WHERE reader='drill' AND fingerprint='42' AND state='done' ORDER BY id DESC LIMIT 1;
EXPLAIN (ANALYZE,BUFFERS,TIMING OFF)
SELECT DISTINCT ON (fingerprint) fingerprint,result FROM attempts
WHERE reader='drill' AND state='done' AND fingerprint=ANY(ARRAY['40','41','42'])
ORDER BY fingerprint,id DESC;
ROLLBACK;
