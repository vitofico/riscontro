"""Offline helpers for the operator's discovery, review and publication steps."""
import argparse
from collections import Counter
from datetime import date, datetime, timezone
from hashlib import sha256
from html.parser import HTMLParser
import json
from pathlib import Path
import re
import sys
import unicodedata
from urllib.parse import urljoin, urlsplit

# This workflow exports headline-only feeds. All downstream uses enabled
# by the reader must be reviewed independently, even when snippets are off.
REQUIRED_USES = ("links", "headlineDisplay", "retention", "embedding",
                 "inference", "translation", "offlineExport", "attribution")
QUEUE = Path(__file__).with_name("feed-candidates.json")


def load(path):
    return json.loads(path.read_text(encoding="utf-8"))


def publisher_url(url, domain):
    if not isinstance(url, str) or not url or len(url) > 2048:
        return False
    if not url.isprintable() or any(c in url for c in (" ", "\\", "#")):
        return False
    try:
        parts = urlsplit(url)
        host = parts.hostname or ""
        return (
            parts.scheme == "https"
            and parts.username is None
            and parts.password is None
            and parts.port in (None, 443)
            and (host == domain or host.endswith("." + domain))
        )
    except ValueError:
        return False


class Discovery(HTMLParser):
    def __init__(self, publisher, page):
        super().__init__()
        self.publisher = publisher
        self.page = page
        self.base = None
        self.urls = []

    def handle_starttag(self, tag, attrs):
        values = {key: value or "" for key, value in attrs}
        href = values.get("href")
        if not href:
            return
        if tag == "base" and self.base is None:
            self.base = urljoin(self.page, href)
        if tag not in ("link", "a"):
            return
        rel = values.get("rel", "").lower().split()
        mime = values.get("type", "").split(";", 1)[0].strip().lower()
        advertised = "alternate" in rel and mime in ("application/rss+xml", "application/atom+xml")
        direct = tag == "a" and any(v in href.lower() for v in ("rss", "/feed", ".atom", ".xml"))
        if advertised or direct:
            self.urls.append(href)

    def candidates(self):
        domain = self.publisher["domain"]
        seen = set()
        for href in self.urls:
            url = urljoin(self.base or self.page, href)
            if publisher_url(url, domain) and url not in seen:
                seen.add(url)
                yield {
                    "publisher": self.publisher["id"],
                    "page": self.page,
                    "url": url,
                    "terms": "",
                    "freeAccess": False,
                    "approvedForUse": False,
                    "reviewedOn": "",
                    "uses": {field: False for field in (*REQUIRED_USES, "snippets")},
                }


def today():
    return datetime.now(timezone.utc).date().isoformat()


def feeds(rows, queue, approving=False):
    if not isinstance(rows, list) or not 1 <= len(rows) <= 32:
        raise ValueError("Select between one and 32 feeds")
    result, urls = [], set()
    for row in rows:
        publisher = queue[row["publisher"]]
        for field in ("page", "url"):
            if not publisher_url(row[field], publisher["domain"]):
                raise ValueError("Check the publisher domain and public HTTPS URLs")
        if row["url"] in urls:
            raise ValueError("Remove duplicate feed URLs")
        urls.add(row["url"])
        if approving and (
            not isinstance(row.get("uses"), dict)
            or not all(row["uses"].get(field) is True for field in REQUIRED_USES)
            or row["uses"].get("snippets") is not False
            or row.get("approvedForUse") is not True
            or row.get("freeAccess") is not True
            or row.get("reviewedOn") != today()
            or not publisher_url(row.get("terms"), publisher["domain"])
        ):
            raise ValueError("Incomplete free access or usage review for " + publisher["id"])
        fieldnames = ("outlet", "lang", "kind", "country")
        feed = {k: publisher[k] for k in fieldnames if k in publisher}
        result.append(dict(feed, url=row["url"]))
    return result


def encode(data):
    return (json.dumps(data, ensure_ascii=False, indent=2) + "\n").encode("utf-8")


