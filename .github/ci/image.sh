#!/usr/bin/env bash
set -euo pipefail
image=$1
revision=$2
net=$(docker network create "riscontro-smoke-$$")
app=
db=
cleanup() {
  if [[ -n $app ]]; then docker rm -f "$app" >/dev/null; fi
  if [[ -n $db ]]; then docker rm -fv "$db" >/dev/null; fi
  docker network rm "$net" >/dev/null
}
trap cleanup EXIT
password=$(openssl rand -hex 24)
owner=$(openssl rand -hex 24)
db=$(docker run -d --network "$net" --network-alias db -e POSTGRES_USER=riscontro -e POSTGRES_PASSWORD="$password" postgres:17-alpine@sha256:84962f84a57fd2e6333de040999ad81cb6497e10bbf428579955fec06c5db325)
for _ in {1..60}; do
  if docker exec "$db" pg_isready -h 127.0.0.1 -U riscontro >/dev/null; then break; fi
  sleep 1
done
start_app() {
app=$(docker run -d --network "$net" --read-only -e OWNER_PASSWORD="$owner" -e BIND=127.0.0.1:3917 -e RISCONTRO_MODE=demo -e DATABASE_URL="postgres://riscontro:$password@db/riscontro" "$@" )
}
probe() {
if ! docker exec -i "$app" python - "$1" <<'PYTHON'
import json
import sys
import time
import os
from urllib.request import Request, build_opener, HTTPCookieProcessor

client = build_opener(HTTPCookieProcessor())
origin = "http://127.0.0.1:3917"


def get(path):
    with client.open(origin + path, timeout=10) as response:
        return response.read().decode()


for _ in range(30):
    try:
        get("/readyz")
        break
    except OSError:
        time.sleep(1)
else:
    raise RuntimeError("Demo unavailable")
if sys.argv[1]:
    assert get("/revision.txt").strip() == sys.argv[1]
    assert get("/revision") == sys.argv[1]
    build=json.loads(get("/version"))
    assert build["revision"]==sys.argv[1] and len(build["catalogue_sha256"])==64
assert "<title>Riscontro</title>" in get("/")
body = json.dumps(dict(username="owner", password=os.environ["OWNER_PASSWORD"])).encode()
with client.open(Request(origin + "/auth/login", data=body, headers={"Content-Type": "application/json", "Origin": origin}), timeout=10) as login:
    user = json.load(login)["user"]
    assert user["owner"]
    client.addheaders = [("X-Riscontro-Session", user["session"])]
assert "rent-vote" in {r["id"] for r in json.loads(get("/api/v1/edition?lang=en"))["events"]}
PYTHON
then
  docker logs "$app"
  exit 1
fi
}
start_app "$image"
probe "$revision"

# Only a temporary database is used. It must survive the explicit restart.
sql() {
  docker exec -i "$db" psql -X -v ON_ERROR_STOP=1 -Atq -U riscontro -c 'SET search_path=riscontro_demo' -f -
}
sql <<'SQL'
UPDATE accounts SET profile='{"saved":["rent-vote"]}' WHERE username='owner';
INSERT INTO attempts(reader,automatic,fingerprint,state) SELECT reader,true,'1','failed' FROM accounts WHERE username='owner';
SQL
docker restart "$db" >/dev/null
for _ in {1..60}; do
  if docker exec "$db" pg_isready -h 127.0.0.1 -U riscontro >/dev/null; then break; fi
  sleep 1
done
probe "$revision"

if [[ $# -ge 3 ]]; then
  [[ $3 =~ @sha256:[0-9a-f]{64}$ ]]
  docker rm -f "$app" >/dev/null
  app=
  start_app --platform linux/amd64 "$3"
  probe ""
fi
test "$(sql <<<"SELECT profile->'saved'->>0 FROM accounts WHERE username='owner'")" = rent-vote
test "$(sql <<<"SELECT count(*) FROM attempts WHERE reader=(SELECT reader FROM accounts WHERE username='owner')")" = 1
echo 'Edition, retained reader and debit verified'
