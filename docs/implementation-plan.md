# Riscontro implementation plan

## Release order

1. Ship account migration independently. Preserve the existing reader and budget, rehearse identity linking on an isolated database, verify both sign-in methods, then enable Authentik. Keep local recovery access.
2. Ship the Rust and web reader improvements against the existing edition format. Add fields and routes compatibly. Keep the prior image and a database backup available.
3. Build and verify Android separately. Require a real device or emulator sign-in and offline walkthrough before distribution. Keep signing keys outside the repository.

## Parallel work

| Area | Work | Acceptance |
| --- | --- | --- |
| Rust | Improve multilingual clustering, thread continuity and grounded comparisons. Add source management and mobile sign-in. | Shared names alone cannot merge unrelated reports. Every comparison points to evidence. Reader settings are isolated. |
| Web | Add a daily briefing, follow-up inbox, timeline navigation, comparison and recommendation explanations, source controls, budget details and offline reading. | Italian, Spanish and English work on phone and desktop. Preserve discovery slots and keep behavioural data local. Switching accounts hides the previous reader's data. |
| Android | Native Compose app with server selection, local and browser sign-in, editions, evidence, follows, saves, progress, Room storage and background updates. | Two devices share account state, offline reads survive restarts, sign-out clears private access and notifications respect device permissions. |

## Verification and release

- Keep local coding separate from execution. Capture a baseline for the pending authentication changes before feature work.
- Exercise PostgreSQL migration, OIDC, account isolation, password recovery, production web assets, browser flows, Svincolo routing and the container image first.
- Check feature fixtures, multilingual regressions, budget ceilings, source filtering and offline isolation. Compile, lint and run Android tests and device flows separately.
- Publish only verified snapshots as squashed commits or PRs. Verify CI and the image digest before deployment. Check readiness, HTTPS, account continuity and news refresh. Roll back on regressions. Record unverified features separately.

## Handoff for verification

Implementation is local. All release gates remain open until the corresponding checks run.

- Use the account-only snapshot for the first release. See [authentication](authentication.md) and [operations](operations.md). Keep deployment-specific identity details and migration fixtures outside the public repository.
- The server supports an operator-supplied [feed file](sources.md). Reader filters affect the edition and model evidence. Recheck that disabling an outlet removes its social posts, its lead text and any earlier claims that cited it.
- Test international coverage with Italian and Spanish pins, a country with no stories, a fresh follow-up and a changed report that sorts before the previous lead. Verify all language editions resolve the same event IDs. Review the actual reports behind sample matches.
- Check keyboard navigation, narrow layouts, offline HTML downloads, sync conflict handling, source toggles and a zero budget. Compare the displayed cache count with an explicit repeated request.
- Follow the [Android device walkthrough](../android/README.md). Check browser sign-in cancellation, revoked sessions, offline changes, notifications, dark mode and a second account. Verify a quick swipe has no effect on learning and a paused reader records no new interests.

## Additional release checks

- Inspect Edicola, Riviera, Vespro, Fondale and both Aegean variants in Italian, Spanish and English. Exercise the system appearance switch, OLED mode, login, article view, desktop keyboard and small screens. Confirm that switching palettes preserves text settings.
- Check time-limited briefings with sparse coverage, corrected stories and different country pins. Check the source links for distinctive numbers. Only describe differences in the evidence supplied.
- Rehearse HTTP revalidation, vector reuse, changes of embedding model, unchanged refreshes, material corrections, concurrent requests and UTC spending cutoffs. Leave optional monetary ceilings unset on installations without verified cost bounds.
- Ask the same question about Italy and Spain in each language. Check each citation, repeated requests, disabled outlets, stale selections and no-match responses. Confirm that two unrelated events cannot establish an agreement.
- Sync a watched name with accents between devices. Confirm that pausing learning preserves explicit follows. Check offline playback without a local voice, language changes, quiet hours, notification deduplication and sign-out.
- Exercise conditional edition requests after profile, budget, language and account changes. A different reader must never receive 304 for another reader's ETag.
- Follow the [publisher review](feed-review.md) before enabling any new source. Review free access and reuse terms, inspect the parsed output and keep institutional statements separate from independent reporting.
