-- Set search_path to the edition schema first.
BEGIN TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY;
SELECT count(*) AS total_debits,
 count(*) FILTER (WHERE state='pending') AS pending,
 count(*) FILTER (WHERE state='pending' AND started < now()-interval '1 hour') AS pending_over_hour,
 count(*) FILTER (WHERE state='done') AS completed,
 count(*) FILTER (WHERE state='failed') AS failed,
 count(*) FILTER (WHERE NOT ((state='done' AND result IS NOT NULL AND jsonb_typeof(result)='array')
                          OR (state<>'done' AND result IS NULL))) AS inconsistent
FROM attempts;
SELECT convalidated FROM pg_constraint WHERE conrelid='attempts'::regclass AND conname='attempt_result_state';
COMMIT;
