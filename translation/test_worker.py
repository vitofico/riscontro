from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch
from zipfile import ZipFile
import worker


class WorkerTest(unittest.TestCase):
    def test_pivot_names_numbers_and_mood(self):
        self.assertTrue(worker.faithful("OpenData non approva", "OpenData did not approve"))
        self.assertFalse(worker.faithful("OpenData did not approve", "OpenData ha approvato"))
        self.assertFalse(worker.faithful("OpenData could approve", "OpenData ha approvato"))
        self.assertFalse(worker.faithful("OpenData approved", "OpenDoor ha approvato"))
        self.assertFalse(worker.faithful("10.2", "102"))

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
        processor.decode.return_value = "complete"
        engine.return_value = processor, translator
        translator.translate_batch.return_value = [
            unittest.mock.Mock(hypotheses=[["token"] * n]) for n in (200, 199)]
        self.assertEqual(worker.translate("it_en", ["a", "b"]), ["", "complete"])


if __name__ == "__main__":
    unittest.main()
