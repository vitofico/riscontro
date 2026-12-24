# Operating Riscontro

## Local development

Use stable Rust with Cargo, Node 24, npm, Chrome, Docker Compose and PostgreSQL 17. On macOS use Colima with the Docker runtime. Set DOCKER_CONTEXT=colima for this shell. From the repository root run

```sh
docker compose up -d --wait db
npm ci --prefix web
npm run build --prefix web
cargo run --locked
```

The native server defaults to the demo at http://127.0.0.1:3917 and serves web/dist. Start npm run dev --prefix web in another terminal for hot reload. To test public feeds use RISCONTRO_MODE=live cargo run --locked. The catalogue refreshes every 30 minutes. On failure it retries in five minutes. It hides editions after 24 hours without a successful refresh. Health endpoints expose process status at /healthz and a cached database and edition check at /readyz.

## Configuration

| Variable | Meaning |
| --- | --- |
| RISCONTRO_MODE | live or demo. The Docker image defaults to live. |
| BIND | Literal socket address, default 127.0.0.1:3917 in native mode. |
| OWNER_PASSWORD | Bootstrap owner once with at least 24 random characters. See [account setup](authentication.md). |
| PUBLIC_ORIGIN | Exact browser origin, including port when nonstandard. Use HTTPS outside loopback. |
| DATABASE_URL | Dedicated local Postgres database. The default matches compose.yaml. Use a private network, the driver uses no transport encryption. |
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

Each account shares one daily request ledger across its devices. Unauthenticated loopback development uses per-browser cookies. The initial allowance is 18 dispatches per UTC day. Preparation can use 60% rounded down. Manual requests can use any remaining capacity. A cache hit costs zero. A timeout or interrupted attempt still consumes a slot. Automatic work skips previously attempted evidence. Use the individual comparison action to retry. Scheduled preparation is opt-in, runs in the selected UTC hour and covers three top stories in the chosen language. Browser preparation can select five ranked stories. No work is queued for past hours.

This limits dispatches, not money or model tokens. Configure provider limits separately. Shared embedding work is independent of the reading allowance. Use a local model for this route. Headline vectors are held in memory and refreshed on changes. Restart after changing the underlying model of an alias. When embeddings fail, matching uses terms and dates. Use a single application replica per database.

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
