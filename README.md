<p align="center"><img src="web/public/mark.svg" width="56" alt=""></p>
<h1 align="center">Riscontro</h1>
<p align="center">
  <strong>Follow events across newspapers, languages and time.</strong><br>
  A self-hosted reader in Italiano, Español, English, Français and Deutsch. Optional AI through Svincolo.
</p>
<p align="center">
  <a href="#get-started">Get started</a> ·
  <a href="docs/sources.md">Sources</a> ·
  <a href="docs/operations.md">Self-hosting</a> ·
  <a href="PRIVACY.md">Privacy</a> ·
  <a href="LICENSE">AGPL-3.0-only</a>
</p>

![Italian reader showing a fictional Spanish housing vote, the original languages and a cited comparison](docs/assets/reader.png)

*The sample edition uses fictional reporting.* [See the mobile reader](docs/assets/mobile.png)

## Follow the event

Riscontro organizes the edition around events. Each event has a timeline of developments. Reports from individual publications supply evidence for those developments. A new copy of a report should add a link without creating another event.

**Today** opens a short live edition with up to five events. With reading history on, the masthead tracks your progress. After the last story, **You’re caught up** appears automatically when you return to Today. You can revisit the selection or open **All stories** without marking any other stories as read. Tap an orange line between stories to compare the reporting on their shared topic. **All stories** keeps the same layout as you scroll into earlier days. The date stays at the top until you scroll into another day. Switch back to **Today** to resume scrolling or tap **Today** again to return to the short edition. **Event connections** shows which reports cover each step. Tap **Reliability** for the evidence behind the central claim. A number out of five describes the supporting evidence. Thin, disputed or ambiguous evidence can leave a claim **Unrated**. The public impact label and your personal reason for following an event are separate.

**Explore** opens the **Event map**. Select a label on a solid line to compare the two reports behind that link. Select a neighbouring event to centre the map on it, or use **Back to** to retrace your path. Dashed lines lead to the selected event’s articles. Choose one to see its headline, date, reporting origin and original link when available. **All coverage** groups the reports by development. **Browse by topic** groups stories by day. **Connections** opens the event map for pairs with supporting reports.

See [how the event feed works](docs/event-feed.md) for a diagram, the evidence scale, and optional shared AI summaries.

## One story, several perspectives

Pin Italy and Spain, read in English and follow a housing bill from the first proposal to the corrected vote count. Riscontro groups related reports into stories. Open a numbered reference to check the original wording, or follow the timeline to see what changed.

- **Build your edition.** Choose [publications](docs/sources.md) independently of your reading language. Add watch phrases in the languages your sources use.
- **Compare reporting.** Use the two-source filter to find stories with at least two reporting origins. Several newspapers can carry the same wire report. It counts once. Institutional statements and Bluesky posts stay separate.
- **Catch up.** Open **More** on Today and choose **Since you last read** for changed developments in events you’ve already read. With no changes, **Quiet reading** offers up to five unread events. Open it inside a sheet to revisit that event at your own pace.
- **Follow a question.** Open **Read further** in a story and choose cost, start date, coverage or outcome inside a sheet. **My questions** on Today shows any matching source quote. Selections stay on this device. Both features work without AI.
- **Listen.** Follow a thread for updates or listen to a 5, 10 or 20-minute briefing with an installed voice. Android can group notifications and respect quiet hours.
- **Read offline.** Export saved stories and their evidence as a standalone HTML file on the web or Android. Anyone with the file can read it.

