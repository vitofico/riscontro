# Reviewing additional feeds

The [publisher queue](../scripts/feed-candidates.json) contains 24 research leads. None is enabled by this file. Domains identify potential publishers only. Current ownership, free access, feed availability and permitted use still require review. The [built-in catalogue](../sources.json) remains separate.

| Coverage | Reporting to investigate | Primary records to investigate |
| --- | --- | --- |
| Italy | ANSA, Il Post, Open, Pagella Politica | Camera dei deputati, Senato, ISTAT |
| Spain | RTVE, Público, Newtral, Maldita.es | Congreso, BOE, INE |
| Europe | EUobserver, Euractiv | Parliament, Commission, ECB |
| International | France 24, The Guardian, Al Jazeera | UN, WHO |

Start with one general newsroom and one primary publication per region. Add different reporting origins before adding more versions of the same wire coverage. A primary source can document an announcement or a vote. It cannot independently confirm its own claims. Use `kind: primary` for direct institutional material and `kind: news` for newsroom reporting. Keep translations from one publisher under a shared outlet label. Reserve country hints for dedicated domestic or regional feeds.

## Discovery

Use a private working directory outside the checkout. Save the original HTML of a public publisher page or RSS directory without session cookies or credentials. Set PAGE_URL to the final HTTPS URL of the saved page. Select a publisher ID from the queue. The discovery script reads local HTML and skips destinations outside that publisher's domain.

```sh
work=$(mktemp -d)
python3 scripts/review-feeds.py discover it-istat "$PAGE_URL" "$PAGE_HTML" > "$work/worksheet.json"
```

Check every result against the publisher's own feed directory. Discovery recognizes RSS and Atom alternate links and likely feed anchors. An empty list means no candidates were found on that page. If the publisher explicitly lists a feed elsewhere, add it manually using the same worksheet fields. Combine selected entries into one JSON array of up to 32 rows. Keep only direct public endpoints without tracking or access tokens. This synthetic row illustrates the shape.

```json
[
  {
    "publisher": "test",
    "page": "https://news.example.org/press/",
    "url": "https://news.example.org/press/feed",
    "terms": "",
    "freeAccess": false,
    "uses": {
      "links": false,
      "headlineDisplay": false,
      "retention": false,
      "embedding": false,
      "inference": false,
      "translation": false,
      "offlineExport": false,
      "attribution": false,
      "snippets": false
    },
    "approvedForUse": false,
    "reviewedOn": ""
  }
]
```

## Probe and approval

