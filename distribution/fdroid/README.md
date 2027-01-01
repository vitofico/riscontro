# Riscontro on F-Droid

Local preparation only. The [build recipe](metadata/io.theficos.riscontro.yml)
targets the [published Android release](https://github.com/vitofico/riscontro/releases/tag/v2027.01.01.1).
That tag predates the [Fastlane listing](../../fastlane/metadata/android).
Use a future release containing the listing for inclusion. Keep the listing,
screenshots and tooling upstream. Only the single verified YAML file belongs
in fdroiddata.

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

## Verify or refresh the recipe

Use a full Git checkout with release tags, Python 3.9+, JDK 17 and Android
Build Tools 34.0.0 on PATH. From the repository root, verify the pinned release
with the following commands.

```sh
assets=$(mktemp -d)
gh release download v2027.01.01.1 -R vitofico/riscontro -D "$assets" -p 'app-release.apk*'
python3 scripts/fdroid-handoff.py "$assets"
```

For a newer release, download its two assets into a fresh directory and run
the helper with `--output "$assets/io.theficos.riscontro.yml"`. Review the
new file against the checked-in recipe. The helper verifies the checksum,
signer, package, tag and first-parent count. It cannot establish build
reproducibility. Run the F-Droid checks for every candidate.

Android CI allocates the name from the UTC day and release sequence and uses
the commit's first-parent count for the code. The checked-in Gradle defaults
are development values. Tag scanning alone cannot recover both, so updates
are manual. Keep the full commit hash, one build and the upstream signing key.
The recipe disables Gradle build cache reuse because a cached R8 result
produced a different DEX and baseline profile in local verification.

Copy the candidate into the metadata directory of a disposable fdroiddata
checkout. Use the Gradle version in the tagged wrapper (8.10.2 for code 83).
Run these there, replacing the version code and using the downloaded APK.

```sh
fdroid lint --format io.theficos.riscontro
fdroid scanner -e "$assets/app-release.apk"
fdroid scanner -e io.theficos.riscontro:83
fdroid build --test io.theficos.riscontro:83
```

Check the log for both a successful reference binary comparison and an allowed
signer. The build command can return zero even after a failed build.
For code 83 the signed APK SHA-256 is
`3f51abee6779ac7112037694b2c03387972c494e7d818cbd3539f8b740ac4032`.

## Listing assets

Maintain the title, summary, full description and version-code changelog in
all five locales. The English listing uses the existing 512 px mark from
`web/public/riscontro-512.png`. The four screenshots show Today, Sources,
Explore and Briefing in the native debug reader with fictional data. The
fixture excludes system bars and never needs a real account.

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
for i in 1 2 3 4; do
  adb exec-out run-as io.theficos.riscontro cat "cache/$i.png" > "$work/$i.png"
done
```
