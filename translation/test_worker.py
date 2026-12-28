from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch
from zipfile import ZipFile
import worker


class WorkerTest(unittest.TestCase):
    def test_ambiguous_headlines(self):
        self.assertEqual(worker.prepare("en_it","Student-backed candidate wins"),
                         "candidate supported by students wins")
        self.assertEqual(worker.prepare("en_es","Student-backed candidate wins"),
                         "Student-backed candidate wins")
        self.assertTrue(worker.uncertain("en_it","Student-backed candidate wins","Vince uno studente"))
        self.assertFalse(worker.uncertain("en_it","Student-backed candidate wins",
                                          "Vince il candidato sostenuto dagli studenti"))
        self.assertTrue(worker.uncertain("en_it","Explosions after strikes","Esplosioni dopo gli scioperi"))
        self.assertFalse(worker.uncertain("en_it","Rail strike begins","Inizia lo sciopero ferroviario"))
        self.assertTrue(worker.uncertain("en_it","A 'precision' strike against a base","Precisione contro una base"))
        self.assertTrue(worker.uncertain("es_en","Pide a los que no irán que voten","Asks them not to go"))
        self.assertFalse(worker.uncertain("es_en","Pide a los que no irán que voten",
                                          "Asks those who will not go to vote"))

    def test_negation_retry_is_bounded_and_rechecked(self):
        from types import SimpleNamespace
        processor = SimpleNamespace(encode=lambda t, **kw: [t], decode=lambda tokens: tokens[0])
        attempts = []
        def predict(batch, beam_size, **kw):
            attempts.append((beam_size,len(batch)))
            return [SimpleNamespace(hypotheses=[[text]]) for text in
                    (["Asks them not to go"] * 3 if beam_size == 1 else
                     ["Asks those who will not go to vote", "Asks them not to go"])]
        with patch("worker.engine",return_value=(processor,SimpleNamespace(translate_batch=predict))):
            self.assertEqual(worker.translate("es_en",["Pide a los que no irán que voten"]*3),
                             ["Asks those who will not go to vote","",""])
        self.assertEqual(attempts,[(1,3),(5,2)])

    def test_only_source_can_introduce_other_alphabets(self):
        for fragment in ("日本語", "Δ", "Ж", "�", "⁇", "<unk>"):
            self.assertFalse(worker.faithful("News | City", f"News {fragment} City"))
        self.assertTrue(worker.faithful("A guide to 日本語", "Una guida a 日本語"))
        self.assertTrue(worker.faithful("Paris and Berlin", "París y Berlín"))
        self.assertFalse(worker.faithful("A guide to 日本語", "Una guida a 日本語 Δ"))

    @patch("worker.engine")
    def test_headline_dividers_preserve_batch_and_pivot_order(self, engine):
        processor, translator = unittest.mock.Mock(), unittest.mock.Mock()
        processor.encode.side_effect = lambda text, out_type: [text]
        processor.decode.side_effect = lambda tokens: tokens[0]
        engine.return_value = processor, translator
        def predict(batch, **options):
            return [unittest.mock.Mock(hypotheses=[["日本語" if part == "bad" else part]])
                    for (part,) in batch]
        translator.translate_batch.side_effect = predict
        result = worker.via_english("es", "it", [
            "First", "🎙️ Live | Council | Vote", "Live | bad", "A|B", "Last"])
        self.assertEqual(result, ["First", "🎙️ Live — Council — Vote", "", "A|B", "Last"])
        self.assertEqual(translator.translate_batch.call_count, 2)
        first, second = [call.args[0] for call in translator.translate_batch.call_args_list]
        self.assertIn(["Live"], first)
        self.assertNotIn(["🎙️ Live"], first)
        self.assertIn(["Live — Council — Vote"], second)
        self.assertNotIn(["bad"], second)

    def test_denial_and_intent_on_each_leg(self):
        for phrase in ("Nexa Biotech smentito", "Nexa Biotech desmintió", "Nexa Biotech geplant",
                       "Nexa Biotech prévoit", "Nexa Biotech planned"):
            self.assertFalse(worker.faithful(phrase,"Nexa Biotech completed the purchase"))
        for verb in ("acquista","compra","buys","achète","kauft"):
            original="Nexa Biotech "+verb
            self.assertTrue(worker.faithful(original,"Nexa Biotech buys"))
            self.assertFalse(worker.faithful(original,"Nexa buys"))
            self.assertFalse(worker.faithful("Nexa Biotech buys","Nexa "+verb))

    def test_blind_review_requires_complete_scores(self):
        import evaluate
        with TemporaryDirectory() as root:
            p=Path(root)
            (p/"timings.json").write_text('{"beam_1_cpu_ms":12,"beam_4_cpu_ms":38,"beam_1_withheld":0,"beam_4_withheld":1}')
            (p/"key.csv").write_text("0,4,1\n")
            heading="id,A,B,meaning_A_0_to_5,meaning_B_0_to_5\n"
            (p/"review.csv").write_text(heading+"0,,translation,0,4\n")
            self.assertEqual(evaluate.score(p)["1"]["mean"],4)
            (p/"review.csv").write_text(heading+"0,,translation,,4\n")
            with self.assertRaises(ValueError): evaluate.score(p)

    def test_new_bundle_does_not_reuse_prior_wording(self):
        entry = ("it", "fr", "Acqua")
        previous = {worker.cache_key(entry):"Eau"}
        with patch("worker.BUNDLE","updated"):
            self.assertNotIn(worker.cache_key(entry),previous)

    @patch("worker.translate")
    def test_withheld_pivot_never_shifts_organization(self, translate):
        translate.side_effect=[["", "Acme Robotics proposes a merger"], ["Acme Robotics propone una fusione"]]
        self.assertEqual(worker.via_english("es","it", ["Otra","Acme Robotics propone una fusión"]),
                         ["","Acme Robotics propone una fusione"])
        self.assertTrue(worker.faithful("Municipal Council Votes Bill", "Consiglio comunale vota"))
        self.assertTrue(worker.faithful("Acme Robotics propone una fusión", "Acme Robotics proposes a merger"))
        self.assertFalse(worker.faithful("Acme Robotics proposes a merger", "Acme propone una fusione"))
        self.assertFalse(worker.faithful("Central bank denies a rate cut", "La banca centrale taglia i tassi"))
        self.assertFalse(worker.faithful("Rat dementiert Entscheidung", "Council confirms decision"))
        self.assertFalse(worker.faithful("Rail strike proposed", "Sciopero ferroviario concluso"))

    def test_pivot_names_numbers_and_mood(self):
        self.assertTrue(worker.faithful("OpenData non approva", "OpenData did not approve"))
        self.assertFalse(worker.faithful("OpenData did not approve", "OpenData ha approvato"))
        self.assertFalse(worker.faithful("OpenData could approve", "OpenData ha approvato"))
        self.assertFalse(worker.faithful("OpenData approved", "OpenDoor ha approvato"))
        self.assertFalse(worker.faithful("10.2", "102"))

    def test_preserve_legislation_and_route_units(self):
        self.assertFalse(worker.faithful("Housing bill wins 23 votes", "Fatturato vince 23 voti"))
        self.assertFalse(worker.faithful("4 bus routes", "4 autobus"))
        self.assertTrue(worker.faithful("4 bus routes","4 linee di autobus"))

    def test_bilingual_hedging(self):
        for source,target in [("Parliament may vote","Il parlamento potrebbe votare"),
                              ("Approval likely","Approvazione probabile"),
                              ("Vote confirmed","Voto confermato")]:
            self.assertTrue(worker.faithful(source,target))
            self.assertFalse(worker.faithful(source,"Il parlamento vota"))
        self.assertFalse(worker.faithful("Approval likely","Approvazione confermata"))
        self.assertTrue(worker.faithful("Vote in May","Voto a maggio"))

    @patch("worker.engine")
    def test_restore_length_bucket_order(self, engine):
        processor, translator = unittest.mock.Mock(), unittest.mock.Mock()
        processor.encode.side_effect = lambda text, out_type: list(text)
        processor.decode.side_effect = lambda tokens: "".join(tokens)
        engine.return_value = processor, translator
        translator.translate_batch.side_effect = lambda batch, **options: [
            unittest.mock.Mock(hypotheses=[tokens]) for tokens in batch]
        self.assertEqual(worker.translate("it_en", ["longer", "a", "cat"]), ["longer", "a", "cat"])
        self.assertEqual(translator.translate_batch.call_args.args[0][0], ["a"])

    def test_incomplete_update_leaves_active_bundle(self):
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            old = root / "old"
            old.write_text("active")
            archive = root / "model.zip"
            with ZipFile(archive, "w") as out:
                out.writestr("dir/sentencepiece.model", "new")
            with self.assertRaises(FileNotFoundError):
                worker.unpack(archive, root / "new")
            self.assertEqual(old.read_text(), "active")
            self.assertFalse((root / "new").exists())
            with ZipFile(archive, "a") as out:
                for name in ("model.bin", "config.json"):
                    out.writestr("dir/model/" + name, "new")
            worker.unpack(archive, root / "new")
            self.assertTrue((root / "new/model/model.bin").is_file())

    @patch("worker.engine")
    def test_never_return_truncated_decoder_output(self, engine):
        processor, translator = unittest.mock.Mock(), unittest.mock.Mock()
        processor.encode.side_effect = lambda text, out_type: list(text)
        processor.decode.return_value = "complete"
        engine.return_value = processor, translator
        translator.translate_batch.return_value = [
            unittest.mock.Mock(hypotheses=[["token"] * n]) for n in (200, 199)]
        self.assertEqual(worker.translate("it_en", ["a", "b"]), ["", "complete"])


if __name__ == "__main__":
    unittest.main()
