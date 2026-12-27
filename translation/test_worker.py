from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch
from zipfile import ZipFile
import worker


class WorkerTest(unittest.TestCase):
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
