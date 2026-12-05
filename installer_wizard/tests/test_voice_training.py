import asyncio
import json
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from fastapi import HTTPException

from agenti.ear import learner as learner_module
from agenti.people import api, people, voice_training
from state import store


class PlanTest(unittest.TestCase):
    def test_every_language_has_wake_command_and_reading_steps(self):
        for lang in ("it", "en", "fr"):
            kinds = [item["kind"] for item in voice_training.plan(lang)]
            self.assertGreaterEqual(kinds.count("wake"), 5)
            self.assertGreaterEqual(kinds.count("command"), 3)
            self.assertGreaterEqual(kinds.count("reading"), 2)
        self.assertEqual(voice_training.plan("de"), voice_training.plan("it"))

    def test_custom_assistant_name_in_plan(self):
        plan = voice_training.plan("it", custom_name="Astra")
        wake_texts = [item["text"] for item in plan if item["kind"] == "wake"]
        self.assertIn("Astra", wake_texts)
        self.assertIn("Hey Astra", wake_texts)
        cmd_texts = [item["text"] for item in plan if item["kind"] == "command"]
        self.assertTrue(any("Astra" in c for c in cmd_texts))

    def test_the_way_a_person_says_the_name_is_extracted(self):
        cases = {"Nuxiva": "nuxiva", "nu xiva": "nuxiva", "Hey Nuxiva": "nuxiva", "Ehi Nuxiba, che ore sono": "nuxiba",
                 "dis Nuxiva": "nuxiva"}
        for heard, variant in cases.items():
            with self.subTest(heard=heard):
                self.assertEqual(learner_module.name_variant(heard), variant)
        for heard in ("che ore sono", "la catena", ""):
            with self.subTest(heard=heard):
                self.assertIsNone(learner_module.name_variant(heard))

    def test_steps_are_judged_by_kind(self):
        wake, command, reading = ({"kind": k, "text": t} for k, t in (("wake", "Nuxiva"), ("command", "Nuxiva, che ore sono?"),
                                                                       ("reading", "Il gatto dorme.")))
        self.assertTrue(voice_training.evaluate(wake, "nu xiva")["ok"])
        self.assertFalse(voice_training.evaluate(wake, "buongiorno")["ok"])
        self.assertTrue(voice_training.evaluate(command, "Nuxiba che ore sono")["ok"])
        self.assertFalse(voice_training.evaluate(command, "Nuxiva accendi la luce")["ok"])
        self.assertTrue(voice_training.evaluate(reading, "il gatto dorme")["ok"])


class LearnerTeachTest(unittest.TestCase):
    def test_a_taught_variant_wakes_at_once(self):
        with tempfile.TemporaryDirectory() as tmp, mock.patch.object(learner_module, "LEARN_FILE", Path(tmp) / "l.json"):
            learner = learner_module.Learner()
            self.assertIsNone(learner.find_wake("naxina accendi la luce"))
            self.assertTrue(learner.teach("naxina"))
            self.assertIsNotNone(learner.find_wake("naxina accendi la luce"))
            self.assertFalse(learner.teach("catena"))


class RecordTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.patch = mock.patch.object(people, "PEOPLE_DIR", Path(self.tmp.name))
        self.patch.start()
        people.ensure("nunzio", "Nunzio")

    def tearDown(self):
        self.patch.stop()
        self.tmp.cleanup()

    def answers(self):
        plan = voice_training.plan("it")
        heard = {"wake": "nu xiva", "command": "", "reading": "testo letto", "passage": ""}
        out = []
        for i, item in enumerate(plan):
            said = item["text"] if item["kind"] in ("command", "passage") else heard[item["kind"]]
            out.append({"index": i, "heard": said, "level": {"rms": 0.07, "peak": 0.99, "clipping": 0.05, "advice": "lower"}})
        return out

    def test_training_builds_the_personal_dictionary(self):
        result = voice_training.record("nunzio", "it", self.answers())
        self.assertEqual(result["wake_variants"], ["nuxiva"])
        self.assertEqual(result["language"], "it")
        self.assertEqual(result["score"], 100)
        self.assertTrue(all(row["heard"] == "nu xiva" for row in result["dictionary"]))
        self.assertEqual(result["level"]["advice"], "lower")
        self.assertIn("voice_training", json.loads((Path(self.tmp.name) / "nunzio.json").read_text(encoding="utf-8")))

    def test_untrusted_results_are_rejected(self):
        for bad in ([], [{"index": 999, "heard": "x"}], [{"index": "0", "heard": "x"}], "testo", [{"heard": "x"}] * 41):
            with self.subTest(bad=str(bad)[:40]):
                with self.assertRaises(ValueError):
                    voice_training.record("nunzio", "it", bad)
        with self.assertRaises(LookupError):
            voice_training.record("nessuno", "it", self.answers())
        long = voice_training.record("nunzio", "it", [{"index": 0, "heard": "x" * 5000, "level": {"rms": "rotto"}}])
        self.assertLessEqual(len(long["results"][0]["heard"]), voice_training.MAX_TEXT)
        self.assertEqual(long["level"]["rms"], 0.0)

    def test_the_display_saves_and_closes_the_request(self):
        store.voice_training = {"id": "abc", "slug": "nunzio"}
        request = mock.Mock(headers={"content-length": "100"})
        request.json = mock.AsyncMock(return_value={"lang": "it", "answers": self.answers()})
        with mock.patch("agenti.people.api.require_display"), mock.patch.object(store, "touch"):
            result = asyncio.run(api.display_voice_training_save("nunzio", request))
        self.assertEqual(result["score"], 100)
        self.assertEqual(store.voice_training, {})

    def test_oversized_display_payloads_are_refused(self):
        request = mock.Mock(headers={"content-length": str(api.TRAINING_BODY_LIMIT + 1)})
        with mock.patch("agenti.people.api.require_display"), self.assertRaises(HTTPException) as caught:
            asyncio.run(api.display_voice_training_save("nunzio", request))
        self.assertEqual(caught.exception.status_code, 413)



class SetupTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.patch = mock.patch.object(people, "PEOPLE_DIR", Path(self.tmp.name))
        self.patch.start()
        people.ensure("nunzio", "Nunzio")

    def tearDown(self):
        self.patch.stop()
        self.tmp.cleanup()
        voice_training.SETUPS.clear()

    def test_the_setup_plan_captures_the_face_then_calibrates_the_voice_with_a_passage(self):
        steps = voice_training.setup_plan("it")
        self.assertEqual([s["view"] for s in steps if s["kind"] == "face"], list(voice_training.FACE_VIEWS))
        self.assertEqual(steps[len(voice_training.FACE_VIEWS):], voice_training.plan("it"))
        passage = " ".join(s["text"] for s in steps if s["kind"] == "passage")
        self.assertGreaterEqual(len(passage.split()), 60)

    def test_a_passage_counts_only_when_most_words_are_understood(self):
        item = {"kind": "passage", "text": "Ogni mattina preparo il caffè e apro le finestre di casa."}
        self.assertTrue(voice_training.evaluate(item, "ogni mattina preparo il caffe e apro le finestre di casa")["ok"])
        self.assertFalse(voice_training.evaluate(item, "ogni mattina")["ok"])

    def test_mistakes_heard_while_reading_correct_later_transcripts(self):
        results = [{"said": "Vorrei sapere che tempo farà domani pomeriggio e se devo portare l'ombrello.",
                    "heard": "Vorrei sapere che tempo fara domani pomerigio e se devo portare lombrello"},
                   {"said": "accendi la luce", "heard": "accendi la voce"}]
        found = voice_training.corrections(results)
        self.assertIn({"heard": "pomerigio", "said": "pomeriggio"}, found)
        self.assertNotIn("voce", [f["heard"] for f in found])
        profile = people.load("nunzio")
        profile["voice_training"] = {"corrections": found}
        people.save(profile)
        self.assertEqual(voice_training.corrected("nunzio", "Domani pomerigio porto Lombrello"),
                         "Domani pomeriggio porto L'ombrello")
        self.assertEqual(voice_training.corrected("nunzio", "la mia voce"), "la mia voce")
        self.assertEqual(voice_training.corrected("", "pomerigio"), "pomerigio")

    def test_setup_answers_use_the_setup_plan_and_skip_face_steps(self):
        steps = voice_training.setup_plan("it")
        first_voice = len(voice_training.FACE_VIEWS)
        result = voice_training.record("nunzio", "it", [{"index": first_voice, "heard": "nu xiva"}], setup=True)
        self.assertEqual(result["wake_variants"], ["nuxiva"])
        with self.assertRaises(ValueError):
            voice_training.record("nunzio", "it", [{"index": 0, "heard": "x"}], setup=True)
        self.assertEqual(steps[0]["kind"], "face")

    def test_face_capture_is_allowed_only_while_a_setup_is_open(self):
        self.assertFalse(voice_training.setup_open("nunzio"))
        voice_training.open_setup("nunzio", now=1000.0)
        self.assertTrue(voice_training.setup_open("nunzio", now=1001.0))
        self.assertFalse(voice_training.setup_open("nunzio", now=1000.0 + voice_training.SETUP_SECONDS + 1))
        voice_training.close_setup("nunzio")
        self.assertFalse(voice_training.setup_open("nunzio", now=1001.0))

    def test_the_display_cannot_capture_a_face_without_a_setup(self):
        request = mock.Mock(query_params={"kind": "front"})
        with mock.patch("agenti.people.api.require_display"), self.assertRaises(HTTPException) as caught:
            asyncio.run(api.display_setup_view("nunzio", request))
        self.assertEqual(caught.exception.status_code, 403)
        bad = mock.Mock(query_params={"kind": "body"})
        with mock.patch("agenti.people.api.require_display"), self.assertRaises(HTTPException) as caught:
            asyncio.run(api.display_setup_view("nunzio", bad))
        self.assertEqual(caught.exception.status_code, 400)


