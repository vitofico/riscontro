# Live catalogue

The default [feed list](../sources.json) is built into the server. Operators can add reviewed feeds at startup. No publisher account, paid API, crawling of linked pages, paywall workaround, third-party proxy or reader credentials are involved. A feed's availability cannot guarantee access to every linked page. Remove any feed that begins gating content.

## Review and usage

The endpoints were tested on 22 December 2026 for personal, non-commercial RSS reading. This review covers public reachability and data minimisation. It does not grant republication, commercial distribution, translation or hosted AI processing rights. Review each publisher's current terms and any third-party credits before enabling those uses. A private endpoint is recommended. When AI is configured, headlines and available snippets may leave the device.

- Headline, publication date, outlet and destination only for [RaiNews](https://www.rainews.it/rss), [DIRE](https://www.dire.it/category/politica/feed/), [Eunews](https://www.eunews.it/feed/), [elDiario.es](https://www.eldiario.es/rss/), [La Marea](https://www.lamarea.com/feed/) and [Common Dreams](https://www.commondreams.org/feeds/feed.rss). The presence of an outlet in the reader is not an endorsement.
- For [Global Voices](https://globalvoices.org/) and [Pressenza](https://www.pressenza.com/about-us/), summaries from RSS are stripped of markup and truncated to 240 characters. Global Voices identifies [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/) as its default licence and Pressenza describes Creative Commons licensing for its own work. The original source link provides context, credits and exceptions. No pictures or full articles are retained.
- [Bluesky public author feed](https://docs.bsky.app/docs/api/app-bsky-feed-get-author-feed) is limited to Global Voices. At most five short previews are kept. Exclude reposts and labelled posts. These leads stay outside article matching and corroboration. A failed social endpoint must never block the newspaper edition.

## Operational limits

Four concurrent requests, ten seconds per endpoint, 2.5 MB per response, no redirects and only HTTPS. Pin DNS to filtered addresses. Article links must match the feed host. Keep up to 28 recent entries per feed. Each successful fetch requires at least one usable non-social article. Partial failure is possible. Check service logs for feeds returning no usable entries.

Matching uses normalized terms, trilingual aliases, a same-day gate, optional normalized vectors, and separate procedural stages. A rolling inverted index bounds candidate comparisons. Related events are suggestions based on shared terms, never assertions of cause. Outlet family, explicit wire names and copied wording provide approximate provenance. Different outlets can still draw on the same underlying evidence. A translated edition is not independent confirmation. Country hints come from dedicated domestic feeds or URL sections. Other country and topic labels are heuristic.

An event ID follows its first member in date and source-ID order. Changes to cluster membership can change that anchor. A content digest versions the evidence. Keep the fixture suite for deterministic regressions and use `cargo test live::tests::live_probe -- --ignored --nocapture` for an explicit network check.

## Adding a publication

Operators can mount a read-only JSON file and set RISCONTRO_FEEDS_FILE to its path. Restart the server after changing it. The file adds up to 32 reviewed public feeds, with a combined file limit of 64 KiB. For example, replace the placeholder URL and label in this entry with a verified free feed.

```json
[{"outlet":"Example News","lang":"es","country":"ES","url":"https://news.example.org/rss"}]
```

Use a distinct outlet label, a direct public HTTPS URL and one of it, es or en. The country hint is optional and accepts IT, ES, EU or WORLD. Additional feeds use headlines only. No credentials, paid content, redirectors or private network destinations. Distribution rights and ongoing review remain the operator's responsibility.

A reader can mute a publication across its languages. The shared collector and headline matching still process that outlet for other readers. Muting removes its evidence from future editions and model requests for this account. Previously exported copies remain unchanged.

## Institutional publications

Follow the [feed review procedure](feed-review.md) to evaluate candidates before adding them to a catalogue. Mark direct institutional releases with `"kind": "primary"`. Newsroom feeds default to `"kind": "news"`. Use an institution's release to document what it announced. Seek independent reporting to assess its claims. Social leads stay outside the passages supplied to the model.
