"""Generate a usage review queue from local catalogue and operator decisions."""
import argparse
import csv
from datetime import date
import json
from pathlib import Path
import sys
from urllib.parse import urlsplit

ROOT = Path(__file__).resolve().parents[1]
USES = ("summary", "translation", "inference", "embedding", "offlineExport")


# Channel metadata checked against the publisher feeds on 2026-12-27.
SECTIONS = {1:"Foreign exchange",11:"Commodities",25:"Stocks",95:"Economic indicators",
            301:"Cryptocurrency",356:"Companies",1062:"Earnings"}


def inventory(feeds, candidates, decisions, mode):
    for feed in feeds:
        url = feed["url"]
        host = urlsplit(url).hostname
        section = ""
        if host == "it.investing.com" and url.startswith("https://it.investing.com/rss/news_"):
            section = SECTIONS.get(int(url.split("_")[-1].split(".")[0]), "")
        matches = [c["id"] for c in candidates if not feed.get("social")
                   and c["lang"] == feed["lang"] and c["kind"] == feed.get("kind", "news")
                   and (host == c["domain"] or host.endswith("." + c["domain"]))]
        collection = ("social" if feed.get("social") else "excerpt" if feed.get("excerpt")
                      else "summary" if feed.get("summary") else "headline")
        record = decisions.get(url, {})
        reviewed = record.get("date", "")
        if reviewed:
            date.fromisoformat(reviewed)
        basis = record.get("evidence", "")
        current = bool(reviewed and basis.strip() and record.get("reviewer", "").strip()
                       and record.get("language") == feed["lang"] and record.get("mode") == mode
                       and record.get("collection") == collection
                       and record.get("outlet") == feed["outlet"])
        row = dict(publisher=host.removeprefix("www."), section=section, outlet=feed["outlet"], language=feed["lang"], endpoint=url,
                   candidates=" ".join(matches), collection=collection, mode=mode,
                   reviewed=reviewed, evidence=basis)
        for use in USES:
            decision = record.get(use)
            row[use] = decision if current and decision in ("allow", "deny") else "review"
        # A later translation review must not refresh an older inference decision.
        for use in USES:
            item = record.get("reviews", {}).get(use)
            when, source, editor = reviewed, basis, record.get("reviewer", "")
            if item is not None:
                when, source, editor = (item.get(k, "").strip() for k in ("date","evidence","reviewer"))
                scoped = (record.get("mode") == mode and record.get("collection") == collection
                          and record.get("outlet") == feed["outlet"] and record.get("language") == feed["lang"])
                accepted = (scoped and source and editor and when and date.fromisoformat(when) <= date.today()
                            and item.get("decision") in {"allow","deny"})
                row[use] = item["decision"] if accepted else "review"
            if when and date.fromisoformat(when) > date.today():
                row[use] = "review"
            row[use+"Reviewed"],row[use+"Evidence"],row[use+"Reviewer"] = when,source,editor
        row["pending"] = " ".join(use for use in USES if row[use] == "review")
        yield row


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--mode", choices=["private", "hosted"], default="private")
    parser.add_argument("--decisions", type=Path)
    parser.add_argument("--pending", action="store_true")
    parser.add_argument("--require-reviewed", action="store_true")
    args = parser.parse_args()
    feeds = json.loads((ROOT / "sources.json").read_text())
    candidates = json.loads((ROOT / "scripts/feed-candidates.json").read_text())
    decisions = json.loads(args.decisions.read_text()) if args.decisions else {}
    rows = list(inventory(feeds, candidates, decisions, args.mode))
    writer = csv.DictWriter(sys.stdout, fieldnames=rows[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(r for r in rows if not args.pending or r["pending"])
    if args.require_reviewed and any(r["pending"] for r in rows):
        sys.exit("Unreviewed transformations remain")


if __name__ == "__main__":
    main()
