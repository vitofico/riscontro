import unittest
from compare_replays import compare


def run(actual):
    return {"labels": [dict(left="a", right=str(i), actual=a, expected=e)
                       for i, (a, e) in enumerate(zip(actual, ["none", "translation", "thread"]))]}


class Comparison(unittest.TestCase):
    def test_saturated_star_and_model_drift(self):
        from replay_metrics import audit, shifts
        result=audit(dict(cards=[dict(id=i,timeline=[] if i==7 else [1],sources=[]) for i in range(8)],
                          edges=[dict(left=0,right=i,rank=130,status="endpoint-cap" if i==7 else "selected") for i in range(1,8)]))
        self.assertEqual(result["isolated_by_cap"],1)
        self.assertEqual(result["greedy"]["edges"],6)
        self.assertIsNone(result["greedy"]["precision"])
        fixture={"es":[1,0],"it":[0,1],"de":[-1,0]}
        self.assertEqual(shifts(fixture,fixture)["flagged"],0)
        self.assertEqual(shifts(fixture,dict(fixture,it=[1,0]))["flagged"],2)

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
