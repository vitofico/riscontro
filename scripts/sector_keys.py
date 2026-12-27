"""Generate client sector keys from the English slot of server labels."""
import json
from pathlib import Path
import re
import sys

source = Path("src/markets.rs").read_text()
groups = [source.split("pub fn labels(self)", 1)[1].split("fn questions", 1)[0],
          source.split("pub const SUBSECTORS", 1)[1].split("pub fn subsectors", 1)[0]]
keys = []
for group in groups:
    for block in re.findall(r'\[([^\[\]]+)\]', group):
        labels = re.findall(r'"([^"]+)"', block)
        if labels:
            assert len(labels) == 5, labels
            keys.append(labels[2])
assert len(keys) >= 10 and len(set(keys)) == len(keys)
values = ", ".join(json.dumps(key) for key in keys)
for path, prefix, suffix in [
    ("web/src/editionFilter.ts", "const sectors = new Set([", "]);"),
    ("android/app/src/main/java/io/theficos/riscontro/EditionFilters.kt", "private val marketSectors = setOf(", ")"),
]:
    file = Path(path)
    text = file.read_text()
    start = text.index(prefix) + len(prefix)
    expected = text[:start] + values + text[text.index(suffix, start):]
    if "--write" in sys.argv:
        file.write_text(expected)
    elif expected != text:
        sys.exit("Run python3 scripts/sector_keys.py --write and review " + path)
