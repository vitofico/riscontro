import unittest
from compare_replays import compare


def run(actual):
    return {"labels": [dict(left="a", right=str(i), actual=a, expected=e)
                       for i, (a, e) in enumerate(zip(actual, ["none", "translation", "thread"]))]}


class Comparison(unittest.TestCase):
    def test_country_and_unknown_denominators(self):
        from replay_metrics import audit
        cards=[dict(id=i,timeline=[],title="Election",sources=[dict(id=i,title="Election",country_hint=k)])
               for i,k in enumerate(["GH","KE",""])]
        labels=[dict(left=0,right=1,expected="none",actual="same-origin"),
                dict(left=1,right=2,expected="none",actual="none")]
        result=audit(dict(cards=cards,labels=labels,edges=[]))["geography"]
        self.assertEqual(result["GH"],dict(negative_pairs=1,false_merges=1))
        self.assertEqual(result["KE"],dict(negative_pairs=2,false_merges=1))
        self.assertEqual(result["unlisted"],dict(negative_pairs=1,false_merges=0))

    def test_new_recurrent_name_passes_known_terms(self):
        from replay_metrics import audit
        def snapshot(n):
            return dict(cards=[dict(id=i,timeline=[],title="Nova Delta",sources=[dict(id=i,title="Nova Delta")]) for i in range(n)],edges=[])
        self.assertEqual(audit(snapshot(4),snapshot(1))["vocabulary"][0]["increase"],3)
        self.assertEqual(audit(snapshot(4),snapshot(1),["nova delta"])["vocabulary"],[])

    def test_router_target_uses_real_elapsed_time_and_headroom(self):
        from vector_budget import plan
        log=["Vector request titles=9 bytes=86740 elapsed_ms=3414"]
        self.assertIsNone(plan(log)["recommended"])
        self.assertEqual(plan(log*20)["recommended"]["target_titles"],207)
        self.assertIsNone(plan(["Vector request titles=12 bytes=12 elapsed_ms=30000"]*20)["recommended"])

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

    def test_model_regrouping_requires_identical_inputs(self):
        from compare_replays import membership
        a,b = (dict(id=k,title="Headline " + k) for k in "ab")
        old=dict(model="before",cards=[dict(sources=[a,b])])
        new=dict(model="after",cards=[dict(sources=[b]),dict(sources=[a])])
        result=membership(old,new)
        self.assertEqual(result["models"],["before","after"])
        self.assertEqual([r["id"] for r in result["changed"]],["a","b"])
        new["cards"][1]=dict(sources=[dict(a,title="Revision")])
        with self.assertRaises(ValueError):
            membership(old,new)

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
