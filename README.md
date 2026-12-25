<p align="center"><img src="web/public/mark.svg" width="56" alt=""></p>
<h1 align="center">Riscontro</h1>
<p align="center">
  <strong>Follow a story across newspapers, languages and time.</strong><br>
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

## One story, several perspectives

Open a story to see which reports agree, where coverage differs and what is still uncertain. Select a numbered reference to check the original headline or passage. Follow the timeline to earlier reporting or ask a question in your reading language.

- **Two places can feel like home.** Pin countries independently of language. Keep Italy and Spain in the same edition alongside world news and discoveries.
- **Learn by reading.** Opens, active reading time and visible cards passed over influence local recommendations. Inspect a recommendation, pause learning, reset it or read chronologically.
- **Ask across stories.** Try “What changed on rent in Spain and Italy?” Check which articles were matched and open the citations. Searches stay within your enabled coverage.
- **Follow a person or topic.** Add a name or phrase in each language you read. Your briefing gives matches priority while keeping room for discovery.
- **Listen to a briefing.** Use an installed local voice. On Android, opt in to grouped updates with quiet hours.
- **Pick up a thread.** Save a story, follow related events and see changes since you last read. Shared links open the event on the same installation.
- **Keep the evidence close.** Syndicated copies and translations can share a reporting origin. Bluesky leads stay separate. Free public feeds supply links, headlines and, for selected feeds, short excerpts.
- **Choose when to use AI.** Use a scoped router token in the current tab or configure a private server credential for scheduled preparation. Set a daily request allowance. Reading original sources, matching and following work without chat inference.

## Android

