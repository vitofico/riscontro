import unittest
from catalogue_review import inventory


class Review(unittest.TestCase):
    def test_domain_and_scope(self):
        url = "https://www.istat.it/channel"
        feed = dict(outlet="Istat", lang="it", kind="primary", url=url)
        queue = [dict(id="it-istat", domain="istat.it", lang="it", kind="primary")]
        decisions = {url: dict(date="2026-03-01", evidence="local review 52",
                               collection="headline", mode="private", outlet="Istat",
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
