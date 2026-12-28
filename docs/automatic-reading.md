# Automatic reading and returning to a story

## Reader experience

1. Keep Today in its existing order during a visit. Use normal type for new reporting, a subdued headline and Read for completed stories, and Continue for unfinished ones. Keep read stories searchable. A quick look, a desktop preview and scrolling past a card leave the story unread. Unread includes unfinished and revised coverage.
2. Let readers return to the last reading position on the same device when the same content is still available. Keep unfinished stories in Recent as well as Today. A new revision starts at the top. Do not silently repeat a paid generation to resume.
3. Reuse Briefing, its time window, Updates and Recent. Only completed readings count toward the last reading day, suppress an update or cover earlier items in a followed thread. Preserve corrections. Use the existing reading revision so minor typography edits do not create an update.
4. Above Approfondisci, show a compact “Since you last read” with linked evidence. Prefer an attributed correction when supported, otherwise identify newly available reports by title and publication. A changed source list alone cannot prove a fact changed. If no reliable comparison is available, say the coverage changed. Keep the prior baseline while reading the update and the complete article available as usual. Preserve article length, sources, follow-up, generation, budget and citation checks.
5. Keep controls optional. Reuse pause and history clearing where available. No prompts to confirm completion, streaks, new queues or mandatory gestures. Localize the experience in Italian, Spanish, English, French and German.

## Implementation and safeguards

- Separate opening, meaningful progress and completion. Count active foreground reading of the story text, scaled by length with a minimum dwell. Require the reader to reach the end of the relevant text. Ignore idle intervals, overlaid UI, backgrounding and passive requests. A short preview can finish without scrolling if the text fits. Independently track an unfinished longer reading when available. Keep interest feedback separate.
- Keep existing signed-in progress, read aliases and conflict handling. Do not reinterpret historical reads. Keep device-local offsets and ignore incompatible or stale checkpoints. The [returning reader plan](reader-continuity.md) adds signed-in paragraph and article retention. Respect paused history and never send a reading log to the model. Only an explicit archive question selects prior source excerpts for inference.
- Reuse the current account and catalogue schema. Preserve publisher links and source restrictions. No claim about reading on another site. No attempt to infer familiarity across unrelated stories. Defer cross-story fact matching until it can distinguish a correction, disagreement and repetition with reliable provenance.

## Verification and release

- Test rapid opening and Back, foreground dwell, unfinished reading, resumption, end detection, revised and unchanged stories, pausing, duplicate and aliased records, corrections and source limits. Verify the briefing, Unread and follows against the same completion rules. Check mobile layout, keyboard access and existing Approfondisci workflows.
- Run web tests and production build, repository checks with disposable PostgreSQL, Android unit tests, lint and builds. Inspect the diff, run branch CI, merge the tested revision, verify main release jobs and the signed Android release.
- Record the current production images. Update the reader and translator together by verified digest only if production still matches the recorded baseline. Verify rollout, readiness, public shell and account-gated edition behavior. On failure restore the previous image pair and verify recovery. No database or configuration changes.
