# Local API v1

The Rust types in [types.rs](../src/types.rs) mirror the [client types](../web/src/data.ts). Dates use YYYY-MM-DD. Supported language codes are it, es, en, fr and de. On live stories, optional `display_lang` describes the presentation title and summary. When absent, fall back to the lead report’s language. The original source fields, evidence version and citation IDs remain unchanged by translation. Send JSON bodies and the exact browser Origin on writes. Start with GET /auth/session to read enabled, local, signup, oidc and user. Loopback guests use the cookie issued by the first edition request. In account mode send both the HttpOnly cookie and X-Riscontro-Session from user.session on protected requests. Refresh session state if the account changes in another tab.

| Login and account routes | Purpose |
| --- | --- |
| POST /auth/login or /auth/register | Send {username, password} to start a local session |
| GET /auth/login/oidc and GET /auth/callback | Browser redirects for Authentik |
| POST /auth/link | Send {password} from a signed-in local account and navigate to the returned authorization URL |
| GET /auth/sessions | List current account sessions |
| POST /auth/revoke | Revoke by {id} |
| POST /auth/password | Send {current, password} to change the local password |
| POST /auth/logout | End the current session |

| Method and path under /api/v1 | Request | Result |
| --- | --- | --- |
| GET /me/profile | Signed-in readers only | {revision, profile} |
| PUT /me/profile | {revision, profile} | New revision and profile, 409 on conflict. Reconcile with a fresh GET before retrying. |
| GET /edition | ?lang=it | Ordered events with cached claims, reader budget and route (null in demo mode) |
| PUT /me/budget | {limit, automatic} | Updated budget |
| POST /events/{id}/syntheses | {lang, version, token?} | Claims and budget |
| POST /prepare | {lang, token?, ids?, versions?} | Up to five unique event IDs. Optional versions maps each ID to the version shown in the preview. An oversized or duplicate selection returns 400. A missing or changed story returns 409. Both checks precede any debit. Omitting IDs selects up to three eligible events. |
| POST /ask | {lang, question, ids?, token?} | Matching events, cited claims and budget |
| POST /events/{id}/ask | {lang, version, token?, question, reading?, progress?} | Claims citing the selected event or its timeline, and budget |
| GET /reading-preview/{id} | Progress UUID from the active article request | {retrying, article?} for the current reader |
| POST /events/{id}/prepare-article | Same payload as a standard managed article, omit progress | Same article response, charged to the automatic allowance on a new attempt |
| PUT /me/schedule | {lang, hour} | Managed preparation schedule, 0 to 23 UTC or null to disable |

Editions include live, managed, route, schedule, social leads and defaultCountries. Original URLs are empty in demo mode. An empty answer means insufficient evidence. Questions are limited to 1000 characters.

A budget reports limit (0–1000 requests per UTC day), automatic (0–100 percent), spent, prepared (automatic attempts) and reset (ISO timestamp). The automatic allowance rounds down. The manual path can use any unspent capacity. A zero limit leaves cache hits available.

A reader token is required for new inference on unmanaged configured routes. Never include it in URLs or store it on disk. A successful response contains source IDs pointing to the event's original passages. The timeline lists related event IDs in chronological order. Changing language keeps event IDs stable.

Application errors carry an error code. Stale versions and busy attempts return HTTP 409. Exhaustion returns 429 on interactive generation. Preparation stops at its allowance and returns the available edition. It also returns the edition when a later story fails, and lists every story without a result in `skipped` with a reason. A failure of the model before any story is ready returns the error. Invalid limits or languages return 400, missing credentials or sessions 401, missing events 404, model failures 502 and database errors 503. Axum may reject malformed requests before the handler.

## Source preferences and usage

Live editions include `sources` with `outlets` and `muted` arrays of exact outlet names. Demo editions return null. PUT /api/v1/me/sources accepts `{"muted":["DIRE"]}` and returns the complete selection. An empty array restores all outlets. Leave at least one newspaper enabled. Fetch a fresh edition after changes. The server filters articles before looking up comparisons, preparing stories or answering questions. A stale event version requires a refresh.

Edition `usage.cacheHits` counts explicit requests satisfied by previously generated results for that reader since UTC midnight. Loading an edition with prepared claims does not increase this count. Monetary costs depend on the upstream route.

## Mobile sessions

