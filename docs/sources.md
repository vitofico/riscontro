# Live catalogue

The local reader uses the fixed [feed list](../sources.json). Changing the list requires a rebuild. No publisher account, paid API, crawling of linked pages, paywall workaround, third-party proxy or reader credentials are involved. A feed's availability cannot guarantee access to every linked page. Remove any feed that begins gating content.

## Review and usage

The endpoints were tested on 22 December 2026 for personal, non-commercial RSS reading. This review covers public reachability and data minimisation. It does not grant republication, commercial distribution, translation or hosted AI processing rights. Review each publisher's current terms and any third-party credits before enabling those uses. A private endpoint is recommended. When AI is configured, headlines and available snippets may leave the device.

- Headline, publication date, outlet and destination only for [RaiNews](https://www.rainews.it/rss), [DIRE](https://www.dire.it/category/politica/feed/), [Eunews](https://www.eunews.it/feed/), [elDiario.es](https://www.eldiario.es/rss/), [La Marea](https://www.lamarea.com/feed/) and [Common Dreams](https://www.commondreams.org/feeds/feed.rss). The presence of an outlet in the reader is not an endorsement.
- For [Global Voices](https://globalvoices.org/) and [Pressenza](https://www.pressenza.com/about-us/), summaries from RSS are stripped of markup and truncated to 240 characters. Global Voices identifies [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/) as its default licence and Pressenza describes Creative Commons licensing for its own work. The original source link provides context, credits and exceptions. No pictures or full articles are retained.
- [Bluesky public author feed](https://docs.bsky.app/docs/api/app-bsky-feed-get-author-feed) is limited to Global Voices. At most five short previews are kept. Exclude reposts and labelled posts. These leads stay outside article matching and corroboration. A failed social endpoint must never block the newspaper edition.

## Operational limits

Four concurrent requests, ten seconds per endpoint, 2.5 MB per response, no redirects and only HTTPS. Pin DNS to filtered addresses. Article links must match the feed host. Keep up to 28 recent entries per feed. Each successful fetch requires at least one usable non-social article. Partial failure is possible. Check service logs for feeds returning no usable entries.

Matching uses normalized terms, trilingual aliases, a same-day gate, optional normalized vectors, and separate procedural stages. A rolling inverted index bounds candidate comparisons. Related events are suggestions based on shared terms, never assertions of cause. Outlet family, explicit wire names and copied wording provide approximate provenance. Different outlets can still draw on the same underlying evidence. A translated edition is not independent confirmation. Country hints come from dedicated domestic feeds or URL sections. Other country and topic labels are heuristic.

An event ID follows its first member in date and source-ID order. Changes to cluster membership can change that anchor. A content digest versions the evidence. Keep the fixture suite for deterministic regressions and use `cargo test live::tests::live_probe -- --ignored --nocapture` for an explicit network check.
