CREATE TABLE IF NOT EXISTS reports (
    lang text NOT NULL,
    id text NOT NULL,
    position int NOT NULL,
    evidence jsonb NOT NULL,
    PRIMARY KEY (lang,id)
);
CREATE TABLE IF NOT EXISTS readers (
    id text PRIMARY KEY,
    maximum int NOT NULL DEFAULT 18 CHECK (maximum BETWEEN 0 AND 1000),
    automatic int NOT NULL DEFAULT 60 CHECK (automatic BETWEEN 0 AND 100)
);
-- One durable debit per attempt. A failed or ambiguous dispatch still uses a slot.
CREATE TABLE IF NOT EXISTS attempts (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    reader text NOT NULL REFERENCES readers ON DELETE CASCADE,
    started timestamptz NOT NULL DEFAULT clock_timestamp(),
    automatic boolean NOT NULL,
    fingerprint text NOT NULL,
    state text NOT NULL DEFAULT 'pending' CHECK (state IN ('pending','done','failed')),
    result jsonb
);
CREATE INDEX IF NOT EXISTS daily ON attempts(reader, started);
CREATE INDEX IF NOT EXISTS cached ON attempts(reader, fingerprint);
CREATE TABLE IF NOT EXISTS articles (
    id text PRIMARY KEY,
    data jsonb NOT NULL,
    seen_at timestamptz NOT NULL DEFAULT now()
);
CREATE TABLE IF NOT EXISTS schedules (
    reader text PRIMARY KEY REFERENCES readers ON DELETE CASCADE,
    lang text NOT NULL,
    hour_utc int NOT NULL CHECK (hour_utc BETWEEN 0 AND 23),
    last_run date
);

-- Existing single-owner ledgers retain their original reader ID. Login
-- identifiers stay separate from the public session ID and cookie secret.
CREATE TABLE IF NOT EXISTS accounts (
    reader text PRIMARY KEY REFERENCES readers ON DELETE CASCADE,
    username text UNIQUE,
    display_name text NOT NULL,
    password_hash text,
    password_version bigint NOT NULL DEFAULT 0,
    disabled boolean NOT NULL DEFAULT false,
    profile jsonb,
    revision bigint NOT NULL DEFAULT 0,
    CHECK ((password_hash IS NULL) = (username IS NULL))
);
CREATE TABLE IF NOT EXISTS identities (
    issuer text NOT NULL,
    subject text NOT NULL,
    reader text NOT NULL REFERENCES accounts ON DELETE CASCADE,
    PRIMARY KEY (issuer,subject),
    UNIQUE (reader,issuer)
);
CREATE TABLE IF NOT EXISTS sessions (
    id text PRIMARY KEY,
    digest bytea NOT NULL UNIQUE,
    reader text NOT NULL REFERENCES accounts ON DELETE CASCADE,
    issuer text,
    method text NOT NULL CHECK(method IN ('local','oidc')),
    created timestamptz NOT NULL DEFAULT now(),
    expires timestamptz NOT NULL DEFAULT now()+interval '30 days'
);
CREATE INDEX IF NOT EXISTS reader_sessions ON sessions(reader,expires);
CREATE TABLE IF NOT EXISTS login_flows (
    state_hash bytea PRIMARY KEY,
    browser_hash bytea NOT NULL UNIQUE,
    nonce text NOT NULL,
    verifier text NOT NULL,
    password_version bigint,
    link_session text REFERENCES sessions ON DELETE CASCADE,
    expires timestamptz NOT NULL DEFAULT now()+interval '5 minutes'
);
CREATE TABLE IF NOT EXISTS login_limits (
    key text PRIMARY KEY,
    attempts integer NOT NULL,
    expires timestamptz NOT NULL
);

CREATE TABLE IF NOT EXISTS login_policy (
    singleton boolean PRIMARY KEY DEFAULT true CHECK (singleton),
    fingerprint bytea NOT NULL
);

ALTER TABLE login_flows ADD COLUMN IF NOT EXISTS mobile_challenge text;
CREATE TABLE IF NOT EXISTS mobile_grants (
    code_hash bytea PRIMARY KEY,
    challenge text NOT NULL,
    reader text NOT NULL REFERENCES accounts ON DELETE CASCADE,
    expires timestamptz NOT NULL DEFAULT now()+interval '60 seconds'
);

ALTER TABLE readers ADD COLUMN IF NOT EXISTS muted text[] NOT NULL DEFAULT '{}';
CREATE TABLE IF NOT EXISTS cache_usage (
    reader text PRIMARY KEY REFERENCES readers ON DELETE CASCADE,
    day date NOT NULL DEFAULT current_date,
    hits bigint NOT NULL DEFAULT 1
);

