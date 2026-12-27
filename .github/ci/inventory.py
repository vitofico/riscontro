"""Review every opt-in test. Database selectors are read from CI itself."""
from pathlib import Path
import json
import re
import sys

here = Path(__file__).parent
manual = json.loads((here / "manual-tests.json").read_text())
selectors = re.findall(r"cargo test --locked (\w+) -- --ignored", (here / "test.sh").read_text())
names = {line.removesuffix(": test") for line in sys.stdin.read().splitlines() if line.endswith(": test")}
selected = {name for name in names if any(q in name for q in selectors)}
if not selected or (names - selected) != set(manual):
    sys.exit("Review ignored test inventory " + str(sorted((names - selected) ^ set(manual))))
print("Ignored tests", len(names), "covered by SQL suites", len(selected), "manual", len(manual))
