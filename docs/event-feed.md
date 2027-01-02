# The event is the unit of the edition

A reader follows an event. Each meaningful change has its own place on the timeline. Reports, translations and wire copies sit under the step they describe. A second newspaper covering yesterday's vote should give the reader another source to inspect. A Senate decision deserves a new step.

```mermaid
flowchart TD
    A[Feeds and allowed excerpts] --> B[Normalize, identify origins and preserve links]
    B --> C[Local matcher and optional headline vectors]
    C --> D{Same place, actors and action?}
    D -->|Same development| E[Add a report to the evidence]
    D -->|New outcome| F[Link a separate development]
    D -->|Different or unclear event| G[Keep separate]
    E --> H[Event timeline]
    F --> H
    G --> H
    H --> I[Filter publications for this reader]
    H --> J[Distinct public reports for one development]
    J -->|Operator opts in| K[Shared Svincolo editor]
    K --> L[Check citations, quantities and corrections]
    L --> M[Cache by evidence, route and language]
    I --> N[Assess central claim from visible evidence]
    M -->|Exact visible evidence match| O[Today and event sheet]
    N --> O
    I --> P[Search, briefing and updates]
    O --> Q[Connections by step and reporting origin]
    O --> R[Completed versions at opening]
    R --> P
    R --> O
    I --> U[Extract candidate quotes from visible reports]
    U --> V[Match questions on this device]
    V --> W[My questions on Today]
    S[Private follows, pins and watch phrases] --> O
```

## How to read the graph

On Today a line on the left can join two selected stories. A line ending at **Related coverage** opens a cited connection beyond that card, including events outside the selection. The number counts connections, independently of article counts and reading progress. Inside an article, expand **Related coverage** to follow the same links in place.

Open **Explore** to see a neighbourhood of events. The map starts with connected events when available. The picker and arrows also reach events with no supported connections. Select a neighbouring headline to move there. The same link stays selected in the opposite direction. **Back to** retraces the path. Drag horizontally to pan, then use the recenter control to return. Close the evidence panel with its close button or press Escape on the web. **More connections** and **Show more reports** reveal additional neighbours and articles.

Select a solid line’s label to inspect its evidence. Editorial comparisons carry the original explanation and the two source IDs used to produce it. Timeline comparisons require reciprocal links, a matching reason and compatible directions. Their labels describe context, chronology or a reaction. Each side cites the report attached to that endpoint when the link was made. Neither kind establishes causation. Following two links does not create a third link between their endpoints.

A missing or withdrawn citation removes the connection. For older editions without citation IDs, both endpoint stories must have exactly one report each. A shared tag, an unlabelled timeline entry or a search result alone cannot connect events.

Dashed lines lead to articles from the selected event. Select one to see its original headline, publication date, outlet and credit. **All coverage** groups reports by development and reporting origin. The map uses only visible episode members and published editorial groups. A separate episode takes precedence over an editorial grouping. A report without a usable URL stays visible as text. Exploring the map uses the loaded edition and never starts research.

Open **Event connections** in a sheet. The vertical line orders developments by time. A reprint keeps the time of the earliest visible report for its step. The labels identify the open step and the latest one when its time is distinct. New steps stay labelled throughout a visit while the reader catches up. Select a step to open it. Expand its branches to compare source headlines and original links. A branch describes attribution. It does not imply independent confirmation or causation. The same outlet can publish more than one report. Unknown origins stay separate without increasing the evidence assessment.

The Rust matcher uses local headline concepts and optional existing vectors. Place, actor, number and stage disagreements can veto a match. Only a clear nearest multilingual candidate can use the additional semantic rule. Every member must agree. Direct, reciprocal follow-up and background links from specific event families can build a timeline. A related topic alone is insufficient. Report identities remain available for citations.

The matcher recognizes multilingual expressions of the same central bank decision, including equivalent changes in basis points. A different institution, a rate increase instead of a cut, or meeting minutes can separate two similar headlines. Election counts distinguish provisional results, final declarations and recounts. These rules use only the headline and incur no model call.

