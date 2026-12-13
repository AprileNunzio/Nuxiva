import asyncio
import sys
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path[:0] = [str(ROOT), str(ROOT / "backend")]

from agenti.experts import power_chat


def say(text):
    return asyncio.run(power_chat.answer(text))[0]


class PowerByVoiceTest(unittest.TestCase):
    def setUp(self):
        power_chat._pending.clear()
        self.run = mock.AsyncMock(return_value="codice di uscita 0\nok")
        patches = [mock.patch.object(power_chat.admin, "power", self.run),
                   mock.patch.object(power_chat, "_speaker", lambda: "boss"),
                   mock.patch.object(power_chat.gate, "tool", lambda *a: SimpleNamespace(allowed=True)),
                   mock.patch.object(power_chat.gate, "refusal", lambda d: "no")]
        for patch in patches:
            patch.start()
            self.addCleanup(patch.stop)

    def test_it_asks_first_and_acts_only_on_a_yes(self):
        self.assertIn("Confermi il riavvio", say("Nuxiva, riavvia il server"))
        self.run.assert_not_called()
        say("confermo")
        self.run.assert_awaited_once_with("reboot", 1)

    def test_no_stops_it_and_other_sentences_are_not_ours(self):
        say("spegni il server")
        say("no")
        self.run.assert_not_called()
        for text in ("sì", "spegni la luce", "riavvia il server multimediale", "come si riavvia il server?"):
            with self.assertRaises(LookupError):
                say(text)

    def test_who_may_not_administer_is_refused(self):
        with mock.patch.object(power_chat.gate, "tool", lambda *a: SimpleNamespace(allowed=False)):
            self.assertEqual(say("spegni il server"), "no")
        with self.assertRaises(LookupError):
            say("confermo")


if __name__ == "__main__":
    unittest.main()
