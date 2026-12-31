# Changelog

## Unreleased

- Today shows a compact front page with progress, expandable topic connections and reliability shields. Follow a story from the reader, open supporting reports or finish the edition. Today, Explore and Following share the same navigation on web and Android.
- The Vespro night palette uses a deep green background, warm text and mint highlights.

- Today opens the daily edition even when you previously chose chronological order or prioritized multiple sources. All stories keeps those preferences.

- Web and Android open a short daily edition. Explore follows the same stories through shared topics. The reader keeps unfinished stories first and reopens reports when they change.
- Expand the reliability index to inspect the original passages, compare differing accounts and see which claim a rating covers. A headline without sufficient evidence stays unrated.
- Today presents top events and a chronological feed. Expand Event connections to trace developments and reports by origin. Inspect the five-point reliability assessment separately from personal relevance.
- Reaching the end of the current sheet completes the event as opened. Mark unread reverses completion. Late developments and corrections remain available.
- Live operators can enable a capped, shared Svincolo event editor. Database migration 2 adds its cache. See [the event feed](docs/event-feed.md).
- News opens and refreshes faster. The server keeps the current stories ready, a page that is up to date downloads nothing again, and browsers keep the app files between visits. A translation you wait for goes before background work, and five selected stories are prepared in about the time three took.
- The Android app saves your place and sends it to your other devices up to every 15 seconds while you read, instead of every three, and at once when you leave the app. This saves battery and data. Offline search no longer blocks typing.
- Account changes are safer on a weak connection. A request that never answers ends after 20 to 30 seconds and can be tried again, an edit made just before you close the tab is still sent, and the browser asks before you leave while a change could not be saved. AI requests keep running without a limit.
- Web settings list the preparation hours in your local time, show pins for Europe and the world, find the reading history choice in the search and open again after Escape. A follow date conflict names the story.
- Watched phrases confirm saved options, offer Undo where the phrase was and explain an alias that cannot be saved. The reading tools announce the paragraph, say when the browser blocks copying and no longer count a date such as 12 May as a measurement.
- Listening no longer stops after titles, initials and abbreviations such as Dr. or Art. 5, and keeps the pause after a link.
- A dropped connection no longer signs a web reader out of the page, and a first visit without a network loads by itself when the network returns. The account panel shows each result beside the form that caused it, keeps what you typed after a mistake and asks before signing out while changes are unsaved. A refused sign-in returns to the password field. Account, budget and answer times drop their seconds.
- Listening goes on with the story you were hearing, remembers voice, speed and options on the device, and keeps its place when you change speed. An expired sleep timer no longer stops a new session, the time left follows the measured voice speed, and a limit that is too short says so.
- The web reader follows the text size of the browser, opens dark on a dark system and has an icon that fits Android launchers. The page shown when Riscontro cannot be reached has a dark version and no longer blames your connection alone. Sorting by title and search explanations count partial words, hyphenated terms and quoted phrases.
- The web edition refreshes by itself when you come back after more than 15 minutes, once no story or panel is open. A refresh tries again before it reports a failure, and messages now tell a missing connection, a busy model and an unavailable service apart. A page that cannot be drawn offers a way back instead of staying blank.
- Today’s cards show the publication time. Going back lands near the story you opened, even when it left the list. An empty list suggests the one filter to drop, including region and multiple sources, or shows how many top stories match your search. Long headline words are hyphenated.
- Two tabs without an account no longer overwrite each other’s saves, and a browser that cannot store them says so. Clearing the history changes the order at once. A question you are typing survives an update of its story. A follow cannot end on a past date.
- On a keyboard, / opens search on every layout and Escape closes the open panel. Save and chronological order announce their state correctly to screen readers.
- The web reader says which story an AI request is preparing while you read another one, and tells you when it is ready. A failed request explains itself beside the button that sent it. The Riscontro logo returns to the top stories without losing answers, filters or the session token. The first visit uses the browser language.
- Saved and followed stories that left the edition are listed with their dates and can be removed. A follow that reached its end date says so, and one tap starts it again. Copying a search confirms it, and origin suggestions work with quotes and accents. Softened headlines also cover French and German sources.
- Screen readers hear what changed on each card, the name of every progress bar and which links open a new tab. All dates follow the reading language.
- A paid AI answer survives a database restart of a few seconds. Bluesky posts stay for up to an hour when an account cannot be polled, and the list continues after a refresh. One unreadable profile no longer stops the seven day cleanup. ECB decisions in Spanish, French and German official texts count as documented.
- Answers and comparisons accept more correct figures. Amounts such as €5bn, 5 Mrd. Euro and 25 millions d’euros keep their scale and currency, 10 000 in French, Spanish and German is one number, CO₂ and m³ add no stray figures, areas differ from distances, and more words for people killed or injured match across languages. German and French statements keep their speaker in the evidence.
- A paid AI answer is stored even when the phone sleeps or the tab closes, so asking again costs nothing. Preparing several stories returns the ones that worked, with a reason for the others. Short bursts of sign-ins, searches and database requests wait a moment instead of failing. Gas explosions and gold medals are no longer filed under commodities, and French headlines find background about the ECB.
- The sign-in page tells an Authentik outage from a refusal. The server log names the cause of failed Authentik sign-ins, AI requests and database connections without personal data. A rejected model answer returns HTTP 502, and comparing changes is refused when the read marker is full.
- Far fewer correct translations are thrown away. Local translation now accepts acronyms that change with the language such as OTAN and NATO, labels such as LIVE, the month of May, contractions, refusals and conditionals in all five languages, and thousands written as 10 mila. A translation that drops a refusal or a condition is withheld more reliably.
- The Italian edition keeps a story when any of its outlets has a translated headline, and shows foreign social posts from the first visit. A refresh waits up to a minute for new headline translations before it groups stories. Summaries of stories with only a headline no longer show raw dates and place codes.
- Translations in use are no longer forgotten once a day, and a broken language model no longer stops the other languages. Compose keeps translation models in a volume and limits the log of the translation worker. The installation check reports that worker. Servers with an HTTPS origin send Strict-Transport-Security, and failures to remove expired sign-in data are logged.
- Stories from abroad group better across languages. Country and capital names, common news topics, months and votes now match in all five languages, and a French or English denial no longer joins the report it denies. Topics recognise German and French headlines, pay disputes are no longer filed under workplace safety, and a count of people is no longer economic news. More countries are recognised as places, including the United Kingdom and the United States by their usual names.
- Titles keep words with inline markup intact and never include script text. Social posts keep text after a less than sign, and posts that link to an article already shown are recognised on www addresses. More wire agencies are credited, and anniversary headlines with a number of years are recognised. A feed host that refuses requests is left alone for 15 minutes or the time it asks for.
- Android remembers narration speed, voice and engine, lets you change speed while paused and keeps the screen on while it plays. Reading tools and marked passages stay as you left them when you scroll. A paused topic resumes on a date picked from a calendar, and languages and countries appear by name. Messages tell a short server outage, too many attempts and a used-up AI allowance apart. Exports carry the date, and a failed export leaves no empty file.
- Accident and earthquake reports group more reliably, with casualty figures read as words and earthquakes recognised in every known country. A headline refused by the embedding service or a short outage no longer switches the whole edition to word matching. An invalid feed file is reported with the entry and rule at fault.
- Android keeps saves and follows working while an AI reading is prepared, and says when the server was slow instead of blaming the connection. Working offline no longer raises a warning. Progress floats over the page, dates follow the phone’s region, offline search matches words in any order, every list offers the save menu, and an article reopens where you left it. A waiting digest follows new quiet hours. Settings show the installed version.
- Android keeps unsent questions when the phone turns, remembers the briefing length, keeps hidden stories hidden until they change, and finds archived saves in offline search and reading history. Back returns to Today first. Slow connections get up to three minutes for an edition. Messages can be closed and say why a search, a sign-in or an AI reading is unavailable. The app has an adaptive, themed icon and a dark launch window.
- Editions and web files are now compressed in transit, and pages keep responding while the server groups new reports. Headline embeddings also work when the token comes from `SVINCOLO_TOKEN_FILE`.
- Web and Android readers can start a cited single-source article while a second provider checks for more coverage, then choose when to open the broader version. Brief readings offer a one-search option. Web edition tools can prepare a standard reading using the automatic allowance.
- Web and Android now keep quick previews unread, show unfinished readings in history, and link to fresh reports or corrections when you revisit a story. Approfondisci keeps the same article generation and citations.

