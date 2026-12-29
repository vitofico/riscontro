# Live catalogue

The default [feed list](../sources.json) is built into the server. Operators can add reviewed feeds at startup. No publisher account, paid API, crawling of linked pages, paywall workaround, third-party proxy or reader credentials are involved. A feed's availability cannot guarantee access to every linked page. Remove any feed that begins gating content.

## Review and usage

The original endpoints were tested on 22 December 2026 for personal, non-commercial RSS reading. This review covers public reachability and data minimisation. It does not grant republication, commercial distribution, translation or hosted AI processing rights. Review each publisher's current terms and any third-party credits before enabling those uses. A private endpoint is recommended. When AI is configured, headlines and available snippets may leave the device.

- Headline, publication date, outlet and destination only for [RaiNews](https://www.rainews.it/rss), [DIRE](https://www.dire.it/category/politica/feed/), [Eunews](https://www.eunews.it/feed/), [elDiario.es](https://www.eldiario.es/rss/), [La Marea](https://www.lamarea.com/feed/) and [Common Dreams](https://www.commondreams.org/feeds/feed.rss). The presence of an outlet in the reader is not an endorsement.
- Automatic web research can check the [NASA station blog feed](https://www.nasa.gov/blogs/spacestation/feed/) for specific station operations. It checks the incident and date, uses only feed material and never follows article links. A longer excerpt is limited to half the feed body and 960 characters. Two updates can document different phases of the same operation. Both are primary material from a single origin.
- For [Global Voices](https://globalvoices.org/) and [Pressenza](https://www.pressenza.com/about-us/), summaries and excerpts from permitted in-feed content are stripped of markup. Story previews stay at 240 characters. When a longer body is present, the evidence can include up to 960 characters, capped at half of the longer body for this extension. The personal-feed rules below are unchanged. Global Voices identifies [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/) as its default licence and Pressenza describes Creative Commons licensing for its own work. The original source link provides context, credits and exceptions. No pictures or full articles are retained.
- [Bluesky public author feed](https://docs.bsky.app/docs/api/app-bsky-feed-get-author-feed) covers twenty editorial, scientific and institutional accounts in the bundled catalogue. Match both the handle and pinned DID. Exclude replies, reposts and labelled posts. Keep at most five previews per account. Search runs locally on these previews. Related story links use shared headline terms in the visible edition and indicate candidate matches only. These leads stay outside article matching and corroboration. A failed social endpoint must never block the newspaper edition. The Italian edition shows Italian posts and locally translated previews, keeping the original post link. The server samples up to 60 posts in rounds across accounts.

## Coverage additions reviewed on 24 December 2026

The collector accepted recent same-host articles from all seven endpoints below. The counts reflect one probe of each feed before cross-feed deduplication. Recheck availability periodically.

| Coverage | Public feed | Recent items | Use |
| --- | --- | ---: | --- |
| Spain and international | [El Salto](https://www.elsaltodiario.com/general/feed) | 28 | Headlines only. See [text licence and author credit](https://www.elsaltodiario.com/comunidad/licencia). |
| Germany and European digital policy | [netzpolitik.org](https://netzpolitik.org/feed/) | 25 | Headlines only. See [editorial and noncommercial reuse terms](https://netzpolitik.org/redaktionsprinzipien/). |
| Italy and international | [RaiNews latest](https://www.rainews.it/rss/tutti) | 28 | Headlines only. Shares the RaiNews identity with the politics and foreign desks. |
| International | [elDiario.es international](https://www.eldiario.es/rss/internacional/) | 25 | Headlines only. Shares the elDiario.es identity with the main feed. |
| French | [Global Voices](https://fr.globalvoices.org/feed/) | 4 | Same excerpt rules and origin as other Global Voices editions. |
| French and German | [Pressenza FR](https://www.pressenza.com/fr/feed/) and [Pressenza DE](https://www.pressenza.com/de/feed/) | 20 each | Same excerpt rules and origin as other Pressenza editions. |

Keep attribution, original links and applicable licence notices with shared material. Adding a regional desk or a translated edition of an existing publication expands discovery without increasing its independent origin count. The German Global Voices endpoint had no recent entries and was omitted.

## Newspaper feeds

The [catalogue](../sources.json) includes the following newspapers. Check publisher terms for your intended use. The collector reads feed metadata only. Some links lead to subscriber articles.

| Edition | Newspaper sources |
| --- | --- |
| Italian | [Il Fatto Quotidiano](https://www.ilfattoquotidiano.it/termini-e-condizioni-dutilizzo-generali/), [Open](https://www.open.online/feed/) |
| Spanish | [EL PAÍS](https://elpais.com/info/rss/), [El Mundo](https://e00-elmundo.uecdn.es/elmundo/rss/portada.xml) |
| English | [The Indian Express](https://indianexpress.com/rss/), [The Straits Times](https://www.straitstimes.com/RSS-Feeds), [Le Monde](https://www.lemonde.fr/en/international/rss_full.xml) |
| French | [Le Monde](https://www.lemonde.fr/le-monde-et-vous/article/2025/07/14/les-flux-rss-du-monde-fr_5498778_3237.html) |
| German | [Der Spiegel](https://gruppe.spiegel.de/syndication/haeufige-fragen), [Die Welt](https://www.welt.de/services/rss/), [Süddeutsche Zeitung](https://www.sueddeutsche.de/service/updates-mit-rss-uebersicht-aller-rss-feeds-fuer-sz-de-sz-magazin-und-jetzt-de-1.393950), [Der Standard](https://about.derstandard.at/services/rss-feeds/), [taz](https://blogs.taz.de/rss_feed/) |

The summary flag enables up to 240 characters of RSS description or Atom summary, excluding full-content fields. Headlines and excerpts use the same translation, matching, research, export and inference rules as other public articles.

Legacy entries matching the reviewed outlet, language and article domain lose their old private preview before reuse. A fresh feed poll supplies public metadata. Unrelated local-only records stay protected.

## Operational limits

Four concurrent requests, ten seconds per endpoint, 2.5 MB per response, no redirects and only HTTPS. Pin DNS to filtered addresses. Article links must match the feed host except for three explicit RSS-to-publisher host pairs for EL PAÍS, El Mundo and Süddeutsche Zeitung. These exceptions never authorize a network fetch. Keep up to 28 recent entries per feed. Each successful fetch requires at least one usable non-social article. Partial failure is possible. After a 429, or a 503 with Retry-After, every feed on that host waits for the requested time, at most a day. A 429 without a time means 15 minutes. Check service logs for feeds returning no usable entries.

Matching uses normalized terms, multilingual aliases, a same-day gate, optional normalized vectors, and separate procedural stages. A second pass compares named events and rare phrases within the same day or across midnight when both timestamps fall within ten hours. It can use locally translated English headlines alongside the original evidence. Every report in a proposed group must pass the pair checks. A rolling inverted index bounds candidate comparisons. Related events are suggestions based on shared terms, never assertions of cause. Outlet family, explicit wire names and copied wording provide approximate provenance. Different outlets can still draw on the same underlying evidence. A translated edition is not independent confirmation. Country hints come from dedicated domestic feeds or URL sections. Other country and topic labels are heuristic.

An event ID follows its first member in date and source-ID order. Changes to cluster membership can change that anchor. A content digest versions the evidence. Keep the fixture suite for deterministic regressions and use `cargo test live::tests::live_probe -- --ignored --nocapture` for an explicit network check.

## Adding a publication

Operators can mount a read-only JSON file and set RISCONTRO_FEEDS_FILE to its path. Restart the server after changing it. If the file is invalid, the server stops and names the entry and the rule it breaks. The file adds up to 32 reviewed public feeds, with a combined file limit of 64 KiB. For example, replace the placeholder URL and label in this entry with a verified free feed.

```json
[{"outlet":"Example News","lang":"es","country":"ES","url":"https://news.example.org/rss"}]
```

Use a distinct outlet label, a direct public HTTPS URL and one of it, es, en, fr or de. The country hint is optional and accepts IT, ES, EU or WORLD. Additional feeds use headlines only. No credentials, paid content, redirectors or private network destinations. Distribution rights and ongoing review remain the operator's responsibility.

A reader can mute a publication across its languages. The shared collector and headline matching still process that outlet for other readers. Muting removes its evidence from future editions and model requests for this account. Previously exported copies remain unchanged.

## Institutional publications

Follow the [feed review procedure](feed-review.md) to evaluate candidates before adding them to a catalogue. Mark direct institutional releases with `"kind": "primary"`. Newsroom feeds default to `"kind": "news"`. Use an institution's release to document what it announced. Seek independent reporting to assess its claims. Social leads stay outside the passages supplied to the model.

## Markets and finance

The 26 December 2026 review checked 15 additional feeds through the normal importer. The live catalogue in [sources.json](../sources.json) contains the exact endpoints. This is coverage of reported events. The reader does not poll exchanges for live quotes.

| Source | Feeds | Handling |
| --- | ---: | --- |
| [Investing.com Italia](https://it.investing.com/webmaster-tools/rss) | 7 | Equities, foreign exchange, commodities, indicators, crypto, companies and earnings. One reporting origin across sections. Omit InvestingPro promotions. Offset-free timestamps supply the calendar date only. |
| [FinanzaOnline](https://www.finanzaonline.com/feed) | 1 | Italian and international markets, bonds and company news. |
| [PMI.it](https://www.pmi.it/feed) | 1 | Household finance, business and taxation. |
| [elDiario.es](https://www.eldiario.es/rss/economia/) | 1 | Spanish economy desk under the existing publisher. |
| [ECB](https://www.ecb.europa.eu/home/html/rss.it.html) | 2 | Primary press and statistical releases. |
| [Federal Reserve](https://www.federalreserve.gov/feeds/feeds.htm) | 1 | Primary Board announcements, including policy decisions. |
| [Istat](https://www.istat.it/altri-servizi/feed-rss/) | 2 | Primary releases and prices. Keep release links from the prices feed and deduplicate overlapping articles. Bounded in-feed excerpts use the same length limits as other excerpt-enabled publishers. See [Istat open data](https://www.istat.it/dati/open-data/). |

The other new feeds supply headline metadata only. Official releases do not add independent reporting origins. The public search checks the asset and publication window for fast-moving financial stories. It can match a named Istat statistic to a formal series and reporting month. A background explanation alone cannot qualify a headline for a paid article.

## Topic variety

The ranked web and Android editions make room in the first ten cards for fresh technology, environment and science reporting. One of the existing discovery positions can surface a fresh Markets story when the topic has not yet appeared. Culture, health, education and cybersecurity can fill openings too. Each pick looks for a subject missing from the preceding cards. If no eligible article is available, normal ordering continues. This works without reading history or a setup questionnaire. Chronological order bypasses the mix.

On 24 December 2026 the collector accepted the following sections under existing outlet identities. Counts cover up to 15 UTC dates before deduplication. These additions use headlines and links only, including the two Global Voices sections.

| Outlet | Sections and recent entries |
| --- | --- |
| RaiNews | [Science and technology](https://www.rainews.it/rss/scienzaetecnologia) (14), [Environment](https://www.rainews.it/rss/ambiente) (19) |
| elDiario.es | [Environment and biodiversity](https://www.eldiario.es/rss/ballenablanca/) (2), [Science](https://www.eldiario.es/rss/ciencia/) (12), [Technology](https://www.eldiario.es/rss/tecnologia/) (20), [Culture](https://www.eldiario.es/rss/cultura/) (28) |
| Global Voices | [Environment](https://globalvoices.org/-/topics/environment/feed/) (5), [Technology](https://globalvoices.org/-/topics/technology/feed/) (6) |

## Coverage review of 27 December 2026

Eight RSS feeds from seven publishers add Mongabay (nature), Media INAF (astronomy), Ars Technica (technology), Eurostat releases and news (statistics), Altreconomia (economics), Facta (fact checks) and Al Jazeera (international reporting). All eight passed the local importer and contributed 142 items with public summaries in one probe. The number varies by refresh. The two Eurostat feeds are one institutional origin. Media INAF is marked primary. Each feed uses only its supplied summary, limited to 240 characters. ECB and Federal Reserve feeds also accept a summary when available. Publisher social posts remain discovery leads.

## Withdrawal rehearsal

Use synthetic reports only. Save a story and export it before changing the source.
Withdraw the outlet from the catalogue, refresh, then check the source selection
test in src/catalogue.rs for removal of old claims and links. If a link is still
permitted but its excerpt is restricted, verify the saved-source withdrawal test
in web/src/offline.test.ts. The new export retains a citation stub and removes
the restricted text. A fully removed outlet must disappear entirely. A prior
download remains a detached file and cannot be recalled remotely.

### Weekly review

Run python3 scripts/publisher_report.py week.json on a local annotated sample.
The test in scripts/test_publisher_report.py illustrates the fields. Supply
start as an ISO date and observations with day, endpoint, canonical article URL,
outlet, topic and distribution language (language). Use originalLanguage and
reportingRegion only when verified by an editor. The optional access field
records free, registration, blocked or unknown. Include hasSummary only for
feeds where collecting a summary is expected. Use origin for verified agency
credit. The report lists weekday gaps for investigation. It cannot infer an
outage from quiet days. Run on a finance-only subset for market comparisons.

Optional before and after inventories contain publisher, owner and endpoint.
For candidate ranking supply candidates (endpoint, topics, kind), covered
topics, asOf and a decisions map keyed by endpoint. Record declined as true
with reason and reconsider date. Ranking does not approve any feed.
Finance section names in feed-usage.csv refer to the channel titles from the
[publisher directory](https://it.investing.com/webmaster-tools/rss).
