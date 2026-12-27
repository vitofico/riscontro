import unittest
from datetime import date
from publisher_report import weekly, changes, rank


class Review(unittest.TestCase):
    def test_week(self):
        day = date(2026, 12, 21)
        entry = dict(day=str(day), outlet="A", canonical="1", endpoint="a", topic="stocks",
                     origin="wire", originalLanguage="es", language="en", reportingRegion="EC")
        data = weekly([entry, entry, dict(entry,outlet="B",endpoint="b"),
                       dict(entry,canonical="2",topic="environment",hasSummary=False),
                       dict(entry,day="2026-12-28",canonical="3")],day)
        self.assertEqual(data["lostVolume"],1)
        self.assertEqual(data["lostTopics"],["environment"])
        self.assertEqual(data["sharedOrigins"],{"wire":["A","B"]})
        self.assertEqual(data["reportingRegions"],{"EC":2})
        self.assertEqual(data["languageFlows"][0]["count"],2)
        top = data["channels"][0]
        self.assertEqual((top["endpoint"],top["unique"]),("a",1))
        self.assertEqual(top["lostTopics"],["environment"])
        self.assertEqual(len(top["quietWeekdays"]),4)
        self.assertEqual(top["summaries"][str(day)]["empty"],1)

    def test_full_week_and_originating_desk(self):
        day=date(2026,12,21)
        rows=[dict(day="2026-12-"+str(i),canonical=str(i),endpoint="general",outlet="News",
                   reportingRegion="EC",subjectRegion="EC",originalLanguage="es",language="it",
                   access="registration",topic="finance") for i in range(21,28)]
        rows.extend([dict(rows[0],endpoint="specialist"),dict(rows[1],canonical="local",topic="climate",endpoint="specialist",reportingRegion="FR"),
                     dict(rows[1],canonical="wire",reportingRegion=None)])
        report=weekly(rows,day)
        self.assertEqual(report["missingDays"],[])
        self.assertEqual(report["reportingLocality"],dict(local=7,foreign=1,unknown=1))
        general,special=report["channels"]
        self.assertEqual(general["lostVolume"],7)
        self.assertEqual(special["lostTopics"],["climate"])
        self.assertEqual(special["retainedTopicFraction"],0.5)
        self.assertEqual(general["sampledAccess"],dict(registration=8,free=0,blocked=0,unknown=0))

    def test_summary_loss(self):
        day = date(2026, 12, 21)
        rows = [dict(day=str(day.replace(day=d)), outlet="News", canonical=f"{d}/{i}", endpoint="a",
                     topic="energy", language="en", hasSummary=d==21 or i==0)
                for i in range(5) for d in (21,22)]
        rows.append(dict(rows[0], endpoint="b", canonical="other",topic="water"))
        report = weekly(rows,day)["channels"][0]
        self.assertEqual(report["summaryDrop"], ["2026-12-22"])
        self.assertEqual(report["retainedTopicFraction"],0.5)

    def test_review(self):
        before = [dict(endpoint=e, publisher="desk",owner="old") for e in "abc"]
        diff = changes(before,[dict(before[0],owner="new"),before[1],dict(before[2],endpoint="d")])
        self.assertEqual(diff,dict(added=["d"],removed=["c"],review=["a","b","d"]))
        queue = rank([dict(endpoint="a",topics=["old"]),dict(endpoint="b",topics=["new"],kind="primary"),
                      dict(endpoint="c",topics=["new"])],
                     {"c":dict(declined=True,reason="duplicate",reconsider="2027-01-01")},
                     {"old"},date(2026,12,21))
        self.assertEqual([r["endpoint"] for r in queue],["b","a","c"])
        self.assertTrue(queue[-1]["deferred"])


if __name__ == "__main__":
    unittest.main()