In the full feed, up to three events from the leading day are highlighted for public safety and civic impact. The other events are ordered by the first report of their current development. A follow, alert or pinned country can explain personal relevance. Live cards and their sheets open on an unfinished step first, then an unread change, then the latest development. This order also applies after switching to chronological or other explicit sorts. A cached summary of an earlier step stays on that step. The fictional edition keeps its curated lead order. Its seven developments appear under five events. The housing example puts the proposal, vote and Senate review under one card and leaves all ten reports available.

## Automatic daily selection

Live editions include an optional `editorial` index alongside the full events.
It selects up to five leads from the most recent eligible publication day
(today or yesterday in UTC). The default web and Android front pages use this
order. A local unfinished episode keeps its place. Saved chronological and
multiple-origin preferences apply to **All stories**. They do not replace
**Today** on a returning reader's device. Explicit sorts and filters keep
their full results. Older servers still work.

On both clients the front page keeps the lead in place and brings the first
available connected partner alongside it within the same completion group.
Each lead appears once. A topic expansion compares the two attributed reports.
It does not establish a causal link. Related reading outside the selection stays
in story details and Explore. A shield opens the existing evidence assessment
and original links without marking the story read.

The index groups visible episode members, near-identical ungrouped headlines
and bulletins naming the same storm. It retains source IDs and distinct
development steps. Newer steps take precedence over reprints. Ranking considers
public impact, reporting origins, language availability and time of day,
then discounts repeated desks and publishers. Each lead retains its own
reliability check. Origins reported for a reading group do not establish
corroboration of a specific claim. An editorial pair requires a common specific
topic on the selected leads. Cited timeline links remain available separately. The connection list can be empty. A lead with
no connection inside the five can offer one optional related story from
the same day. These paths are picked after ranking and never take a slot.
Both clients resolve each link against visible events when the story opens.

**Connections** in Explore opens the same paths as the edition, starting with a connection
between leads when one exists. Select a topic to see its stories. The labels
show each lead's position in the edition and distinguish extra reading. The
centre picker opens the full topic map. A date or source filter that removes
either endpoint removes the path. When no paths remain, Connections shows available headline comparisons.
**Browse by topic** opens the full topic map. Neither route changes the order of the edition.

Two reports can appear side by side when their reported death tolls differ.
This requires a shared hazard, matching names, distinct outlets, explicit
counts and publication times within eight hours. These are comparison links.
They do not resolve discrepancies or combine the reporting into a single claim.

When at least five leads are available in the requested language, the short
edition uses only those. The full feed stays multilingual. Ranking gives
priority to ongoing disruptions and decisions over reactions, retrospective
pieces and questions. A third hazard or road incident gets a lower priority.
No reliability score is used to establish newsworthiness.

After selection, `insight.edition` supplies optional daily wording. The
publisher title and the reading revision stay intact. The editor removes
known live-blog prefixes, expands headline grammar and moves a count or
delay into a clearer position. It keeps numeric bounds, attributions and
uncertainty. Unsupported constructions and quotations keep the original
wording. The edition section comes from the same topics as Explore.

If a compound report contains a mutual accusation and a completed exchange,
the editor can put the exchange in the headline and keep the accusations
as a separate sentence. This requires another visible, dated dispatch with
explicit prose matching the parties, action and count. The reliability
panel spells out the scope. It never gives the accusations that score.

The clients keep the original daily selection and move completed leads
below the remaining ones. Opening an unread lead skips finished entries
in the next-story sequence. A completed entry remains available to reopen.
Returning readers can see newly added outlets or context from a previous
development when the earlier story is still visible and its saved revision
matches. A shared topic or a difference in reported death tolls cannot
establish that relationship. Paused history disables this personalization.
The server receives no additional reading history.

An unrated lead includes an explanation in the reader's language. If the
headline contains several sentences, the checker can assess a complete
first claim when later text has no figures or conflicting qualifications.
The checked wording is visible. A repeated title in an RSS attribution
footer is excluded from evidence. Missing evidence never counts as zero.
An exact count, a lower or upper bound and an estimate are checked separately.
An unrated headline can include a second publisher's wording from the same
event. The client looks up the source by ID and keeps it separate from proofs.
The collapsed row can distinguish a partial passage, a short excerpt, a
missing figure, differing qualifications or differing tolls. Expanding it
keeps the unrated state explicit.