1. Select an HTTPS server origin. Generate 32 random bytes, encode as 64 lowercase hex characters and keep this verifier private, bound to that origin. Compute the lowercase hex SHA-256 digest of the ASCII verifier.
2. Open the system browser at /auth/login/oidc?mobile_challenge=DIGEST. The server handles the Authentik callback. Its success redirect to `riscontro://auth/callback?code=CODE` carries a one-use grant valid for 60 seconds. A denied sign-in can return `?error=denied`.
3. Accept only the expected callback during a pending sign-in. POST /auth/mobile/exchange with JSON fields code and verifier to the original server. Send its Origin header and disable network redirects. The response has the same session shape and cookie as local sign-in.
4. Discard the pending verifier. Keep the cookie private and send X-Riscontro-Session on subsequent requests. Use /auth/logout to end the device session. Never send provider tokens or a password through the callback URL.

## Questions across stories

POST /api/v1/ask accepts a trimmed question of 1–1,000 characters. Omit ids to rank up to eight stories by terms in the current filtered edition. Matching uses a limited multilingual vocabulary. It can miss synonyms or translations. Supply one to eight distinct event IDs to restrict the search to specific stories. An unavailable ID returns 409. The server uses the latest available versions.

Resolve each claim's source IDs against the returned events. The server sends up to 24 non-social passages to the configured model. An empty events array means no evidence was found and no inference was requested. An empty claims array with matching events means the model returned no supported answer and the attempt can still count against the allowance. Repeating an identical cached request for the same reader and evidence uses no further allowance.

## Watch phrases and refreshes

The optional profile field `watch` holds up to 30 phrases of 2–64 characters each. Use trimmed phrases containing at least one letter or digit. Matching ignores case, accents and punctuation, respects word boundaries and stays within a single field. Add separate translations when needed.

Clients that can reconstruct an incremental edition send `X-Riscontro-Delta: 1` on **every** edition request, including the first. The server may return a normal full edition or a 304. With an exact known If-None-Match it may instead return a smaller 200 response with a `delta` object. Verify its `base` against the saved ETag and `previous` against the saved event count. Walk `order` in sequence. A nonnegative index takes that event from the saved list once, starting at zero. Each -1 takes the next response event. Unreferenced old events disappear. Require every transmitted event to be consumed and unique event IDs. Replace all other edition fields from the response, drop `delta`, and commit the reconstructed list and returned ETag together. On a base mismatch retry once without If-None-Match. A failed transfer leaves the prior snapshot intact. The server keeps a bounded in-memory history of per-reader, per-language event fingerprints. Eviction or restart automatically falls back to a full response.

An edition response includes a reader-specific ETag. Send its value in If-None-Match with the same account and language to reuse a local copy on HTTP 304. Always authenticate the request. Discard local copies on account change. Editions are gzip-compressed when the client accepts it. `X-Riscontro-Size` gives the uncompressed length in bytes for progress display. A source with `primary: true` is first-party material. It can support an attributed statement but does not count towards the two independent origins required for agreement or dispute.

## Edition quality

Live sources may include UTC RFC 3339 publication and update instants, format, credited byline and a publisher-scoped GUID digest. Empty values mean unavailable. Event dates use the original publication day. A later translation retains its own date. For a reader’s local day, use the latest publication instant on the event’s original date and fall back to the stored calendar date for older records.

Events expose localized tags and genre, stable English topic_key and tag_keys, places, regions, a geography confidence band and classification_basis. The coarse country remains IT, ES, EU or WORLD for compatibility. WORLD with low confidence and no places means unresolved. Place codes may denote multiple participants, with numeric 002 for Africa. A directory key offers a contextual official lookup and is never cited as evidence.

The timeline IDs are accompanied by links with id, kind and reason. A related link supplies context without a follow subscription. An alias identifies a prior card absorbed by a merge. Source controls remove hidden evidence and invalidate dependent links. Profiles may carry up to 500 rules keyed by followed IDs. Each rule accepts an optional inclusive until date and a boolean confirm for independent confirmation. Clients evaluate expiry by local day. The scheduled worker uses UTC.

Live preparation skips single-origin events before reserving budget. The default automatic selection looks for up to three eligible recent events. Explicitly selected IDs can include older comparisons. Direct requests can still ask about one source. Coverage contains per-date and desk arrays indexed by the fields listed in that response. See [collector diagnostics](feed-review.md) for usage.feeds.

### Personal RSS

