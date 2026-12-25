# Riscontro UI parity plan

Base 7d4d6bc. Readers should be able to scan an edition, inspect a report, tune typography and navigate narration with the same choices on the web and Android. Use native interactions, existing paper, ink and accent tokens, short labels and progressive disclosure. Keep primary headlines prominent. No new accounts, server state, remote inference, analytics or permissions.

## A · Edition and search

Today already has an independent coverage switch. Add a compact, collapsible refinement area to Today on both clients. Filter only the visible local collection, after existing scope and coverage rules. Preserve ranking by default and keep personalized exposure tracking accurate.

1. Show a visible result count for Today.
2. Offer an unread-only view using existing reading history.
3. Isolate saved stories within Today.
4. Isolate followed stories within Today.
5. Offer a topic picker derived from available stories.
6. Filter by original reporting language.
7. Offer newest publication first.
8. Offer shortest estimated read first.
9. Indicate active refinements even when collapsed.
10. Reset all new refinements in one action.
11. Explain when refinements removed every result and offer recovery there.
12. Mark saved stories directly in the list.
13. Mark followed stories directly in the list.
14. Distinguish previously read stories without relying on color.
15. Expose a per-story reading estimate outside the timed briefing.
16. Provide a clear-query action in local search, keeping the input ready for typing.

Check intersections, aliases, missing dates, stable ordering, empty results, switching scope and returning from detail. Do not change timed digest membership.

## B · Original reports

The compact source rows hide provenance. Keep the direct link and concise title. Put additional metadata and local filters behind disclosure. Never renumber or hide a requested citation.

17. Show total reports in the source list.
18. Identify each publisher in compact rows.
19. Show original language before opening a link.
20. Display publication day when available.
21. Distinguish institutional material.
22. Identify reports excluded from AI.
23. Distinguish headline-only material from available extracts.
24. Let readers expand an extract inline and collapse it again.
25. Reveal author credit when supplied.
26. Explain missing or unusable original links.
27. Search reports by publisher or headline.
28. Filter reports by original language.
29. Limit to reports with extracts.
30. Show the matching count as filters change.
31. Offer a single reset including in the no-match state.
32. Offer a newest-first view preserving original citation identifiers.

Verify social leads remain distinct, unsafe URLs stay inert, unknown dates sort last and switching stories clears filters. No fetching report bodies.

## C · Reading appearance

Both clients already persist individual settings. Build reversible shortcuts over those same fields. Keep the current palette and mode when applying typography.

33. Add a compact sans-serif preset for scanning.
34. Add a relaxed serif preset for long reads.
35. Add a large, narrow preset for easier tracking.
36. Mark the matching preset based on actual settings.
37. Identify a custom combination after manual changes.
38. Restore just typography and spacing to defaults.
39. Restore just color settings to defaults.
40. Undo the latest appearance edit.
41. Redo an undone edit, invalidating redo on a new edit.
42. Revert to the appearance from the start of this editing session.
43. Show a realistic live headline sample.
44. Preview a wrapping body paragraph with selected type size and measure.
45. Preview secondary metadata and accent contrast.
46. Show the currently resolved palette and light/dark/OLED state.
47. Provide a quick switch between day and night previews without overwriting the saved mode.
48. Compare the starting look with the draft on the same sample.

Check undo boundaries, preview isolation, persistence after reopen and OS theme changes. Preserve existing controls and default behavior.

## D · Listening

Android currently has basic transport. Web includes rate and transcript controls. Bring these into alignment and add precise navigation on both. Keep speech local and avoid exposing private questions.

49. Show the narration queue before playback.
50. Start directly from any queued headline.
51. Show the narration language for each entry.
52. Expand the actual spoken text before playback.
53. Mark the current queue entry.
54. Highlight the active passage in the transcript.
55. Jump directly to a selected passage.
56. Step back a passage.
57. Step forward a passage.
58. Replay the current story from its beginning.
59. Display passage position and total within the story.
60. Show story progress visually and accessibly.
61. Offer speech speeds from 0.75× to 2×.
62. Estimate duration at the selected speed.
63. Stop automatically after the current story on request.
64. Preserve pause when stepping between stories or passages.

Exercise first and last boundaries, multi-passage text, missing voices, cancellation, navigation away and changed queues. Some controls exist on web already and count once as parity work.

## Delivery and verification

Implement A, B and C as independent paired changes, D alongside them after planning. Keep localized copy in English, Italian, Spanish, French and German. Test deterministic logic with Vitest and JUnit. Review integrated code, run production build, Android unit tests, lint and debug packaging. Exercise the demo in Chrome at desktop and mobile widths, keyboard and dark mode, plus available emulator tests. Record actual verification and any platform constraints below.
