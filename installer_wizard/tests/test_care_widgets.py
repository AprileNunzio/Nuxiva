import importlib.util
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest import mock

from agenti.home_assistant import home

ROOT = Path(__file__).resolve().parents[1] / "agenti"


def load(rel: str):
    spec = importlib.util.spec_from_file_location(f"{Path(rel).parent.name}_care_test", ROOT / rel / "source.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def brain(entities: dict, states: dict, areas: dict):
    return SimpleNamespace(entities=entities, states=states, areas={a: {"name": a.title()} for a in areas}, area_entities=areas)


def sensor(cls: str, domain: str = "sensor", name: str = "S") -> dict:
    return {"name": name, "domain": domain, "device_class": cls}


class BatteriesTest(unittest.TestCase):
    def test_only_low_batteries_show_sorted_by_urgency(self):
        src = load("domotica/home_assistant/widget/home_batteries")
        ents = {"sensor.a": sensor("battery", name="Porta"), "sensor.b": sensor("battery", name="Tele"), "sensor.c": sensor("battery"),
                "binary_sensor.d": sensor("battery", "binary_sensor", "Fumo"), "sensor.t": sensor("temperature")}
        fine = {"sensor.a": {"state": "80"}, "sensor.b": {"state": "55"}, "sensor.c": {"state": "unavailable"}, "binary_sensor.d": {"state": "off"}, "sensor.t": {"state": "3"}}
        with mock.patch.object(home, "brain", brain(ents, fine, {"ingresso": ["sensor.a"]})):
            self.assertIsNone(src.source())
        low = {**fine, "sensor.a": {"state": "15"}, "sensor.b": {"state": "6"}}
        with mock.patch.object(home, "brain", brain(ents, low, {"ingresso": ["sensor.a"]})):
            data = src.source()
        self.assertEqual(data["level"], "critical")
        self.assertEqual([(b["name"], b["pct"]) for b in data["items"]], [("Tele", 6), ("Porta", 15)])
        self.assertEqual((data["items"][1]["area"], data["fine"]), ("Ingresso", 1))
        with mock.patch.object(home, "brain", brain(ents, {**fine, "binary_sensor.d": {"state": "on"}}, {})):
            self.assertEqual(src.source()["items"][0]["pct"], None)


class AirTest(unittest.TestCase):
    def test_advice_follows_the_worst_room(self):
        src = load("domotica/home_assistant/widget/indoor_air")
        ents = {"sensor.c1": sensor("carbon_dioxide"), "sensor.h1": sensor("humidity"), "sensor.h2": sensor("humidity"), "sensor.t2": sensor("temperature")}
        areas = {"camera": ["sensor.c1", "sensor.h1"], "bagno": ["sensor.h2", "sensor.t2"]}
        good = {"sensor.c1": {"state": "700"}, "sensor.h1": {"state": "50"}, "sensor.h2": {"state": "55"}, "sensor.t2": {"state": "22.44"}}
        with mock.patch.object(home, "brain", brain(ents, good, areas)):
            self.assertIsNone(src.source())
        with mock.patch.object(home, "brain", brain(ents, {**good, "sensor.c1": {"state": "1600"}, "sensor.h2": {"state": "68"}}, areas)):
            data = src.source()
        self.assertEqual(data["level"], "bad")
        self.assertEqual([(r["area"], r["advice"]) for r in data["rooms"]], [("Camera", "ventilate"), ("Bagno", "dry")])
        self.assertEqual(data["rooms"][1]["temp"], 22.4)
        with mock.patch.object(home, "brain", brain(ents, {**good, "sensor.h1": {"state": "25"}}, areas)):
            data = src.source()
        self.assertEqual((data["level"], data["rooms"][0]["advice"]), ("stale", "humidify"))


class BackupTest(unittest.TestCase):
    def test_hidden_when_on_time_and_loud_when_failed(self):
        src = load("infrastruttura/backup/widget/backup_status")
        now = 1_800_000_000.0
        status = {"enabled": True, "interval_hours": 24, "total_size": 10, "next": now, "items": [{"created": now - 20 * 3600, "sha256": "x"}]}
        self.assertIsNone(src._state(status, {}, now))
        late = {**status, "items": [{"created": now - 50 * 3600, "sha256": "x"}]}
        self.assertEqual(src._state(late, {}, now)["level"], "overdue")
        self.assertEqual(src._state({**status, "items": []}, {}, now)["level"], "never")
        self.assertEqual(src._state(status, {"ts": now - 60}, now)["level"], "failed")
        self.assertIsNone(src._state({**late, "interval_hours": 0}, {}, now))
        self.assertIsNone(src._state({**late, "enabled": False}, {}, now))


class AllClearTest(unittest.TestCase):
    def test_only_known_topics_are_confirmed(self):
        from agenti.desktop import all_clear
        with mock.patch("agenti.desktop.desk.desk.show") as show:
            all_clear.confirm("mail")
            show.assert_called_once_with("all_clear", {"topic": "mail"}, key="all_clear:mail")
            with self.assertRaises(ValueError):
                all_clear.confirm("<script>")
