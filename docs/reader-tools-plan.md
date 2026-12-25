# Reader tools implementation plan

Base 7d4d6bc. Focus on the web reader. Keep existing defaults, account sync and server APIs intact. Reuse existing local storage for export history. No additional remote calls or AI usage. Localize controls in Italian, Spanish, English, French and German. Use native keyboard controls and compact disclosures on small screens.

## A. Listening (audio agent, Listen.tsx and speech helpers)

1. Choose among installed local voices per language when more than one exists. Revalidate on voice changes.
2. Seek to the previous passage within the current story.
3. Seek to the next passage. Disable both directions at their boundaries and respect pause.
4. Start at a specific transcript passage without reading earlier chunks.
5. Show estimated remaining queue time at the selected rate, accounting for stop after story.
6. Show individual story durations before playing so readers can budget time.

Keep current local-only fallback and cancel stale callbacks. Test passage math, voice selection, pause and seeking with a speech mock.

## B. Bluesky leads (social agent, SocialDesk.tsx and own helpers)

7. Narrow leads by posting account.
8. Narrow by feed language, the language metadata available on each lead.
9. Isolate leads linked to available stories or those without a match.
10. Order by newest or oldest while retaining default feed order.
11. Show a live filtered result count.
12. Reset search, filters and sorting in one action.

Compose with accent-insensitive search. Derive related status from resolvable IDs, keep manual lookup separate and preserve the lead disclaimer. Test combined filters, dates, missing references and empty recovery.

## C. Standalone saved edition (offline agent, offline.ts and own helpers)

13. Add a directory by reporting language.
14. Add a chronological day index.
15. Provide shortcuts to cited corrections.
16. Provide shortcuts to cited disputes.
17. Provide shortcuts to cited uncertainties.
18. Include a compact edition overview counting distinct publications and languages plus included reports.

Use only rendered evidence, exclude omitted history, avoid empty groups and duplicate links. Preserve CSP, escaping, script-free navigation, privacy options and print readability. Test target integrity, exclusions and hostile text.

## D. Selective export (lead, ExportSaved.tsx and main.tsx)

19. Select a subset of the current saved results with checkboxes.
20. Search within the picker by title or publication, ignoring accents.
21. Include all matching stories in one action without disturbing other choices.
22. Exclude all matches with the same scope.
23. Select stories with no prior recorded export or with changed versions.
24. Preview selected story and current report totals before downloading.

Default to the full feed. Preserve feed order, guard empty selection, invalidate stale manual links and update export history only for downloaded versions. Test subset selection, version changes, empty selection and actual downloaded HTML.

## Integration and acceptance

Implement A–C independently after this plan, D in parallel with them. Use separate files for tests, labels and styles. Review diffs and cross-feature interactions, run web tests and production build, then exercise browser flows at mobile and desktop widths and run repository CI where available. Keep test logs outside tracked files. Document discoverability and limitations in README. The follow-up extends the same scope to native Android and includes release verification.
