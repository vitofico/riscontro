"""Allocate a daily Android release name while keeping retries idempotent."""

import re
import subprocess
from datetime import datetime, timezone


def release_name(day, tags, head_tags):
    pattern = re.compile(r"v" + re.escape(day) + r"\.([1-9][0-9]*)")
    existing = [tag for tag in head_tags if pattern.fullmatch(tag)]
    if len(existing) > 1:
        raise ValueError("Multiple Android releases point to HEAD")
    if existing:
        return existing[0][1:]
    runs = (int(m[1]) for tag in tags if (m := pattern.fullmatch(tag)))
    return f"{day}.{max(runs, default=0) + 1}"


def git(*args):
    return subprocess.check_output(["git", *args], text=True).strip()


if __name__ == "__main__":
    timestamp = int(git("show", "-s", "--format=%ct", "HEAD"))
    day = datetime.fromtimestamp(timestamp, timezone.utc).strftime("%Y.%m.%d")
    tags = git("tag", "--list", f"v{day}.*").splitlines()
    head_tags = git("tag", "--points-at", "HEAD").splitlines()
    print(release_name(day, tags, head_tags))
