"""Derive conservative batch targets from completed, sequential router requests."""
from collections import defaultdict
from math import ceil
import json
import re
import sys


def plan(lines, deadline_ms=90000, reserve_ms=10000, minimum=20):
    if not 0 <= reserve_ms < deadline_ms or minimum < 1:
        raise ValueError("Invalid budget")
    times = defaultdict(list)
    for line in lines:
        match = re.fullmatch(r"Vector request titles=(\d+) bytes=\d+ elapsed_ms=(\d+)", line.strip())
        if match:
            size, elapsed = map(int, match.groups())
            if 1 <= size <= 12:
                times[size].append(max(elapsed, 1))
    candidates = []
    for size, data in sorted(times.items()):
        p95 = sorted(data)[ceil(len(data) * .95)-1]
        target = size * ((deadline_ms-reserve_ms)//p95) if len(data)>=minimum and p95<30000 else None
        candidates.append(dict(batch=size,samples=len(data),p95_ms=p95,target_titles=target))
    eligible = [r for r in candidates if r["target_titles"]]
    return dict(samples=candidates, deadline_ms=deadline_ms,reserve_ms=reserve_ms,
                recommended=max(eligible,key=lambda r:r["target_titles"],default=None))


if __name__=="__main__":
    print(json.dumps(plan(sys.stdin),indent=2))
