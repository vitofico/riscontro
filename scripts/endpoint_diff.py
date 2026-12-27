"""Review catalogue changes between a PR merge commit and its first parent."""
from pathlib import Path
import json
import sys
from urllib.parse import urlsplit
from publisher_report import changes


def read(path):
    return [dict(feed, endpoint=feed["url"], publisher=urlsplit(feed["url"]).hostname)
            for feed in json.loads(Path(path).read_text())]


if __name__ == "__main__":
    print("### Feed inventory")
    for section, urls in changes(read(sys.argv[1]),read(sys.argv[2])).items():
        print(f"- {section.title()} ({len(urls)})")
        for url in urls:
            print("  - " + chr(96) + url.replace(chr(96),"%60").replace(chr(10),"%0A") + chr(96))