Check the publisher's terms before requesting a feed. The Rust probe is the only networked step in these commands. It uses the collector's public HTTPS restrictions, pinned DNS, no redirects, 10-second timeout, 2.5 MB response cap, four concurrent fetches, headline-only parsing and same-host article links with the three reviewed [publisher exceptions](sources.md#operational-limits). It does not initialize PostgreSQL, fetch article pages, use AI or write to the active catalogue.

```sh
python3 scripts/review-feeds.py prepare "$work/worksheet.json" > "$work/proposed.json"
cargo run --locked -- feed-review "$work/proposed.json" > "$work/report.json"
```

A failing probe exits nonzero. Read the report by zero-based worksheet index. A usable source has at least one distinct eligible article within the current UTC day and the preceding 14 days. Results include status, count and newest date. A redirect, unsupported format, stale publication or different article host can make a feed ineligible. Remove failed rows and repeat both commands. Do not relax network controls for a particular publication.

Review a sample of linked articles for access without payment, sign-in or circumvention. Confirm language, publication scope, reporting origin and whether headline display, retention, translations and any enabled third-party model processing fit the intended installation. Record a current publisher terms URL in `terms`. Mark each permitted use in the private worksheet. The headline-only exporter requires explicit `true` for links, headline display, retention, embedding, inference, translation, offline export and attribution. Confirm attribution requirements are met in every enabled output before marking that field. Keep `snippets` false. Missing or uncertain permissions block export. Set `freeAccess` and `approvedForUse` to true only after these checks. Record `reviewedOn` as today's UTC date in YYYY-MM-DD format. Leave out uncertain sources.

```sh
python3 scripts/review-feeds.py export "$work/worksheet.json" "$work/report.json" > "$work/approved.json"
```

Export checks the same day's report against the exact proposed list and requires the separate operator attestations. It cannot establish usage rights. Keep the worksheet privately as a review record. After successful export inspect the resulting file, preserve existing operator feeds, and follow [source configuration](sources.md). Recheck the live reader for attribution, language, primary-source labels and independent coverage after refreshing. Withdraw feeds that introduce gating or change terms.

## Offline development checks

```sh
python3 scripts/review-feeds.test.py
cargo test --locked live::review
```

These fixtures exercise discovery, domain restrictions, stale or mismatched proposals, access checks and freshness counting without contacting publishers.

## Measure coverage before activation

For an optional local comparison, prepare a JSON array containing only public non-social source records from a recent edition, one record per source ID. Use a private file with no account, question, credential or profile data. The limit is 1,800 records and 8 MiB. Check that the publisher permits this evaluation before requesting candidate feeds.

```sh
RISCONTRO_SHADOW_SOURCES="$work/public-sources.json" cargo run --locked -- feed-review "$work/proposed.json" > "$work/report.json"
```

The report compares each candidate separately with the same baseline. It counts new cards, cards matching baseline reports, potential second newsroom origins and matches adding primary documents. The normal local matcher runs without embeddings or model requests. No source text appears in the report. Review the matches for agency copies and translations before treating the counts as evidence of independent coverage.

Prefer independent parliamentary reporting from Italy and Spain, Madrid health procurement, Catalan local justice, electoral oversight and EU regulatory desks. For world coverage seek English newsrooms and local reporting from affected countries. Look for actual articles as well as video feeds. Review parliamentary calendars, chamber records, audit reports and weather notices separately as primary publications. Keep holiday samples separate from typical weekdays and compare a full week of coverage before replacing an outlet.

## Inspect the current mix

Prepare a local JSON object containing only `events` from one language edition. Do not combine three translations of the same catalogue. Use the same selection of outlets when comparing days.

```sh
python3 scripts/review-feeds.py coverage "$work/edition.json" --day 2026-12-24
```

The report uses UTC card dates. It includes lead outlet concentration, distinct English origins in the seven days ending on that date, and counts by geography, language and selected policy desks. Subject keywords are an audit aid and can miss synonyms. A desk with zero cards is a prompt to inspect coverage. It does not show that publishers had no news. Country and desk slices overlap. For language slices, origin and primary counts cover the entire card, while excerpts and video count only that language. The 24-hour measure is available only for stories whose reports include publication instants. It measures publication gaps, not discovery latency. Distinct origin strings remain candidates for manual verification.

## Read the collector diagnostics

The live edition returns `usage.feeds` scoped to enabled outlets. A snapshot timestamp advances on source changes or recovery. A quiet publisher can have a successful poll and zero current-day records. During an outage, `lastSuccess` gives the last time the feed returned usable entries, if any. Counts are for the latest poll and use UTC dates. They differ from event counts because the catalogue retains articles and groups related reports.

The operator can inspect `feed_status` in the live schema. Each row identifies an endpoint by a digest. The row contains poll time, previous successful poll time, current source IDs, per-poll counters and overlap with the preceding usable response. HTTP 304 revalidations count only the retained representation. A capped feed with low overlap deserves a frequency review. The public response omits internal identifiers for individual articles and excludes volatile diagnostic counters so repeated unchanged polls preserve the edition ETag.

Raw publication and edit instants are normalized to UTC. The article table separately tracks first observation after upgrade, last sighting and substantive headline or excerpt changes. Previous headlines expire after seven days or when their article is removed. Only approved excerpt feeds retain a supplied author name, excluding email-like strings. Public social cards are deduplicated against this poll's news by direct publisher link without following redirects.

## Evaluate changes offline

Run coverage twice on the same inventory in server order and in client order to compare first-ten exposure. The optional `--labels desks.json` argument accepts a map from source ID to IT, ES, EU, WORLD or unresolved and reports precision, recall and denominators by language. Comparison claims count structurally supported agreement and dispute citations. They do not measure factual accuracy. Divide by the matching period’s actual generation attempts only when evaluating a controlled run with a known cache state.

Replay private or synthetic inputs outside the checkout. The sources file is an array of public Source objects. Optional vector input maps source IDs to normalized float arrays. Optional review labels are an array of objects with left and right source IDs and an expected relation of same-origin, distinct-origins, translation, thread or none. Use a new output path.

```sh
RISCONTRO_REPLAY_SOURCES="$work/sources.json" \
RISCONTRO_REPLAY_VECTORS="$work/vectors.json" \
RISCONTRO_REPLAY_LABELS="$work/labels.json" \
RISCONTRO_REPLAY_OUTPUT="$work/result.json" \
cargo test --locked live::pairing::tests::replay_catalogue -- --ignored --exact
```

The test emits cards, sample pairs, stage decisions and a confusion matrix. Keep the output private. Review rejected candidates as well as accepted joins and use held-out dates to estimate generalization. Passing hand-selected examples demonstrates regression coverage only.

For a private replay, run the ignored `live_probe` with `RISCONTRO_PROBE_OUTPUT` set to a new file outside the repository. This saves the non-social reports only. Run the same collection through both builds with `RISCONTRO_REPLAY_SOURCES`. The updated matcher also accepts `RISCONTRO_REPLAY_PIVOT`, a JSON object mapping eligible source IDs to English translations of their matching headline revision. Keep snapshots private and inspect the new cross-publisher pairs before interpreting count changes.

## Active channels and usage decisions

[The built-in inventory](feed-usage.csv) lists every current endpoint. Candidate IDs
match the domain, language and kind of a channel. Keep other channels open for
separate review. Run the following after changing the catalogue.

    python3 -B scripts/catalogue_review.py > docs/feed-usage.csv

The collection column describes software behavior. The review columns describe
documented decisions only. Unknown uses remain pending. The inventory does
not grant rights or change runtime behavior.

Keep a private JSON object keyed by exact feed URL. Each entry supplies the
outlet, collection, mode (private or hosted), date (YYYY-MM-DD), evidence
(reference to the dated review) and an allow or deny value for each use in the
CSV. A different scope or collection policy reopens review. Check the full
report for denied uses before enabling processing. Before a hosting change run

    python3 -B scripts/catalogue_review.py --mode hosted --decisions decisions.json --pending

For a reservation sensitivity check, replay the identical private input and vectors with RISCONTRO_REPLAY_RESERVATION set to 125, 130 and 135. Compare selected edges and the number of cards retaining timeline context. Only the test target accepts the override. For regrouping studies set RISCONTRO_REPLAY_MODEL to the vector revision per run. Use python3 scripts/compare_replays.py --membership before.json after.json to compare source memberships without exporting headline text. The comparison rejects changed inputs and does not infer a cause from membership changes alone.

## Transformation reviews

Key each record by exact feed URL. Include outlet, language, collection and mode from the generated worksheet. In its reviews object, key each decision by summary, translation, inference, embedding or offlineExport. Each entry needs decision (allow or deny), reviewer, evidence and an ISO calendar date. A common date and evidence may also be supplied with the reviewer and decisions at record level when all uses were reviewed together. Changing scope or omitting evidence leaves a review pending. Run with --require-reviewed to fail on any pending use. This worksheet records editorial decisions and does not change runtime permissions.

See [release experiments](release-experiments.md) for private observation and evaluation formats.