A newspaper source can carry a short original-language feed preview in `text`. The reader may show a local translation or the original in `summary` with `summary_kind: excerpt`. A source with `local_only: true` contributes to manual comparison and provenance. Exclude it from external inference and saved HTML text. Missing or false preserves existing behavior. Reporting-origin counts can exceed the number of sources eligible for automatic AI preparation.

### Reading and follow-up questions

The story question endpoint also accepts an optional `reading` object. For an article, send a localized question label and `{"article":{"style":"plain","depth":"short"}}` inside `reading`. Styles are `news`, `plain`, `technical`, `narrative`, `brief`, and `analysis`. Depths are `flash`, `short`, `medium`, and `long` (approximate ceilings of 30 seconds, 2, 5 and 10 minutes). Evidence, model limits and validation can shorten or prevent an answer.

The model cites individual headlines and excerpt passages using temporary IDs. The server resolves each ID to the original text, checks citations and quantities and returns the usual source IDs once per paragraph. The opening paragraph must cite the current event. Publication dates cannot supply missing event dates. Background reference material can explain the story but does not independently confirm it. These checks do not prove every interpretation. Article depth is a maximum, and clients show the generated word count.

An article response can include `sections` with a localized `title`, a `kind` and independently cited `claims`. Kinds are context, impact, timeline, comparison, uncertainty, figures, glossary, people and question. For a question the title is the question and the claims are its prepared answer. Each article claim can have `passages` containing the source ID in `source`, exact original `text` and an optional local `translation`. Never treat the translation as evidence. Optional items that fail checks are omitted. Essential qualifications and corrections belong in the main article. Opening any part of the reading is local and free.

`coverage` describes the material used in the main article (single, multiple, headlines, limited). It is not a truth score. A research result or article can have `insufficient: true` when too little complementary information is available. The same check applies across topics before generation. A developed report can qualify on its own. Shorter excerpts must contribute distinct details from independent origins. Headlines alone need both independent coverage of the same event and substantial, matched background. Repeated headlines, clipped tails, common subscription prompts and publishing credits do not qualify on their own. Such article requests return the current budget and available public previews without making a model request or charging a credit. The article cache includes the sections and citations, bound to the reader, selected sources, request and evidence.

If an article fails output validation, the response includes `reading_fallback: true`, an empty `claims` array, the checked story version, the updated budget and any available public `background` results. The attempt counts toward the limit. Show these results as search matches and leave this turn out of follow-up history. Never retry automatically. An empty answer without this flag indicates insufficient evidence.

For a follow-up, send `{"history":[{"question":"…","answer":"…"}]}` instead, in chronological order. The server accepts at most three exchanges with up to 200 and 440 Unicode characters respectively. History helps resolve references and cannot supply citations. New article requests start fresh. The clients retain up to ten exchanges in memory. Clearing the conversation drops that context from subsequent requests. As with other questions, the server caches validated results under a reader-specific fingerprint and the configured model receives the submitted content. When the reader chooses web research, include `web: true` in the same reading object. A live response may include a `background` array of additional reports. Resolve claim references against that array as well as the existing evidence for this turn. Absence of the array means no usable results were added. Search results cannot establish agreement or a dispute.

Market coverage uses the stable `topic_key` value `Markets`. The parallel `tag_keys` and `tags` arrays provide canonical keys and localized labels for any applicable sections. The section keys are `Stocks and bonds`, `Companies`, `Macroeconomics`, `Commodities`, `Currencies and crypto` and `Personal finance`. Clients also include these stories when filtering by `Economy`. Sector selection is local. The article request uses the existing schema, budget and citation checks.

