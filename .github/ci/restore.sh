#!/usr/bin/env bash
set -euo pipefail
db=$1
base=$2
sql() { docker exec -i "$db" psql -X -qAt -v ON_ERROR_STOP=1 -U riscontro -d "$1" -c 'SET search_path=riscontro_demo' -f -; }
sql riscontro <<'SQL'
CREATE DATABASE drill;
CREATE DATABASE restored;
SQL
export RISCONTRO_MODE=demo DATABASE_URL="$base/drill"
app=./target/debug/riscontro
"$app" migrate & first=$!
"$app" migrate & second=$!
wait "$first"
wait "$second"
sql drill <<'SQL'
INSERT INTO readers(id) VALUES ('drill');
INSERT INTO accounts(reader,display_name,profile) VALUES ('drill','Drill','{"saved":["rent-vote"]}');
INSERT INTO attempts(reader,automatic,fingerprint,state,result) VALUES
 ('drill',true,'1','pending',NULL),('drill',false,'2','done','[]'),('drill',false,'3','failed',NULL);
SQL
sql drill <scripts/ledger-audit.sql | grep -Fx '3|1|0|0|1|1|0'
sql drill <scripts/ledger-validate.sql
sql drill <scripts/ledger-plan.sql
sql drill <scripts/feed-health.sql
docker exec "$db" pg_dump -U riscontro -Fc drill | docker exec -i "$db" pg_restore --exit-on-error -U riscontro -d restored
export DATABASE_URL="$base/restored"
"$app" migrate-check
sql restored <scripts/ledger-audit.sql | grep -Fx '3|1|0|0|1|1|0'
test "$(sql restored <<<"SELECT convalidated FROM pg_constraint WHERE conname='attempt_result_state'")" = t
test "$(sql restored <<<"SELECT profile->'saved'->>0 FROM accounts")" = rent-vote
sql restored <<<"UPDATE schema_migrations SET migration='unexpected' WHERE revision=1"
if "$app" migrate-check; then echo 'Conflicting migration was accepted'; exit 1; fi
