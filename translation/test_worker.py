from collections import OrderedDict
from contextlib import redirect_stdout
from hashlib import sha256
from io import BytesIO, StringIO
from itertools import count
from pathlib import Path
from queue import PriorityQueue
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import json
import unittest
from unittest.mock import Mock, call, patch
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
            self.assertFalse(worker.faithful("en_it", "News | City", f"News {fragment} City"))
        self.assertTrue(worker.faithful("en_it", "A guide to 日本語", "Una guida a 日本語"))
        self.assertTrue(worker.faithful("en_es", "Paris and Berlin", "París y Berlín"))
        self.assertFalse(worker.faithful("en_it", "A guide to 日本語", "Una guida a 日本語 Δ"))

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
        for lang, verb in (("it", "smentito"), ("es", "desmintió"), ("de", "geplant"), ("fr", "prévoit")):
            self.assertFalse(worker.faithful(lang + "_en", "Nexa Biotech " + verb, "Nexa Biotech completed the purchase"))
        self.assertFalse(worker.faithful("en_it", "Nexa Biotech planned", "Nexa Biotech ha completato l'acquisto"))
        for lang, verb in (("it", "acquista"), ("es", "compra"), ("fr", "achète"), ("de", "kauft")):
            original="Nexa Biotech "+verb
            self.assertTrue(worker.faithful(lang + "_en", original,"Nexa Biotech buys"))
            self.assertFalse(worker.faithful(lang + "_en", original,"Nexa buys"))
            self.assertFalse(worker.faithful("en_" + lang, "Nexa Biotech buys","Nexa "+verb))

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
        self.assertTrue(worker.faithful("en_it", "Municipal Council Votes Bill", "Consiglio comunale vota"))
        self.assertTrue(worker.faithful("es_en", "Acme Robotics propone una fusión", "Acme Robotics proposes a merger"))
        self.assertFalse(worker.faithful("en_it", "Acme Robotics proposes a merger", "Acme propone una fusione"))
        self.assertFalse(worker.faithful("en_it", "Central bank denies a rate cut", "La banca centrale taglia i tassi"))
        self.assertFalse(worker.faithful("de_en", "Rat dementiert Entscheidung", "Council confirms decision"))
        self.assertFalse(worker.faithful("en_it", "Rail strike proposed", "Sciopero ferroviario concluso"))

    def test_pivot_names_numbers_and_mood(self):
        self.assertTrue(worker.faithful("it_en", "OpenData non approva", "OpenData did not approve"))
        self.assertFalse(worker.faithful("en_it", "OpenData did not approve", "OpenData ha approvato"))
        self.assertFalse(worker.faithful("en_it", "OpenData could approve", "OpenData ha approvato"))
        self.assertFalse(worker.faithful("en_it", "OpenData approved", "OpenDoor ha approvato"))
        self.assertFalse(worker.faithful("en_it", "10.2", "102"))

    def test_preserve_legislation_and_route_units(self):
        self.assertFalse(worker.faithful("en_it", "Housing bill wins 23 votes", "Fatturato vince 23 voti"))
        self.assertFalse(worker.faithful("en_it", "4 bus routes", "4 autobus"))
        self.assertTrue(worker.faithful("en_it", "4 bus routes","4 linee di autobus"))

    def test_bilingual_hedging(self):
        for source,target in [("Parliament may vote","Il parlamento potrebbe votare"),
                              ("Approval likely","Approvazione probabile"),
                              ("Vote confirmed","Voto confermato")]:
            self.assertTrue(worker.faithful("en_it", source,target))
            self.assertFalse(worker.faithful("en_it", source,"Il parlamento vota"))
        self.assertFalse(worker.faithful("en_it", "Approval likely","Approvazione confermata"))
        self.assertTrue(worker.faithful("en_it", "Vote in May","Voto a maggio"))

    def assert_meaning(self, same, different=()):
        for pair, source, target in same:
            self.assertTrue(worker.faithful(pair, source, target), (source, target))
        for pair, source, target in different:
            self.assertFalse(worker.faithful(pair, source, target), (source, target))

    def test_acronyms_change_with_the_language(self):
        self.assert_meaning([
            ("es_en", "Estados Unidos y la OTAN refuerzan el flanco", "The United States and NATO strengthen the flank"),
            ("it_en", "La BCE alza i tassi, il PIL cala", "ECB raises rates, GDP falls"),
            ("es_en", "EEUU avisa a la ONU", "The U.S. warns the UN"),
            ("en_de", "IMF and WHO warn", "IWF und WHO warnen"),
        ], [
            ("es_en", "La OTAN avisa", "WHO warns"),
            ("es_en", "RTVE avisa", "RTE warns"),
        ])

    def test_labels_in_capitals_are_not_names(self):
        self.assert_meaning([
            ("es_en", "DIRECTO | Última hora de la guerra", "LIVE | Latest on the war"),
            ("fr_en", "EN DIRECT, guerre en Ukraine", "LIVE, war in Ukraine"),
        ], [("es_en", "DIRECTO | ENDESA sube", "LIVE | Enel rises")])

    def test_markers_belong_to_one_language(self):
        self.assert_meaning([
            ("de_en", "Wahl im Mai", "Election in May"),
            ("fr_en", "Élections le 8 mai", "Elections on 8 May"),
            ("fr_en", "Une centrale nucléaire à l'arrêt", "A nuclear plant is shut down"),
            ("de_en", "Berlin plant neue Schulen", "Berlin plans new schools"),
            ("it_en", "Al terzo piano di un palazzo", "On the third floor of a building"),
            ("fr_en", "Le projet de réforme avance", "The reform plan moves forward"),
        ], [
            ("it_en", "Il Senato non ha mai approvato", "The Senate approved"),
            ("de_en", "Berlin plant neue Schulen", "Berlin opens new schools"),
        ])

    def test_negation_words(self):
        self.assert_meaning([
            ("en_it", "Senate won't approve the budget", "Il Senato non approverà il bilancio"),
            ("en_it", "Senate won’t approve the budget", "Il Senato non approverà il bilancio"),
            ("de_en", "Keine Einigung im Haushalt", "No agreement on the budget"),
            ("fr_en", "Aucun survivant", "No survivors"),
            ("it_en", "Nessuno sapeva", "Nobody knew"),
            ("es_en", "Ninguna víctima", "No victims"),
            ("fr_en", "Personne n’a été blessé", "Nobody was injured"),
            ("en_fr", "Nobody was hurt", "Personne n'a été blessé"),
            ("fr_en", "Une personne blessée à Lyon", "One person injured in Lyon"),
            ("fr_en", "Pas-de-Calais : deux morts", "Pas-de-Calais: two dead"),
            ("de_en", "Gericht lehnt Klage ab", "Court dismisses lawsuit"),
        ], [
            ("en_it", "Senate won't approve the budget", "Il Senato approva il bilancio"),
            ("de_en", "Niemand verletzt", "Several injured"),
            ("fr_en", "Personne n’a été blessé", "One person was injured"),
        ])

    def test_verbs_agree_in_present_and_past(self):
        forms = {
            "refuse": ("refuses refused", "rifiuta rifiutò", "rehúsa rehusó", "refuse refusé", "verweigert verweigerte"),
            "reject": ("rejects rejected", "respinge respinto", "rechaza rechazó", "rejette rejeté", "ablehnt abgelehnt"),
            "deny": ("denies denied", "nega smentì", "niega desmintió", "dément nié", "bestreitet dementierte"),
            "confirm": ("confirms confirmed", "conferma confermò", "confirma confirmó", "confirme confirmé",
                        "bestätigt bestätigte"),
            "plan": ("plans planned", "progetta pianificato", "planea planeado", "planifie planifié", "plant geplant"),
        }
        for verb, (english, *others) in forms.items():
            for lang, words in zip(("it", "es", "fr", "de"), others, strict=True):
                for ours, theirs in zip(english.split(), words.split(), strict=True):
                    with self.subTest(verb=verb, lang=lang, form=theirs):
                        self.assert_meaning(
                            [(lang + "_en", "Rossi " + theirs, "Rossi " + ours),
                             ("en_" + lang, "Rossi " + ours, "Rossi " + theirs)],
                            [(lang + "_en", "Rossi " + theirs, "Rossi signs")])
        self.assert_meaning([
            ("it_en", "Meloni rifiuta l'accordo", "Meloni refuses the deal"),
            ("fr_en", "Le ministre confirme le départ", "The minister confirms the departure"),
            ("de_en", "Merz lehnt den Vorschlag ab", "Merz rejects the proposal"),
            ("de_en", "Merz weist Kritik zurück", "Merz rejects criticism"),
            ("it_en", "I piani del governo", "The government's plans"),
            ("it_en", "Emergenza rifiuti a Roma", "Waste emergency in Rome"),
        ])

    def test_conditional_endings(self):
        self.assert_meaning([
            ("it_en", "I prezzi potrebbero calare", "Prices could fall"),
            ("es_en", "El acuerdo sería inminente", "The agreement would be imminent"),
            ("fr_en", "Les prix baisseraient", "Prices would fall"),
            ("de_en", "Die Preise könnten fallen", "Prices could fall"),
            ("de_en", "Die Bahn soll 2027 fahren", "The railway should run in 2027"),
            ("fr_en", "Le musée devrait ouvrir", "The museum is expected to open"),
            # Past tenses and nouns with a similar form are not conditional.
            ("it_en", "L'attesa crebbe", "Expectation grew"),
            ("fr_en", "Le retrait des troupes", "The withdrawal of troops"),
            ("fr_en", "Il espérait gagner", "He hoped to win"),
            ("de_en", "Das Museum wurde eröffnet", "The museum was opened"),
            ("es_en", "Una seria amenaza", "A serious threat"),
        ], [
            ("it_en", "I prezzi potrebbero calare", "Prices fall"),
            ("de_en", "Die Preise könnten fallen", "Prices fall"),
        ])

    def test_thousands(self):
        # Keep in step with the same table in src/translation.rs.
        self.assert_meaning([
            ("it_en", "10 mila persone in piazza", "10,000 people in the square"),
            ("it_en", "30mila tifosi", "30,000 fans"),
            ("de_en", "15 Tausend Euro", "15.000 euros"),
            ("fr_en", "5 100 euros", "5,100 euros"),
            ("es_en", "10 mil millones", "10 billion"),
            ("it_en", "2,5 punti", "2.5 points"),
        ], [
            ("it_en", "10 mila persone", "100,000 people"),
            ("it_en", "10 mila persone", "10 people"),
            ("it_en", "10.2", "102"),
        ])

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

    def test_installation_keeps_only_the_unpacked_model(self):
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            data = BytesIO()
            with ZipFile(data, "w") as out:
                for name in ("sentencepiece.model", "model/model.bin", "model/config.json"):
                    out.writestr("dir/" + name, "new")
            digest = sha256(data.getvalue()).hexdigest()
            (root / "code").mkdir()
            (root / "code/models.sha256").write_text(f"{digest}  translate-de_en-1_0.argosmodel\n")
            models = root / "models"
            (models / "de_en-older").mkdir(parents=True)
            with (patch("worker.ROOT", models), patch("worker.BUNDLES", {}),
                  patch("worker.__file__", str(root / "code/worker.py")),
                  patch("worker.urlopen", return_value=BytesIO(data.getvalue())) as download):
                worker.install()
                self.assertEqual(worker.BUNDLES, {"de_en": models / ("de_en-" + digest)})
                worker.install()
            download.assert_called_once()
            self.assertEqual({path.name for path in models.iterdir()}, {"de_en-older", "de_en-" + digest})

    def test_one_broken_language_does_not_stop_the_others(self):
        def translate(source, target, batch):
            if source == "de":
                raise RuntimeError("missing model")
            return [text.upper() for text in batch]
        output = StringIO()
        with (patch("worker.via_english", translate), patch.object(worker, "CACHE", OrderedDict()) as cache,
              redirect_stdout(output)):
            worker.process((("de", "it", "eins"), ("en", "it", "one")))
            self.assertEqual([value for value, _ in cache.values()], ["ONE"])
        self.assertEqual(output.getvalue(), "Translation failed de_it RuntimeError batches=1\n")

    def test_a_reader_overtakes_background_work(self):
        reader = (("en", "it", "one"), ("en", "de", "text 40"))
        background = tuple(("en", "de", f"text {i}") for i in range(96))
        batches = []
        def translate(source, target, batch):
            if not batches:
                worker.PENDING.add((False, reader))
                worker.QUEUE.put((False, 2, reader))
            batches.append((target, len(batch)))
            return [text.upper() for text in batch]
        with (patch("worker.via_english", translate), patch.object(worker, "CACHE", OrderedDict()) as cache,
              patch.object(worker, "PENDING", {(True, background)}) as pending):
            worker.run(True, 1, background)
            self.assertEqual(len(cache), 97)
            self.assertEqual(pending, set())
        # The text that both asked for is translated once.
        self.assertEqual(batches, [("de", 32), ("it", 1), ("de", 1), ("de", 31), ("de", 32)])

    def test_the_same_texts_can_wait_for_a_reader_and_for_the_background(self):
        body = json.dumps([["en", "it", "one"]])
        def post(**headers):
            handler = SimpleNamespace(
                connection=Mock(), path="/", rfile=BytesIO(body.encode()), wfile=BytesIO(),
                headers={"Content-Length": len(body), **{k.replace("_", "-"): v for k, v in headers.items()}},
                send_response=Mock(), send_header=Mock(), end_headers=Mock())
            worker.Handler.do_POST(handler)
            return handler
        with (patch.object(worker, "QUEUE", PriorityQueue()) as queue, patch.object(worker, "PENDING", set()),
              patch.object(worker, "CACHE", OrderedDict()), patch("worker.time.sleep"),
              patch("worker.time.monotonic", side_effect=count())):
            for headers in ({"X_Background": "1"}, {"X_Background": "1"}, {}, {}):
                post(**headers)
            body = "[]"
            self.assertIn(call("X-Process", worker.PROCESS), post(X_Cache_Only="1").send_header.mock_calls)
            self.assertEqual([queue.get()[0] for _ in range(queue.qsize())], [False, True])

    def test_cache_forgets_only_unused_translations(self):
        hour = 3600
        with patch.object(worker, "CACHE", OrderedDict(used=("a", 0), unused=("b", 0))) as cache:
            worker.trim(23 * hour)
            self.assertEqual(worker.recall("used", 23 * hour), "a")
            worker.trim(25 * hour)
            self.assertEqual(worker.recall("used", 25 * hour), "a")
            self.assertIsNone(worker.recall("unused", 25 * hour))
            cache["newer"] = ("c", 25 * hour)
            worker.recall("used", 25 * hour)
            with patch("worker.CACHE_LIMIT", 1):
                worker.trim(25 * hour)
            self.assertEqual(list(cache), ["used"])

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
