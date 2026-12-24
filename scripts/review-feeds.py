"""Offline helpers for the operator's discovery, review and publication steps."""
import argparse
from datetime import datetime, timezone
from hashlib import sha256
from html.parser import HTMLParser
import json
from pathlib import Path
import sys
from urllib.parse import urljoin, urlsplit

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
            row.get("approvedForUse") is not True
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
    args = parser.parse_args()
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
