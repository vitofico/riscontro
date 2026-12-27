"""Forward one suite to the console. Only fixed diagnostic codes reach artifacts."""
from collections import Counter
import json
import os
from pathlib import Path
import re
import sys

suite = sys.argv[1]
assert re.fullmatch(r"[a-z-]+", suite)
rules = {
    "timeout": r"timed? ?out|timeout",
    "browser": r"browserType|playwright|target closed",
    "assertion": r"assertion|assert_eq|expected .*received",
    "postgres": r"postgres|psql:",
    "connection": r"ECONNREFUSED|connection refused|connection closed",
    "typescript": r"error TS[0-9]+",
    "compilation": r"could not compile|error\[E[0-9]+\]",
    "test": r"failed|failure|panicked",
    "readiness": r"readiness exhausted",
}
patterns = [(key,re.compile(pattern,re.I)) for key,pattern in rules.items()]
counts = Counter()
events = []
lines = 0
for lines, raw in enumerate(sys.stdin.buffer, 1):
    sys.stdout.buffer.write(raw)
    sys.stdout.buffer.flush()
    line = raw[:4096].decode("utf-8","replace")
    for key, pattern in patterns:
        if pattern.search(line):
            counts[key] += 1
            events.append([lines,key])
            del events[:-32]
if os.getenv("RISCONTRO_CI_REPORT"):
    path = Path(os.environ["RISCONTRO_CI_REPORT"]) / (suite+".log.json")
    path.write_text(json.dumps(dict(suite=suite,lines=lines,signals=counts,recent=events)))
