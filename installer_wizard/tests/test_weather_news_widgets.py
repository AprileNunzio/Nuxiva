import importlib.util
import time
import unittest
from pathlib import Path
from unittest import mock

BASE = Path(__file__).resolve().parents[1] / "agenti" / "domotica" / "weather" / "widget"


def load(name: str):
    spec = importlib.util.spec_from_file_location(f"{name}_weather_news_test", BASE / name / "source.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def cached(payload: dict):
    return mock.patch("agenti.weather.provider.cache", {"k": (time.time(), payload)})


class RainSoonTest(unittest.TestCase):
    def test_start_and_stop_are_found_within_the_hour(self):
        src = load("rain_soon")
        self.assertEqual(src.change([0, 0.05, 1.2, 2.0]), ("starts", 30))
        self.assertEqual(src.change([1.5, 0.8, 0.0, 0.0, 0.0]), ("stops", 30))
        self.assertIsNone(src.change([0, 0, 0, 0, 0, 3.0]))
        self.assertEqual(src.change([1.5, 0.0, 0.9, 0.0, 0.0]), ("stops", 3 * 15))
        self.assertIsNone(src.change([None, 2.0]))
        self.assertIsNone(src.change([0.15, 2.0]))

    def test_source_reads_the_latest_nowcast(self):
        src = load("rain_soon")
        with cached({"location": "Napoli", "nowcast": [{"rain": 0}, {"rain": 0.4}, {"rain": "x"}]}):
            data = src.source()
        self.assertEqual((data["level"], data["minutes"], data["slots"]), ("starts", 15, [0.0, 0.4, None]))
        with cached({"nowcast": [{"rain": 0}, {"rain": 0}]}):
            self.assertIsNone(src.source())


class WarningTest(unittest.TestCase):
    def test_red_wins_and_expired_warnings_are_dropped(self):
        src = load("weather_warning")
        now = time.time()
        alerts = [{"event": "Vento", "level": "yellow", "severity": "moderate", "onset": now, "expires": now + 3600},
                  {"event": "Alluvione", "level": "red", "severity": "extreme", "onset": now + 60, "expires": now + 7200},
                  {"event": "Vecchia", "level": "orange", "severity": "severe", "onset": now - 9000, "expires": now - 60}]
        with cached({"location": "Napoli", "alerts": alerts}):
            data = src.source()
        self.assertEqual(data["level"], "red")
        self.assertEqual([a["event"] for a in data["items"]], ["Alluvione", "Vento"])
        with cached({"alerts": []}):
            self.assertIsNone(src.source())
        with cached({"alerts": [{"event": "Caldo", "severity": "severe", "level": ""}]}):
            self.assertEqual(src.source()["level"], "orange")


class MoonTest(unittest.TestCase):
    def test_only_full_or_new_moon_nights(self):
        src = load("moon_tonight")
        self.assertEqual(src._event(14.8), "full")
        self.assertEqual(src._event(0.3), "new")
        self.assertEqual(src._event(29.2), "new")
        self.assertEqual(src._event(7.0), "")
