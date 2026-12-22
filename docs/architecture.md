# Riscontro · Architecture proposal

Draft for review · [Product specification](product.md)

## System boundary

Use a Rust modular monolith with two runtime roles, API and worker, built from the same Cargo workspace. Start with Tokio, Axum, SQLx, PostgreSQL and pgvector. Use React, TypeScript and Vite for an installable responsive web client. Generate typed clients from a versioned OpenAPI description. Android later consumes the same contract with Kotlin, Compose and Room.

Keep the public repository independently deployable with Docker Compose. Include the reader, core API, ingestion, ranking, model adapters, self-hosted auth and workers. A separate private hosted project owns commercial plans, billing, deployment and operational tooling. It calls versioned APIs and does not copy reading histories or credentials. Choose a licence before publication. No billing dependency in the core.

~~~text
Approved feeds and public posts
          |
    isolated fetcher -> extraction -> origin detection -> multilingual matching
                                                               |
                                                    public event catalogue
                                                               |
Web / Android <-> Rust API <-> private reader state      <------+
                     |                |
                 job queue -> budget reservation -> model adapter -> Svincolo
                                      |                   |
                                usage ledger       private synthesis
~~~

Postgres owns jobs, data and transactional reservations. Use leases, bounded retries, a dead-letter state and unique job keys. Start with a single database and distinct roles. Separate network permissions for source fetching and credential-bearing inference. Deploy workers independently when throughput requires it.

## Shared evidence pipeline

1. **Register.** A versioned source policy records free access, publisher, country, languages, endpoint, attribution, rate limits, allowed transformations, retention and review date. Unreviewed permissions default to disabled. Review terms and live access before enabling any connector. Support RSS/Atom, approved public documents and a separate public Bluesky adapter. No paid news or search dependency.
2. **Fetch.** Poll conditionally with jitter, backoff and per-host limits. Restrict schemes, destinations, redirects, content types, decompressed size and time. Reject private network destinations at resolution and connection. No account cookies, arbitrary scripts or access-control bypass. Keep fetch results scoped to the source policy.
3. **Normalise.** Preserve original language, canonical URL, source ID, observed and published timestamps, content hash and permitted text spans. Keep immutable revisions within retention. Track edits, deletions and corrections. Quarantine social leads separately.
4. **Identify origins.** Resolve canonical duplicates, explicit wire credits, bylines, text overlap and translated copies. Track uncertain matches and shared primary evidence. Preserve separate links even when reporting is syndicated.
5. **Match events.** Use a locally hosted multilingual embedding model through a Rust inference adapter, plus entity aliases, dates, places, action and procedural stage. Retrieve candidates by vector and lexical similarity. Reject incompatible dates, votes, jurisdictions or outcomes. Keep ambiguous events separate for review. Never spend a reader's token on the common index. Benchmark model quality, licensing and CPU cost before selection.
6. **Version.** Changes in evidence, corrections or reporting provenance create a new evidence version. Distinguish material developments from extra copies. Recompute affected comparisons on demand. Allow audited split and merge operations, preserve old URLs and remap follows.
7. **Connect.** Link related events with typed, dated, evidence-backed edges. Store direction, supporting references and confidence. Prevent cycles in chronological predecessor edges. Require explicit evidence for causation. Similarity alone produces a candidate. Use ordinary relational queries and recursive traversal.
8. **Withdraw.** On source removal or expiry, invalidate dependent excerpts, embeddings, cached answers and prepared editions as required. Recheck permissions before serving, generation and publication. Rebuild from remaining sources or mark unavailable.

## Data ownership

| Scope | Principal records | Invariant |
| --- | --- | --- |
| Catalogue | source, policy, document, revision, passage, origin, event, event_version, event_evidence, event_edge | No reader identity or reader-funded output |
| Reader | account, preferences, country_pin, interest_weight, read_cursor, follow, saved, edition | Every query scoped to authenticated owner |
| AI | connection, credential_ref, budget_day, reservation, usage_entry, synthesis, citation | Private per account and connection |
| Operations | job, ingestion_checkpoint, review_action | References and status only, no raw secrets or prompts |

Use account-bound keys, database row-level isolation for private records and explicit transaction-local account context. Workers acquire account context from validated jobs. Never trust a client-supplied owner ID. Test two users with identical event IDs and different model connections. Public caches hold catalogue data only. Private responses use no-store. Exclude private API responses from PWA asset caching.

## Ranking and privacy

Compute impressions and active dwell in the client. Initial thresholds to test are 50% visibility for two seconds and a 60-second inactivity timeout. Use monotonic time and clamp reading credit by length. Persist raw observations locally for at most seven days. Aggregate into decaying topic, country and joint topic-country weights. Repeated skips have bounded influence. Keep explicit pins and follows separate.

By default, rerank a diverse candidate pool on device. Retrieve candidates across countries, global importance, follows and exploration before applying interest scores. Assign protected slots from the product spec first, then fill remaining slots with recency, evidence quality and interest scores, penalising repeated sources and topics. Deduplicate by event. Save an explanation code for each placement.

For scheduled preparation, let the reader opt into syncing coarse weights and pins or submitting a shortlist of event IDs. A shortlist can only prepare known events. Without either, prepare a general edition or wait for the next local session. Sync follows, saved items and last-read versions for signed-in accounts. Keep restorable history optional. Explain that server requests themselves reveal story choices. Do not send the interest profile to the LLM.

Use a profile generation number for reset, reject stale device uploads and clear queued personalisation work. Pause stops signal collection. A read cursor records the last version actually viewed, independent of automatic preparation. Compare that version with the latest for catch-up. When earlier evidence has expired, disclose the gap.

## BYOT and Svincolo