Automatic research uses short queries from an eligible public headline. For follow-ups about incidents such as fires or shipwrecks, it searches for the named event and checks the location and reported year against the introductory text. Ambiguous matches are excluded. This background can explain the original incident but cannot independently corroborate a later allegation. If the generated reading omits that history, the server can include a short, attributed opening sentence in the reading language. It must identify and date the incident and pass the same citation checks. For supported topics it can also use an English variant in parallel. The server also looks back through seven days of public reporting for relevant decisions, research and agreements, using a date-bounded news query alongside the latest coverage. For a matching decision it can retrieve an earlier press release from the GOV.UK Content API. For selected concepts and named subjects it checks an exact English Wikipedia page alongside the native lookup. A person’s name must also match contextual clues. For matching space station operations it can use up to two reports from NASA’s fixed public station feed. No search terms go to NASA. Both reports count as one origin. Earlier matches labeled `context_only` are background, never proof of the current event. Up to four background results fit within the existing eight additional sources. The same article request incorporates supported dates, terms, roles and consequences directly into the narrative. It queries Google News and Wikipedia in the headline language and, when English terms are available from the headline or local translation, GOV.UK and Europe PMC. No local-only material, question or previous exchange is sent to these search services. The configured model receives the retrieved context alongside ordinary evidence. The server caches up to 128 result sets in memory for 30 minutes. Web search is on by default for interactive articles and questions in both clients. Readers can switch it off before sending. Local length suggestions use up to five recent successful requests per topic and respect paused learning. The web and Android clients keep these preferences on the device.

### Exploring a topic outside the edition

Authenticated live readers can POST `{"lang":"it","language":"en","terms":"solar energy"}` to `/api/v1/research`. The clients suggest editable keywords for public Bluesky posts, including posts without matches. The search sends up to six words from the submitted field to Google News and Wikipedia. The optional source language falls back to the reader language.

Alternatively, submit `{"lang":"it","event":"<story ID>"}` to look up public coverage without inference. Only the authenticated reader’s current edition is searched. The server checks each non-social headline locally across languages, including permitted translations from the local worker. Personal previews never enter matching. External search in that case requires a related public report and uses its public headline. The server filters additional hits against the original topic locally. The reading view shows related coverage and any available excerpt inline. With no public match it keeps originals accessible and offers an optional manual search. News matches must be published within seven days of the story. The date restriction does not apply to reference works or independent keyword searches.

The Italian live edition includes only Italian headlines and available Italian translations. A missing translation never inserts an untranslated preview into an Italian card. Original reports remain accessible in the source list of retained stories.

A successful lookup returns a temporary story or JSON null for no matches. The server keeps up to 128 result sets in memory for 30 minutes, scoped to the reader and language. A restart or eviction requires a fresh search. The normal versioned question endpoint accepts the temporary ID for questions and styled readings, with the usual budget checks. Search alone makes no model request. Search matches have no effect on the edition or confidence indicator. News titles and encyclopedia excerpts may cover separate events. The social post is never supplied as evidence.

The optional `source_reading` array contains up to four display passages from distinct public outlets. Each carries the original source `id`, display `text`, and `headline` and `translated` flags. An explanatory excerpt takes priority when available. In that case the preview skips the opening headline and includes at most one other current headline. All sources stay accessible. For Italian, foreign material requires a local translation. These items are not generated claims or independent confirmation. An article about a temporary result uses the retrieved set without starting another search. If validation fails, the answer can return passages from the selected sources and any background alongside the budget. Requests for the article still count. Reading the initial passages is free.

### Editorial focus and article sources

The optional fields in `reading.article` work with every style and depth. Omit `angle` for the general overview. Other values are `timeline`, `people`, `numbers`, `impact`, `causes`, `evidence`, `voices`, `next`, `glossary`, `geography`, `costs`, `method`, `rules` and `updates`.

An optional `sources` array restricts the article to a nonempty set of eligible source IDs on the current event. The server validates the set before inference. Custom selections exclude timeline reports. If explicitly enabled, web background uses a headline from the selection. Questions still use the full eligible evidence. Source order in the array does not change the cache identity.

```json
{"reading":{"article":{"style":"analysis","depth":"short","angle":"evidence","sources":["r1","r3"]}}}
```

### Central claim evidence

Article answers can carry a server-computed `verification` on their first claim. Older cached responses without it continue to work. Revision 1 contains `fact`, `checked_at` (UTC assessment time), `status`, optional `detail`, and `proofs` with source ID, observed passage, translation flag and evidence type. Resolve IDs against the selected story and its returned background, never against a URL in generated prose.

Only `scored` includes an ordinal `level`. Level 1 means matching reporting without identifiable direct evidence. Level 2 means one direct method. Level 3 requires distinct reporting origins indicating different direct methods. Level 4 requires an on-site account and a separate account explicitly identifying records or minutes examined. These are heuristics on reported methods, not authentication of footage, physical inspection or a probability of truth. They can miss paraphrases or misread attribution. Duplicate, agency, headline-only, social, context-only and local-only material cannot increase the score.

