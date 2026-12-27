import unittest
from compare_replays import compare


def run(actual):
    return {"labels": [dict(left="a", right=str(i), actual=a, expected=e)
                       for i, (a, e) in enumerate(zip(actual, ["none", "translation", "thread"]))]}


class Comparison(unittest.TestCase):
    def test_regressions_and_label_drift(self):
        old = run(["none", "translation", "none"])
        new = run(["same-origin", "none", "thread"])
        self.assertEqual(compare(old, new)["delta"],
                         dict(false_merges=1, missed_merges=1, missed_threads=-1,
                              false_threads=0, wrong_provenance=0))
        new["labels"].pop()
        with self.assertRaises(ValueError):
            compare(old, new)


if __name__ == "__main__":
    unittest.main()
