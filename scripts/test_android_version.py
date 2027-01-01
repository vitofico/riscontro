from pathlib import Path
import re
import subprocess
import tempfile
import textwrap
import unittest

from android_version import release_name


class ReleaseNameTest(unittest.TestCase):
    def test_numeric_sequence_and_reset(self):
        tags = ["v2026.12.24.99", "v2026.12.25.9", "v2026.12.25.12", "v2026.12.25.13-rc"]
        self.assertEqual(release_name("2026.12.25", tags, []), "2026.12.25.13")
        self.assertEqual(release_name("2026.12.26", tags, []), "2026.12.26.1")

    def test_retry_reuses_published_version(self):
        tags = ["v2026.12.25.22", "v2026.12.25.23"]
        self.assertEqual(release_name("2026.12.25", tags, tags[:1]), "2026.12.25.22")
        with self.assertRaises(ValueError):
            release_name("2026.12.25", tags, tags)


class FDroidUpdatesTest(unittest.TestCase):
    root = Path(__file__).resolve().parents[1]

    def test_only_stable_markers_supply_both_gradle_properties(self):
        recipe = (self.root / "distribution/fdroid/metadata/io.theficos.riscontro.yml").read_text()
        self.assertIn("AutoUpdateMode: Version\n", recipe)
        tags = re.search(r"^UpdateCheckMode: Tags (.+)$", recipe, re.M)[1]
        data = re.search(r"^UpdateCheckData: '(.+)'$", recipe, re.M)[1]
        code_file, code, name_file, name = data.split("|")
        self.assertEqual((code_file, name_file), ("", ""))
        marker = "fdroid/2027.01.01.12/107"
        self.assertRegex(marker, tags)
        self.assertEqual(re.search(code, marker)[1], "107")
        self.assertEqual(re.search(name, marker)[1], "2027.01.01.12")
        self.assertIn("releaseCode=$$VERCODE$$", recipe)
        self.assertIn("releaseName=$$VERSION$$", recipe)
        for tag in ["v2027.01.01.12", marker + "-rc", "fdroid/2027.01.01.12/0", "fdroid/2027.01.01/107"]:
            self.assertNotRegex(tag, tags)
        self.assertEqual(release_name("2027.01.01", [marker], [marker]), "2027.01.01.1")

    def test_publish_is_create_only_and_requires_the_verified_apk(self):
        workflow = (self.root / ".github/workflows/android.yml").read_text()
        step = workflow.split("- name: Mark the published source for F-Droid updates\n")[1]
        command = textwrap.dedent(step.split("run: |\n", 1)[1].split("\n      - ", 1)[0])
        stub = r"""
            GITHUB_REPOSITORY=example/app GITHUB_SHA=abc VERSION=2027.01.01.12 CODE=107
            gh() {
              case "$1 $2" in
                "api repos/example/app/git/ref/tags/v$VERSION") echo abc ;;
                "release view") echo '{"isDraft":false,"isPrerelease":false}' ;;
                "release download") cp -R assets published ;;
                "api repos/example/app/git/matching-refs/tags/fdroid/$VERSION/$CODE")
                  if test -f marker; then cat marker; fi ;;
                "api repos/example/app/git/refs")
                  test "$4" = "ref=refs/tags/fdroid/$VERSION/$CODE" && test "$6" = "sha=abc" || return 1
                  echo abc >> marker ;;
                "api repos/example/app/git/ref/tags/fdroid/$VERSION/$CODE") cat marker ;;
                *) return 1 ;;
              esac
            }
        """
        for existing, asset, expected in [(None, "apk", True), ("abc", "apk", True),
                                           ("other", "apk", False), (None, "wrong", False)]:
            with self.subTest(existing=existing, asset=asset), tempfile.TemporaryDirectory() as tmp:
                root = Path(tmp)
                (root / "assets").mkdir()
                for directory in (root, root / "assets"):
                    (directory / "app-release.apk.sha256").write_text("checksum")
                    (directory / "app-release.apk").write_text("apk" if directory == root else asset)
                marker = root / "marker"
                if existing:
                    marker.write_text(existing + "\n")
                result = subprocess.run(["bash", "-c", stub + command], cwd=root,
                                        capture_output=True, text=True)
                self.assertEqual(result.returncode == 0, expected, result.stderr)
                if expected or existing:
                    self.assertEqual(marker.read_text(), (existing or "abc") + "\n")
                else:
                    self.assertFalse(marker.exists())
