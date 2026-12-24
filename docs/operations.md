# Operating Riscontro

## Local development

Use stable Rust with Cargo, Node 24, npm, Chrome, Docker Compose and PostgreSQL 17. On macOS use Colima with the Docker runtime. Set DOCKER_CONTEXT=colima for this shell. From the repository root run

```sh
docker compose up -d --wait db
npm ci --prefix web
npm run build --prefix web
cargo run --locked
```

The native server defaults to the demo at http://127.0.0.1:3917 and serves web/dist. Start npm run dev --prefix web in another terminal for hot reload. To test public feeds use RISCONTRO_MODE=live cargo run --locked. The catalogue refreshes every 30 minutes. On failure it retries in five minutes. It hides editions after 24 hours without a successful refresh. Health endpoints expose process status at /healthz and a cached database and edition check at /readyz. Readiness requires an edition in each supported language. Samples expire after 15 seconds. The managed worker checks for due jobs immediately at startup and then waits 60 seconds between scans. Failed scans and deferred jobs are logged without reader identifiers. A previous attempt blocks automatic recharging for that fingerprint while retained, including comparisons saved under the former evidence rules.

## Configuration

| Variable | Meaning |
| --- | --- |
| RISCONTRO_MODE | live or demo. The Docker image defaults to live. |
| BIND | Literal socket address, default 127.0.0.1:3917 in native mode. |
| OWNER_PASSWORD | Bootstrap owner once with at least 24 random characters. See [account setup](authentication.md). |
| PUBLIC_ORIGIN | Exact browser origin, including port when nonstandard. Use HTTPS outside loopback. |
| DATABASE_URL | Dedicated local Postgres database. The default matches compose.yaml. Use a private network, the driver uses no transport encryption. |
| RISCONTRO_FEEDS_FILE | Optional file of [additional public feeds](sources.md). |
| DEFAULT_COUNTRIES | Up to two comma-separated initial pins such as IT,ES. Applies to new profiles only. |
| SVINCOLO_BASE | Trusted OpenAI-compatible base URL ending in /v1. |
| SVINCOLO_ROUTE | Allowed managed Chat Completions alias, supplied together with the base URL. |
| SVINCOLO_TOKEN | Optional operator token shared by all admitted readers. Without it the reader supplies a token in the tab. |
| SVINCOLO_EMBEDDINGS | Optional local embedding alias for shared headline matching. Requires an operator token. |
| SVINCOLO_TRUSTED_ORIGIN | Exact origin for an isolated HTTP router behind network policy. Omit for HTTPS or loopback. |

For a local [Svincolo](https://github.com/vitofico/svincolo) router try the following with a permitted alias.

```sh
RISCONTRO_MODE=live SVINCOLO_BASE=http://127.0.0.1:8080/v1 SVINCOLO_ROUTE=low cargo run --locked
```

For Compose, add optional configuration under services.app.environment in a private override file. A container's loopback points to itself. Do not mount the Docker socket. Keep secrets out of Git, logs and images. Restrict ingress to your TLS proxy. Configure local accounts or Authentik before exposing the service. When developing with Vite, set PUBLIC_ORIGIN on the backend to the origin of the Vite tab.

## Costs and availability

Each account shares one daily request ledger across its devices. Unauthenticated loopback development uses per-browser cookies. The initial allowance is 18 dispatches per UTC day. Preparation can use 60% rounded down. Manual requests can use any remaining capacity. A cache hit costs zero. A timeout or interrupted attempt still consumes a slot. Automatic work skips previously attempted evidence. Use the individual comparison action to retry. Scheduled preparation is opt-in, runs in the selected UTC hour and covers up to three stories in the chosen language. It reserves space for pinned countries and international coverage where available, prioritizing unseen developments in followed threads within each region. Browser preparation can select five ranked stories. No work is queued for past hours.

Request allowances count dispatches. For managed chat you can also set all three optional ceilings below in millionths of a single billing currency. Use a conservative maximum per dispatch derived from your route pricing and token bounds. Leave them unset if the route has no known upper bound.

| Variable | Meaning |
| --- | --- |
| AI_CALL_MAX_MICROS | Positive maximum charge reserved for each new request. |
| AI_DAY_MAX_MICROS | Aggregate allowance across readers per UTC day. Zero blocks new requests. |
| AI_MONTH_MAX_MICROS | Aggregate allowance across readers per UTC calendar month. |

Each dispatch reserves the entire configured amount in the same transaction as the reader debit. Timeouts and failures retain the reservation. Cached results require no additional reservation. These totals track configured allowances from activation, not provider invoices. Configure provider limits separately. Embedding work is independent of the reading allowance. Use a local model for this route.

The collector revalidates eligible RSS feeds for up to 24 hours and skips publishing unchanged editions. Social feeds are fetched separately. Headline vectors are persisted in PostgreSQL for up to 1,800 eligible articles and 4,096 dimensions per vector. Set SVINCOLO_EMBEDDINGS_REVISION to a new value when changing the model behind a stable alias and restart. When embeddings fail, matching uses terms and dates. Use a single application replica per database.

## Upgrade and recovery

Back up the dedicated Postgres database and secrets separately before upgrades. With the default local database running, use docker compose exec -T db pg_dump -U riscontro -Fc riscontro to write an archive to a protected location via shell redirection. Restore to an empty database with pg_restore. Test the restore before switching traffic. Keep browser storage intact to retain device interests and guest saves. Demo and live data use separate schemas.

Build a reviewed commit from source and deploy its image by digest. Check /readyz and perform an authenticated edition request. Keep the previous image and restore the matching database backup if needed. The GitHub workflow builds the tested main revision for linux/amd64. The source build does not depend on registry visibility.

## Checks

With the native demo running, execute

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
DATABASE_URL=postgres://riscontro:local-demo@127.0.0.1:53917/riscontro cargo test --locked ledger -- --ignored
npm test --prefix web
node web/smoke.mjs
node web/smoke-live.mjs
```

The ledger test removes its own temporary readers. The live browser test uses simulated feeds and model responses. For a real router with a simulated upstream, run python3 scripts/check_router.py with SVINCOLO_BIN pointing to a Svincolo executable. This uses ephemeral local ports and a temporary caller key. The ignored live_probe test contacts public feeds.

For account checks, build web/dist and the debug server first. Set DATABASE_URL to a **separate disposable database**. The scripts create accounts, change login policies and link a simulated issuer. Use a fresh database for each run. CI additionally seeds a previous owner budget before startup.

```sh
export RISCONTRO_TEST_PASSWORD="$(openssl rand -hex 32)"
node scripts/local-auth-smoke.mjs
node scripts/oidc-smoke.mjs
unset RISCONTRO_TEST_PASSWORD
node web/smoke-auth.mjs
```

For the live source isolation fixture set RISCONTRO_CATALOGUE_TEST_URL to an additional empty disposable database. Run `cargo test --locked source_isolation -- --ignored`. It initializes the live schema with synthetic evidence and leaves that fixture in place for inspection. Use a fresh database on subsequent runs.


After source_isolation, run `cargo test --locked refresh_cache -- --ignored` against the same disposable database. Run `node web/smoke-appearance.mjs` with the built web assets to exercise theme switching and persistence.
