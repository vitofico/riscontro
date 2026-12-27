#!/usr/bin/env bash
# Run from the repository root. Only this process's database is removed.
set -euo pipefail
start=$SECONDS
rustc -Vv
cargo -V
cc --version
if [[ -n ${GITHUB_STEP_SUMMARY:-} ]]; then
  { rustc -Vv; cargo -V; cc --version; ld --version; } >>"$GITHUB_STEP_SUMMARY"
fi
if [[ -n ${RISCONTRO_CI_REPORT:-} ]]; then mkdir -p "$RISCONTRO_CI_REPORT"; fi
export POSTGRES_PASSWORD
POSTGRES_PASSWORD=$(openssl rand -hex 24)
db=$(docker run -d --rm --label "riscontro-ci=${RISCONTRO_CI_LABEL:-test}" -p 127.0.0.1::5432 -e POSTGRES_USER=riscontro -e POSTGRES_PASSWORD \
  -e TZ=Europe/Madrid -v /var/lib/postgresql/data postgres:17-alpine@sha256:84962f84a57fd2e6333de040999ad81cb6497e10bbf428579955fec06c5db325)
work=$(mktemp -d)
cleanup(){
  trap - EXIT
  for child in $(jobs -pr); do kill "$child" 2>/dev/null || true; done
  wait || true
  docker rm -f "$db" >/dev/null
  rm -f "$work/reader.log" "$work/shell"
  rmdir "$work"
}
trap cleanup EXIT
smoke(){ python3 .github/ci/timed.py node "$1"; }

web() {
  npm ci --prefix web --prefer-offline --no-audit
  npm test --prefix web
  npm run build --prefix web
  python3 -c 'from pathlib import Path
import gzip, json, os
sizes = {p.name:len(gzip.compress(p.read_bytes(),mtime=0)) for p in Path("web/dist/assets").iterdir() if p.suffix in (".js",".css")}
assert sizes
print("Bundle gzip bytes",sizes)
if os.getenv("RISCONTRO_CI_REPORT"):
    (Path(os.environ["RISCONTRO_CI_REPORT"])/"bundles.json").write_text(json.dumps(sizes,sort_keys=True))'
}

rust() {
  cargo fmt --check
  cargo clippy --locked --all-targets -- -D warnings
  cargo test --locked
  cargo test --locked -- --ignored --list | python3 -B .github/ci/inventory.py
  cargo build --locked
}

web 2>&1 | python3 .github/ci/diagnostics.py web &
web_pid=$!
rust 2>&1 | python3 .github/ci/diagnostics.py rust &
rust_pid=$!
python3 scripts/review-feeds.test.py
python3 -B scripts/test_catalogue_review.py
python3 -B scripts/test_compare_replays.py
python3 -B scripts/test_evidence_review.py
python3 -B scripts/sector_keys.py
python3 -B scripts/test_publisher_report.py
python3 -B translation/test_worker.py
python3 -B scripts/catalogue_review.py | diff -u docs/feed-usage.csv -

port=$(docker port "$db" 5432/tcp | cut -d: -f2)
[[ $port =~ ^[0-9]+$ ]]
base="postgres://riscontro:$POSTGRES_PASSWORD@127.0.0.1:$port"
ready=false
for _ in {1..60}; do
  if docker exec "$db" pg_isready -h 127.0.0.1 -U riscontro >/dev/null; then ready=true; break; fi
  sleep 0.5
done
if ! "$ready"; then
  echo "PostgreSQL readiness exhausted" >&2
  docker logs --tail 12 "$db" 2>&1 | cut -c1-200
  exit 1
fi
echo "PostgreSQL ready after $((SECONDS-start))s"
seed=$SECONDS
docker exec -i "$db" psql -v ON_ERROR_STOP=1 -U riscontro <<'SQL'
CREATE DATABASE cataloguedb;
CREATE DATABASE readingdb;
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

# Exercise reconciliation without introducing a reader into the suite database.
{
  cat <<'SQL'
CREATE TEMP TABLE attempts(started timestamptz,state text,result jsonb);
INSERT INTO attempts VALUES (now()-interval '2 hours','pending',NULL),
 (now(),'pending',NULL),(now(),'failed',NULL),(now(),'done','[]');
SELECT set_config('riscontro.workers_stopped_at',(now()-interval '1 hour')::text,false);
SQL
  cat scripts/ledger-audit.sql
} | docker exec -i "$db" psql -XAtq -v ON_ERROR_STOP=1 -U riscontro | grep -Fx '4|1|1|1|1|1|0'
echo "SQL setup $((SECONDS-seed))s"
reader() (
  export DATABASE_URL="$base/riscontro"
  BIND=127.0.0.1:0 ./target/debug/riscontro >"$work/reader.log" 2>&1 &
  server=$!
  trap 'kill "$server" 2>/dev/null || true; wait "$server" || true' EXIT
  export SMOKE_ORIGIN
  local serving=false
  for _ in {1..90}; do
    kill -0 "$server" 2>/dev/null || break
    SMOKE_ORIGIN=$(sed -n 's/^Riscontro listening on \(127\.0\.0\.1:[0-9]*\)$/http:\/\/\1/p' "$work/reader.log")
    if [[ -n $SMOKE_ORIGIN ]] && curl --max-time 2 -fsS "$SMOKE_ORIGIN/readyz"; then serving=true; break; fi
    sleep .25
  done
  if ! "$serving"; then
    echo "Reader readiness exhausted" >&2
    tail -15 "$work/reader.log" | cut -c1-200 | sed -E 's#postgres[^ ]*://[^ ]+#<database>#g'
    exit 1
  fi
  curl -fsS "$SMOKE_ORIGIN/" >"$work/shell"
  cmp web/dist/index.html "$work/shell"
  cargo test --locked ledger -- --ignored
  smoke web/smoke.mjs
  smoke web/smoke-a11y.mjs
  smoke web/smoke-shell.mjs
  smoke web/smoke-settings.mjs
)

