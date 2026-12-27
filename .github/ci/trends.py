"""Compare downloaded suite-results folders from successful test jobs."""
from collections import defaultdict
import json
from pathlib import Path
from statistics import median
import sys

REQUIRED = {"live", "signin", "appearance", "catalogue", "oidc", "ask", "reader", "local-auth"}


def trends(folders, threshold=10):
    samples = defaultdict(list)
    accepted = 0
    for folder in dict.fromkeys(folders):
        if not all((folder / (name + ".json")).is_file() and
                   json.loads((folder / (name + ".json")).read_text())["status"] == 0
                   for name in REQUIRED):
            continue
        rows = [json.loads(p.read_text()) for p in folder.glob("*.timing.json")]
        if not rows or any(row["exit_code"] != 0 for row in rows):
            continue
        accepted += 1
        for row in rows:
            samples[row["suite"]].append(row["elapsed"])
    def summary(times):
        count = sum(t >= threshold for t in times)
        kind = ("insufficient" if len(times) < 3 else "recurring" if count >= 2
                else "isolated" if count else "normal")
        return dict(runs=len(times), slow=count, pattern=kind, median=median(times), maximum=max(times))
    return dict(successful=accepted, threshold_seconds=threshold,
                suites={k: summary(v) for k,v in sorted(samples.items())})


if __name__ == "__main__":
    print(json.dumps(trends(map(Path,sys.argv[1:])), indent=2))
