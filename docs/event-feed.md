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
    I --> X[Quiet reading]
    R --> Y[Only changed steps]
    Y --> X
    X --> R
    S[Private follows, pins and watch phrases] --> O
```

## How to read the graph

Open **Event connections** in a sheet. The vertical line orders developments by time. A reprint keeps the time of the earliest visible report for its step. The labels identify the open step and the latest one when its time is distinct. New steps stay labelled throughout a visit while the reader catches up. Select a step to open it. Expand its branches to compare source headlines and original links. A branch describes attribution. It does not imply independent confirmation or causation. The same outlet can publish more than one report. Unknown origins stay separate without increasing the evidence assessment.

The Rust matcher uses local headline concepts and optional existing vectors. Place, actor, number and stage disagreements can veto a match. Only a clear nearest multilingual candidate can use the additional semantic rule. Every member must agree. Direct, reciprocal follow-up and background links from specific event families can build a timeline. A related topic alone is insufficient. Report identities remain available for citations.

The matcher recognizes multilingual expressions of the same central bank decision, including equivalent changes in basis points. A different institution, a rate increase instead of a cut, or meeting minutes can separate two similar headlines. Election counts distinguish provisional results, final declarations and recounts. These rules use only the headline and incur no model call.

Today selects up to three events from the leading day with preference for public safety and civic impact and room for distinct topics. The other events are ordered by the first report of their current development. A follow, alert or pinned country can explain personal relevance. Live cards and their sheets open on an unfinished step first, then an unread change, then the latest development. This order also applies after switching to chronological or other explicit sorts. A cached summary of an earlier step stays on that step. The fictional edition keeps its curated lead order. Its seven developments appear under five events. The housing example puts the proposal, vote and Senate review under one card and leaves all ten reports available.

## Quiet reading and catch-up

Today uses the current filters. When an event you read has changed, **Since you last read** collects its changed steps in chronological order. A revision to a standalone story also counts. The launch button shows the number of events and estimated minutes. Estimates allow 180 words per minute plus a short pause between developments. With no updates, **Quiet reading** offers up to five unread events in feed order. With reading history paused it offers a selection without recording completion. Inside a sheet the same reader opens that event’s full visible sequence.

Swipe left or right, use **Previous** and **Next**, or use the arrow keys on the web. The forward action becomes available when the current text has reached its end. Expand **Reliability** or **Sources** to check the reporting. The small country outlines locate Spain and Italy at national level. They do not indicate where an incident occurred.

Finishing the last step completes the event even when you close the reader before the final screen. Earlier steps alone leave the event open. The session keeps its initial list. Completion skips removed and changed versions, respects paused history and preserves positions in unfinished long articles. The end screen refers to this selection.

## Follow a question

In a sheet, expand **Follow a question**. Choose price, start date, coverage or outcome. A report that already contains a matching quotation appears immediately. Otherwise select **Follow**. The device keeps up to 40 question choices per reader, including answered ones. Each contains the question category, story identifier and available event key. No question text or answer is saved in the synchronized profile. **Remove** clears the choice.

For each development the server looks for short, direct statements in visible reporting in the five supported languages. The rules exclude social, personal, retrospective and context-only material, skip uncertain wording and withhold conflicting amounts. The device checks the quotation against the current source text and lists it in **My questions** with the outlet, date and available link. A late reprint keeps the first appearance time of its step. An answer leaves the waiting list automatically. If the quotation disappears, the device reevaluates the question using the remaining evidence. A missing event can still be removed.

These are language heuristics. They can miss answers, match a quotation about another detail or miss a disagreement. A quotation records what a publisher said. Inspect the cited report to assess its meaning. This feature runs on edition updates, uses no model requests and sends no separate notification.

## Evidence behind the number

The feed checks the central claim against eligible passages after source selection. A number is a description of available corroboration. It cannot certify truth. Expand the label for the claim, evidence date, methods and source passages.

| Display | Support |
| --- | --- |
| Unrated | Inadequate attributable evidence, an unresolved correction or disagreement, or no comparable passage |
| 1/5 | One attributable report |
| 2/5 | Separate reporting chains with different passages |
| 3/5 | Direct evidence such as an inspected record or on-site report |
| 4/5 | Different direct methods from distinct origins |
| 5/5 | An on-site account and an independent check of relevant records |

This is a conservative language-dependent heuristic. A translation can remain unrated when the original cannot be matched. The fictional edition uses its reviewed agreement claims. Earlier generated readings retain their own four-level checks. The model writing a brief cannot assign the score.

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