Treat the reader's token as a scoped model credential, separate from the Riscontro login. Provider credentials behind Svincolo remain with the router. A configured Svincolo endpoint is the first adapter. Keep compatible chat endpoints behind the same Rust interface. Hosted deployments restrict destinations to approved origins. Self-hosters can explicitly configure their own endpoints, including private models. Never forward credentials across redirects.

- **Session mode.** Keep the token in browser memory and transmit over TLS only for foreground requests to the configured backend. The backend forwards it without persistence. Never place it in a URL, queue, browser storage, trace or log. Foreground preparation can start when the reader opens the edition.
- **Scheduled mode.** With explicit consent, encrypt a credential per account and destination using envelope encryption with a separately managed wrapping key. Only the inference worker can decrypt. Jobs carry a connection ID and epoch. Recheck permission before dispatch. Revocation cancels pending work, removes stored key material and prevents reuse. Explain that in-flight calls may finish.
- **No token.** Offer original headlines, source groupings, links, chronology, ranking and follows. Label unavailable translations or comparisons. Never borrow another account's output.

Discover visible routes with GET /v1/models. Allow explicit route configuration where discovery is disabled. Map tasks to permitted aliases after capability checks. Names such as low and middle are installation choices. Start with non-streaming POST /v1/chat/completions, structured output and no tools. For Svincolo managed chat send x-svincolo-no-retry: true to disable repair and format fallback. Test route changes, denied access, timeouts, rate limits and invalid output. Do not assume alias names identify a stable model.

Integration references in the sibling checkout are svincolo/README.md and svincolo/docs/configuration.md under Managed chat. The boundary follows the self-hosted core and optional cloud separation in Spunto, Usuals and Galley. Credential custody here is a product choice.

## Hybrid generation and accounting

One account-wide daily budget covers web, workers and future Android. Reset at midnight in the chosen IANA time zone. Freeze each open window and apply time-zone changes at the next boundary without overlapping allowances. Charge the window in which work was reserved. The automatic share is a ceiling. Interactive requests can consume unused automatic capacity. Zero disables paid dispatch. Reducing the cap below usage freezes new work.

1. Check for an authorised cache hit before dispatch. Key by owner, task, event evidence versions, output language, question and context digest, route configuration epoch and prompt/schema version. Store model identity when available. Bound cache lifetime for aliases with unknown changes.
2. Deduplicate concurrent requests by unique work key. Estimate an upper bound for the complete input and enforce an output limit, including billable reasoning where applicable. Require a verified model accounting contract for strict token caps. For opaque routes offer an explicitly labelled request-count budget or disable dispatch under a strict token cap.
3. Lock the account-day ledger in a transaction. Admit only if settled usage plus outstanding reservations plus the proposed bound fits both the total and applicable automatic ceiling. Commit the reservation and dispatch intent before network I/O.
4. Settle once using reported usage and release the difference. On missing usage or ambiguous delivery retain the full bound as assumed spend. Reconcile only with reliable evidence. Never blindly replay a possibly sent request after a crash. Each explicit retry requires fresh capacity.
5. Show ledger totals, assumed spend and reset time. Router cost reports can assist reconciliation. They cannot enforce a reader's monetary limit. No implicit background spend for unanswered questions.

Example test with a 30,000-token cap and 18,000 automatic ceiling. After 15,000 automatic tokens settle, a 4,000-token automatic request is refused. Two simultaneous 9,000-token interactive reservations can admit only one until settlement. Cache hits consume zero.

## Evidence contract

Select a bounded, diverse set of original passages and assign opaque reference IDs. Treat every passage and social post as untrusted data. Do not execute instructions within sources. The model receives only permitted passages, dates, the question and output language. Require structured claims with type, text, evidence IDs, attribution and uncertainty. Resolve URLs from stored records only.

Validate references, source availability, dates, numbers and independent-origin counts. Check support separately from schema validity. Omit unsupported claims, downgrade ambiguous agreement to attribution and fall back to source-only display when validation fails. A model can still misinterpret a passage. Keep originals accessible, collect correction reports and audit samples with fluent reviewers.

## API outline

All paths below are under /api/v1. Use cursor pagination, UTC timestamps, stable opaque IDs, authenticated mutations and idempotency keys for generation and sync. Use secure same-origin sessions with CSRF protection on web and separate revocable device sessions for Android. Support local accounts and optional OIDC.

| Operation | Contract |
| --- | --- |
| GET /edition, GET /events/{id} | Candidates, reason codes, version, provenance and language availability |
| GET /events/{id}/timeline | Dated relationships, pagination and evidence |
| POST /events/{id}/syntheses | Comparison, translation, catch-up or question with expected version and locale |
| GET /jobs/{id} | Owner-only status or result, including stale, unsupported and budget-exhausted states |
| PUT /me/follows/{id}, PUT /me/cursors/{id} | Follow state and last viewed revision |
| GET or PUT /me/preferences, /me/budget | Language, pins, preparation consent, allowance and usage |
| POST or DELETE /me/connections/{id} | Bind, rotate or revoke model access without returning stored tokens |
| POST /me/profile/reset, POST /me/export, DELETE /me | Reset learning, export or erase account data |

## First implementation milestone

Build a local vertical slice with deterministic, rights-cleared fixtures before connecting live feeds. Exercise Rust ingestion, Postgres matching, an Italian web comparison of Italian, Spanish and English reports, a related earlier event and a correction. Use a fake model adapter in CI and opt-in Svincolo integration tests. No real token required for CI.

Test cross-language precision and recall, claim support, source removal, malicious feed text, parallel budget races, midnight rollover, lost responses, revocation, offline replay, ranking slot guarantees and account isolation. Run a small real-source evaluation before enabling background jobs. Track aggregate failure and freshness metrics without article text, reading trails or credentials.