`documented` links to an original act with a matching passage. Supported routes cover ECB and Federal Reserve monetary decisions, selected EUR-Lex Official Journal acts and Gazzetta Ufficiale records. Only the act itself is covered. `conflict`, `correction` and `unknown` withhold a number. The first sentence is the claim under review and a separate uncertainty note can highlight an unresolved detail. An unavailable or unsupported record, missing passage, uncertain claim or weak match can leave the result unassessed. No second inference is requested for this check.

### Managed search budget

For an article with web search and no source subset, setting reading.single_provider
to true disables the second managed provider. The setting participates in the
reading identity. Omission preserves normal fallback. Each provider has at most
30 seconds and together they have 45 seconds. Citation verification follows this
window. A valid first response survives an unsuccessful fallback.

For a managed brief, send `{"web":true,"quick":true,"article":{"style":"brief","depth":"flash"}}` in `reading`. This caps Luna at one web tool call and disables Haiku. It has a separate cache identity. Other depths, explicit source subsets and non-native routes reject this option before reservation. Omitting it preserves the normal search budget.

### Progressive reading

Generate a fresh UUID for each request and send it as the top-level `progress` field. While the POST is pending, the clients poll `/reading-preview/{id}` every 1.5 seconds. The older boolean endpoint `/reading-progress/{id}` remains available. A missing preview is normal. Continue waiting for the original POST and never resubmit on a polling failure.

During a second provider attempt, `retrying` is true. If the first response passed the citation checks but had a single apparent origin, `article` can contain the checked reading with `coverage: "single"`. The server validates the story and timeline again before returning the preview. Keep its references together. Offer a more diverse final article as an explicit update. Only the final response belongs in conversation history or the reader cache. Ignore late replies after navigation, cancellation or completion.

### Preparing a reading

The web client offers the first eligible ranked story in edition tools. Preparation requires an explicit click, two reporting origins, a current edition story and a standard managed web reading with style `news`, depth `short` and no custom options. Use the same localized question label as for a manual reading. Both operations share the same per-reader cache key. Preparation consumes the automatic share of the daily budget and respects installation limits. A cache hit needs no new reservation. Preparation does not change scheduled comparisons.

## Event coverage in the live edition

After applying the reader's source choices, the server can attach an optional
`episode` to an existing report card. Its `key` groups cards within this edition.
Its `step` groups reports of one development. Rank 2 selects the central event,
rank 1 identifies an update and rank 0 keeps additional coverage accessible.
These fields are hints for navigation. Keep the original IDs, versions, attribution,
links, saved items and evidence boundaries. Clients may ignore the fields.

The daily feed groups matching cards after applying topic and source filters.
For repeated accounts of the same central fact on the latest day, a card with
more distinct visible outlets can supply the headline. When several outlets
support each candidate equally, clients prefer the shorter headline. A revision
takes priority.
A separate line can show a development that the reader has not caught up on.
The full list and the individual reports remain accessible from the article.
The event badge compares the first publication of each recognized development
with the reader's activity on the event. Clients order developments by the
earliest visible lead report for each step. Adding a source to that card does
not advance the step. The full archive keeps later reports, including forecasts
and projections superseded by a result. An edited report that has already
been read can surface again. Exact syndicated copies preserve the read cursor
while evidence revisions still invalidate generated comparisons.

Grouping uses a maximum three-calendar-day window and requires corroborating
outlets. It recognizes selected families of incidents, elections, market
transactions, military actions and denied entry. The latter requires two outlets
naming the same person in the same country in reports of a refusal.
The existing semantic and lexical article matcher runs first. When headline vectors are available, the collector can
also suggest groups of single-report cards from different outlets within
12 hours. Every pair must pass checks for shared names, details, timing,
compatible actions and figures, and semantic similarity. The server discards
a suggestion if fewer than two eligible cards remain after source selection
or explicit event grouping. The feed makes no additional AI requests.
Unrecognized or low-confidence stories stay individually
accessible. Event keys can change when coverage ages out. Do not persist them
as permanent story or reader identities.

For grouped articles, the reading endpoint selects up to eight additional
cards from different developments, preferring varied origins. For a group
of repeated accounts it selects one alternate report for verification. Native web
readings use public headline leads for verification. The local evidence path
uses eligible reports with attributable passages. The same selection is checked
again at delivery and contributes to cache identity. Explicit source selections
remain limited to those sources. The comparison endpoint continues to use the
original card's evidence.
