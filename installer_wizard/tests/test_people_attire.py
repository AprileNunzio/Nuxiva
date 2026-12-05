import tempfile
import time
import unittest
from pathlib import Path
from unittest import mock

from agenti.people import attire, people


def seen(slug: str, color: str = "blue", confidence: float = 0.8, known: bool = True, state: str = "live") -> dict:
    return {"slug": slug, "known": known, "liveness": {"state": state},
            "attire": {"color": color, "confidence": confidence}}


class AttireMemoryTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.dir = Path(self.tmp.name)
        self.patch = mock.patch.object(people, "PEOPLE_DIR", self.dir)
        self.patch.start()
        people.ensure("nunzio", "Nunzio")
        self.memory = attire.AttireMemory()
        self.day = time.mktime((2026, 12, 5, 10, 0, 0, 0, 0, -1))

    def tearDown(self):
        self.patch.stop()
        self.tmp.cleanup()

    def test_the_clothes_of_a_known_person_are_remembered_privately_by_day(self):
        self.assertEqual(self.memory.ingest([seen("nunzio")], now=self.day), ["nunzio"])
        self.memory.ingest([seen("nunzio", "blue")], now=self.day + 120)
        self.memory.ingest([seen("nunzio", "red")], now=self.day + 86400)
        view = self.memory.view("nunzio")
        self.assertEqual(view["favourite"], "blue")
        self.assertEqual(view["last"]["color"], "red")
        self.assertEqual([d["color"] for d in view["days"]], ["red", "blue"])
        public = (self.dir / "nunzio.json").read_text(encoding="utf-8")
        self.assertNotIn("attire_traits", public)

    def test_strangers_spoofs_doubtful_readings_and_quick_repeats_are_ignored(self):
        self.assertEqual(self.memory.ingest([seen("nunzio", known=False)], now=self.day), [])
        self.assertEqual(self.memory.ingest([seen("nunzio", state="spoof")], now=self.day), [])
        self.assertEqual(self.memory.ingest([seen("nunzio", confidence=0.3)], now=self.day), [])
        self.assertEqual(self.memory.ingest([seen("nunzio")], now=self.day), ["nunzio"])
        self.assertEqual(self.memory.ingest([seen("nunzio")], now=self.day + 10), [])

    def test_people_who_withdrew_consent_are_not_observed(self):
        profile = people.load("nunzio")
        profile["consent"] = False
        people.save(profile)
        self.assertEqual(self.memory.ingest([seen("nunzio")], now=self.day), [])


if __name__ == "__main__":
    unittest.main()
