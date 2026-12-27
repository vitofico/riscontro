#!/usr/bin/env bash
# Read local Compose health and publication state without dumping configuration.
set -euo pipefail
compose=(docker compose -f compose.yaml -f compose.live.yaml)
status=0
if "${compose[@]}" exec -T db pg_isready -q -U riscontro; then
  echo "Database available"
  case ${RISCONTRO_MODE:-live} in
    live) "${compose[@]}" exec -T db psql -XAt -U riscontro -v ON_ERROR_STOP=1 -c "SELECT 'Last publication age '||coalesce((now()-max(verified_at))::text,'unavailable') FROM riscontro_live.publication" || status=1 ;;
    demo) echo "Sample edition" ;;
  esac
else
  echo "Database unavailable"
  status=1
fi
if "${compose[@]}" exec -T app python -c "import urllib.request as u; u.urlopen('http://127.0.0.1:3917/readyz', timeout=4).close()"; then
  echo "Reader ready"
  "${compose[@]}" exec -T app riscontro --version
else
  echo "Reader unavailable"
  status=1
fi
exit "$status"