You can read, search and follow stories without AI. [Explore further](#explore-further) adds optional readings and cited answers through Svincolo.

## Android

[Add Riscontro to Obtainium](https://apps.obtainium.imranr.dev/redirect?r=obtainium://add/https://github.com/vitofico/riscontro) or [download the signed APK](https://github.com/vitofico/riscontro/releases/latest/download/app-release.apk). For manual setup in Obtainium, add `https://github.com/vitofico/riscontro` as a GitHub source. The universal APK supports Android 8 and later.

Open Riscontro and enter the HTTPS address of your server. See the [Android guide](android/README.md) for sign-in, offline reading and signature verification.

## Get started

For a fresh installation, use OpenSSL and a Docker Compose version that supports `!reset`. Save both generated passwords in a password manager before closing the shell. If you already have a database volume, follow the [upgrade instructions](docs/operations.md#existing-compose-volumes) first.

For a **demo**, run `export RISCONTRO_MODE=demo` before starting Compose. Otherwise the server fetches live feeds.

```sh
git clone https://github.com/vitofico/riscontro.git
cd riscontro
export RISCONTRO_DB_PASSWORD="$(openssl rand -hex 32)"
export OWNER_PASSWORD="$(openssl rand -hex 24)"
docker compose -f compose.yaml -f compose.live.yaml up -d --build
```

Open [the reader](http://127.0.0.1:3917) and sign in as **owner** using `OWNER_PASSWORD`. In live mode, allow time for the first feed refresh. In the demo, open the fictional housing vote and compare the corrected tally across languages. The [sample edition](fixtures/README.md) contains 22 reports across seven events and needs no model.

After your first successful sign-in, remove the bootstrap password from the app container by running these commands in the same shell.

```sh
unset OWNER_PASSWORD
docker compose -f compose.yaml -f compose.live.yaml up -d
```

Keep `RISCONTRO_DB_PASSWORD` available for subsequent Compose commands. Use both files together to keep PostgreSQL inside the Compose network. The reader listens on loopback. For [remote access](docs/authentication.md), set `PUBLIC_ORIGIN` to your external HTTPS origin and use a TLS reverse proxy.

## Explore further

Open a story and choose **Length and sources** to set the reading time and choose which reports to include. **Explore further** requests a reading in your language. **Ask a question** uses all eligible reports for that story, even if you narrowed the selection for the reading.

For a story with only public reports, select a passage to **Explain** it or **Ask** a question. You can also **Translate** original text. Review the draft before sending. Selecting text alone sends nothing.

**Search the web** starts enabled for interactive readings and story questions. Switch it off before sending to use only the available reporting. When enabled, Riscontro sends keywords from a public headline to search providers. Your question goes to the configured AI service and stays out of the search query. See [how search and follow-ups work](docs/api.md#reading-and-follow-up-questions).

You can also [look for public coverage](docs/api.md#exploring-a-topic-outside-the-edition) without spending an AI request. Check the matches alongside the story. They leave the edition’s source count unchanged. If you enter search terms manually, Google News and Wikipedia receive those words.

## Reading across borders

With [local translation](docs/operations.md#local-translation), you can read headlines and available context in your language while checking the original wording in the evidence. If translation fails or changes a number, the original stays visible.

[Newspapers](docs/sources.md#newspaper-feeds) use the standard catalogue. The collector reads RSS metadata and leaves the full article on the publisher’s site.

### Markets and finance

On Android or the web, open **Today → Refine edition → Topic → Markets**. In Italian, choose **Oggi → Affina edizione → Argomento → Mercati**. A second selector appears for stocks and bonds, companies, macroeconomics, commodities, currencies and crypto, or personal finance. Available choices reflect the current edition. Select **All** in the second selector to return to the whole market desk. **Economy** includes these stories too.

The reader shows dated reporting. Prices mentioned in an article belong to that report. A reading can explain the comparison period, a documented cause or who is affected when the sources support it. If the evidence is too thin for an article, the free preview remains available.

### Search the web edition

Search for `affitti Roma` in either order. Use straight or curly double quotes for a phrase within one field, such as `"Banco de España"`. Combine alternatives with uppercase `OR` or `O`. Try `Roma -calcio OR Milano -calcio` to exclude football from both groups. Use `origin:ANSA` for a reporting origin and `host:example.org` for a publisher domain and its subdomains. Country names work in all five interface languages. Social posts are excluded.

The browser stores public interface files for reconnecting. Opening a story without a network connection shows a retry link that keeps your address. Export your saved stories before disconnecting to read them offline.

## Web reader tools

- **On a phone**, use the collection menu above search to switch between top stories, saves, the briefing and other collections. On a keyboard, press **/** outside a text field to focus search, **Enter** to move to the first match and **Escape** to clear the query or close the open panel. The question mark shows examples you can insert.
- **Refine edition** brings together topic, language, reading state, corrections, short reads, reporting origins and feed health. Remove one active filter at a time or reset them together. Long lists show 40 stories initially. Search still covers all matching stories.
- **Inside a story**, use the footer to move within your current results. Follow timeline links for related reporting instead.
- **Saved** opens with every visible story selected for download. Expand **Choose stories** to search titles and publications, then include or exclude the matches. **Only new or updated stories** replaces the selection across the full list using export history on this device. The browser records versions when a download starts. Check the selection again after changing the edition or filters.
- **Offline editions** group stories by date and reports by publication and language. Follow the links under **Corrections and open issues** to jump to cited passages. The preview counts distinct current reports. The downloaded edition also counts any earlier reports needed for citations unless you exclude history.
- **Briefing** lets you choose between installed local voices for each language in the transcript. Select a passage to start there, or use the arrows to move one passage at a time. Estimated time remaining updates at passage boundaries. Voice choices last until you leave the briefing.
- **Bluesky leads** can be filtered by account, feed language and links to available stories. Sort by date or reset to the original order. Feed language can differ from the language of an individual post.

## Picking up a story

When the end of the current text is visible, the event is read through the developments available when you opened it. A short sheet that fits the screen can finish immediately. A partial reading can still be resumed. **Mark unread** reverses completion. A correction or a new step can return to Unread even if its publication time predates your visit.

When a story changes, **Since you last read** links to newly available reporting or a sourced correction. A new report may repeat facts you know. The full **Approfondisci** reading, its citations and follow-up questions work as before. Progress never starts a generation.

A check beside **Read** marks a completed version. The personalized feed gives priority to corrections, updates and interrupted articles. Chronological order remains available. Catch-up includes unread stories from today, later reporting and unfinished readings. **Only what changed** is a separate, optional AI request when both sets of reports can be compared.

For signed-in readers, Riscontro saves article positions, eligible generated articles and excerpts of read sources for seven days by default. Change the period to one or 30 days, or turn it off in Settings. The separate completion history continues to sync. Pause history to suspend tracking or clear it to remove stored readings. An exact article can reopen without a new AI request. If the language, version or evidence changes, you can start again from the preview.

In the edition question panel, choose **My reading history** to search recent readings. Only selected public reporting and your question go to the configured AI provider. Check the original dates and citations. See the [reading plan](docs/reader-continuity.md).

## Reading preferences

Open **Settings** to search for reading, privacy, source and budget controls. Reading choices take effect immediately. Review and save your budget and schedule together. On Android, a new reader follows the system language until a language is selected.

Open **Appearance** on the sign-in screen or in the reader to choose day and night colors independently. Edicola and Riviera are daytime options. Vespro and Fondale are designed for night reading. **Aegean** pairs blue with terracotta across both modes. Choose it for day and night in one step, or mix it with another palette. Adjust text size, column width and list density on each device.

Your device learns from stories you open, time spent reading and cards you scroll past. Inspect a recommendation, pause learning, reset it or switch to chronological order. On the web, review the past week and discover reporting from outlets you rarely read.

## What to expect

- **Account sync.** [Local accounts and Authentik](docs/authentication.md) sync saves, follows, progress and reading preferences. If upgrading, sign in as **owner** first and choose **Account → Link Authentik** to keep your existing reader.
- **Retention.** The server keeps a rolling catalogue. Export stories you want to keep before their links expire.
- **AI usage.** Use a scoped router token in the current tab or configure a server credential for scheduled preparation. Set a daily request allowance and check the usage panel for remaining requests. Review [costs and availability](docs/operations.md#costs-and-availability).
- **Evidence limits.** Some feeds supply only a headline. Matching, attribution and translation can be wrong. A valid citation points to a passage but cannot establish that a conclusion is true. Check the original report.

## Project

[Operations and development](docs/operations.md) · [API](docs/api.md) · [Source policy](docs/sources.md) · [Product direction](docs/product.md) · [Architecture proposal](docs/architecture.md)

Read [Contributing](CONTRIBUTING.md) and the [CLA](CLA.md) before submitting a patch. Report vulnerabilities [privately](SECURITY.md). See [NOTICE](NOTICE) for third-party credits.

### Ledger maintenance

Use psql with ON_ERROR_STOP and set search_path to riscontro_live or riscontro_demo.
Run scripts/ledger-audit.sql first. Pending rows older than an hour need operator
review against job completion logs. Age alone cannot establish abandonment.
Preserve debits, including failed attempts. After resolving inconsistent rows
and taking a backup, run scripts/ledger-validate.sql as schema owner and repeat
the audit to confirm validation and counts. CI rehearses concurrent migrations,
validation and a dump and restore against a disposable database.

### Comparing headline routes

Use the offline replay command in src/live/replay.rs twice with the same
source snapshot and labels. Change the vector file and output path for the
candidate. Run python3 scripts/compare_replays.py baseline.json candidate.json.
A positive delta means more mistakes. Keep both inputs private. The report
prints aggregate counts and rejects mismatched label sets. Check actual
source and vector revisions separately before adopting a route.

### Checking image compatibility

On a host supporting the published amd64 image, run
bash .github/ci/image.sh IMAGE REVISION PREVIOUS_IMAGE_AT_DIGEST.
The optional third argument must include the digest of the last verified
release. This creates a disposable demo database, checks packaged revisions,
restarts PostgreSQL, runs the previous release against the resulting schema
and verifies the saved reference and debit count. It never uses DATABASE_URL
from the host.

Run riscontro preview-defaults with DEFAULT_COUNTRIES set to inspect the two
effective country pins before starting the server. Codes are case insensitive.
Coverage version 2 keeps the original byDate counter order. Read details using
additionalFields. The largest-origin count counts a story once per known
non-primary origin. Stories may contribute to several origins.

### Local installation checks

Run **bash scripts/installation.sh** with the same Compose environment as the
live stack. It checks PostgreSQL, the age of the latest verified publication
and application readiness, and the translation worker when it is enabled. The
app, database and translation worker each keep three 10 MB log files. The public /version endpoint reports the compiled catalogue digest
even when an operator supplies a separate feed list.

Build the **server** Docker target to omit the translation packages on hosts
without a local worker. The default **runtime** target supports both roles.
Review weekly Docker dependency updates. For each PostgreSQL refresh resolve
the manifest digest with **docker buildx imagetools inspect postgres:17-alpine**
and update the matching references in compose.yaml and both CI shell scripts
in the same review. Require the restore rehearsal and image smoke before merging.

Use **SVINCOLO_EMBEDDINGS_MAX_TITLES** to cap the number of uncached distinct
headlines sent per refresh. Zero or malformed values disable new requests.
The default has no title quota. The 90 second deadline remains in effect.
Deferred titles use lexical matching until a later refresh. Inspect vector
refresh and cache logs for counts, rejected rows and elapsed request times.

The live feed status retains 35 UTC days of aggregate poll, usable response
and accepted item counts per active endpoint. Run **scripts/feed-health.sql**
with the live schema in the search path for a seven-day comparison and up to
four previous matching weekdays. Feed country describes the outlet scope.
