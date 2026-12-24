"""Offline review fixtures. They never fetch a publisher page."""
import runpy
import unittest
from hashlib import sha256
from pathlib import Path

review = runpy.run_path(str(Path(__file__).with_name("review-feeds.py")))
publisher = {"id": "test", "domain": "example.org", "lang": "it", "kind": "primary", "outlet": "Test"}
page = "https://news.example.org/press/"


class ReviewTest(unittest.TestCase):
    def test_catalogue_keeps_publisher_identity_across_languages_and_desks(self):
        rows = review["load"](Path(__file__).parents[1] / "sources.json")
        self.assertEqual(len(rows), len({row["url"] for row in rows}))
        publishers = {"globalvoices.org": "Global Voices", "pressenza.com": "Pressenza",
                      "rainews.it": "RaiNews", "eldiario.es": "elDiario.es"}
        for row in rows:
            self.assertIn(row["lang"], {"it", "es", "en", "fr", "de"})
            for domain, outlet in publishers.items():
                if review["publisher_url"](row["url"], domain):
                    self.assertEqual(row["outlet"], outlet)
            if row["outlet"] in {"El Salto", "netzpolitik.org", "RaiNews", "elDiario.es"}:
                self.assertFalse(row.get("excerpt", False))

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

    def test_coverage_counts_origins_not_languages_or_primary_sources(self):
        day = "2026-12-24"
        source = dict(lang="es", origin="A", outlet="A", date=day, text="", title="Congreso",
                      url="https://example.org/a", published_at=day + "T12:00:00Z")
        event = dict(date=day, country="ES", sources=[source, dict(source, lang="en"),
                                                     dict(source, origin="Gov", primary=True)])
        def measure():
            return review["coverage"]({"events": [event]}, day)["slices"]["Spain chambers/executive"]
        self.assertEqual(measure()["oneOrigin"], 1)
        self.assertEqual(measure()["sameOriginMultilingual"], 1)
        self.assertEqual(measure()["primaryEvidence"], 1)
        self.assertEqual(measure()["secondWithin24Hours"], 0)
        event["sources"].append(dict(source, origin="B"))
        self.assertEqual(measure()["secondWithin24Hours"], 0)
        event["sources"][-1]["outlet"] = "B"
        self.assertEqual(measure()["secondWithin24Hours"], 1)
        self.assertEqual(measure()["multipleOrigins"], 1)

    def test_metrics_keep_false_positive_and_false_negative(self):
        rows = [dict(country="IT", sources=[dict(id="a", lang="it")]),
                dict(country="WORLD", confidence="low", sources=[dict(id="b", lang="es")])]
        scores = review["evaluation"](rows, {"a":"WORLD", "b":"unresolved"})
        self.assertEqual(scores["it"]["IT"]["precision"], 0)
        self.assertEqual(scores["it"]["WORLD"]["recall"], 0)
        self.assertEqual(scores["es"]["unresolved"]["recall"], 1)
        with self.assertRaises(ValueError):
            review["evaluation"](rows, {"missing":"ES"})

    def test_publication_requires_two_checks(self):
        rows = [{"publisher": "test", "page": page, "url": page + "feed"}]
        queue = {"test": publisher}
        with self.assertRaises(ValueError):
            review["feeds"](rows, queue, True)
        rows[0].update(terms=page + "terms", reviewedOn=review["today"](), approvedForUse=True, freeAccess=True)
        with self.assertRaises(ValueError):
            review["feeds"](rows, queue, True)
        uses = dict.fromkeys(review["REQUIRED_USES"], True)
        rows[0]["uses"] = dict(uses, snippets=False)
        for key in (*uses, "snippets"):
            original = rows[0]["uses"][key]
            rows[0]["uses"][key] = not original
            with self.assertRaises(ValueError):
                review["feeds"](rows, queue, True)
            rows[0]["uses"][key] = original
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
