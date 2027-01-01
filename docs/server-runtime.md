# Server startup and upgrades

Use the same `DATABASE_URL` and `RISCONTRO_MODE` as the intended server process.
The modes are `demo` (schema `riscontro_demo`) and `live` (schema `riscontro_live`).
Always take a verified backup before an upgrade. See [recovery](operations.md#upgrade-and-recovery).

## Database roles

Run `riscontro migrate-check` to check the selected schema without changing it.
An empty or older installation returns a nonzero exit status and an upgrade
instruction. Run `riscontro migrate` with the schema owner to apply the upgrade.
Revision 3 removes the stored history of replaced headlines, which nothing read.
To return to a version that expects revision 2, stop the server and run
`scripts/restore-headline-history.sql` in the selected schema first.
Revision 2 adds the shared event summary cache and daily reservations.
Revision 1 records the scheduler, ledger and publication changes in
`schema_migrations`. Migrations run in a transaction with an eight-second
lock timeout. A database with a newer revision requires a matching binary.

A regular startup applies pending migrations by default. To separate the
schema owner from the running service, migrate first, grant the service
role database connection, schema usage, read and write access to application
tables and usage of their sequences, then start with
`RISCONTRO_AUTO_MIGRATE=false`. Give the service read access only to
`schema_migrations`. Run `migrate-check` as that role before restarting.
Account maintenance commands only need the database and mode configuration.

Demo startup replaces its fixture reports in a transaction and preserves
readers and their ledgers. A live upgrade can serve a consistent previous
Italian, Spanish and English edition for at most one hour while rebuilding
all five languages. The handoff requires matching evidence observed within
24 hours and cannot extend that deadline. Without eligible reports the
service waits for successful publication before advertising readiness.

## Credentials and schedules

Mount a read-only secret file accessible to the service account and set
`SVINCOLO_TOKEN_FILE` to its path. Leave `SVINCOLO_TOKEN` unset. Configure
the same base, route and authentication as for a managed token. The file
must contain one nonempty token. Replace it atomically, restart the server,
verify managed access, then retire the previous credential. Startup reports
the credential source without logging the token or its path.

A managed server starts scheduling by default. Set `SCHEDULE_ENABLED=false`
and restart to pause it. Existing opt-ins remain saved and can be removed.
Interactive inference stays available. A schedule's `active` field indicates
whether the server runs scheduled work. Re-enable scheduling by restoring
the default and restarting.

Each UTC hour window allows at most three attempts to process a schedule,
with a ten-minute lease and three-minute retry delay. A reader can incur
at most three new scheduled debits per UTC day. Cached comparisons remain
available under the normal source and version checks. Prepared and skipped
counts describe the most recent processing attempt. An exhausted allowance
records a blocked outcome. A failed completion write retries once.

## Readiness and termination

Use `/healthz` for liveness and `/readyz` for traffic routing. Readiness
samples run five seconds after each previous check, with a five-second
check timeout. They share one database connection and open a new one every
minute. A negative result immediately withdraws readiness. A positive
sample expires after 15 seconds or when the monitor exits. Allow an extra
probe interval for the orchestrator to notice this change.

On TERM or interrupt the server stops accepting requests and scheduled
work, then allows up to 20 seconds for existing HTTP requests and scheduled
work to finish. An AI request whose reader disconnects continues and stores
its result, so that repeating the request costs nothing. A shutdown does not
wait for it. Allow a longer termination grace period. A model dispatch
interrupted at the deadline can retain a pending debit. Reconcile such a
debit before a manual retry.