def checked(data, report):
    checks = report["checks"]
    if (
        report["date"] != today()
        or report["sha256"] != sha256(encode(data)).hexdigest()
        or len(checks) != len(data)
        or not all(
            row["index"] == i and row["status"] == "usable" and row["recent"] > 0
            for i, row in enumerate(checks)
        )
    ):
        raise ValueError("Obtain a fresh successful feed-review report for this exact list")


# Heuristics for measuring coverage, never used to assign story labels.
DESKS = {
    "Italy chambers": ("IT", ("manovra", "senato", "camera", "parlamento", "italian parliament")),
    "Spain chambers/executive": ("ES", ("congreso", "diputados", "gobierno", "moncloa", "spanish parliament")),
    "Madrid healthcare/contracts": ("ES", ("madrid", "ayuso"), ("sanidad", "salud", "contrato", "quiron")),
    "Catalonia justice": ("ES", ("cataluna", "catalunya", "badalona", "barcelona"), ("juez", "jueza", "justicia", "tribunal")),
    "Spain oversight": ("ES", ("tribunal de cuentas", "auditoria", "fiscalizacion")),
    "EU regulation": ("EU", ("commission", "commissione", "comision", "regulation", "regolamento", "reglamento", "cese", "eesc")),
    "Andes and Mexico": (None, ("peru", "ecuador", "chiapas", "mexico", "messico")),
    "International affairs": (None, ("guerra", "war", "peace", "ucraina", "ucrania", "ukraine", "diplomacy", "sanctions")),
}


def words(text):
    text = unicodedata.normalize("NFD", text.casefold())
    return " " + " ".join(re.findall(r"\w+", "".join(c for c in text if not unicodedata.combining(c)))) + " "


def desks(event, sources):
    yield "All"
    country = event["country"]
    yield "Country " + country
    for lang in sorted({s["lang"] for s in sources}):
        yield "Language " + lang
    text = words(" ".join(s["title"] for s in sources))
    for label, (region, *groups) in DESKS.items():
        if region and region != country and region not in event.get("places", []):
            continue
        if all(any(" " + word + " " in text for word in group) for group in groups):
            yield label


def diversity(reports):
    valid = [(s["origin"].strip().casefold(), s["outlet"].strip().casefold()) for s in reports
             if not (s.get("primary") or s.get("social"))]
    valid = [(a, b) for a, b in valid if a and b and "unknown" not in (a, b)]
    return min(len({a for a, _ in valid}), len({b for _, b in valid}))


def evaluation(events, labels):
    # Input maps public source IDs to manually adjudicated desk codes.
    scores = {}
    seen = set()
    for event in events:
        desk = "unresolved" if event.get("confidence") == "low" else event["country"]
        for source in event["sources"]:
            ident = source.get("id")
            if ident not in labels:
                continue
            if ident in seen:
                raise ValueError("A labelled source appears in more than one event")
            seen.add(ident)
            expected = labels[ident]
            if expected not in ("IT", "ES", "EU", "WORLD", "unresolved"):
                raise ValueError("Unknown evaluation desk")
            rows = scores.setdefault(source["lang"], {})
            for key in {expected, desk}:
                row = rows.setdefault(key, Counter(expected=0, predicted=0, correct=0))
                row["expected"] += key == expected
                row["predicted"] += key == desk
                row["correct"] += key == expected == desk
    if len(seen) != len(labels):
        raise ValueError("Missing labelled sources")
    for rows in scores.values():
        for row in rows.values():
            for field, den in (("precision", "predicted"), ("recall", "expected")):
                row[field] = row["correct"] / row[den] if row[den] else None
    return scores


def exposure(events):
    def share(items):
        counts = Counter(s["outlet"] for e in items for s in e["sources"][:1])
        return {"cards": sum(counts.values()), "outlets": len(counts),
                "largestShare": max(counts.values()) / sum(counts.values()) if counts else None,
                "languages": Counter(s["lang"] for e in items for s in e["sources"][:1])}
    return {"inventory": share(events), "firstTen": share(events[:10])}


