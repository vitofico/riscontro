# Riscontro · Product specification

Draft for review · Web first, Android next · [Architecture](architecture.md)

Riscontro helps a reader answer three questions. What happened? How do independent accounts differ? What changed since I last checked?

## Decisions and scope

The first public release is a multilingual web app with a self-hostable core and a hosted offering. Readers bring their own AI token (BYOT). They can budget for a prepared edition and request additional work as they read. Reading, browsing sources and following stories work without AI. Source access must be free. Model inference may cost money.

The initial language set, feed proportions and budget units below are proposed defaults to test. No interest survey, inferred political allegiance, paywall bypass, advertising profile or engagement streaks. Android follows the web release.

## A morning across two countries

Consider a reader who wants to read in Italian, follows domestic politics in Italy and Spain, and also wants a world briefing. These are three independent preferences. Changing the interface language or travelling should never replace a country in the feed.

A sample **Oggi** edition after the app has learned those interests, using fictional events:

| Headline | What the reader sees |
| --- | --- |
| Il Congresso spagnolo approva la proposta sugli affitti | Which chamber voted, what still needs approval and where two Spanish reports differ. Original Spanish sources open in one tap. |
| Manovra italiana, cambiano le detrazioni | A follow-up highlights the amendment since yesterday and links to the earlier draft. |
| Nuove regole UE per la rete elettrica | One story with separate Italian and Spanish implications where evidence exists. Show original documents alongside reporting. |
| Riprendono i negoziati di pace | A world story with reporting from the region, even if the reader rarely opens foreign affairs. |
| Un nuovo atlante dei fondali oceanici | A discovery outside the usual politics coverage, with an explanation of why it appeared. |

**Oggi** interleaves stories. **Italia**, **España**, **Mondo** and **Seguiti** open focused views of the same catalogue. The reader can pin both countries immediately or let them surface through reading. A pin keeps coverage visible without requiring a topic questionnaire. World coverage includes events outside Europe.

On first use, default the reading language to a supported browser language and show a balanced edition across the launch catalogue. Make language and edition controls visible. Never infer nationality from language or residence from IP. No location permission. Use the device time zone for edition delivery until changed.

## What makes a story

A story covers one event. Reports of the same vote in different languages belong together. A proposal, the vote and its implementation are separate events in a thread. Preserve a stable link to each event and show the latest material update time.

1. **Card.** A descriptive headline, date, place, independent reporting count, available languages and a short sourced summary when ready. Otherwise show a labelled original headline, outlet and source list. Show single-source reporting explicitly.
2. **Comparison.** Start with what is supported. Separate attributed statements, disputed facts, differences in emphasis and open questions. Omit empty sections. Describe omissions only within the reviewed sample. Never manufacture an opposing view.
3. **Evidence.** Each factual clause opens a reference to the relevant report, publisher, author when available, publication time, language, original link and permitted supporting passage. Label machine translations and keep originals accessible. A citation to a claim by a minister establishes what the minister said.
4. **Context.** Offer “What led to this?”, “What changed since I read it?” and a free-form question. Show dated links and explain each connection. Say when the available evidence cannot answer. Avoid suggesting causation from timing alone.
5. **Follow.** Following subscribes to material developments and corrections in the thread. More copies, translations and headline edits do not create alerts. A separate action saves just this event. Start with an in-app inbox.

A correction remains visible to previous readers even if their interests change. Preserve what was corrected and when, subject to source retention rules. A new allegation is labelled as such. A later retraction invalidates affected summaries immediately.

## Multilingual reporting from the first edition

Launch with Italian, Spanish and English across navigation, search, summaries and questions. Source language, publisher location, event jurisdiction, affected countries and output language are separate fields. An Italian newspaper reporting on Madrid is evidence about Spain. It is not automatically an Italian domestic story.

Group original reporting before translating. Preserve names, numbers, dates, currency, institutional titles and degrees of certainty. Explain unfamiliar institutions briefly when supported. A reader can compare original headlines side by side with translations. Show how many sources were reviewed and which languages were represented. Never describe one outlet's view as a national consensus.

## Coverage and trust

