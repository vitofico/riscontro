import unittest
from evidence_review import recurring,evaluate,compare_passages

class Cases(unittest.TestCase):
    def test_judged_admission(self):
        from evidence_review import admission
        row=dict(facts=["date","vote"],sufficient=True,admitted=True)
        pair=dict(id="vote",reviewer="fixture",languages={"en":row,"de":dict(row,admitted=False)})
        self.assertEqual([x["false_refusal_rate"] for x in admission([pair])],[1,0])
        pair["languages"]["de"]["facts"]=["vote"]
        with self.assertRaises(ValueError): admission([pair])

    def test_lookup_denominators(self):
        from evidence_review import lookups
        row=dict(id=1,integration="fallback",elapsed_ms=20,complete=True,usable_passage_ids=["a","a"],
                 prior_origins=["wire"],origins=["wire","unknown","local"])
        report=lookups([row,dict(row,id=2,complete=False,elapsed_ms=100)])["fallback"]
        self.assertEqual([report[k] for k in ("origins_per_100","mean_ms","cited_per_completed")],[50,60,1])

    def test_cta_repeated_across_unique_reports(self):
        rows=[dict(id=str(i),outlet="Test",text="Subscribe to our daily edition today.") for i in range(3)]
        found=recurring({"cards":[dict(sources=rows+rows)]})
        self.assertEqual(found[0]["count"],3)
        rows[0]["local_only"]=True
        self.assertEqual(recurring({"cards":[dict(sources=rows)]}),[])

    def test_entity_top_three_and_missing_summaries(self):
        case=dict(id=1,query="River flood",relevant=["a"],local=["b","a"],translated=["b"],
                  lead_original=["a"],lead_translated=["b"],
                  candidates=[dict(id="b",title="Flood"),dict(id="a",title="River flood")])
        result=evaluate([case])
        self.assertEqual((result["local_hit_at_3"],result["translated_hit_at_3"]),(1,0))
        self.assertEqual((result["first_correct"],result["reranked_correct"],result["headlines_correct"]),(0,1,1))
        self.assertEqual(result["lead_translated_wrong"],1)
        self.assertEqual((result["lead_original_precision"],result["lead_translated_recall"]),(1,0))

    def test_compounds_do_not_make_translations_independent(self):
        de=dict(words="Bundesregierung beschliesst heute neue Regeln fuer Bahn Bus Strasse Verkehr Ausbau regional Betrieb".split(),
                characters=201,statements=2,compounds={"Bundesregierung":["Bund","Regierung"]},facts=["decision","scope"])
        en=dict(de,words="Government adopts new rules today for national railway bus road transport expansion regional service".split())
        row=compare_passages([dict(id="law",en=en,de=de)])[0]
        self.assertTrue(row["redundant"] and row["split_german"] and row["english"])
        self.assertFalse(row["complementary"] or row["german"])

if __name__=="__main__":
    unittest.main()