class SetupCommandTest(unittest.TestCase):
    def test_the_spoken_command_starts_a_full_setup(self):
        from agenti.chat import voice_id
        for text in ("avvia configurazione utente", "Nuxiva, avvia la configurazione utente", "rifai la configurazione da zero"):
            with self.subTest(text=text):
                self.assertTrue(voice_id.SETUP.search(text))
        self.assertFalse(voice_id.SETUP.search("avvia la configurazione del router"))
        profile = {"slug": "nunzio", "name": "Nunzio", "first_name": "Nunzio"}
        with mock.patch.object(voice_id, "_setup_person", return_value=profile), \
                mock.patch.object(voice_id, "forget") as forget:
            reply, ui = voice_id.setup("avvia configurazione utente")
        forget.assert_called_once_with("nunzio")
        self.assertTrue(ui["setup"])
        self.assertEqual(ui["plan"][0]["kind"], "face")
        self.assertTrue(voice_training.setup_open("nunzio"))
        voice_training.SETUPS.clear()
        with mock.patch.object(voice_id, "_setup_person", return_value=None):
            reply, ui = voice_id.setup("avvia configurazione utente")
        self.assertEqual(ui, {"mode": "face"})


if __name__ == "__main__":
    unittest.main()


class ConditionsTest(unittest.TestCase):
    def test_plan_covers_tones_and_distances_with_the_chosen_name(self):
        plan = voice_training.plan("it", custom_name="Astra")
        tones = {item["tone"] for item in plan}
        distances = {item["distance"] for item in plan}
        self.assertEqual(tones, set(voice_training.TONES))
        self.assertEqual(distances, set(voice_training.DISTANCES))
        self.assertFalse(any("nuxiva" in item["text"].lower() for item in plan))
        self.assertLessEqual(len(plan), voice_training.MAX_ITEMS)

    def test_summary_flags_weak_far_speech_and_clipping(self):
        def res(tone, distance, ok):
            return {"tone": tone, "distance": distance, "ok": ok}

        results = [res("normal", "near", True), res("normal", "far", False), res("normal", "far", False), res("soft", "near", True)]
        levels = [{"rms": 0.05, "clipping": 0.0}, {"rms": 0.01, "clipping": 0.0}, {"rms": 0.01, "clipping": 0.0},
                  {"rms": 0.03, "clipping": 0.05}]
        groups, tips = voice_training.summarize(results, levels)
        self.assertEqual(groups["normal_far"], {"ok": 0, "total": 2, "rms": 0.01})
        self.assertIn("far_weak", tips)
        self.assertIn("clipping", tips)
        self.assertNotIn("soft_weak", tips)

    def test_training_made_under_another_name_is_stale(self):
        with mock.patch.object(voice_training, "get_assistant_name", return_value="Astra"):
            self.assertTrue(voice_training.stale({"assistant": "Nuxiva"}))
            self.assertFalse(voice_training.stale({"assistant": "astra"}))
            self.assertFalse(voice_training.stale({}))