Maintain a reviewed catalogue of freely readable local, national, international and specialist reporting, public broadcasters, public documents and public Bluesky posts. Check each source for permitted retrieval, storage, translation, model processing, display and retention. Exclude paywalled or unverified access paths. Label limited evidence such as feed excerpts. Do not infer the contents of an article from a headline.

Count reporting origins separately from publications. Five copies of a wire report and one original investigation give six articles and two reporting origins. If independence is unresolved, show the uncertainty. Distinguish shared underlying evidence from independent verification. Two articles quoting the same press release do not independently verify its claims.

Use Bluesky for leads, local perspectives and attributed first-hand statements. Keep unconfirmed leads out of the verified briefing. A post can support a statement about what an account posted. Popularity never establishes accuracy. Provide a report-error action on every comparison.

## Learning without narrowing the feed

Learn interests in combinations such as Spanish politics, Italian politics or global energy. Maintain separate, overlapping country interests. Do not force them to compete for a single home-country setting.

| Signal | Proposed interpretation |
| --- | --- |
| Card actually visible, then passed over repeatedly | Small negative signal, capped per topic per day |
| Open | Weak positive |
| Active reading relative to length | Stronger, capped positive |
| Compare sources, inspect context or open original | Interest in depth. External reading time is unknown |
| Follow or pin | Durable instruction until removed |

Count visible, foreground reading with a recent interaction grace period. Exclude idle tabs, unopened cards below the viewport and accidental taps. Decay learned weights over weeks. Retain pins. Expose “Why this story?”, pause, reset, unpin and chronological mode. Never optimise directly for time spent.

For a 20-story edition, start with 10 learned interests, 4 important general or world stories, 3 discoveries, 2 follow-ups and 1 undercovered story. Count each event once. Reserve at least two world slots outside the dominant countries and one outside Europe when available. Give each pinned country at least one domestic story in the first ten for the two-country case. Spread those slots through the feed. Keep at least one discovery in the first five. Select by public consequence, evidence quality and freshness, independent of click popularity.

When history or follow-ups are sparse, fill from diverse current coverage. When supply is thin, show fewer stories or flag a coverage gap. Never pad with duplicates, stale events or unverified claims. Audit exposure by country, topic, source family and language alongside usefulness feedback.

## AI controls

Setup explains what leaves the device, the configured model destination and the cost implications. Default to manual generation until the reader enables preparation and sets a budget. Support a session-only token and optional encrypted server custody for unattended preparation. Show the difference between morning preparation and preparation on first open.

Proposed first control is a daily allowance in model tokens, with a configurable automatic share (default 60%). For example, 30,000 tokens permit up to 18,000 for preparation. Interactive work may use any remaining allowance. Include translations, questions and retries. Show spent, reserved, remaining, reset time and estimates before expensive work. A token allowance does not guarantee a monetary ceiling.

Prepare across the edition, including both countries, world news and discovery, before preparing second stories on the same subject. On opening an unprepared story, generate within the remaining budget if enabled. At exhaustion keep source links, timelines and cached results available. Never switch to a different payer or provider silently.

## Release sequence and acceptance

1. **Editorial prototype.** A Rust service and responsive web reader demonstrate one trilingual event, a separate follow-up, a disputed claim and a syndicated duplicate. Verify citations manually in the original languages.
2. **Private beta.** Add live approved feeds, Bluesky leads, personal ranking, hybrid preparation, questions and following. Test a new account, the two-country reader and a reader without a token.
3. **Public web release.** Verify account isolation, accessibility, mobile layouts, export and deletion, source withdrawal, cost controls and correction handling. Publish source selection and ranking explanations. Offer self-hosting instructions and hosted sign-in.
4. **Android.** Reuse the versioned API, reading state and budget. Add offline reading and opt-in notifications.

Before beta, evaluate a human-labelled multilingual sample containing related but separate events, syndication, conflicting numbers, corrections and unsupported claims. Record false merges, missed matches, citation support and translation errors by language pair. Block release on any unsupported factual claim in the acceptance fixtures, duplicate charge caused by replay, cross-account disclosure or failure of the protected discovery and world slots when candidates exist.