When the lead has no public excerpt, a separate source in the event can
supply context. A hazard report outside the event must be the only qualifying
match, in the same language and day, within eight hours, with the same
hazard and matching names. A differing estimate remains unverified.

An ungraded comparison may include `comparison_passage`. It belongs to
`difference` when present, otherwise to `comparison`. The clients show
the passage only while that visible source still has exactly that text.
A shared number must refer to the same quantity and role, including
whether a prisoner count is per side. These comparisons never raise a grade.

For an unqualified headline reporting a completed prisoner exchange,
the checker can also use an original English dispatch in the visible feed.
It requires the same pair of named countries, a dated release within
eight hours and explicit completion in prose. This rule cannot verify
a specific round or a per-side total. A single report earns at most 1/5
under this rule. The original wording and source language remain visible.

For a reproducible offline replay, export the following query results in one
read-only transaction using the live schema and unaligned, tuples-only output.
The first line records the clock and publication date. Each remaining line is
one published event. Treat this input as private and keep it outside version
control.

```sql
BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY;
SELECT json_build_object('captured',now(),'refresh',max(verified_at)) FROM publication;
SELECT evidence FROM reports WHERE lang='en'
  AND EXISTS (SELECT 1 FROM publication WHERE verified_at>now()-interval '24 hours')
  AND EXISTS (SELECT 1 FROM articles WHERE seen_at>now()-interval '24 hours'
              AND data->>'social' IS DISTINCT FROM 'true')
ORDER BY position,id;
COMMIT;
```

```sh
cargo run --locked -- editorial-replay en /path/to/snapshot.jsonl > /tmp/edition.json
python3 scripts/editorial_preview.py /tmp/edition.json > /tmp/edition.html
```

Replay uses the configured catalogue, no personal exclusions, and original
headlines. It runs the same grouping, claim checks and selection function
without a database connection, model calls, shared briefs or translation
service. This can yield several languages in a thin edition. The Italian readability filter
still applies. Preview renders the selected lead IDs in order, with no
replacement stories, scoring or rewriting.

To compare changes, replay the same private snapshot with both builds.
Keep the JSON files separate and use descriptive filenames. Run
`python3 scripts/editorial_compare.py original.json revised.json > comparison.html`.
The report checks capture metadata and rejects overlapping coverage, broken
links and repeated optional targets. It preserves headline order and counts
links between leads separately from optional paths. Inspect the actual pairs
for relevance. Counts alone cannot establish that two stories belong together.

Freeze the chosen build before reading the next publication. Check that the
publication timestamp advanced and compare the input IDs to measure overlap.
Replay both builds on that new snapshot and generate a separate comparison.
Repeat the revised replay and check that its output is byte-identical.
Use fictional fixtures for committed regression tests.

## Follow a question

In a story’s actions, open **Follow a question**. Choose price, start date, coverage or outcome. A report that already contains a matching quotation appears immediately. Otherwise select **Follow**. The device keeps up to 40 question choices per reader, including answered ones. Each contains the question category, story identifier and available event key. No question text or answer is saved in the synchronized profile. **Remove** clears the choice.

For each development the server looks for short, direct statements in visible reporting in the five supported languages. The rules exclude social, personal, retrospective and context-only material, skip uncertain wording and withhold conflicting amounts. The device checks the quotation against the current source text and lists it in **My questions** with the outlet, date and available link. A late reprint keeps the first appearance time of its step. An answer leaves the waiting list automatically. If the quotation disappears, the device reevaluates the question using the remaining evidence. A missing event can still be removed.

These are language heuristics. They can miss answers, match a quotation about another detail or miss a disagreement. A quotation records what a publisher said. Inspect the cited report to assess its meaning. This feature runs on edition updates, uses no model requests and sends no separate notification.

## Evidence behind the number

The feed checks the central claim against eligible passages after source selection. A number is a description of available corroboration. It cannot certify truth. Expand the label for the claim, evidence date, methods and source passages.

