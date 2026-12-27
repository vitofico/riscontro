#!/usr/bin/env bash
set -euo pipefail
image=$1
revision=$2
net=$(docker network create "riscontro-smoke-$$")
app=
probe_client=
volume=
db=
cleanup() {
  if [[ -n $probe_client ]]; then docker rm -f "$probe_client" >/dev/null; fi
  if [[ -n $app ]]; then docker rm -f "$app" >/dev/null; fi
  if [[ -n $db ]]; then docker rm -fv "$db" >/dev/null; fi
  if [[ -n $volume ]]; then docker volume rm "$volume" >/dev/null; fi
  docker network rm "$net" >/dev/null
}
trap cleanup EXIT
password=$(openssl rand -hex 24)
owner=$(openssl rand -hex 24)
database=riscontro
volume=$(docker volume create)
start_db() {
db=$(docker run -d -v "$volume:/var/lib/postgresql/data" --network "$net" --network-alias db -e POSTGRES_USER=riscontro -e POSTGRES_PASSWORD="$password" postgres:17-alpine@sha256:84962f84a57fd2e6333de040999ad81cb6497e10bbf428579955fec06c5db325)
for _ in {1..60}; do
  if docker exec "$db" pg_isready -h 127.0.0.1 -U riscontro >/dev/null; then break; fi
  sleep 1
done
}
start_db
limits=()
if [[ ${SMALL_HOST:-0} == 1 ]]; then
  limits=(--memory=256m --memory-swap=256m -e SMALL_HOST=1)
fi
start_app() {
app=$(docker run -d ${limits[@]+"${limits[@]}"} --network "$net" --read-only -e OWNER_PASSWORD="$owner" -e BIND=127.0.0.1:3917 -e RISCONTRO_MODE=demo -e DATABASE_URL="postgres://riscontro:$password@db/$database" "$@" )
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
import re
page = get("/")
assert "<title>Riscontro</title>" in page
assets = re.findall(r'(?:src|href)="(/assets/[^"]+\.(?:js|css))"',page)
assert assets and all(len(get(asset))>100 for asset in assets)
body = json.dumps(dict(username="owner", password=os.environ["OWNER_PASSWORD"])).encode()
with client.open(Request(origin + "/auth/login", data=body, headers={"Content-Type": "application/json", "Origin": origin}), timeout=10) as login:
    user = json.load(login)["user"]
    assert user["owner"]
    client.addheaders = [("X-Riscontro-Session", user["session"])]
assert "rent-vote" in {r["id"] for r in json.loads(get("/api/v1/edition?lang=en"))["events"]}
if os.getenv("SMALL_HOST"):
    from concurrent.futures import ThreadPoolExecutor
    def read_edition(i):
        return any(row["id"]=="rent-vote" for row in json.loads(get("/api/v1/edition?lang=en"))["events"])
    with ThreadPoolExecutor(max_workers=8) as pool:
        assert all(pool.map(read_edition, range(64)))
    print("64 authenticated reads at concurrency 8 passed")
    if os.path.exists("/sys/fs/cgroup/memory.peak"):
        print("peak bytes",open("/sys/fs/cgroup/memory.peak").read().strip())
PYTHON
then
  docker logs "$app"
  exit 1
fi
}

# Only a temporary database is used. It must survive the explicit restart.
sql() {
  docker exec -i "$db" psql -X -v ON_ERROR_STOP=1 -Atq -U riscontro -d "$database" -c 'SET search_path=riscontro_demo' -f -
}
if [[ $# -ge 3 ]]; then
  [[ $3 =~ @sha256:[0-9a-f]{64}$ ]]
  start_app --platform linux/amd64 "$3"
  probe ""
else
  start_app "$image"
  probe "$revision"
fi
sql <<'SQL'
UPDATE accounts SET profile='{"saved":["rent-vote"]}' WHERE username='owner';
INSERT INTO attempts(reader,automatic,fingerprint,state) SELECT reader,true,'1','failed' FROM accounts WHERE username='owner';
SQL
docker rm -f "$app" >/dev/null
app=
if [[ ${RESTORE_DRILL:-0} == 1 ]]; then
  # The source and target exist only in this job's disposable Postgres.
  database=restored
  docker exec "$db" createdb -U riscontro "$database"
  docker exec "$db" pg_dump -Fc -U riscontro riscontro |
    docker exec -i "$db" pg_restore -U riscontro -d "$database" --exit-on-error --single-transaction
  echo 'Restored demo archive into an empty database'
fi
docker stop "$db" >/dev/null
docker rm "$db" >/dev/null
db=
start_db
start_app "$image"
probe "$revision"
docker restart "$db" >/dev/null
for _ in {1..60}; do
  if docker exec "$db" pg_isready -h 127.0.0.1 -U riscontro >/dev/null; then break; fi
  sleep 1
done
probe "$revision"

# Hold a real HTTP POST open until the server confirms body admission.
probe_client=$(docker run -d --network "container:$app" --entrypoint python "$image" -uc '
import socket, time
s=socket.create_connection(("127.0.0.1",3917),timeout=15)
s.sendall(b"POST /auth/login HTTP/1.1\r\nHost: 127.0.0.1:3917\r\nOrigin: http://127.0.0.1:3917\r\nContent-Type: application/json\r\nContent-Length: 2\r\nExpect: 100-continue\r\nConnection: close\r\n\r\n")
f=s.makefile("rb")
assert b"100 Continue" in f.readline()
while f.readline().strip(): pass
print("admitted")
time.sleep(3)
s.sendall(b"{}")
status=f.readline()
print(status)
assert status.split()[1] in (b"400",b"422")
')
for _ in {1..30}; do
  if docker logs "$probe_client" | grep -q admitted; then break; fi
  sleep .1
done
docker logs "$probe_client" | grep -q admitted
docker stop -t 20 "$app" >/dev/null
test "$(docker inspect -f '{{.State.ExitCode}}' "$app")" = 0
docker logs "$probe_client"
test "$(docker wait "$probe_client")" = 0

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
