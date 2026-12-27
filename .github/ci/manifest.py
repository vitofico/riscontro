"""Collect package names and exact release versions from the verified image."""
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys
import tomllib

image, revision = sys.argv[1:]
def run(entry, *args):
    return subprocess.check_output(["docker", "run", "--rm", "--network=none", "--read-only",
        "--entrypoint", entry, image, *args], text=True)
build = json.loads(run("/usr/local/bin/riscontro", "--version"))
assert build["revision"] == revision
assert build["catalogue_sha256"] == hashlib.sha256(Path("sources.json").read_bytes()).hexdigest()
build["image"] = image
build["parents"] = re.findall(r"^FROM .*?([^ ]+@sha256:[a-f0-9]{64})", Path("Dockerfile").read_text(), re.M)
assert len(build["parents"]) == 3
build["python"] = json.loads(run("python", "-c", "import importlib.metadata as m,json;print(json.dumps({d.name:d.version for d in m.distributions()}))"))
build["os_packages"] = run("dpkg-query", "-W").splitlines()
with open("Cargo.lock","rb") as lock:
    build["rust_lock"] = [{"name":p["name"],"version":p["version"]} for p in tomllib.load(lock)["package"]]
print(json.dumps(build, indent=2, sort_keys=True))
