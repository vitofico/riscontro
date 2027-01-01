"""Check the local recipe or write one for a newer verified GitHub release."""

import argparse
import hashlib
from pathlib import Path
import re
import subprocess

ROOT = Path(__file__).resolve().parents[1]
APP = "io.theficos.riscontro"
RECIPE = ROOT / "distribution/fdroid/metadata" / f"{APP}.yml"


def run(*args):
    return subprocess.check_output(args, cwd=ROOT, text=True).strip()


def require(condition, message):
    if not condition:
        raise SystemExit(message)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("assets", type=Path, help="directory with the signed APK and .sha256")
    parser.add_argument("--output", type=Path, help="new candidate file, outside the checkout")
    args = parser.parse_args()
    apk = (args.assets / "app-release.apk").resolve()
    digest = hashlib.sha256(apk.read_bytes()).hexdigest()
    require(apk.with_suffix(".apk.sha256").read_text().split() == [digest, apk.name],
            "Unexpected release checksum")

    certs = run("apksigner", "verify", "--print-certs", apk)
    workflow = (ROOT / ".github/workflows/android.yml").read_text()
    expected = re.findall(r"^ +CERT: ([0-9a-f]{64})$", workflow, re.M)
    require(len(expected) == 1 and re.findall(
        r"^Signer #\d+ certificate SHA-256 digest: (\S+)$", certs, re.M) == expected,
        "Release signer differs from Android CI")
    recipe = RECIPE.read_text()
    require(f"AllowedAPKSigningKeys: {expected[0]}" in recipe.splitlines(),
            "Recipe does not pin the release signer")

    package = run("aapt", "dump", "badging", apk)
    match = re.match(rf"package: name='{re.escape(APP)}' versionCode='(\d+)' "
                     r"versionName='(\d{4}\.\d{2}\.\d{2}\.[1-9]\d*)' ", package)
    require(match and "application-debuggable" not in package, "Unexpected APK identity or build type")
    code, version = match.groups()
    require(run("git", "rev-parse", "--is-shallow-repository") == "false",
            "The release code requires full Git history")
    commit = run("git", "rev-parse", "--verify", f"refs/tags/v{version}^{{commit}}")
    require(run("git", "rev-list", "--first-parent", "--count", commit) == code,
            "Release code differs from tagged first-parent count")

    # The original bootstrap release predates publication of F-Droid tags.
    if int(code) > 83:
        marker = run("git", "rev-parse", "--verify", f"refs/tags/fdroid/{version}/{code}^{{commit}}")
        require(marker == commit, "F-Droid tag differs from the signed release source")

    candidate = recipe
    for field, value in [("  - versionName", version), ("    versionCode", code),
                         ("    commit", commit), ("CurrentVersion", version),
                         ("CurrentVersionCode", code)]:
        candidate, count = re.subn(rf"^{field}: \S+$", f"{field}: {value}", candidate, flags=re.M)
        require(count == 1, f"Expected exactly one {field.strip()}")

    if args.output:
        require(not args.output.resolve().is_relative_to(ROOT), "Choose a file outside the checkout")
        with args.output.open("x") as output:
            output.write(candidate)
    else:
        require(candidate == recipe, "Recipe differs from the verified release")
    print(f"{APP} {version} ({code}) {commit} APK SHA-256 {digest}")


if __name__ == "__main__":
    main()