def coverage(edition, day):
    """Report one UTC publication day in one edition, never profiles or credentials."""
    date.fromisoformat(day)
    slices = {name: Counter() for name in ("All", "Language en", "Language es", "Language it", *DESKS)}
    outlets = Counter()
    weekly_english = set()
    for event in edition["events"]:
        sources = [s for s in event["sources"] if not s.get("social")]
        for s in sources:
            age = (date.fromisoformat(day) - date.fromisoformat(s["date"])).days
            if s["lang"] == "en" and 0 <= age < 7 and not s.get("primary"):
                weekly_english.add(s["origin"])
        if event["date"] != day or not sources:
            continue
        reporting = [s for s in sources if not s.get("primary")]
        origin_count = diversity(reporting)
        if reporting:
            outlets[reporting[0]["outlet"]] += 1
        for key in desks(event, sources):
            subset = [s for s in reporting if "Language " + s["lang"] == key] if key.startswith("Language ") else reporting
            row = slices.setdefault(key, Counter())
            row["cards"] += 1
            row["oneOrigin"] += origin_count == 1
            row["multipleOrigins"] += origin_count > 1
            row["primaryEvidence"] += any(s.get("primary") for s in sources)
            row["sameOriginMultilingual"] += origin_count == 1 and len({s["lang"] for s in reporting}) > 1
            row["withExcerpt"] += any(s["text"] for s in subset)
            row["withVideo"] += any(s.get("format") == "video" or "/video/" in s["url"] for s in subset)
            if subset and all(s.get("published_at") for s in reporting):
                row["timestamped"] += 1
                def instant(s):
                    return datetime.fromisoformat(s["published_at"].replace("Z", "+00:00"))
                first = min(map(instant, reporting))
                window = [s for s in reporting if (instant(s)-first).total_seconds() <= 86400]
                row["secondWithin24Hours"] += diversity(window) >= 2
            row["comparisonClaims"] += sum(
                c["kind"] in ("agreement", "disputed") and
                diversity([s for s in reporting if s.get("id") in c["sources"]]) > 1
                for c in event.get("claims", []))
    daily = [e for e in edition["events"] if e["date"] == day]
    return {
        "publicationDayUTC": day,
        "exposure": exposure(daily),
        "englishOriginsLastSevenDays": len(weekly_english),
        "leadOutletCounts": outlets,
        "slices": {key: {"cards": 0, **row} for key, row in slices.items()},
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    actions = parser.add_subparsers(dest="action", required=True)
    discover = actions.add_parser("discover", help="Extract links from a local publisher page")
    discover.add_argument("publisher")
    discover.add_argument("page")
    discover.add_argument("html", type=Path)
    prepare = actions.add_parser("prepare", help="Produce input for the Rust feed-review command")
    prepare.add_argument("worksheet", type=Path)
    export = actions.add_parser("export", help="Require a probe and a separate editorial review")
    export.add_argument("worksheet", type=Path)
    export.add_argument("report", type=Path)
    measure = actions.add_parser("coverage", help="Count evidence and desk gaps in a local edition")
    measure.add_argument("edition", type=Path)
    measure.add_argument("--day", default=today())
    measure.add_argument("--labels", type=Path, help="Local source ID to adjudicated desk JSON map")
    args = parser.parse_args()
    if args.action == "coverage":
        edition = load(args.edition)
        result = coverage(edition, args.day)
        if args.labels:
            result["geography"] = evaluation(edition["events"], load(args.labels))
        sys.stdout.buffer.write(encode(result))
        return
    queue = {item["id"]: item for item in load(QUEUE)}
    if args.action == "discover":
        publisher = queue[args.publisher]
        if not publisher_url(args.page, publisher["domain"]):
            raise ValueError("Use the publisher's final public HTTPS URL")
        with args.html.open("rb") as stream:
            html = stream.read(5_000_001)
        if len(html) > 5_000_000:
            raise ValueError("Publisher page exceeds 5 MB")
        scanner = Discovery(publisher, args.page)
        scanner.feed(html.decode("utf-8", errors="replace"))
        scanner.close()
        result = list(scanner.candidates())
    else:
        approving = args.action == "export"
        result = feeds(load(args.worksheet), queue, approving)
        if approving:
            checked(result, load(args.report))
    sys.stdout.buffer.write(encode(result))


if __name__ == "__main__":
    try:
        main()
    except (OSError, KeyError, TypeError, ValueError) as error:
        sys.exit(f"Review failed. {error}")