catalogue() {
  export RISCONTRO_CATALOGUE_TEST_URL="$base/cataloguedb"
  cargo test --locked source_isolation -- --ignored
  cargo test --locked refresh_cache -- --ignored
  RISCONTRO_READING_TEST_URL="$base/readingdb" cargo test --locked progressive_reading_and_preparation -- --ignored
}

# Keep the real browser checks behind the web build. Each identity suite
# bootstraps its own owner and uses an ephemeral server port.
# Join both builds even on failure. A killed shell can leave cargo running.
build_status=0
wait "$web_pid" || build_status=$?
wait "$rust_pid" || build_status=$?
if (( build_status )); then exit "$build_status"; fi
smoke web/smoke-live.mjs 2>&1 | python3 .github/ci/diagnostics.py live & live_pid=$!
smoke web/smoke-auth.mjs 2>&1 | python3 .github/ci/diagnostics.py signin & signin_pid=$!
smoke web/smoke-appearance.mjs 2>&1 | python3 .github/ci/diagnostics.py appearance & appearance_pid=$!
bash .github/ci/restore.sh "$db" "$base"
catalogue 2>&1 | python3 .github/ci/diagnostics.py catalogue & catalogue_pid=$!
export RISCONTRO_TEST_PASSWORD
RISCONTRO_TEST_PASSWORD=$(openssl rand -hex 32)
DATABASE_URL="$base/oidcdb" smoke scripts/oidc-smoke.mjs 2>&1 | python3 .github/ci/diagnostics.py oidc & oidc_pid=$!
DATABASE_URL="$base/askdb" smoke scripts/ask-smoke.mjs 2>&1 | python3 .github/ci/diagnostics.py ask & ask_pid=$!
reader 2>&1 | python3 .github/ci/diagnostics.py reader & reader_pid=$!
RISCONTRO_TEST_LEGACY=true DATABASE_URL="$base/authdb" smoke scripts/local-auth-smoke.mjs 2>&1 | python3 .github/ci/diagnostics.py local-auth & auth_pid=$!
result=0
for pid in "$live_pid" "$signin_pid" "$appearance_pid" "$catalogue_pid" "$oidc_pid" "$ask_pid" "$reader_pid" "$auth_pid"; do
  case "$pid" in
    "$live_pid") name=live ;;
    "$signin_pid") name=signin ;;
    "$appearance_pid") name=appearance ;;
    "$catalogue_pid") name=catalogue ;;
    "$oidc_pid") name=oidc ;;
    "$ask_pid") name=ask ;;
    "$reader_pid") name=reader ;;
    "$auth_pid") name=local-auth ;;
  esac
  status=0
  wait "$pid" || status=$?
  echo "Suite $name exited $status"
  if [[ -n ${RISCONTRO_CI_REPORT:-} ]]; then
    printf '{"suite":"%s","status":%d}\n' "$name" "$status" >"$RISCONTRO_CI_REPORT/$name.json"
  fi
  if (( status )); then result=1; fi
done
if (( result == 0 )); then
  # The other suites have released this job's disposable database.
  drill_sql() { docker exec -i "$db" psql -XqAt -v ON_ERROR_STOP=1 -U riscontro -d cataloguedb -c "$1"; }
  drill_sql 'CREATE SCHEMA publication_drill;
    CREATE TABLE publication_drill.reports (LIKE riscontro_live.reports INCLUDING ALL);
    CREATE TABLE publication_drill.publication (LIKE riscontro_live.publication INCLUDING ALL)'
  drill_phase() {
    local port
    port=$(docker port "$db" 5432/tcp | cut -d: -f2)
    [[ $port =~ ^[0-9]+$ ]]
    DRILL_PHASE="$1" RISCONTRO_DRILL_URL="postgres://riscontro:$POSTGRES_PASSWORD@127.0.0.1:$port/cataloguedb" \
      cargo test --locked publication_restart_drill -- --ignored
  }
  snapshot() {
    drill_sql "SELECT min(id),max(id),count(*),count(DISTINCT lang),get_byte(basis,0)
      FROM publication_drill.reports CROSS JOIN publication_drill.publication GROUP BY basis"
  }
  drill_phase interrupt & writer=$!
  for _ in {1..90}; do
    paused=$(drill_sql "SELECT count(*) FROM pg_stat_activity WHERE datname=current_database()
      AND wait_event='PgSleep' AND query LIKE 'INSERT INTO publication(basis)%'")
    if [[ $paused == 1 ]]; then break; fi
    sleep .25
  done
  [[ $paused == 1 ]]
  # Concurrent readers must see the prior complete publication even while
  # all five replacement language views have uncommitted changes.
  observer_pids=()
  for _ in {1..8}; do
    (snapshot | grep -Fx 'prior|prior|5|5|1') &
    observer_pids+=("$!")
  done
  for observer in "${observer_pids[@]}"; do wait "$observer"; done
  docker restart "$db" >/dev/null
  wait "$writer"
  for _ in {1..60}; do
    if docker exec "$db" pg_isready -h 127.0.0.1 -U riscontro >/dev/null; then break; fi
    sleep .5
  done
  snapshot | grep -Fx 'prior|prior|5|5|1'
  drill_phase recover
  snapshot | grep -Fx 'next|next|5|5|2'
fi
exit "$result"