- Comparisons now open with a concise overview and group each outlet’s contributions under one heading. Tap a source row to check the original. Android keeps a single agreement citing the same reports as the overview in an expandable section.

- Fixed duplicate-story ranking stalls, preserved briefing filters, and added keyboard navigation, clearer source references and guest import disclosures.
- Improved multilingual matching, search relevance and watch matching. Generated comparisons now check more quantities, currencies, quoted evidence and corrections. Readers can still inspect the original reports.
- Retired comparisons cached under the previous evidence rules. While a prior attempt is retained, automatic preparation skips it. A reader can explicitly request a new comparison against their allowance.
- Fixed Android recovery after profile conflicts, notification suppression, uncertain publisher changes and interrupted sign-out. After an interrupted publisher update the reader may clear cached articles while keeping pending profile edits.
- Scheduled preparation checks account and schedule changes between requests. Readiness requires all three edition languages and a recent successful sample.

- Fixed reversed web recency ranking and restricted live daily briefings to the reader’s local date. Older reports remain accessible through catch-up and archive views.
- Added multilingual subject tags, geography confidence, contextual links, translation grouping, incident updates and merged-story bookmarks.
- Show headline-only and single-origin coverage. Automatic live comparisons require two reporting newsrooms and two distinct origins.
- Added optional second-origin alerts, dated follows, source health, coverage audits and an offline matching replay.

- Cited questions across stories, synced watch phrases and local speech playback.
- Grouped Android updates with quiet hours and conditional edition refreshes.
- Feed review tools and separate labels for institutional sources.

- Original reading palettes and shared Aegean day and night colors on both clients.
- Time-limited briefings, catch-up, weekly web coverage and comparisons of figures in source excerpts.
- Conditional RSS requests, persistent headline embeddings, incremental clustering and optional managed chat spending ceilings.
- Local accounts and Authentik with revocable sessions and account profile sync.
- Daily briefing, follow-up inbox, source preferences and offline HTML export.
- Multilingual matching and evidence comparison improvements.
- Native Android development client and mobile sign-in.

## 0.1.0 · 2026-12-22

Initial web release with Italian, Spanish and English editions, public feeds and Bluesky leads, cited comparisons, connected reporting, owner authentication and a daily AI request allowance. Includes a synthetic offline edition and a Docker image build.
