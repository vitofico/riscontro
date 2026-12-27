BEGIN;
SET LOCAL lock_timeout='3s';
SET LOCAL statement_timeout='5min';
ALTER TABLE attempts VALIDATE CONSTRAINT attempt_result_state;
COMMIT;
