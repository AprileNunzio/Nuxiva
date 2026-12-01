import tempfile
import unittest
from datetime import datetime
from pathlib import Path

from sealed import SealedFile

from agenti.people import arrivals
from agenti.tasks.reminders import Reminders, parse_when
from agenti.weather.outfit import advise


class OutfitTest(unittest.TestCase):
    def test_cold_rainy_day_asks_for_heavy_clothes_and_umbrella(self):
        out = advise({"tmin": 2, "tmax": 7, "feels_min": -1, "feels_max": 5, "rain": 85, "gust": 20, "uv": 1}, {"tmax": 13})
        self.assertGreaterEqual(out["layers"], 3)
        self.assertIn("umbrella", out["items"])
        self.assertIn("gloves", out["items"])
        self.assertEqual(out["swing"], -6)
        self.assertTrue({"rain", "cold", "swing"} <= set(out["reasons"]))

    def test_mild_day_is_not_notable(self):
        out = advise({"tmin": 15, "tmax": 22, "rain": 10, "gust": 15, "uv": 3}, {"tmax": 21})
        self.assertFalse(out["notable"])
        self.assertEqual(out["items"], [])

    def test_snow_replaces_umbrella_with_boots_and_missing_data_is_safe(self):
        out = advise({"tmin": -4, "tmax": 0, "rain": 90, "snow_sum": 3})
        self.assertIn("boots", out["items"])
        self.assertNotIn("umbrella", out["items"])
        self.assertEqual(advise({})["layers"], 0)


class RemindersTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        root = Path(self.tmp.name)
        self.file = SealedFile(root / "r.sealed", root / "r.key")
        self.r = Reminders(self.file)

    def tearDown(self):
        self.tmp.cleanup()

    def test_reminder_is_encrypted_shown_an_hour_before_and_rings_once(self):
        self.r.add("Andare dal cliente", 10_000, owner="nunzio", now=0)
        self.assertNotIn(b"cliente", (Path(self.tmp.name) / "r.sealed").read_bytes())
        self.assertEqual(self.r.tick(5_000), ([], []))
        shown, rang = self.r.tick(7_000)
        self.assertEqual((len(shown), rang), (1, []))
        shown, rang = self.r.tick(10_001)
        self.assertEqual(len(rang), 1)
        self.assertEqual(Reminders(self.file).tick(10_002)[1], [])
        self.assertEqual(self.r.tick(20_000), ([], []))

    def test_bad_input_is_refused(self):
        with self.assertRaises(ValueError):
            self.r.add("  ", 100, now=0)
        with self.assertRaises(ValueError):
            self.r.add("x", 10 ** 12, now=0)

    def test_cancel_by_words(self):
        self.r.add("Chiamare il dentista", 500, now=0)
        self.assertEqual(self.r.cancel("dentista"), 1)
        self.assertEqual(self.r.upcoming(0), [])

    def test_parse_when_handles_clock_iso_and_words(self):
        now = datetime(2026, 12, 1, 10, 0).timestamp()
        self.assertEqual(datetime.fromtimestamp(parse_when("16:00", now)).hour, 16)
        self.assertEqual(datetime.fromtimestamp(parse_when("09:00", now)).day, 2)
        self.assertEqual(datetime.fromtimestamp(parse_when("2026-12-03T08:30", now)).day, 3)
        self.assertEqual(datetime.fromtimestamp(parse_when("domani alle 9", now)).day, 2)
        with self.assertRaises(ValueError):
            parse_when("boh", now)


class ArrivalsTest(unittest.TestCase):
    def test_recent_arrivals_expire_and_do_not_repeat(self):
        arrivals.clear()
        arrivals.record("anna", "Anna", 3600, now=100)
        arrivals.record("anna", "Anna", 3600, now=200)
        self.assertEqual(len(arrivals.recent(300)), 1)
        self.assertEqual(arrivals.recent(100 + arrivals.WINDOW + 200), [])
        arrivals.clear()


if __name__ == "__main__":
    unittest.main()
