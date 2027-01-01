import unittest
from copy import deepcopy

from editorial_compare import compare, metrics


def example():
    return {
        "captured": "2026-03-03T08:13:00Z", "refresh": "2026-03-03T08:00:00Z",
        "language": "en", "records": 3,
        "events": [
            {"id": key, "title": f"<{key}>", "language": "en", "level": None}
            for key in ("a", "b", "c")
        ],
        "editorial": {
            "connections": [],
            "items": [
                {"lead": "b", "members": ["b"], "impact": "policy", "topics": ["Trade"],
                 "related": {"from": "b", "to": "c", "topic": "Trade"}},
                {"lead": "a", "members": ["a"], "impact": "safety", "topics": []},
            ],
        },
    }


class ComparisonTest(unittest.TestCase):
    def test_leads_keep_order_and_exclude_optional_target(self):
        data = example()
        data["events"][2]["level"] = 2
        self.assertEqual(metrics(data), {
            "Leads": 2, "EN": 2, "Safety¹": 1, "Rated": 0, "Excerpts": 0, "Second passages": 0, "Links": 0, "Paths": 1,
        })
        page = "".join(compare([("one", data), ("two", data)]))
        self.assertLess(page.index("&lt;b&gt;"), page.index("&lt;a&gt;"))
        self.assertIn("Trade → &lt;c&gt;", page)

    def test_one_optional_path_can_include_two_distinct_pairs(self):
        data = example()
        data["events"].append({"id": "d", "title": "<d>"})
        item = data["editorial"]["items"][0]
        item["continuation"] = {"from": "c", "to": "d", "topic": "Trade", "explanation": "<different>"}
        self.assertEqual(metrics(data)["Paths"], 1)
        page = "".join(compare([("two", data)]))
        self.assertIn("&lt;different&gt;", page)
        self.assertIn("Trade → &lt;d&gt;", page)
        for invalid in ({"from": "a"}, {"to": "c"}, {"to": "a"}, {"topic": "News"}, {"explanation": ""}):
            broken = deepcopy(data)
            broken["editorial"]["items"][0]["continuation"].update(invalid)
            with self.assertRaises(ValueError):
                metrics(broken)
        del item["related"]
        with self.assertRaises(ValueError):
            metrics(data)

    def test_only_resolved_excerpts_count_and_never_raise_the_rating(self):
        data = example()
        data["events"][0]["check"] = {"excerpt": {"source": "other"}}
        self.assertEqual(metrics(data)["Excerpts"], 0)
        data["previews"] = {"other": {"text": "Source wording"}}
        self.assertEqual(metrics(data)["Excerpts"], 1)
        self.assertEqual(metrics(data)["Rated"], 0)

    def test_different_snapshots_are_not_a_controlled_comparison(self):
        old = example()
        new = deepcopy(old)
        new["refresh"] = "2026-03-03T08:10:00Z"
        with self.assertRaises(ValueError):
            list(compare([("one", old), ("two", new)]))

    def test_comparison_requires_exact_ungraded_wording(self):
        data = example()
        check = {"status": "unknown", "comparison": "other", "comparison_passage": "Some details."}
        data["events"][0]["check"] = check
        data["previews"] = {"other": {"text": "Some details."}}
        self.assertEqual(metrics(data)["Second passages"], 1)
        self.assertEqual(metrics(data)["Rated"], 0)
        check["difference"] = "elsewhere"
        self.assertEqual(metrics(data)["Second passages"], 0)
        del check["difference"]
        check["comparison_passage"] += " Revised."
        self.assertEqual(metrics(data)["Second passages"], 0)

    def test_reject_overlap_and_broken_navigation(self):
        for target in ("b", "a", "missing"):
            data = example()
            data["editorial"]["items"][0]["related"]["to"] = target
            with self.assertRaises(ValueError):
                metrics(data)
        data = example()
        data["editorial"]["items"][1]["members"].append("b")
        with self.assertRaises(ValueError):
            metrics(data)
        data = example()
        data["editorial"]["connections"] = [{"from": "a", "to": "b", "topic": "Trade"}]
        with self.assertRaises(ValueError):
            metrics(data)


if __name__ == "__main__":
    unittest.main()
