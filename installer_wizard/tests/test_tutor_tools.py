import asyncio
import os
import stat
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from agenti.agent import registry
from agenti.authz.principal import Principal, current
from agenti.didattica import tutor
from agenti.didattica.tools import tutor_tools

REAL_BIN = Path(__file__).resolve().parents[2] / "native" / "target" / "debug" / "nuxiva-tutor"


def run(coro):
    return asyncio.run(coro)


class TutorParsingTest(unittest.TestCase):
    def test_cards_are_parsed_from_lines(self):
        cards = tutor.parse_cards("Geografia", "Capitale d'Italia :: Roma\nfiume più lungo | Po\nsenza separatore\n :: vuota")
        self.assertEqual([(c["front"], c["back"]) for c in cards], [("Capitale d'Italia", "Roma"), ("fiume più lungo", "Po")])

    def test_learner_slug_is_sanitized(self):
        token = current.set(Principal(slug="../root"))
        try:
            self.assertEqual(tutor.learner(), "ospite")
        finally:
            current.reset(token)
        token = current.set(Principal(slug="Marta"))
        try:
            self.assertEqual(tutor.learner(), "marta")
        finally:
            current.reset(token)

    def test_tools_are_registered_for_the_teacher(self):
        for name in ("tutor_add_cards", "tutor_next", "tutor_answer", "tutor_rate", "tutor_progress"):
            self.assertEqual(registry.TOOLS[name]["agent"], "didattica")

    def test_missing_binary_is_reported(self):
        with tempfile.TemporaryDirectory() as folder, mock.patch.dict(os.environ, {"NUXIVA_TUTOR_DATA": folder, "NUXIVA_TUTOR_BIN": "/nonexistent/nuxiva-tutor"}):
            text = run(tutor_tools.tutor_progress())
        self.assertIn("non è installato", text)

    def test_corrupted_deck_is_refused(self):
        with tempfile.TemporaryDirectory() as folder, mock.patch.dict(os.environ, {"NUXIVA_TUTOR_DATA": folder}):
            Path(folder, "ospite.json").write_text("{nope")
            with self.assertRaises(tutor.TutorRefused):
                tutor.load("ospite")


@unittest.skipUnless(os.access(REAL_BIN, os.X_OK), "nuxiva-tutor non compilato")
class TutorEndToEndTest(unittest.TestCase):
    def test_full_study_session(self):
        with tempfile.TemporaryDirectory() as folder, mock.patch.dict(os.environ, {"NUXIVA_TUTOR_DATA": folder, "NUXIVA_TUTOR_BIN": str(REAL_BIN)}):
            added = run(tutor_tools.tutor_add_cards("Chimica", "Simbolo del sodio :: Na\nSimbolo del ferro :: Fe"))
            self.assertIn("Aggiunte 2 schede", added)
            self.assertIn("già presenti", run(tutor_tools.tutor_add_cards("Chimica", "Simbolo del sodio :: Na")))
            due = run(tutor_tools.tutor_next())
            self.assertIn("#0 [Chimica] (nuova): Simbolo del sodio", due)
            self.assertIn("Giusto", run(tutor_tools.tutor_answer(0, "na")))
            self.assertIn("Non corretto", run(tutor_tools.tutor_answer(1, "Fo")))
            self.assertIn("Registrato", run(tutor_tools.tutor_rate(1, "difficile")))
            progress = run(tutor_tools.tutor_progress())
            self.assertIn("Chimica: 2/2 imparate", progress)
            mode = stat.S_IMODE(Path(folder, "ospite.json").stat().st_mode)
            self.assertEqual(mode, 0o600)
