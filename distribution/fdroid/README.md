# Riscontro on F-Droid

The [recipe](metadata/io.theficos.riscontro.yml) starts with verified release
83. That tag predates the [Fastlane listing](../../fastlane/metadata/android).
Use the latest verified release for initial inclusion. Keep the listing,
screenshots and tooling upstream. Only the single verified YAML file belongs
in fdroiddata. This repository does not submit changes there.

## Automatic updates

After signing and publishing a stable APK, Android CI checks the public files
against the signed files and adds `fdroid/<versionName>/<versionCode>` to the
same commit as `v<versionName>`. Both identifiers come from the APK checks.
A retry can fill in a missing tag and cannot overwrite a conflicting tag.

F-Droid scans only these tags. The first capture in `UpdateCheckData` reads
the final path component as the code. The second reads the middle component
as the name. F-Droid resolves the tag to the source commit and substitutes
both values in the Gradle prebuild commands. GitHub continues serving the
APK under its original `v` tag. The version code still counts first-parent
commits. No separate version bump on main is needed.

In a disposable fdroiddata checkout, copy the checked-in YAML into `metadata/`
and run `fdroid checkupdates --auto --allow-dirty io.theficos.riscontro`.
Check the generated build against the current release. This only changes
the local copy. Once included, F-Droid runs its own update checks.

## What to review

Riscontro is a native Android reader for a [self-hosted server](../../README.md#get-started).
Sign in to a trusted HTTPS instance with a local account or Authentik.
The server is in this repository under the same AGPL-3.0-only license.

1. Open Today and follow an event across dates. Compare the number of
   publications with the number of independent reporting origins. Reprints
   of one wire report count once.
2. Open the sources, filter by language and compare original headlines.
   Use Explore to find other events connected by topic.
3. Save a story, go offline and search the downloaded edition. With a local
   voice installed, listen to a briefing.

Reading and following work without an AI service. The recipe declares
NonFreeNet because optional server features can send reporting and questions
to proprietary AI services. See [privacy](../../PRIVACY.md) for what leaves
the device and server.

Before any future submission, recheck the [inclusion policy](https://f-droid.org/en/docs/Inclusion_Policy/)
and current app inclusion template. The first public Android release was
[24 December 2026](https://github.com/vitofico/riscontro/releases/tag/v2026.12.24.4).
The six-month public development guideline points to 24 June 2027 using that
conservative baseline. Check for any applicable exception and document
continued maintenance and distinctive features.

## Verify the latest release for inclusion

Use a full Git checkout with release tags, Python 3.9+, JDK 17 and Android
Build Tools 34.0.0 on PATH. From the repository root, generate a one-build
candidate for the latest signed release.

```sh
git fetch origin main --tags
assets=$(mktemp -d)
gh release download -R vitofico/riscontro -D "$assets" -p 'app-release.apk*'
python3 scripts/fdroid-handoff.py "$assets" --output "$assets/io.theficos.riscontro.yml"
```

The helper verifies the checksum, signer, package, both tags and first-parent
count. Review the generated YAML against the update check. Keep one build,
the full source commit and the upstream signing key. The recipe disables
Gradle cache reuse because cached R8 output produced a different DEX and
baseline profile in local verification.

Copy the candidate into the metadata directory of a disposable fdroiddata
checkout. Use the Gradle version in the tagged wrapper and run the checks
there with the downloaded APK.

```sh
fdroid lint --format io.theficos.riscontro
fdroid scanner -e "$assets/app-release.apk"
fdroid scanner -e io.theficos.riscontro
fdroid build --test --latest io.theficos.riscontro
```

Check the log for both a successful reference binary comparison and an allowed
signer. The build command can return zero even after a failed build.

## Listing assets

Maintain the title, summary, full description and version-code changelog in
all five locales. The English listing uses the existing 512 px mark from
`web/public/riscontro-512.png`. The five screenshots show Today, the event map,
a connection with its two reports, the multilingual source list and the
evidence for the bridge closure. The native debug reader uses fictional
stories and an example comparison. The fixture excludes system bars and
needs no account, live server or model.

To recapture them, use a disposable API 35 Pixel 6 emulator in English with
default font and display settings. Set ANDROID_SERIAL to that emulator.
Run from the root of a clean checkout containing the fixture.

```sh
work=$(mktemp -d)
git archive HEAD android | tar -xf - -C "$work"
cp distribution/fdroid/ListingScreenshots.kt "$work/android/app/src/androidTest/java/io/theficos/riscontro/"
(
  cd "$work/android" || exit 1
  ./gradlew :app:installDebug :app:installDebugAndroidTest
)
adb shell am instrument -w -e class io.theficos.riscontro.ListingScreenshots \
  io.theficos.riscontro.test/androidx.test.runner.AndroidJUnitRunner
```

After the test reports success, extract the images and inspect each one
before replacing the files under `en-US/images/phoneScreenshots/`.

```sh
for i in 1 2 3 4 5; do
  adb exec-out run-as io.theficos.riscontro cat "cache/$i.png" > "$work/$i.png"
done
```
