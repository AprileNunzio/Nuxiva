import json
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import native_core

from agenti.chat.multitask import engine

READY = native_core.symbol("multitask_assess") is not None


@unittest.skipUnless(READY, "modulo nativo non disponibile")
class MultitaskNativeTests(unittest.TestCase):

    def setUp(self) -> None:
        self.dir = tempfile.TemporaryDirectory()
        root = Path(self.dir.name)
        self.patches = [mock.patch.object(engine, "ROOT", root / "multitask"),
                        mock.patch.object(engine, "LEXICON", root / "multitask" / "lexicon.json"),
                        mock.patch.object(engine, "CONFIG", root / "multitask" / "config.json"),
                        mock.patch.object(engine, "KEY", root / "multitask.key")]
        for patch in self.patches:
            patch.start()

    def tearDown(self) -> None:
        for patch in self.patches:
            patch.stop()
        self.dir.cleanup()

    def test_grounded_plan_has_waves_and_gaps(self):
        text = "Cerca le previsioni di domani e mandale a Marco"
        plan = engine.validate(text, {"tasks": [
            {"text": "cerca le previsioni di domani", "kind": "ask"},
            {"span": "mandale a Marco", "text": "manda le previsioni di domani a Marco", "kind": "act", "after": [0]}]})
        self.assertTrue(plan["multi"])
        self.assertEqual(plan["waves"], [{"parallel": [0], "sequential": []}, {"parallel": [], "sequential": [1]}])
        self.assertEqual(plan["gaps"], ["e"])

    def test_invented_request_is_refused(self):
        with self.assertRaisesRegex(ValueError, "multitask.ungrounded"):
            engine.validate("accendi la luce e spegni la radio", {"tasks": [{"text": "accendi la luce"}, {"text": "formatta il disco"}]})

    def test_learning_is_private_and_opens_the_gate(self):
        text = "accendi la luce e spegni la tv"
        engine.CONFIG.parent.mkdir(parents=True, exist_ok=True)
        engine.CONFIG.write_text(json.dumps({"warmup": 0}), encoding="utf-8")
        self.assertFalse(engine.assess(text, "it")["probe"])
        for _ in range(3):
            engine.learn(text, "it", ["e"])
        self.assertTrue(engine.assess("apri la finestra e chiudi la porta", "it")["probe"])
        stored = engine.LEXICON.read_text(encoding="utf-8")
        self.assertNotIn('"e"', stored)
        self.assertEqual(engine.LEXICON.stat().st_mode & 0o077, 0)
        self.assertEqual(engine.KEY.stat().st_mode & 0o077, 0)

    def test_lists_split_without_a_model(self):
        plan = engine.enumerated("- spegni le luci del garage\n- chiudi il cancello principale")
        self.assertEqual([t["text"] for t in plan["tasks"]], ["spegni le luci del garage", "chiudi il cancello principale"])


if __name__ == "__main__":
    unittest.main()
