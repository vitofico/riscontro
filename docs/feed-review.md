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
    "approvedForUse": false,
    "reviewedOn": ""
  }
]
```

## Probe and approval

Check the publisher's terms before requesting a feed. The Rust probe is the only networked step in these commands. It uses the collector's public HTTPS restrictions, pinned DNS, no redirects, 10-second timeout, 2.5 MB response cap, four concurrent fetches, headline-only parsing and same-host article links. It does not initialize PostgreSQL, fetch article pages, use AI or write to the active catalogue.

```sh
python3 scripts/review-feeds.py prepare "$work/worksheet.json" > "$work/proposed.json"
cargo run --locked -- feed-review "$work/proposed.json" > "$work/report.json"
```

A failing probe exits nonzero. Read the report by zero-based worksheet index. A usable source has at least one distinct eligible article within the current UTC day and the preceding 14 days. Results include status, count and newest date. A redirect, unsupported format, stale publication or different article host can make a feed ineligible. Remove failed rows and repeat both commands. Do not relax network controls for a particular publication.

Review a sample of linked articles for access without payment, sign-in or circumvention. Confirm language, publication scope, reporting origin and whether headline display, retention, translations and any enabled third-party model processing fit the intended installation. Record a current publisher terms URL in `terms`. Set `freeAccess` and `approvedForUse` to true only after these checks. Record `reviewedOn` as today's UTC date in YYYY-MM-DD format. Leave out uncertain sources.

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
