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
