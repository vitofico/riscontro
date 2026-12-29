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

## Existing Compose volumes

The base file is for development and publishes the demo database on loopback. Always use both files together for live services. Live Compose removes the host database port and requires RISCONTRO_DB_PASSWORD. Use a unique random 64-character hexadecimal string so it is safe in the connection URL. Changing the environment alone cannot change an initialized PostgreSQL role.

Before upgrading, use your existing Compose files to take a backup, close ingress and stop the app. In the existing database container run `docker compose exec db psql -U riscontro -d riscontro` under the same project name. Use `\password riscontro` and paste the new value twice at the prompts. Store it in your password manager and set RISCONTRO_DB_PASSWORD to that same value. Exit psql with `\q`. Remove OWNER_PASSWORD from the environment after initial bootstrap. Check the merged file without printing credentials using `docker compose -f compose.yaml -f compose.live.yaml config --quiet`. Recreate both services with the same project and volume. Check readiness and sign in before reopening ingress. If rolling back, keep the same database credential in the previous application configuration.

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
| AI_INTERACTIVE_RESERVE_MICROS | Optional portion of each shared ceiling protected from automatic work. Defaults to zero and must fit both ceilings. Manual requests draw from the remaining total. |

AI_READER_DAY_MAX_CALLS independently caps the effective daily request count for each reader. Set an integer from 0 to 1000. Zero stops new dispatches and does not erase individual preferences. The default upper bound is 1000.

Each dispatch reserves the entire configured amount in the same transaction as the reader debit. Timeouts and failures retain the reservation. Cached results require no additional reservation. These totals track configured allowances from activation, not provider invoices. Configure provider limits separately. Embedding work is independent of the reading allowance. Use a local model for this route.

The collector revalidates eligible RSS feeds for up to 24 hours and skips publishing unchanged editions. Social feeds are fetched separately. Headline vectors are persisted in PostgreSQL for up to 1,800 eligible articles and 4,096 dimensions per vector. Set SVINCOLO_EMBEDDINGS_REVISION to a new value when changing the model behind a stable alias and restart. When embeddings fail, matching uses terms and dates. Use a single application replica per database.

## Upgrade and recovery

Back up the dedicated Postgres database and secrets separately before upgrades. With the default local database running, use docker compose exec -T db pg_dump -U riscontro -Fc riscontro to write an archive to a protected location via shell redirection. Restore to an empty database with pg_restore. Test the restore before switching traffic. Keep browser storage intact to retain device interests and guest saves. Demo and live data use separate schemas.

Build a reviewed commit from source and deploy its image by digest. Check /readyz and perform an authenticated edition request. Keep the previous image and restore the matching database backup if needed. The GitHub workflow builds the tested main revision for linux/amd64. The source build does not depend on registry visibility.

### Recovery checklist

1. Close ingress and stop all writers, including scheduled workers. Wait for in-flight requests to finish. Record the UTC cutoff, deployed digest, schema revision, last accepted profile revisions and the final backup checksum. Keep secrets in a separately access-controlled backup.
2. Encrypt each archive before transferring it off the host. Keep the decryption key separately with a recovery custodian. Use daily snapshots with 14-day expiry and four weekly generations with 28-day expiry, including replicas. Audit expiry weekly. Treat archives as sensitive even after account deletion.
3. On an isolated host, retrieve the matching digest and encrypted archive. Verify the checksum against the protected record, obtain the recovery key independently and decrypt into a restricted temporary directory. Restore to a new empty database with `pg_restore --exit-on-error --single-transaction`. Block outbound traffic, including feeds, inference and notification delivery. Leave all managed credentials unset.
4. Before starting any app, invalidate restored access and pause delivery. For the live schema run the following **only on the isolated restore**. Repeat for riscontro_demo if used. This requires fresh sign-in and explicit schedule opt-in.

```sql
BEGIN;
DELETE FROM riscontro_live.mobile_grants;
DELETE FROM riscontro_live.login_flows;
DELETE FROM riscontro_live.sessions;
DELETE FROM riscontro_live.schedules;
COMMIT;
```

5. Reconcile all account deletions, disables, password resets and consent withdrawals since the archive cutoff from the authoritative change record. Keep access closed where that record is incomplete. Check each language, a fresh login, rejection of an old session, saves and revision counts. Record elapsed recovery time. Remove the isolated copy after the drill.
6. If the previous image passed an isolated read and write test against the upgraded schema, revert the image while retaining current data. Otherwise restore its matching pre-upgrade snapshot and reconcile every acknowledged write after the cutoff before reopening. Never switch to a stale snapshot while clients can write. Re-enable integrations individually after verification.

## Checks

