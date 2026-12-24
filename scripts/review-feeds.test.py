"""Offline review fixtures. They never fetch a publisher page."""
import runpy
import unittest
from hashlib import sha256
from pathlib import Path

review = runpy.run_path(str(Path(__file__).with_name("review-feeds.py")))
publisher = {"id": "test", "domain": "example.org", "lang": "it", "kind": "primary", "outlet": "Test"}
page = "https://news.example.org/press/"


class ReviewTest(unittest.TestCase):
    def test_discovery_limits_destinations(self):
        parser = review["Discovery"](publisher, page)
        parser.feed("""
            <link rel="alternate" type="application/atom+xml" href="./bulletin">
            <a href="/news/rss.xml">News</a><a href="/news/rss.xml">Duplicate</a>
            <a href="https://example.org.invalid/rss">Lookalike</a>
            <a href="https://user:pass@news.example.org/rss">Private</a>
            <a href="http://news.example.org/rss">Insecure</a>
            <a href="//127.0.0.1/feed">Loopback</a>
        """)
        rows = list(parser.candidates())
        self.assertEqual([r["url"] for r in rows], [page + "bulletin", "https://news.example.org/news/rss.xml"])
        self.assertFalse(any(row["approvedForUse"] for row in rows))

    def test_publication_requires_two_checks(self):
        rows = [{"publisher": "test", "page": page, "url": page + "feed"}]
        queue = {"test": publisher}
        with self.assertRaises(ValueError):
            review["feeds"](rows, queue, True)
        rows[0].update(terms=page + "terms", reviewedOn=review["today"](), approvedForUse=True, freeAccess=True)
        data = review["feeds"](rows, queue, True)
        self.assertEqual(data[0]["kind"], "primary")
        self.assertNotIn("terms", data[0])
        report = {"date": review["today"](), "sha256": sha256(review["encode"](data)).hexdigest(),
                  "checks": [{"index": 0, "status": "usable", "recent": 3}]}
        review["checked"](data, report)
        data[0]["url"] = page + "different"
        with self.assertRaises(ValueError):
            review["checked"](data, report)


if __name__ == "__main__":
    unittest.main()
