# Local API v1

The Rust types in [types.rs](../src/types.rs) mirror the [client types](../web/src/data.ts). Dates use YYYY-MM-DD. Supported language codes are it, es and en. Owner mode uses HTTP Basic authentication on every request. Loopback development without a password uses the HttpOnly cookie issued by the first edition request. Send application/json on writes.

| Method and path under /api/v1 | Request | Result |
| --- | --- | --- |
| GET /edition | ?lang=it | Ordered events with cached claims, reader budget and route (null in demo mode) |
| PUT /me/budget | {limit, automatic} | Updated budget |
| POST /events/{id}/syntheses | {lang, version, token?} | Claims and budget |
| POST /prepare | {lang, token?, ids?} | Edition with available comparisons for up to five IDs, defaulting to the first three events |
| POST /events/{id}/ask | {lang, version, token?, question} | Claims citing the selected event or its timeline, and budget |
| PUT /me/schedule | {lang, hour} | Managed preparation schedule, 0 to 23 UTC or null to disable |

Editions include live, managed, route, schedule, social leads and defaultCountries. Original URLs are empty in demo mode. An empty answer means insufficient evidence. Questions are limited to 1000 characters.

A budget reports limit (0–1000 requests per UTC day), automatic (0–100 percent), spent, prepared (automatic attempts) and reset (ISO timestamp). The automatic allowance rounds down. The manual path can use any unspent capacity. A zero limit leaves cache hits available.

A reader token is required for new inference on unmanaged configured routes. Never include it in URLs or store it on disk. A successful response contains source IDs pointing to the event's original passages. The timeline lists related event IDs in chronological order. Changing language keeps event IDs stable.

Application errors carry an error code. Stale versions and busy attempts return HTTP 409. Exhaustion returns 429 on interactive generation. Preparation stops at its allowance and returns the available edition. Invalid limits or languages return 400, missing credentials or sessions 401, missing events 404, model failures 502 and database errors 503. Axum may reject malformed requests before the handler.