-- Shared public reporting only. Both caches can be dropped between releases.
CREATE TABLE IF NOT EXISTS rss_cache (
    feed_key text PRIMARY KEY,
    fetched timestamptz NOT NULL DEFAULT now(),
    payload jsonb NOT NULL CHECK(octet_length(payload::text) <= 196608)
);
CREATE TABLE IF NOT EXISTS headline_vectors (
    revision bytea PRIMARY KEY CHECK(octet_length(revision)=32),
    embedding bytea NOT NULL CHECK(octet_length(embedding) BETWEEN 4 AND 16384 AND octet_length(embedding)%4=0)
);

-- Aggregate reservations only. No account IDs, article IDs or credentials.
CREATE TABLE IF NOT EXISTS managed_spending (
    month_start date PRIMARY KEY,
    day date NOT NULL DEFAULT current_date,
    daily bigint NOT NULL DEFAULT 0 CHECK(daily>=0),
    monthly bigint NOT NULL DEFAULT 0 CHECK(monthly>=0)
);

-- Distinguish publication time (in source JSON) from observation and edits.
-- Pre-migration rows retain NULL first_seen until their first post-upgrade poll.
ALTER TABLE articles ADD COLUMN IF NOT EXISTS first_seen timestamptz;
ALTER TABLE articles ADD COLUMN IF NOT EXISTS changed_at timestamptz;
CREATE TABLE IF NOT EXISTS headline_history (
    article_id text NOT NULL REFERENCES articles(id) ON DELETE CASCADE,
    replaced_at timestamptz NOT NULL DEFAULT now(),
    title text NOT NULL,
    PRIMARY KEY (article_id, replaced_at)
);
CREATE TABLE IF NOT EXISTS feed_status (
    feed_key text PRIMARY KEY,
    polled timestamptz NOT NULL DEFAULT now(),
    snapshot_at timestamptz,
    last_success timestamptz,
    ids jsonb NOT NULL,
    stats jsonb NOT NULL
);

-- Verification advances only with an atomic edition swap or a successful
-- unchanged check, never with intermediate article ingestion.
CREATE TABLE IF NOT EXISTS publication (
    singleton boolean PRIMARY KEY DEFAULT true CHECK (singleton),
    basis bytea NOT NULL CHECK(octet_length(basis)=32),
    verified_at timestamptz NOT NULL DEFAULT clock_timestamp()
);
CREATE INDEX IF NOT EXISTS article_retention ON articles(seen_at);
CREATE INDEX IF NOT EXISTS attempt_retention ON attempts(started);
CREATE INDEX IF NOT EXISTS schedule_due ON schedules(hour_utc,reader) INCLUDE(last_run);
CREATE INDEX IF NOT EXISTS latest_result ON attempts(reader,fingerprint,id DESC) WHERE state='done';

-- NOT VALID keeps legacy malformed results isolated without making deployment
-- depend on rewriting the ledger. All new writes must satisfy this check.
DO $$ BEGIN
    IF NOT EXISTS(SELECT 1 FROM pg_constraint WHERE conrelid='attempts'::regclass
                  AND conname='attempt_result_state') THEN
        ALTER TABLE attempts ADD CONSTRAINT attempt_result_state CHECK (
            (state='done' AND result IS NOT NULL AND jsonb_typeof(result)='array')
            OR (state<>'done' AND result IS NULL)
        ) NOT VALID;
    END IF;
END $$;

-- A lease and its optimistic xmin revision expire within one UTC window.
ALTER TABLE schedules ADD COLUMN IF NOT EXISTS attempted_at timestamptz;
ALTER TABLE schedules ADD COLUMN IF NOT EXISTS retry_after timestamptz;
ALTER TABLE schedules ADD COLUMN IF NOT EXISTS attempts_today integer NOT NULL DEFAULT 0;
ALTER TABLE schedules ADD COLUMN IF NOT EXISTS outcome text;
ALTER TABLE schedules ADD COLUMN IF NOT EXISTS prepared integer NOT NULL DEFAULT 0;
ALTER TABLE schedules ADD COLUMN IF NOT EXISTS skipped integer NOT NULL DEFAULT 0;
ALTER TABLE schedules ADD COLUMN IF NOT EXISTS completed_at timestamptz;
ALTER TABLE attempts ADD COLUMN IF NOT EXISTS scheduled boolean NOT NULL DEFAULT false;

CREATE TABLE IF NOT EXISTS schema_migrations (
    revision integer PRIMARY KEY,
    migration text NOT NULL UNIQUE,
    oldest_compatible integer NOT NULL CHECK(oldest_compatible BETWEEN 1 AND revision),
    applied_at timestamptz NOT NULL DEFAULT clock_timestamp()
);
INSERT INTO schema_migrations(revision,migration,oldest_compatible)
VALUES (1,'publication-scheduler-and-ledger',1) ON CONFLICT(revision) DO NOTHING;