[Add Riscontro to Obtainium](https://apps.obtainium.imranr.dev/redirect?r=obtainium://add/https://github.com/vitofico/riscontro) or [download the signed APK](https://github.com/vitofico/riscontro/releases/latest/download/app-release.apk). For manual setup in Obtainium, add `https://github.com/vitofico/riscontro` as a GitHub source. The universal APK supports Android 8 and later.

Open Riscontro and enter the HTTPS address of your server. See the [Android guide](android/README.md) for sign-in, offline reading and signature verification.

## Get started

Use a current Docker Compose with support for `!reset` and OpenSSL. For a fresh installation, generate two different passwords and save both in a password manager before leaving this shell. For an existing volume, [rotate the database password first](docs/operations.md#existing-compose-volumes).

```sh
git clone https://github.com/vitofico/riscontro.git
cd riscontro
export RISCONTRO_DB_PASSWORD="$(openssl rand -hex 32)"
export OWNER_PASSWORD="$(openssl rand -hex 24)"
docker compose -f compose.yaml -f compose.live.yaml up -d --build
```

Open [the reader](http://127.0.0.1:3917) and sign in as **owner** with the value of OWNER_PASSWORD. Allow the first feed refresh to finish. The default Compose ports bind to loopback. After sign-in, run `unset OWNER_PASSWORD` and repeat the Compose command to remove the bootstrap secret from the app container. Keep RISCONTRO_DB_PASSWORD available for subsequent Compose commands. The database is reachable only inside the live Compose network. For remote access set PUBLIC_ORIGIN to your external HTTPS origin and use a TLS reverse proxy.

For a reproducible offline tour, set RISCONTRO_MODE=demo before starting the stack. The built-in edition has 22 reports and seven events. Try the housing vote, check the corrected tally, switch languages and open its timeline. The demo simulates usage and needs no model.

## Reading across borders

Pin Italy and Spain to keep both in your briefing alongside international coverage. Open a story to compare reports and follow the thread to receive updates. The web reader can export available saved stories and their evidence as a standalone HTML file. Check the usage panel for remaining AI requests. [Choose publications](docs/sources.md) independently of the language you read in.

### Search the web edition

Search for `affitti Roma` in either order. Use straight or curly double quotes for a phrase within one field, such as `"Banco de España"`. Combine alternatives with uppercase `OR` or `O`. Try `Roma -calcio OR Milano -calcio` to exclude football from both groups. Use `origin:ANSA` for a reporting origin and `host:example.org` for a publisher domain and its subdomains. Country names work in all five interface languages. Social posts are excluded.

The browser stores public interface files for reconnecting. Opening a story without a network connection shows a retry link that keeps your address. Export your saved stories before disconnecting to read them offline. Anyone with the exported file can read it.

## Web reader tools

- **On a phone**, use the collection menu above search to switch between top stories, saves, the briefing and other collections. On a keyboard, press **Alt + /** outside a text field to focus search, **Enter** to move to the first match and **Escape** to clear the query. The question mark shows examples you can insert.
- **Refine edition** brings together topic, language, reading state, corrections, short reads, reporting origins and feed health. Remove one active filter at a time or reset them together. Long lists show 40 stories initially. Search still covers all matching stories.
- **Inside a story**, use the footer to move within your current results. Follow timeline links for related reporting instead.

- **Saved** opens with every visible story selected for download. Expand **Choose stories** to search titles and publications, then include or exclude the matches. **Only new or updated stories** replaces the selection across the full list using export history on this device. The browser records versions when a download starts. Check the selection again after changing the edition or filters.
- **Offline editions** group stories by date and reports by publication and language. Follow the links under **Corrections and open issues** to jump to cited passages. The preview counts distinct current reports. The downloaded edition also counts any earlier reports needed for citations unless you exclude history.
- **Briefing** lets you choose between installed local voices for each language in the transcript. Select a passage to start there, or use the arrows to move one passage at a time. Estimated time remaining updates at passage boundaries. Voice choices last until you leave the briefing.
- **Bluesky leads** can be filtered by account, feed language and links to available stories. Sort by date or reset to the original order. Feed language can differ from the language of an individual post.

## Reading preferences

Open **Settings** to search for reading, privacy, source and budget controls. Reading choices take effect immediately. Review and save your budget and schedule together. On Android, a new reader follows the system language until a language is selected.

Open **Appearance** on the sign-in screen or in the reader to choose day and night colors independently. Edicola and Riviera are daytime options. Vespro and Fondale are designed for night reading. **Aegean** pairs blue with terracotta across both modes. Choose it for day and night in one step, or mix it with another palette. Adjust text size, column width and list density on each device.

Use the briefing for a 5, 10 or 20-minute selection. Web readers can also review the past week and see coverage outside frequently encountered outlets. The latter requires three opened stories involving an outlet and at least two reporting origins on a suggested story. It describes the reports collected here. Publication choices outside this catalogue are unknown.

## What to expect

Install the web reader from a supporting browser. [Local accounts and Authentik](docs/authentication.md) support synced saves, follows, reading progress and preferences. Interest learning stays on each device. If upgrading, sign in as **owner** first and choose **Account → Link Authentik** to keep your existing reader. The server retains a rolling catalogue, so a saved link can expire. The [native Android client](android/README.md) requires an HTTPS server with mobile sign-in support.

When [local translation](docs/operations.md#local-translation) is enabled, headlines and available context appear in your reading language. Evidence retains the original wording. If translation is unavailable or changes a number, the original stays visible. AI comparisons and answers use your selected language. Some feeds supply only a title. Use the two-source filter to see stories with at least two reporting origins. Wire copies, translations from the same outlet, social posts and institutional statements do not add independent reporting. Private installations can enable [12 newspaper publishers](docs/sources.md#personal-newspaper-feeds) as RSS sources. Some headlines remain in their original language and personal feeds stay out of hosted AI requests. The Sources view also links to newspapers for manual searches. Opening these links does not send the headline or add to the source count. Single-source reports remain common. Matching, provenance and translations can be wrong. Check the original reporting before relying on a claim. Citation validation checks references and evidence anchors, and cannot determine whether a conclusion is true.

## Project

[Operations and development](docs/operations.md) · [API](docs/api.md) · [Source policy](docs/sources.md) · [Product direction](docs/product.md) · [Architecture proposal](docs/architecture.md)

Read [Contributing](CONTRIBUTING.md) and the [CLA](CLA.md) before submitting a patch. Report vulnerabilities [privately](SECURITY.md). See [NOTICE](NOTICE) for third-party credits.
