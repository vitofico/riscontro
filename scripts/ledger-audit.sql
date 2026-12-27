-- Set search_path to the edition schema first.
BEGIN TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY;
-- Only an operator-confirmed stop of ALL prior workers establishes abandonment.
-- Without that confirmation every unresolved attempt remains pending.
WITH cutoff AS (
 SELECT nullif(current_setting('riscontro.workers_stopped_at',true),'')::timestamptz AS stopped
), classified AS (
 SELECT a.*,coalesce(started < stopped AND stopped <= now(),false) AS before_stop
 FROM attempts a CROSS JOIN cutoff
)
SELECT count(*) AS total_debits,
 count(*) FILTER (WHERE state='pending' AND NOT before_stop) AS pending,
 count(*) FILTER (WHERE state='pending' AND before_stop) AS abandoned,
 count(*) FILTER (WHERE state='pending' AND started < now()-interval '1 hour') AS pending_over_hour,
 count(*) FILTER (WHERE state='done') AS completed,
 count(*) FILTER (WHERE state='failed') AS failed,
 count(*) FILTER (WHERE NOT ((state='done' AND result IS NOT NULL AND jsonb_typeof(result)='array')
                          OR (state<>'done' AND result IS NULL))) AS inconsistent
FROM classified;
SELECT convalidated FROM pg_constraint WHERE conrelid='attempts'::regclass AND conname='attempt_result_state';
COMMIT;
