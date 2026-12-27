import unittest
from catalogue_review import inventory


class Review(unittest.TestCase):
    def test_scoped_reviews(self):
        feed=dict(url="https://example.org/rss",lang="it",outlet="Local")
        item=dict(date="2025-03-01",evidence="record 4",reviewer="editor",decision="deny")
        record=dict(mode="hosted",collection="headline",outlet="Local",language="it",
                    reviews=dict(summary=item,translation=dict(item,reviewer="")))
        row=next(inventory([feed],[],{feed["url"]:record},"hosted"))
        self.assertEqual((row["summary"],row["summaryReviewed"],row["summaryEvidence"]),("deny","2025-03-01","record 4"))
        self.assertEqual(row["translation"],"review")
        self.assertEqual(next(inventory([feed],[],{feed["url"]:record},"private"))["summary"],"review")

    def test_domain_and_scope(self):
        url = "https://www.istat.it/channel"
        feed = dict(outlet="Istat", lang="it", kind="primary", url=url)
        queue = [dict(id="it-istat", domain="istat.it", lang="it", kind="primary")]
        decisions = {url: dict(date="2026-03-01", evidence="local review 52",
                               collection="headline", mode="private", outlet="Istat", language="it", reviewer="desk",
                               inference="deny", translation="allow")}
        rows = list(inventory([feed, dict(feed, url="https://notistat.it/channel"),
                               dict(feed, lang="es")], queue, decisions, "private"))
        self.assertEqual([r["candidates"] for r in rows], ["it-istat", "", ""])
        self.assertEqual(rows[0]["translation"], "allow")
        self.assertEqual(rows[0]["inference"], "deny")
        self.assertEqual(rows[0]["summary"], "review")
        for mode, source in [("hosted", feed), ("private", dict(feed, excerpt=True))]:
            self.assertEqual(next(inventory([source], queue, decisions, mode))["translation"], "review")


if __name__ == "__main__":
    unittest.main()
