# Riscontro for Android

Native Kotlin and Jetpack Compose reader for Android 8 or later. [Install with Obtainium](https://apps.obtainium.imranr.dev/redirect?r=obtainium://add/https://github.com/vitofico/riscontro) or get `app-release.apk` from [GitHub Releases](https://github.com/vitofico/riscontro/releases/latest).

The application ID is `io.theficos.riscontro`. The release certificate SHA-256 fingerprint is `a9b32251a0380ccaf5e2a8eb27f8acee2a4ea0f0a477837842243be997ac2d77`. Check it with Android SDK Build Tools and verify the checksum alongside the APK.

```sh
sha256sum -c app-release.apk.sha256
apksigner verify --print-certs app-release.apk
```

Debug builds have a different signature. Preserve any local data before uninstalling a debug build.

For F-Droid preparation, see the [build recipe, verification steps and listing assets](../distribution/fdroid/README.md).

## Publishing

Android source changes on main trigger testing and publication. Workflow-only changes test both variants without releasing a duplicate APK. Manual runs on main can still publish. Release names use `YYYY.MM.DD.N`. The first release for each UTC commit date starts at 1. Later releases use the highest suffix for that date plus one, and retries reuse the existing tag. The first-parent commit count remains the Android version code. Keep main history append-only to keep updates increasing.

After publication, CI checks that the public APK and checksum match the signed files. It adds a lightweight tag named `fdroid/<versionName>/<versionCode>` to the same commit as the GitHub release. This lets F-Droid read both values without reconstructing the main branch history. Re-running publication can create a missing tag. An existing tag pointing elsewhere fails verification. Only the original `v` tag identifies the joint server release.

Release builds use R8 and resource shrinking. CI skips the Gradle build cache and maps the original ART profiles through R8 to keep independent builds reproducible. CI limits the unsigned universal APK to 3,900,000 bytes, below half the 7,943,483-byte baseline at c66de03. Release workflows retain the matching R8 mapping as the `android-mapping` artifact for 30 days to decode stack traces.

After tests, lint and assembly, a separate runner signs the universal APK using the repository secrets `RISCONTRO_KEYSTORE_B64` and `RISCONTRO_STORE_PASSWORD` with the PKCS12 alias `riscontro`. It checks the pinned certificate, package, version, release flags and alignment before publishing. Pull requests only build and test. Keep an encrypted backup of the original keystore for future updates.

## Development

Use JDK 17 and Android SDK 35. Point ANDROID_HOME or a private local.properties at the SDK. From this directory, the verification commands are

```sh
./gradlew --no-daemon :app:testDebugUnitTest :app:lintDebug :app:assembleDebug
./gradlew --no-daemon :app:connectedDebugAndroidTest
```

The second command requires an emulator or device. Use a disposable device profile. The instrumentation test exercises Android Keystore and Room with a dedicated test key and database. Do not distribute debug builds. Signing credentials belong outside the checkout.

## Sign in

Enter the hostname or HTTPS origin of your trusted Riscontro server. Check the displayed destination. Choose **Authentik** to continue in the browser or **Password** for a local account. If you already have a local profile, link your provider in the web account settings first unless the operator has migrated your identity. Public development guests are unsupported.

Some browsers show an extra confirmation when Android opens a link from another app. Continue with Authentik only if you just started sign-in on this device. The browser receives only the challenge. A random verifier remains encrypted in the app. A successful authorization returns a one-use code through `riscontro://auth/callback`. The app redeems it with the original verifier at the original HTTPS server. API calls refuse redirects. An expired session or a server revocation detected on refresh clears the local account.

## Reading and storage

- Today, Briefing and Saved are shortcuts. More opens Updates, Topics, Seven days, offline search, questions, Bluesky leads when available, and refresh. Reselect a section to return to its first story. Use Refresh in More or pull down to update the edition. Local search includes available archived saves and finds stories that contain every word, in any order. Put a phrase in double quotes to keep its words together.
- Open the original report directly below the story, or tap **Original reports** to inspect all coverage. If there are multiple reports, expand **Filter reports** to search titles and publications, filter by language or sort by time. The reader keeps the thread trail on rotation.

- Scroll down to hide the reader’s navigation bar while reading. Scroll up or use **Back to the top** to restore it. **Next story** follows the order of the current list. Related links open a separate thread, and Android Back returns to the previous article.
- If the story has only public reports and AI is available, select words from a headline, extract, original report or cited answer to **Explain** or **Ask** about the passage. Original text also offers **Translate** into the reading language. Edit the draft before sending it. Selection alone makes no request. Private, social and mixed-source stories retain plain text selection and copy.

- In **Saved**, choose stories, search by title or publication and include or exclude the matches. **Only new or updated stories** uses the last 500 saved versions recorded on this device. Choose **Export HTML** and a destination in the system file picker. The suggested name carries the date. If an export fails, the app removes the empty file it created. Exports remain readable after sign-out. The app clears its encrypted export history on sign-out.
- Open the HTML file in a browser to jump to a day, publication, source language, correction, dispute or open question. The file counts distinct reports, including cited history. The selection preview counts current reports only.
- Open the listening queue to choose an installed local voice for each language with multiple voices. Estimated time left updates between passages. Select a transcript passage to play from there. Change the speed while paused to continue from the same passage. The device remembers speed, voices and speech engine until you sign out. The screen stays on while a story plays.
- Filter Bluesky leads by account, feed language or available story links. Sorting by date and resetting the filters leave your edition preferences unchanged.


- In **Today**, open **Filters** to see the last successful sync, choose the order or filter stories. Older sync times and sync failures remain visible when filters are closed. Turn on **Only 2+ reporting sources** to hide stories with fewer than two distinct reporting origins. Turn it off to see all stories again. Under **Settings → Coverage and order**, **Multiple sources first** prioritizes these stories on this device while keeping today’s live coverage ahead of older articles. In chronological mode, the preference breaks ties within a day. Reprints of one agency report count once. Institutional statements, social posts and unknown sources do not count.

- On first launch and for accounts without a language preference, Riscontro chooses the first supported Android language, falling back to English. Under **Settings → Reading language**, choose English, French, German, Italian or Spanish to sync a preference with the account. **Use device language** follows Android on this device only. Updating the downloaded edition requires a connection.
- Story cards include a summary even in compact mode. When a summary is missing, a labeled excerpt from an available report can supply context. Open the article to check original reports in their published language.
- Search **Settings** for individual sections. Appearance and notifications apply to this device. Coverage and reading preferences save automatically. Adjust the daily AI allowance or news outlets and select **Save** in that section. Closing settings with unsaved edits offers a choice to keep editing or discard them.
- Pin Italy, Spain, the European Union or world coverage, filter sources and optionally enable follow-up notifications. The app shows cited comparisons and lets you ask about the timeline. Reader-supplied AI tokens are held in memory for one submission.
- **Explore further** shows the cost before you request a reading. For a personal-feed story on a managed account, one tap finds public coverage and uses one request if the server confirms enough evidence. The info button offers a free search. Older servers without this check keep the preview step. Choose brief, standard or extended coverage in **Reading options**. The length depends on the evidence available. Open the contextual sections after the main article for more detail. Tap a numbered reference to inspect a supporting passage when available. **Sources** brings together the cited reports, originals, comparison, keyword search and reading tools. If there is too little material to generate a reading, no AI request is charged. Web search starts enabled. Switch it off for a reading based only on the available reports. Use **Ask a question** to write your own. When AI is unavailable, you can still look for public coverage online.
- The latest edition and up to 100 saved stories that leave it are available locally. Archived stories retain their original edition language. Opening an original goes to the publisher. AI calls, account changes and fresh news need a connection.
- Open Today to read the encrypted edition immediately, even offline. Android checks for updates roughly every 30 minutes when connected and the battery is not low. Android can delay that work. Opening a stale edition also triggers a quiet check. This works with notifications off and makes no AI requests.
- On opening Today, a quick check can update the page automatically until you start interacting. Later changes wait behind the new stories button in the header or appear on the next visit. An open article stays in place. The first download and manual refresh still show progress.
- Use **Filters** to narrow the feed. Once you finish a story, **All** and **Unread** show counts for the current selection. Updated and unfinished stories count as unread. Tap **Continue reading** to jump to the latest unfinished story or use the story menu to save or hide an item. Other lists offer the same menu without hiding.
- Pull down at the top of a news list to refresh. TalkBack users can choose the refresh action on the list. When a multi-source story cannot be compared by AI, **Compare sources** opens the available headlines and previews on the device.
- **✓ Read** appears when the end of the current text is visible, with no timer. This includes the known steps of the event. **Mark unread** reverses completion. New steps and corrections can still appear after an offline visit. Open **Event connections** to follow the timeline and expand the reporting origins for each step.
- Saves, follows, reading progress, pins and language changes queue offline. Refresh retries them against the latest profile revision. Reader interest weights use active story time on this device. A story passed over receives a small negative weight only after at least 65% of its card was visible for 2.5 seconds, you scrolled past it and you opened something else. Saved, read and followed stories are exempt. Pause learning under **Settings → Coverage and order**. The ranking reserves opportunities for discovery.
- Enabling notifications schedules network-connected checks through WorkManager approximately every three hours, subject to Android scheduling. Notifications omit headlines. Background checks never request AI generation.
- The device holds one active account. Android Keystore protects the encrypted Room snapshot, including the session, offline editions and queued changes. Signing out clears these, including unsent changes. If server sign-out fails, revoke the session in the web app. Signing out leaves the Authentik browser session active.

## Device walkthrough

1. Test local login, direct Authentik login, cancellation and expired callbacks against a trusted staging origin. Verify both logins lead to the same linked reader and budget.
2. Exercise portrait, landscape, large screens, dark mode and all languages. Open a comparison, inspect sources, ask about earlier coverage and follow a story.
3. Disable networking, mark a story saved and restart. Make an independent change on the web, reconnect and refresh. Check both edits survived and the daily budget did not change.
4. Check notification permission denial, updates on a followed thread and sign-out while disconnected. Sign in with a second account and verify the first reader’s content and pending actions are absent.

## Appearance and daily reading

Open Appearance from sign-in or Settings. The defaults are Edicola by day and Vespro by night. Choose Riviera, Fondale or either Aegean variant independently. Use Aegean day and night selects both variants and follows the device without changing type or spacing. System follows device appearance. OLED keeps the night accent and switches the canvas to black. Typeface, size, column width and list density are device settings that survive sign-out. Android font scaling remains active.

Briefing picks unread and revised stories from your pinned regions, international coverage, followed topics and discovery. Choose a 5, 10 or 20 minute reading window. Estimates cover in-app text only. Briefing resumes from your last recorded reading day and includes revisions to older stories. On a first visit or with history paused it starts with today. The selection uses the available edition without an AI request.

During device verification, exercise independent day and night choices, Aegean in both modes, OLED, large text, narrow columns and TalkBack. Open stories in a five-minute briefing and confirm that marking them read leaves the current selection stable.

## Topics, updates and audio

- Follow a person, institution, topic or phrase from Topics. Up to 30 terms sync through your profile. Matching ignores capitalization, accents and punctuation, but respects whole words and their order. Add translations separately. Under **Options**, choose a region or pick the date on which a paused topic resumes. These alerts coexist with following individual story threads.
- Updates can be grouped into a single optional notification. It opens the inbox and shows only a count. Local quiet hours default to 22:00–08:00 and can be changed or switched off in Settings. The next eligible WorkManager run collects pending updates. Delivery is approximate.
- Seven days shows the last seven calendar dates present in the rolling edition, including already read stories. Briefing and Seven days offer foreground audio. Riscontro asks the system TTS engine for installed voices that declare offline support. An AI overview uses your edition language. A translated headline uses the language indicated by the edition. For missing local voices, install them in Android settings or explicitly skip the affected articles. There is no cloud speech fallback. Choose a trusted system engine. Leaving the view, switching accounts or putting the app in the background stops playback.
- Ask across stories uses the same server-side allowance and route as individual questions. Answers stay in memory and include expandable source references. Institutional releases carry their own label.
- Conditional edition refreshes reuse the encrypted snapshot for a matching server validator, language and session. Changes to sources, budgets or local comparisons invalidate the validator.

During device verification, exercise offline narration, missing voices, multiple languages and interruption. Verify overnight silence, grouped alerts after waking, local and remote topic edits, source removal, conditional refreshes and answer isolation on logout.

## Joint releases

When both builds ship from the same source, the Joint release workflow adds
the APK version (without `v`) to the Riscontro server image. It checks that this
tag resolves to the same digest as the source SHA. Independent builds need
no matching release. Deploy by digest. To retry pairing, run Joint release
on main with the full server source SHA.