With the native demo running, execute

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
DATABASE_URL=postgres://riscontro:local-demo@127.0.0.1:53917/riscontro cargo test --locked ledger -- --ignored
npm test --prefix web
node web/smoke.mjs
node web/smoke-shell.mjs
node web/smoke-live.mjs
```

With an empty disposable PostgreSQL database, set `RISCONTRO_READING_TEST_URL` and run `cargo test --locked native::flow_test -- --ignored`. This creates a fresh live schema with synthetic stories, uses only loopback model fixtures, and checks preview isolation, changes to publisher preferences, the automatic cap and final cache reuse.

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

## Local translation

To offer translated editions, run a second container from the same verified image, sharing only the reader’s network namespace. Override its entry point with `python -B /app/translation/worker.py`. Give the worker a writable /models directory, a CPU limit and about 1 GiB of RAM. Keep database and provider credentials out of this container. Set RISCONTRO_LOCAL_TRANSLATION=true on the reader. The worker listens only on 127.0.0.1:53941. Leave the option unset for original-language headlines.

The first run downloads eight Argos language packages over HTTPS, verifies their SHA-256 digests against [the pinned manifest](../translation/models.sha256) and extracts only translation weights and tokenizers. Each downloaded archive is deleted once it is unpacked. Allow 2 GiB of disk. A persistent model directory avoids repeat downloads. compose.translation.yaml keeps it in the models volume. Models of an earlier manifest stay there for a rollback. No model is included in the repository. Review publisher and model terms before enabling. To test a prepared installation, run `python -B /app/translation/worker.py --test` inside the worker container.

Only public headlines and permitted excerpts are translated. Non-English pairs go through English. The worker uses a bounded in-memory cache and forgets translations that nobody requested for 24 hours. If a language model fails, the other languages continue and the log names the language pair. While models or translations load, readers can see original text. Refresh the edition to pick up completed translations. An unavailable worker never triggers a paid request. Comparisons and personal questions use the separate allowance described above.

### Offline event grouping check

Set `RISCONTRO_EVENT_INPUT` to a JSON array of public cards and
`RISCONTRO_EVENT_OUTPUT` to a new file. Run
`cargo test --locked episodes::tests::replay -- --ignored --exact` once
without vectors, then again with a fresh output and `RISCONTRO_EVENT_VECTORS`
pointing to the matching normalized headline vectors keyed by source ID.
Use only vectors from the exact headline revision and configured model.
Compare membership, steps and ranks and inspect new matches for changed
figures, actors, actions and unrelated incidents. Keep inputs outside the repository.
The replay makes no network requests.

### Native web readings

Managed live web articles use Svincolo routes `gpt-6-luna` (Responses) and `claude-haiku-5-5` (Messages). Allow both routes. Each attempt has a 30 second deadline, up to three searches and 5,000 output tokens. One reader reservation covers both attempts. Provider charges can apply to both. Authentication and configuration failures stop immediately. Personal credentials, explicit source selections, comparisons, offline readings and follow-up questions retain their configured route. Native citations establish provenance at paragraph level. They do not prove entailment or independent corroboration.

For event readings the first headline anchors the request. The additional eight slots favor corrections and developments before commentary, then diversify outlets within each priority. Dates on headlines describe publication. They do not establish when the event occurred.

Both routes receive the requested language by name. Before a preview or a final answer, a conservative check rejects clear language mismatches using distinct common words in the five supported languages. A rejected reply follows the existing invalid-response path within the same request limits. Short or mixed-language text can remain ambiguous.

Progress is held in the serving process only until the second attempt ends. In a multi-replica deployment a poll may reach another process and miss the preview. The final POST works independently. Deploy the server before enabling the new client options. Quick flash readings allow one Luna web tool call and no Haiku attempt. Standard preparation can use both providers and is initiated by the reader.

When Luna returns valid citations from only one apparent origin, the same fallback budget also permits one Haiku attempt. Keep the whole Luna article unless the replacement passes the citation and diversity checks. If only one origin remains, show single-source coverage. The check groups subdomains by registrable domain, uses detectable wire attribution and compares normalized titles for likely republications. It cannot identify every syndicated story or infer independent verification from publisher counts. Use the ignored replay_plural_topics test with RISCONTRO_NATIVE_REPLAY pointing to JSONL pairs with case, model and reply fields for public topics with broad coverage.

## Weekly recovery rehearsal

The restore workflow builds a clean image on Sundays at 04:23 UTC. It seeds a disposable demo database, streams a custom-format dump into a second empty database and starts the server against the restored copy. The drill verifies a login, the saved edition item, a ledger row, concurrent reads and recovery after restarting PostgreSQL. It has no production credentials. Continue to rehearse the encrypted backup procedure separately.

Run locally with RESTORE_DRILL=1 SMALL_HOST=1 bash .github/ci/image.sh IMAGE REVISION, substituting your local tag and revision. The application container has a 256 MiB limit with no extra swap allowance. PostgreSQL runs separately. The smoke probe shares the application budget. On Colima the highest observed peak for the native candidate was about 65 MiB across 64 authenticated demo reads at concurrency eight. This is a demo profile only. Live refresh and translation require separate measurement.

## Comparing successful browser checks

Download each suite-results artifact into its own folder and run python3 .github/ci/trends.py run-1 run-2 run-3. Missing or failed suite results exclude the entire folder. A suite needs three observations. Two or more runs at or above ten seconds count as recurring, while one counts as isolated. Only compare matching runner classes.

## Interrupted requests

Run scripts/ledger-audit.sql with psql in the intended edition schema. If all earlier workers are confirmed stopped, set the session variable riscontro.workers_stopped_at to the UTC instant before replacement workers started. The read-only audit counts unresolved attempts before that boundary as abandoned. Without a confirmed cutoff it leaves them pending. Age alone never changes classification. Reconcile total debits against pending, abandoned, completed and failed. The over-hour column includes all unresolved attempts and overlaps those counts. The audit never refunds or retries a dispatch.

## Embedding fallback

Vector outage log records show the elapsed milliseconds since the start of the first failed refresh in this process. A refresh with usable vectors closes the interval with a Vector recovery record. Headlines that already have a vector keep it during an outage, and the record counts the titles without one. A title the provider refuses is left out without counting as an outage. Restarting or disabling the integration clears this local timer. A missing endpoint or an empty edition alone does not establish a provider failure.

## Local translation smoke

With the runtime image built and all pinned models installed locally, set MODEL_DIR to the absolute model directory and run bash .github/ci/translation.sh IMAGE. The probe mounts only the named model directories read-only under the models tmpfs and uses container loopback. It measures initialization and engine eviction separately. Network downloads are excluded.