| Display | Support |
| --- | --- |
| Partial evidence | The available passages do not establish the entire claim |
| Headline only, short excerpt, wording differs or figure missing | A specific gap prevents a score |
| Needs review, conflicting accounts or correction | A discrepancy requires attention |
| Unrated | No more specific assessment is available, or supporting material is no longer visible |
| 1/5 | One attributable report |
| 2/5 | Separate reporting chains with different passages |
| 3/5 | Direct evidence such as an inspected record or on-site report |
| 4/5 | Different direct methods from distinct origins |
| 5/5 | An on-site account and an independent check of relevant records |

For a claim with several reports and no score, open the shield to compare headlines, see how many articles include an excerpt and check the number of known reporting origins. Several outlets can carry the same wire report. These counts describe the available material. They do not measure agreement. The event’s source list can also include reports about other developments.

The feed can compare active and passive accounts of a signature, approval or rejection when both explicitly identify the actor and object. It checks the roles on either side of the verb. Reversing the parties cannot establish the same claim. A matching figure also needs to refer to the same category when both are identifiable. For example, 12 injuries cannot confirm 12 deaths.

When evidence is incomplete, the explanation can name one or two outlets that use a short phrase from the headline in their visible excerpts. It identifies wording found only in another headline separately. Multiple versions of a dispatch can share one reporting origin even across languages. These details explain coverage and never contribute points.

For partial matches, the explanation can highlight a word from the original headline absent from the excerpts. Translations and paraphrases can omit a literal term. This diagnostic never changes the score. A separate same-day dispatch can support the entire claim with an attribution before or after it, subject to the same source, wording and uncertainty checks.

This is a conservative language-dependent heuristic. A translation can remain unrated when the original cannot be matched. The fictional edition uses its reviewed agreement claims. Earlier generated readings retain their own four-level checks. The model writing a brief cannot assign the score.

The local checker can read the longer public excerpt already collected for eligible Pressenza and Global Voices reports. Cards, translations and generated briefs keep their short previews. The replay field `extendedReports` counts distinct visible reports for which the checker had more text.

For an unrated daily lead, **Source excerpt** lets readers inspect the publisher’s wording. If a number is missing, a separate same-day report from the same outlet may supply context when the count, qualifier and subject match. This lookup adds no reporting origin or grade. A separate check can credit a full claim in that day’s visible coverage only when an eligible passage satisfies the evidence rules. The clients withhold an external score if its proof disappears or the source text changes. The offline replay includes the referenced previews in `previews`, original titles in `title`, and the optional presentation in `reading`.

## Shared editor for live operators

Run the normal migration to revision 2. Configure the managed Svincolo base, route and token as described in the server guide. Set these variables on the server to enable feed generation. Confirm the selected route exists in your own Svincolo deployment.

```sh
SVINCOLO_FEED_DAILY=50
SVINCOLO_FEED_LANGUAGE=it
SVINCOLO_FEED_ROUTE=gpt-6-luna
```

The default limit is zero. A positive integer through 2,000 permits that many shared attempts per UTC day. The worker processes one language per deployment. It polls every five minutes and uses the managed credential only. Budget reservations are serialized in PostgreSQL before dispatch. Failed attempts also consume a slot. The worker skips duplicate packets for 48 hours and ends a pass after three consecutive failures. Each request is limited to 32 distinct reports, 12,000 bytes of evidence JSON and 300 output tokens. An oversized set stays local. Identical texts appear once in the packet while the original links remain in the graph.

The model receives the eligible evidence for one development. Its summary must cite existing reports with text and preserve sourced figures. Unsupported figures and omitted correction sources trigger local fallback. These checks do not prove semantic accuracy. The native reader and web client label generated summaries and retain the original headline and sources. Opening a sheet, viewing an assessment or marking the event read costs no model request. No extra web search is part of the editor.

Estimate daily expense as attempts times the average input and output tokens at your router rates. For example, 500 attempts at 2,000 input and 300 output tokens at $0.10 and $0.50 per million cost $0.175 per day. Embedding, individual deep reading, web search, retries outside the editor and host costs are separate. A request cap is not a currency cap.

## Regression checks

Use fictional reports for replays. Include translated headlines, wire duplicates, separate cities, a strike cancellation, a later decision, a corrected number and an older report that arrives during a visit. Count wrong merges and hidden developments separately from missed matches. Inspect both the event and the visible timeline. An offline completion must only affect the versions known at opening. Rating inspection from the feed must leave the event unread.
