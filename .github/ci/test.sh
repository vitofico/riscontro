#!/usr/bin/env bash
# Run from the repository root. Only this process's database is removed.
set -euo pipefail
export POSTGRES_PASSWORD
POSTGRES_PASSWORD=$(openssl rand -hex 24)
db=$(docker run -d --rm -p 127.0.0.1::5432 -e POSTGRES_USER=riscontro -e POSTGRES_PASSWORD \
  --tmpfs /var/lib/postgresql/data postgres:17-alpine)
trap 'docker rm -f "$db" >/dev/null' EXIT

web() {
  npm ci --prefix web --prefer-offline --no-audit
  npm test --prefix web
  npm run build --prefix web
}

rust() {
  cargo fmt --check
  cargo clippy --locked --all-targets -- -D warnings
  cargo test --locked
  cargo build --locked
}

web &
web_pid=$!
rust &
rust_pid=$!
python3 scripts/review-feeds.test.py
python3 -B scripts/test_catalogue_review.py
python3 -B scripts/test_compare_replays.py
python3 -B scripts/test_publisher_report.py
python3 -B translation/test_worker.py
python3 -B scripts/catalogue_review.py | diff -u docs/feed-usage.csv -

port=$(docker port "$db" 5432/tcp | cut -d: -f2)
[[ $port =~ ^[0-9]+$ ]]
base="postgres://riscontro:$POSTGRES_PASSWORD@127.0.0.1:$port"
for _ in {1..60}; do
  if docker exec "$db" pg_isready -h 127.0.0.1 -U riscontro >/dev/null; then break; fi
  sleep 0.5
done
docker exec -i "$db" psql -v ON_ERROR_STOP=1 -U riscontro <<'SQL'
CREATE DATABASE cataloguedb;
CREATE DATABASE authdb;
CREATE DATABASE oidcdb;
CREATE DATABASE askdb;
\connect authdb
CREATE SCHEMA riscontro_demo;
CREATE TABLE riscontro_demo.readers (
  id text PRIMARY KEY,
  maximum int NOT NULL DEFAULT 18 CHECK (maximum BETWEEN 0 AND 1000),
  automatic int NOT NULL DEFAULT 60 CHECK (automatic BETWEEN 0 AND 100)
);
INSERT INTO riscontro_demo.readers VALUES ('00000000-0000-4000-8000-000000000001',37,42);
SQL

reader() (
  export DATABASE_URL="$base/riscontro"
  ./target/debug/riscontro &
  server=$!
  trap 'kill "$server" 2>/dev/null || true' EXIT
  curl --retry 15 --retry-connrefused --retry-delay 1 -fsS http://127.0.0.1:3917/readyz
  kill -0 "$server"
  cargo test --locked ledger -- --ignored
  node web/smoke.mjs
  node web/smoke-a11y.mjs
  node web/smoke-shell.mjs
  node web/smoke-settings.mjs
)

catalogue() {
  export RISCONTRO_CATALOGUE_TEST_URL="$base/cataloguedb"
  cargo test --locked source_isolation -- --ignored
  cargo test --locked refresh_cache -- --ignored
}

# Keep the real browser checks behind the web build. Each identity suite
# bootstraps its own owner and uses an ephemeral server port.
wait "$web_pid"
node web/smoke-live.mjs & live_pid=$!
node web/smoke-auth.mjs & signin_pid=$!
node web/smoke-appearance.mjs & appearance_pid=$!
wait "$rust_pid"
bash .github/ci/restore.sh "$db" "$base"
catalogue & catalogue_pid=$!
export RISCONTRO_TEST_PASSWORD
RISCONTRO_TEST_PASSWORD=$(openssl rand -hex 32)
DATABASE_URL="$base/oidcdb" node scripts/oidc-smoke.mjs & oidc_pid=$!
DATABASE_URL="$base/askdb" node scripts/ask-smoke.mjs & ask_pid=$!
reader & reader_pid=$!
RISCONTRO_TEST_LEGACY=true DATABASE_URL="$base/authdb" node scripts/local-auth-smoke.mjs & auth_pid=$!
result=0
for pid in "$live_pid" "$signin_pid" "$appearance_pid" "$catalogue_pid" "$oidc_pid" "$ask_pid" "$reader_pid" "$auth_pid"; do
  wait "$pid" || result=1
done
exit "$result"
